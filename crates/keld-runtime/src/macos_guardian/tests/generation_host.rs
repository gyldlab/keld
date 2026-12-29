use std::io;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use super::super::generation_host::GenerationRegistrationFence;
use super::super::{
    CONTROL_CLEAR, CONTROL_CLEARED, CONTROL_PREPARE, CONTROL_PREPARED, CONTROL_REGISTERED,
    CONTROL_REVOKE, CONTROL_REVOKED, CONTROL_SPAWNED, GenerationControlRecord,
    GuardedPrimaryUpdate, RecoveryState, RestartPolicy, RevocationCause, RoleEvent, RuntimeError,
    Supervisor, SupervisorOutcome, interrupted_successor_preparation,
    is_owned_preparation_interruption, lock_recovery, read_generation_control, run_generation_host,
    terminate_registered_group, write_generation_control,
};
use super::preparation_fixture::GatedUnmarkedFailurePreparer;
use super::test_support::long_running_command;

mod clear_authority;
mod invalid_spawn_after_revoke;

#[derive(Debug, Clone, Copy)]
enum PreparationAttribution {
    Accepted,
    Requested,
    Unattributed,
}

fn guardian_exchange(
    guardian: &mut std::os::unix::net::UnixStream,
    request: &GenerationControlRecord,
    expected: u8,
) -> GenerationControlRecord {
    write_generation_control(guardian, request).expect("write guardian control request");
    let response = read_generation_control(guardian).expect("read guardian control response");
    assert_eq!(response.kind, expected);
    assert_eq!(response.attempt, request.attempt);
    response
}

fn await_bound_generation(
    updates: &mpsc::Receiver<GuardedPrimaryUpdate>,
    diagnostic: &str,
) -> crate::primary::BoundPrimaryGeneration {
    loop {
        match updates
            .recv_timeout(Duration::from_secs(5))
            .expect(diagnostic)
        {
            GuardedPrimaryUpdate::Bound(bound) => return bound,
            GuardedPrimaryUpdate::Role(_) => {}
        }
    }
}

// Native generation-host fixture: group leaders below are real direct children
// of this test process, which is the deliberately retained host/Guardian owner.
fn start_generation_host_fixture(
    host: std::os::unix::net::UnixStream,
    updates_tx: mpsc::Sender<GuardedPrimaryUpdate>,
    current: Arc<Mutex<Option<super::super::RegisteredPrimaryGeneration>>>,
    recovery: Arc<Mutex<RecoveryState>>,
) -> std::thread::JoinHandle<Result<(), RuntimeError>> {
    start_generation_host_fixture_with_setup(host, updates_tx, current, recovery, || ())
}

fn start_generation_host_fixture_with_setup<T>(
    host: std::os::unix::net::UnixStream,
    updates_tx: mpsc::Sender<GuardedPrimaryUpdate>,
    current: Arc<Mutex<Option<super::super::RegisteredPrimaryGeneration>>>,
    recovery: Arc<Mutex<RecoveryState>>,
    setup: impl FnOnce() -> T + Send + 'static,
) -> std::thread::JoinHandle<Result<(), RuntimeError>> {
    std::thread::spawn(move || {
        let _setup = setup();
        run_generation_host(
            super::super::generation_host::GenerationHostAdmission::new(
                std::process::id(),
                Instant::now() + super::super::GUARDIAN_SHUTDOWN_DEADLINE,
            ),
            host,
            &updates_tx,
            &current,
            &recovery,
            None,
            None,
        )
    })
}

#[test]
fn generation_host_rejects_out_of_order_revoke_before_prepare() {
    let (host, mut guardian) = std::os::unix::net::UnixStream::pair().expect("KGC1 pair");
    let (updates_tx, _updates_rx) = mpsc::channel();
    let current = Mutex::new(None);
    write_generation_control(
        &mut guardian,
        &GenerationControlRecord::new(CONTROL_REVOKE, 1).with_cause(RevocationCause::ChildExited),
    )
    .expect("write out-of-order revoke");
    let error = run_generation_host(
        super::super::generation_host::GenerationHostAdmission::new(
            std::process::id(), // unit peer: direct child groups belong to this harness
            Instant::now() + super::super::GUARDIAN_SHUTDOWN_DEADLINE,
        ),
        host,
        &updates_tx,
        &current,
        &Mutex::new(RecoveryState::new()),
        None,
        None,
    )
    .expect_err("revoke before prepare must fail");
    assert!(
        error.to_string().contains("invalid revoke transition"),
        "{error}"
    );
}

