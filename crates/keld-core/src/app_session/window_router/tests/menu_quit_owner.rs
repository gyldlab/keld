//! Actual Core handler and registry component tests. No native app activation.
use super::super::super::menu_quit::{CommitAdmission, MenuQuit, Phase, Query, Refusal, Settled};
use super::super::{MenuQuitSweep, owner};
use super::*;
use std::time::Instant;

fn prepare_empty(fixture: &Fixture) -> Result<u64, Box<dyn std::error::Error>> {
    let handle = &fixture.handle;
    let _transition = handle.shutdown.transition_guard();
    let mut current = handle.current.lock().map_err(|_| "current lock poisoned")?;
    let active = current.as_mut().ok_or("current role missing")?;
    let session = handle
        .windows
        .as_ref()
        .ok_or("window owner missing")?
        .lock()
        .map_err(|_| "registry lock poisoned")?;
    active.menu_quit = Some(MenuQuit::new());
    active
        .menu_quit
        .as_mut()
        .ok_or("test ledger missing")?
        .begin(1, None, Instant::now(), |_| false)
        .map_err(|e| format!("Begin refused: {e:?}"))?;
    Ok(
        PrimaryRouterHandle::menu_quit_prepare_locked(&session, active, 1, true)
            .map_err(|e| format!("actual registry prepare refused: {e:?}"))?
            .prepared
            .ok_or("prepare token missing")?,
    )
}

#[test]
fn actual_create_cut_invalidates_even_before_native_build() -> TestResult {
    let mut fixture = Fixture::new(Some(true))?;
    fixture.subscribe()?;
    fixture.ready()?;
    let prepared = prepare_empty(&fixture)?;
    fixture.call(
        &WindowRequest::Create {
            width: 640,
            height: 480,
            x: None,
            y: None,
        },
        31,
    )?;
    let command = fixture.commands.recv_timeout(Duration::from_secs(3))?;
    assert!(matches!(command, AppWindowCommand::CreateWindow { .. }));
    let _transition = fixture.handle.shutdown.transition_guard();
    let mut current = fixture.handle.current.lock().expect("current");
    let active = current.as_mut().expect("current role");
    let session = fixture
        .handle
        .windows
        .as_ref()
        .expect("window owner")
        .lock()
        .expect("registry");
    assert!(!session.registry.menu_quit_zero(), "Opening counts as live");
    let ledger = active.menu_quit.as_mut().expect("test ledger");
    assert!(
        matches!(ledger.query(1, Instant::now()), Ok(Query::Active(s)) if s.phase == Phase::Invalidated)
    );
    assert_eq!(
        ledger.begin_commit(1, prepared, Instant::now()),
        Ok(CommitAdmission::Replay(Phase::Retained))
    );
    assert!(fixture.handle.shutdown.is_running());
    Ok(())
}