#[test]
fn a_guardian_that_already_closed_is_read_to_its_end_of_file() {
    for record in [None, Some(CONTROL_REVOKE)] {
        let (host, mut guardian) = std::os::unix::net::UnixStream::pair().expect("KGC1 pair");
        if let Some(kind) = record {
            write_generation_control(
                &mut guardian,
                &GenerationControlRecord::new(kind, 1).with_cause(RevocationCause::ChildExited),
            )
            .expect("write a record before closing");
        }
        drop(guardian);
        let error = run_generation_host(
            super::super::generation_host::GenerationHostAdmission::new(
                std::process::id(),
                Instant::now() + super::super::GUARDIAN_SHUTDOWN_DEADLINE,
            ),
            host,
            &mpsc::channel().0,
            &Mutex::new(None),
            &Mutex::new(RecoveryState::new()),
            None,
            None,
        )
        .expect_err("neither case is an orderly shutdown");
        if record.is_some() {
            assert!(
                error.to_string().contains("invalid revoke transition"),
                "{error}"
            );
        } else {
            assert_eq!(
                super::super::generation_host::runtime_io_kind(&error),
                Some(io::ErrorKind::UnexpectedEof)
            );
        }
    }
}

/// GH-1710: the owner has no timer, so the end of the Guardian must reach it, also
/// while a process still holds the control stream open and before the owner listens.
#[test]
fn the_owner_is_told_that_the_guardian_ended() {
    let mut guardian = std::process::Command::new("/bin/cat")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .spawn()
        .expect("guardian stand-in");
    let (host, mut control) = std::os::unix::net::UnixStream::pair().expect("KGC1 pair");
    let admission = super::super::generation_host::GenerationHostAdmission::new(
        guardian.id(),
        Instant::now() + super::super::GUARDIAN_SHUTDOWN_DEADLINE,
    );
    let changes = Arc::clone(&admission.changes);
    let (signal_tx, signals) = mpsc::channel();
    let early = signal_tx.clone();
    changes.watch(Box::new(move |ending| {
        let _ = early.send(ending);
    }));
    assert_eq!(signals.recv_timeout(Duration::from_secs(5)), Ok(false));
    let mut recovery = RecoveryState::new();
    recovery.arm();
    let recovery = Arc::new(Mutex::new(recovery));
    let host_recovery = Arc::clone(&recovery);
    let (updates_tx, _updates_rx) = mpsc::channel();
    let worker = std::thread::spawn(move || {
        run_generation_host(
            admission,
            host,
            &updates_tx,
            &Mutex::new(None),
            &host_recovery,
            None,
            None,
        )
    });
    write_generation_control(
        &mut control,
        &GenerationControlRecord::new(super::super::CONTROL_PREPARE, 1),
    )
    .expect("first record");
    control
        .set_read_timeout(Some(Duration::from_secs(5)))
        .expect("control deadline");
    let mut prepared = [0; 1];
    std::io::Read::read_exact(&mut control, &mut prepared).expect("PREPARED record");
    drop(guardian.stdin.take());
    while !signals
        .recv_timeout(Duration::from_secs(5))
        .expect("the end of the Guardian")
    {}
    guardian.wait().expect("reap");
    changes.watch(Box::new(move |ending| {
        let _ = signal_tx.send(ending);
    }));
    assert_eq!(signals.recv_timeout(Duration::from_secs(5)), Ok(true));
    drop(control);
    assert!(worker.join().expect("worker").is_err());
}

/// GH-1710: without a new record, the generation host makes no timed read.
#[test]
fn an_idle_generation_host_waits_for_the_next_record() {
    let (host, mut guardian) = std::os::unix::net::UnixStream::pair().expect("KGC1 pair");
    guardian
        .set_read_timeout(Some(Duration::from_secs(5)))
        .expect("guardian control deadline");
    let recovery = Arc::new(Mutex::new(RecoveryState::new()));
    let host_recovery = Arc::clone(&recovery);
    let armed = Arc::new(AtomicBool::new(false));
    let (idle_tx, idle_rx) = mpsc::sync_channel(1);
    let (entered, _entered) = mpsc::sync_channel(1);
    let (_release, release) = mpsc::channel();
    let fence = GenerationRegistrationFence {
        attempt: 1,
        entered,
        release,
        received_prepare: None,
        received_idle: Some((Arc::clone(&armed), idle_tx)),
        received_spawned: None,
    };
    let host_thread = std::thread::spawn(move || {
        run_generation_host(
            super::super::generation_host::GenerationHostAdmission::new(
                std::process::id(),
                Instant::now() + super::super::GUARDIAN_SHUTDOWN_DEADLINE,
            ),
            host,
            &mpsc::channel().0,
            &Mutex::new(None),
            &host_recovery,
            None,
            Some(&fence),
        )
    });
    for (kind, expected) in [
        (CONTROL_PREPARE, CONTROL_PREPARED),
        (CONTROL_REVOKE, CONTROL_REVOKED),
        (CONTROL_CLEAR, CONTROL_CLEARED),
    ] {
        let mut request = GenerationControlRecord::new(kind, 1);
        if kind == CONTROL_REVOKE {
            request = request.with_cause(RevocationCause::AdmissionFailed);
        }
        guardian_exchange(&mut guardian, &request, expected);
    }
    armed.store(true, Ordering::Release);
    let idle = idle_rx.recv_timeout(Duration::from_millis(500));
    {
        let mut recovery = lock_recovery(&recovery);
        recovery.deny();
        recovery.shutdown_acknowledged = true;
    }
    drop(guardian);
    host_thread
        .join()
        .expect("generation host joins")
        .expect("clean generation host EOF");
    assert!(idle.is_err(), "the idle generation host still polls");
}

fn start_watched_generation_host(
    host: std::os::unix::net::UnixStream,
    updates_tx: mpsc::Sender<GuardedPrimaryUpdate>,
    current: Arc<Mutex<Option<super::super::RegisteredPrimaryGeneration>>>,
    recovery: Arc<Mutex<RecoveryState>>,
) -> (
    mpsc::Receiver<bool>,
    std::thread::JoinHandle<Result<(), RuntimeError>>,
) {
    let admission = super::super::generation_host::GenerationHostAdmission::new(
        std::process::id(),
        Instant::now() + super::super::GUARDIAN_SHUTDOWN_DEADLINE,
    );
    let (signal_tx, signals) = mpsc::channel();
    admission.changes.watch(Box::new(move |ending| {
        let _ = signal_tx.send(ending);
    }));
    let worker = std::thread::spawn(move || {
        run_generation_host(
            admission,
            host,
            &updates_tx,
            &current,
            &recovery,
            None,
            None,
        )
    });
    (signals, worker)
}

/// GH-1710: the owner has no timer, so the physical drain must wake it.
fn clear_wakes_the_owner(
    guardian: &mut std::os::unix::net::UnixStream,
    child_pid: u32,
    signals: &mpsc::Receiver<bool>,
) {
    let _ = signals.try_iter().count();
    guardian_exchange(
        guardian,
        &GenerationControlRecord::new(CONTROL_CLEAR, 1).with_pid(child_pid),
        CONTROL_CLEARED,
    );
    assert_eq!(signals.try_iter().collect::<Vec<_>>(), [false]);
}