#[test]
fn actual_sweep_veto_is_sticky_and_unowned_merge_is_not_adopted() -> TestResult {
    let mut fixture = Fixture::new(Some(true))?;
    fixture.subscribe()?;
    fixture.ready()?;
    let window = fixture.build(31, 7)?;
    let close_seq = {
        let _transition = fixture.handle.shutdown.transition_guard();
        let mut current = fixture.handle.current.lock().expect("current");
        let active = current.as_mut().expect("current role");
        let mut session = fixture
            .handle
            .windows
            .as_ref()
            .expect("window owner")
            .lock()
            .expect("registry");
        active.menu_quit = Some(MenuQuit::new());
        active
            .menu_quit
            .as_mut()
            .expect("test ledger")
            .begin(1, None, Instant::now(), |_| false)
            .expect("Begin");
        let outcome = PrimaryRouterHandle::menu_quit_sweep_locked(&mut session, active, 1, window)
            .expect("sweep");
        let MenuQuitSweep::New(super::super::CloseOutcome::Requested {
            close_seq,
            fact: Some(_),
            ..
        }) = outcome
        else {
            panic!("expected actual registry close request");
        };
        assert!(matches!(
            PrimaryRouterHandle::menu_quit_sweep_locked(&mut session, active, 1, window),
            Ok(MenuQuitSweep::Replay(receipt)) if receipt.close_seq == close_seq
        ));
        close_seq
    };
    verdict(&fixture, window, close_seq, CloseVerdict::Veto, 32)?;
    reply(&mut fixture, 32, WindowResponse::ReplyApplied)?;
    let _transition = fixture.handle.shutdown.transition_guard();
    let mut current = fixture.handle.current.lock().expect("current");
    let active = current.as_mut().expect("current role");
    let mut session = fixture
        .handle
        .windows
        .as_ref()
        .expect("window owner")
        .lock()
        .expect("registry");
    let caller = owner(active);
    let ledger = active.menu_quit.as_mut().expect("test ledger");
    assert!(
        matches!(ledger.query(1, Instant::now()), Ok(Query::Active(s)) if s.phase == Phase::Canceled)
    );
    assert_eq!(ledger.settle(1, Settled::Canceled), Ok(Settled::Canceled));
    ledger
        .begin(2, None, Instant::now(), |_| false)
        .expect("fresh Q");
    // Ordinary close goes to the real registry, but its Merged sequence cannot
    // be borrowed for a new quit attempt.
    assert!(matches!(
        session.registry.request_close(caller, window),
        Ok(super::super::CloseOutcome::Requested { .. })
    ));
    assert!(matches!(
        PrimaryRouterHandle::menu_quit_sweep_locked(&mut session, active, 2, window),
        Ok(MenuQuitSweep::Retained)
    ));
    Ok(())
}

#[test]
fn actual_shutdown_reserve_fences_future_create() -> TestResult {
    let mut fixture = Fixture::new(Some(true))?;
    fixture.subscribe()?;
    fixture.ready()?;
    let prepared = prepare_empty(&fixture)?;
    let caller = fixture.caller()?;
    {
        let _transition = fixture.handle.shutdown.transition_guard();
        let mut current = fixture.handle.current.lock().expect("current");
        let ledger = current
            .as_mut()
            .expect("current role")
            .menu_quit
            .as_mut()
            .expect("test ledger");
        assert!(matches!(
            ledger.begin_commit(1, prepared, Instant::now()),
            Ok(CommitAdmission::DrainUntil(_))
        ));
    }
    // Fixture has no FS or native-work owner. This directly exercises actual
    // Core reserve; it is not native admission, Guardian acceptance or exit.
    assert_eq!(
        fixture
            .handle
            .menu_quit_reserve_cut(&caller, 1, prepared, |_, _| true),
        Ok(Phase::Committed)
    );
    assert!(!fixture.handle.shutdown.is_running());
    assert_eq!(
        fixture
            .handle
            .menu_quit_reserve_cut(&caller, 1, prepared, |_, _| true),
        Err(Refusal::OwnerUnavailable)
    );
    fixture.call(
        &WindowRequest::Create {
            width: 640,
            height: 480,
            x: None,
            y: None,
        },
        33,
    )?;
    assert!(
        fixture.commands.try_recv().is_err(),
        "Create crossed irreversible reserve"
    );
    Ok(())
}

/// Component-only paired-socket call through the real dispatcher and codec.
/// No production selection or native authority is created by this fixture.
fn menu_call(
    fixture: &mut Fixture,
    operation: keld_ipc::lifecycle::MenuQuitOperation,
    correlation: u32,
) -> TestResult<LifecycleResponse> {
    let mut reader = fixture.reader()?;
    assert!(!fixture.handle.dispatch_menu_only(
        &fixture.caller()?,
        CorrelationId(correlation),
        &encode(&keld_ipc::LifecycleRequest::MenuOnly { operation })?,
        &mut reader,
    )?);
    let (header, bytes) = read_frame(&mut fixture.peer)?;
    assert_eq!(
        (header.kind, header.channel, header.corr),
        (
            FrameKind::Reply,
            LIFECYCLE_CHANNEL,
            CorrelationId(correlation)
        )
    );
    Ok(keld_ipc::lifecycle::decode_menu_only_reply(&bytes)?)
}