#[test]
fn generation_host_revokes_and_clears_before_preparing_successor() {
    use std::os::unix::net::UnixStream;

    let (host, mut guardian) = UnixStream::pair().expect("KGC1 pair");
    guardian
        .set_read_timeout(Some(Duration::from_secs(5)))
        .expect("guardian control deadline");
    let (updates_tx, updates_rx) = mpsc::channel();
    let current = Arc::new(Mutex::new(None));
    let recovery_armed = Arc::new(Mutex::new(RecoveryState::new()));
    lock_recovery(&recovery_armed).arm();
    let host_current = Arc::clone(&current);
    let host_recovery = Arc::clone(&recovery_armed);
    let (signals, host_thread) =
        start_watched_generation_host(host, updates_tx, host_current, host_recovery);

    let prepared_one = guardian_exchange(
        &mut guardian,
        &GenerationControlRecord::new(CONTROL_PREPARE, 1),
        CONTROL_PREPARED,
    );
    let app_link = String::from_utf8(prepared_one.payload)
        .unwrap_or_else(|_| panic!("g1 app link must be UTF-8"));
    let fixture_root = tempfile::tempdir().expect("owned g1 app fixture root");
    let mut child = clear_authority::start_real_bun_group(fixture_root.path(), None);
    let child_pid = child.leader.id();
    guardian_exchange(
        &mut guardian,
        &GenerationControlRecord::new(CONTROL_SPAWNED, 1).with_pid(child_pid),
        CONTROL_REGISTERED,
    );
    clear_authority::provide_fixture_app_link(&mut child, &app_link);
    drop(app_link);
    let bound = await_bound_generation(&updates_rx, "g1 bound update");
    assert_eq!(bound.attempt(), 1);
    let original_principal = bound.principal();

    guardian_exchange(
        &mut guardian,
        &GenerationControlRecord::new(CONTROL_REVOKE, 1).with_cause(RevocationCause::ChildExited),
        CONTROL_REVOKED,
    );
    terminate_registered_group(child_pid).expect("signal g1 group");
    let _ = child.leader.wait().expect("wait g1 group leader");
    clear_wakes_the_owner(&mut guardian, child_pid, &signals);
    lock_recovery(&recovery_armed).arm();
    guardian_exchange(
        &mut guardian,
        &GenerationControlRecord::new(CONTROL_PREPARE, 2),
        CONTROL_PREPARED,
    );

    guardian_exchange(
        &mut guardian,
        &GenerationControlRecord::new(CONTROL_REVOKE, 2)
            .with_cause(RevocationCause::AdmissionFailed),
        CONTROL_REVOKED,
    );
    guardian_exchange(
        &mut guardian,
        &GenerationControlRecord::new(CONTROL_CLEAR, 2),
        CONTROL_CLEARED,
    );
    {
        let mut recovery = lock_recovery(&recovery_armed);
        recovery.deny();
        recovery.shutdown_acknowledged = true;
    }
    drop(guardian);
    host_thread
        .join()
        .expect("generation host joins")
        .expect("clean generation host EOF");

    let events: Vec<RoleEvent> = updates_rx
        .try_iter()
        .filter_map(|update| match update {
            GuardedPrimaryUpdate::Role(event) => Some(event),
            GuardedPrimaryUpdate::Bound(_) => None,
        })
        .collect();
    let revoked = events
        .iter()
        .position(|event| matches!(event, RoleEvent::Revoked { attempt: 1, .. }))
        .expect("g1 Revoked event");
    let provisioned = events
        .iter()
        .position(|event| matches!(event, RoleEvent::Provisioned { attempt: 2, .. }))
        .expect("g2 Provisioned event");
    let physically_drained = events
        .iter()
        .position(|event| {
            matches!(event,
        RoleEvent::ProcessDrained { retirement }
            if retirement.attempt() == 1 && retirement.principal() == original_principal)
        })
        .expect("actual reaped native group has an exact-old-generation physical witness");
    assert!(
        revoked < physically_drained && physically_drained < provisioned,
        "physical old-process absence must follow logical revoke and precede any successor"
    );
}

#[test]
fn unmarked_successor_preparation_errors_preserve_failed_outcome() {
    use crate::SupervisorEvent;
    use PreparationAttribution::{Accepted, Requested, Unattributed};
    use io::ErrorKind::{Interrupted, InvalidData};

    const DIAGNOSTIC_PHASE: &str = "macOS guardian generation control transition";
    // Ordinary I/O kinds and public diagnostic phases do not mark an
    // intentional runtime cancellation, even after a stop fact is set.
    for attribution in [Accepted, Requested, Unattributed] {
        for (phase, kind) in [
            (DIAGNOSTIC_PHASE, Interrupted),
            (DIAGNOSTIC_PHASE, InvalidData),
            ("test unrelated preparation I/O", Interrupted),
            ("test unrelated preparation I/O", InvalidData),
        ] {
            let (entered_tx, entered_rx) = mpsc::channel();
            let (release_tx, release_rx) = mpsc::channel();
            let mut command = Command::new("/bin/sh");
            command.args([
                "-c",
                "printf KEL143_UNMARKED_G1_STDOUT; \
                 printf KEL143_UNMARKED_G1_STDERR >&2; exit 1",
            ]);
            let supervisor = Supervisor::start_prepared(
                RestartPolicy::default(),
                GatedUnmarkedFailurePreparer {
                    initial: Some(command),
                    entered_tx,
                    release_rx,
                    phase,
                    kind,
                    owned: false,
                },
            )
            .expect("initial real child must spawn");
            // Only attempt 2 reaches this fence, after actual G1 retirement.
            let entered = entered_rx.recv_timeout(Duration::from_secs(5));
            match attribution {
                Accepted => supervisor.accept_shutdown(),
                Requested => supervisor.shutdown(),
                Unattributed => {}
            }
            if entered.is_err() {
                supervisor.shutdown();
            }
            // Release before asserting so Drop cannot wait on our own gate.
            let released = release_tx.send(());
            drop(release_tx);
            entered.expect("successor preparation must reach the existing trait fence");
            released.expect("release the controlled preparation error");

            let deadline = Instant::now() + Duration::from_secs(5);
            let terminal = loop {
                let remaining = deadline
                    .checked_duration_since(Instant::now())
                    .expect("successor preparation terminal event deadline");
                match supervisor.recv_event(remaining) {
                    Some(SupervisorEvent::Started { attempt: 2, .. }) => {
                        panic!("failed successor preparation spawned G2");
                    }
                    Some(event @ (SupervisorEvent::Stopped | SupervisorEvent::Failed { .. })) => {
                        break event;
                    }
                    Some(_) => {}
                    None => panic!("no terminal successor event for {attribution:?}/{kind:?}"),
                }
            };
            let outcome = supervisor.wait_for_outcome();
            assert!(
                supervisor.current_pid().is_none(),
                "G2 must not remain live"
            );
            let ledger = supervisor.crash_ledger();
            assert_eq!(ledger.self_termination_count, 1);
            assert!(
                ledger
                    .last_self_termination
                    .is_some_and(|exit| exit.exit_code == Some(1)),
                "shutdown must preserve the already-observed G1 exit"
            );
            let output = supervisor.output();
            assert!(output.stdout.contains("KEL143_UNMARKED_G1_STDOUT"));
            assert!(output.stderr.contains("KEL143_UNMARKED_G1_STDERR"));
            assert!(
                matches!(terminal, SupervisorEvent::Failed { attempt: 2 }),
                "unmarked error became a stop: {attribution:?}/{phase}/{kind:?}: {terminal:?}"
            );
            match outcome {
                SupervisorOutcome::Failed(RuntimeError::Lifecycle {
                    phase: actual,
                    source,
                }) => {
                    assert_eq!(actual, phase);
                    assert_eq!(source.kind(), kind);
                    assert_eq!(
                        source.to_string(),
                        "controlled successor preparation failure"
                    );
                }
                other => panic!("unmarked preparation failure was hidden: {other:?}"),
            }
        }
    }
}