#[test]
fn menu_only_wire_is_refused_without_qualified_ledger() -> TestResult {
    use keld_ipc::lifecycle::MenuQuitOperation as Op;
    let mut fixture = Fixture::new(Some(true))?;
    fixture.subscribe()?;
    fixture.ready()?;
    let mut reader = fixture.reader()?;
    assert!(
        fixture
            .handle
            .dispatch_menu_only(
                &fixture.caller()?,
                CorrelationId(51),
                &encode(&keld_ipc::LifecycleRequest::MenuOnly {
                    operation: Op::Begin {
                        sequence: 1,
                        native_intent: None
                    }
                })?,
                &mut reader,
            )
            .is_err()
    );
    assert!(fixture.handle.shutdown.is_running());
    assert!(fixture.commands.try_recv().is_err());
    assert!(
        fixture
            .handle
            .current
            .lock()
            .unwrap()
            .as_ref()
            .unwrap()
            .menu_quit
            .is_none()
    );
    Ok(())
}

fn dispatch_sweep_and_observe(fixture: &mut Fixture, window: WindowRef) -> TestResult<u64> {
    use keld_ipc::lifecycle::{MenuQuitOperation as Op, MenuQuitPhase as P, MenuQuitReceipt as R};
    let mut reader = fixture.reader()?;
    assert!(!fixture.handle.dispatch_menu_only(
        &fixture.caller()?,
        CorrelationId(52),
        &encode(&keld_ipc::LifecycleRequest::MenuOnly {
            operation: Op::SweepClose {
                sequence: 1,
                window
            }
        })?,
        &mut reader
    )?);
    let (header, body) = read_frame(&mut fixture.peer)?;
    assert_eq!(
        (header.kind, header.channel),
        (FrameKind::Event, keld_ipc::channel_table::WINDOW.id())
    );
    let WindowEvent::CloseRequested {
        window: observed,
        close_seq,
        ..
    } = decode(&body)?
    else {
        return Err("expected real registry close event".into());
    };
    assert_eq!(observed, window);
    let (header, body) = read_frame(&mut fixture.peer)?;
    assert_eq!(
        (header.kind, header.channel, header.corr),
        (FrameKind::Reply, LIFECYCLE_CHANNEL, CorrelationId(52))
    );
    assert_eq!(
        keld_ipc::lifecycle::decode_menu_only_reply(&body)?,
        LifecycleResponse::MenuOnly {
            sequence: 1,
            phase: P::Sweeping,
            native_intent: None,
            receipt: R::CloseRequested { window, close_seq }
        }
    );
    Ok(close_seq)
}

fn component_menu_fixture() -> TestResult<Fixture> {
    let mut fixture = Fixture::new(Some(true))?;
    fixture.subscribe()?;
    fixture.ready()?;
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("keld.permissions.jsonc");
    let policy = br#"{"app":{"system":["menu","dialog"]}}"#;
    std::fs::write(&path, policy)?;
    let verified = keld_guard::verified_manifest::load_verified_manifest(
        std::fs::File::open(&path)?,
        path,
        <sha2::Sha256 as sha2::Digest>::digest(policy).into(),
    )?;
    let (wake, _wake_rx) = mpsc::channel();
    fixture.handle.dialog = Some(Arc::new(
        super::super::super::dialog_session::DialogSession::new(verified.clone(), wake.clone()),
    ));
    fixture.handle.menu = Some(Arc::new(
        super::super::super::menu_router::MenuSession::new(verified, wake),
    ));
    // Test-only fixture ledger. This deliberately does not claim installed
    // pairing, runtime authentication, AppKit intent or native window proof.
    fixture
        .handle
        .current
        .lock()
        .map_err(|_| "fixture current lock poisoned")?
        .as_mut()
        .ok_or("fixture current role missing")?
        .menu_quit = Some(MenuQuit::new());
    Ok(fixture)
}

#[test]
fn menu_only_actual_dispatch_roundtrips_veto_settlement_and_fresh_attempt() -> TestResult {
    use keld_ipc::lifecycle::{
        MenuQuitOperation as Op, MenuQuitPhase as P, MenuQuitReceipt as R,
        MenuQuitReceiptKind as K, MenuQuitSettledOutcome as S,
    };
    let mut fixture = component_menu_fixture()?;
    let window = fixture.build(41, 7)?;
    assert_eq!(
        menu_call(
            &mut fixture,
            Op::Begin {
                sequence: 1,
                native_intent: None
            },
            51
        )?,
        LifecycleResponse::MenuOnly {
            sequence: 1,
            phase: P::Begun,
            native_intent: None,
            receipt: R::Begun {
                native_intent: None
            }
        }
    );
    let close_seq = dispatch_sweep_and_observe(&mut fixture, window)?;
    verdict(&fixture, window, close_seq, CloseVerdict::Veto, 53)?;
    reply(&mut fixture, 53, WindowResponse::ReplyApplied)?;
    assert!(matches!(
        menu_call(
            &mut fixture,
            Op::Query {
                sequence: 1,
                receipt_kind: K::SweepClose
            },
            54
        )?,
        LifecycleResponse::MenuOnly {
            phase: P::Canceled,
            receipt: R::CloseRequested { .. },
            ..
        }
    ));
    assert!(matches!(
        menu_call(
            &mut fixture,
            Op::Settle {
                sequence: 1,
                outcome: S::Canceled
            },
            55
        )?,
        LifecycleResponse::MenuOnly {
            phase: P::Settled {
                outcome: S::Canceled
            },
            receipt: R::Settled {
                outcome: S::Canceled
            },
            ..
        }
    ));
    assert!(matches!(
        menu_call(&mut fixture, Op::RetireUnadmitted { sequence: 1 }, 56)?,
        LifecycleResponse::MenuOnly {
            phase: P::Settled {
                outcome: S::Canceled
            },
            receipt: R::Settled {
                outcome: S::Canceled
            },
            ..
        }
    ));
    assert!(matches!(
        menu_call(
            &mut fixture,
            Op::Begin {
                sequence: 2,
                native_intent: None
            },
            57
        )?,
        LifecycleResponse::MenuOnly {
            sequence: 2,
            phase: P::Begun,
            ..
        }
    ));
    assert!(fixture.handle.shutdown.is_running());
    assert!(fixture.commands.try_recv().is_err());
    Ok(())
}

fn prepare_component_commit(fixture: &mut Fixture) -> TestResult<u64> {
    use keld_ipc::lifecycle::{MenuQuitOperation as Op, MenuQuitPhase as P, MenuQuitReceipt as R};
    assert_eq!(
        menu_call(
            fixture,
            Op::Begin {
                sequence: 1,
                native_intent: None
            },
            61
        )?,
        LifecycleResponse::MenuOnly {
            sequence: 1,
            phase: P::Begun,
            native_intent: None,
            receipt: R::Begun {
                native_intent: None
            }
        }
    );
    let LifecycleResponse::MenuOnly {
        sequence: 1,
        phase: P::Prepared { prepared },
        native_intent: None,
        receipt: R::Prepared { prepared: receipt },
    } = menu_call(fixture, Op::Prepare { sequence: 1 }, 62)?
    else {
        return Err("expected prepared receipt".into());
    };
    assert_eq!(prepared, receipt);
    assert_ne!(prepared, 0);
    Ok(prepared)
}

fn dispatch_component_commit(
    fixture: &Fixture,
    prepared: u64,
) -> TestResult<std::thread::JoinHandle<Result<bool, super::super::super::HostAppError>>> {
    use keld_ipc::lifecycle::MenuQuitOperation as Op;
    let mut reader = fixture.reader()?;
    let caller = fixture.caller()?;
    let handle = fixture.handle.clone();
    let bytes = encode(&keld_ipc::LifecycleRequest::MenuOnly {
        operation: Op::Commit {
            sequence: 1,
            prepared,
        },
    })?;
    Ok(std::thread::spawn(move || {
        handle.dispatch_menu_only(&caller, CorrelationId(63), &bytes, &mut reader)
    }))
}

fn observe_commit_phase(fixture: &Fixture, expected: Phase) -> TestResult {
    let mut current = fixture
        .handle
        .current
        .lock()
        .map_err(|_| "current lock poisoned")?;
    let ledger = current
        .as_mut()
        .and_then(|active| active.menu_quit.as_mut())
        .ok_or("component ledger missing")?;
    assert!(matches!(ledger.query(1, Instant::now()), Ok(Query::Active(s)) if s.phase == expected));
    Ok(())
}