#[test]
fn owned_successor_interruption_requires_supervisor_stop_and_exact_attempt() {
    use crate::SupervisorEvent;
    for attribution in [
        PreparationAttribution::Accepted,
        PreparationAttribution::Requested,
        PreparationAttribution::Unattributed,
    ] {
        let (entered_tx, entered_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        let mut command = Command::new("/bin/sh");
        command.args(["-c", "exit 1"]);
        let supervisor = Supervisor::start_prepared(
            RestartPolicy::default(),
            GatedUnmarkedFailurePreparer {
                initial: Some(command),
                entered_tx,
                release_rx,
                phase: "unused marked phase",
                kind: io::ErrorKind::Interrupted,
                owned: true,
            },
        )
        .expect("initial real child");
        let entered = entered_rx.recv_timeout(Duration::from_secs(5));
        match attribution {
            PreparationAttribution::Accepted => supervisor.accept_shutdown(),
            PreparationAttribution::Requested => supervisor.shutdown(),
            PreparationAttribution::Unattributed => {}
        }
        if entered.is_err() {
            supervisor.shutdown();
        }
        let released = release_tx.send(());
        drop(release_tx);
        entered.expect("actual successor preparation fence");
        released.expect("release owned interruption");
        let deadline = Instant::now() + Duration::from_secs(5);
        let terminal = loop {
            let remaining = deadline
                .checked_duration_since(Instant::now())
                .expect("terminal event bound");
            match supervisor.recv_event(remaining) {
                Some(event @ (SupervisorEvent::Stopped | SupervisorEvent::Failed { .. })) => {
                    break event;
                }
                Some(SupervisorEvent::Started { attempt: 2, .. }) => {
                    panic!("cancelled G2 spawned")
                }
                Some(_) => {}
                None => panic!("missing owned preparation terminal"),
            }
        };
        let outcome = supervisor.wait_for_outcome();
        assert!(supervisor.current_pid().is_none());
        assert_eq!(supervisor.crash_ledger().self_termination_count, 1);
        match attribution {
            PreparationAttribution::Accepted | PreparationAttribution::Requested => {
                assert!(matches!(terminal, SupervisorEvent::Stopped));
                assert!(matches!(outcome, SupervisorOutcome::Stopped));
            }
            PreparationAttribution::Unattributed => {
                assert!(matches!(terminal, SupervisorEvent::Failed { attempt: 2 }));
                assert!(matches!(outcome, SupervisorOutcome::Failed(_)));
            }
        }
    }
    let marker = interrupted_successor_preparation(2);
    assert!(is_owned_preparation_interruption(&marker, 2));
    assert!(!is_owned_preparation_interruption(&marker, 1));
    assert!(!is_owned_preparation_interruption(&marker, 3));
}