fn assert_no_component_reply(fixture: &mut Fixture) -> TestResult {
    use std::io::Read as _;
    fixture.peer.set_nonblocking(true)?;
    let observed = fixture.peer.read(&mut [0_u8; 1]);
    fixture.peer.set_nonblocking(false)?;
    assert!(matches!(observed, Err(e) if e.kind() == std::io::ErrorKind::WouldBlock));
    Ok(())
}

#[test]
fn menu_only_actual_commit_ack_waits_for_guardian_then_closes_before_owner_shutdown() -> TestResult
{
    use keld_ipc::lifecycle::{MenuQuitPhase as P, MenuQuitReceipt as R};
    use std::io::Read as _;
    let mut fixture = component_menu_fixture()?;
    let prepared = prepare_component_commit(&mut fixture)?;
    let dispatch = dispatch_component_commit(&fixture, prepared)?;
    let OwnerCommand::PrepareAcceptedShutdown(prepare) = fixture
        .owner_commands
        .recv_timeout(Duration::from_secs(5))?
    else {
        return Err("expected owner preparation".into());
    };
    observe_commit_phase(&fixture, Phase::Committed)?;
    assert!(!fixture.handle.shutdown.is_running());
    assert_no_component_reply(&mut fixture)?;
    prepare.send(Ok(()))?;
    let (header, body) = read_frame(&mut fixture.peer)?;
    assert_eq!(
        (header.kind, header.channel, header.corr),
        (FrameKind::Reply, LIFECYCLE_CHANNEL, CorrelationId(63))
    );
    assert_eq!(
        keld_ipc::lifecycle::decode_menu_only_reply(&body)?,
        LifecycleResponse::MenuOnly {
            sequence: 1,
            phase: P::Accepted,
            native_intent: None,
            receipt: R::Accepted { prepared }
        }
    );
    fixture.peer.shutdown(std::net::Shutdown::Write)?;
    let OwnerCommand::Shutdown(shutdown) = fixture
        .owner_commands
        .recv_timeout(Duration::from_secs(5))?
    else {
        return Err("expected owner shutdown after link retirement".into());
    };
    assert!(
        fixture
            .handle
            .current
            .lock()
            .map_err(|_| "current lock poisoned")?
            .is_none()
    );
    fixture.peer.set_nonblocking(true)?;
    assert!(
        matches!(fixture.peer.read(&mut [0_u8; 1]), Ok(0)),
        "link must reach EOF before owner shutdown ACK"
    );
    assert!(
        fixture.commands.try_recv().is_err(),
        "UI Quit cannot precede owner shutdown ACK"
    );
    shutdown.send(Ok(()))?;
    assert!(dispatch.join().map_err(|_| "commit dispatch panicked")??);
    assert!(matches!(
        fixture.commands.recv_timeout(Duration::from_secs(5))?,
        AppWindowCommand::Quit
    ));
    assert!(fixture.commands.try_recv().is_err());
    Ok(())
}

#[test]
fn menu_only_actual_guardian_preparation_refusal_never_emits_accepted() -> TestResult {
    let mut fixture = component_menu_fixture()?;
    let prepared = prepare_component_commit(&mut fixture)?;
    let dispatch = dispatch_component_commit(&fixture, prepared)?;
    let OwnerCommand::PrepareAcceptedShutdown(prepare) = fixture
        .owner_commands
        .recv_timeout(Duration::from_secs(5))?
    else {
        return Err("expected owner preparation".into());
    };
    prepare.send(Err("controlled owner preparation refusal".to_owned()))?;
    assert!(
        dispatch
            .join()
            .map_err(|_| "commit dispatch panicked")?
            .is_err()
    );
    observe_commit_phase(&fixture, Phase::TerminalFailed)?;
    assert!(!fixture.handle.shutdown.is_running());
    assert_no_component_reply(&mut fixture)?;
    assert!(matches!(
        fixture.commands.recv_timeout(Duration::from_secs(5))?,
        AppWindowCommand::Fatal
    ));
    assert!(fixture.commands.try_recv().is_err());
    assert!(fixture.owner_commands.try_recv().is_err());
    Ok(())
}
