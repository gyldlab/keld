//! Recover Bun authority while retaining the same host and renderer window.

#[cfg(debug_assertions)]
use crate::support::renderer::HeldRendererRequest;
use crate::support::{
    PRODUCT_DEADLINE,
    control::{
        accept_control_or_host_failure, assert_nonzero_descendant, expect_ready_and_echoes,
        read_control_line,
    },
    process::{
        StrictGeneration, wait_child, wait_for_strict_generation, wait_process_identity_gone,
    },
    project::{DARK_BG, PRODUCT_TITLE, ProductFixture},
    renderer::{expect_renderer_beacon, spawn_renderer_beacon},
};
#[cfg(debug_assertions)]
use keld_runtime::{
    RestartPolicy,
    primary::{PrimaryRoleConfig, PrimaryRoleSupervisor},
};
use std::{
    fs,
    io::{BufReader, Write as _},
    net::TcpListener,
    os::unix::net::UnixListener,
    path::Path,
    process::{Child, Command, Stdio},
    time::Instant,
};
#[cfg(debug_assertions)]
use std::{io::Read as _, time::Duration};

#[test]
fn linux_no_flag_host_recovers_bun_in_the_same_renderer_window() {
    let fixture = ProductFixture::new();
    let control_path = fixture.root.path().join("recovery-control.sock");
    let listener = UnixListener::bind(&control_path).expect("bind recovery control");
    listener
        .set_nonblocking(true)
        .expect("nonblocking recovery control");
    let beacon_listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind recovery beacon");
    let beacon_probe = beacon_listener.try_clone().expect("clone recovery beacon");
    let beacon_port = beacon_listener
        .local_addr()
        .expect("recovery beacon")
        .port();
    let beacon = spawn_renderer_beacon(beacon_listener);
    fs::write(
        fixture.project.join("index.html"),
        format!(
            "<!doctype html>{DARK_BG}<title>{PRODUCT_TITLE}</title><img src=\"http://127.0.0.1:{beacon_port}/ready.png\">\n"
        ),
    )
    .expect("recovery renderer");
    let stage = keld_cli::boot::stage_dev_boot(
        &fixture.project,
        Path::new(env!("CARGO_BIN_EXE_keld-host")),
    )
    .expect("stage recovery host");
    let mut host = Command::new(stage.host())
        .current_dir(stage.root())
        .env("KELD_T1B_CONTROL", &control_path)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("launch recovery host");
    let host_pid = host.id();
    let (mut g1_reader, mut g1_writer, g1, g1_link) = accept_generation(&listener, &mut host);
    expect_renderer_beacon(beacon, "initial renderer beacon");
    expect_ready_and_echoes(&mut g1_reader);
    g1_writer
        .write_all(b"CRASH\n")
        .expect("crash generation one");
    g1_writer.flush().expect("flush generation-one crash");
    drop((g1_reader, g1_writer));
    wait_process_identity_gone(&g1.bun, Instant::now() + PRODUCT_DEADLINE);
    wait_process_identity_gone(&g1.descendant, Instant::now() + PRODUCT_DEADLINE);

    let (mut g2_reader, mut g2_writer, g2, g2_link) = accept_generation(&listener, &mut host);
    expect_ready_and_echoes(&mut g2_reader);
    assert_ne!(
        g1.bun.pid, g2.bun.pid,
        "recovery must spawn a fresh Bun process"
    );
    assert_ne!(g1_link, g2_link, "recovery must mint fresh authority");
    assert_eq!(host.id(), host_pid, "recovery cannot replace the host");
    beacon_probe
        .set_nonblocking(true)
        .expect("nonblocking recovery beacon probe");
    assert!(
        matches!(
            beacon_probe.accept(),
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock
        ),
        "recovery reloaded or replaced the renderer"
    );

    g2_writer.write_all(b"QUIT\n").expect("quit generation two");
    g2_writer.flush().expect("flush generation-two quit");
    assert_eq!(read_control_line(&mut g2_reader), "QUIT_REPLY");
    assert_eq!(read_control_line(&mut g2_reader), "LINK_EOF");
    let status = wait_child(&mut host, Instant::now() + PRODUCT_DEADLINE);
    assert!(status.success(), "recovery host exited with {status}");
    wait_process_identity_gone(&g2.bun, Instant::now() + PRODUCT_DEADLINE);
    wait_process_identity_gone(&g2.descendant, Instant::now() + PRODUCT_DEADLINE);
}

fn accept_generation(
    listener: &UnixListener,
    host: &mut Child,
) -> (
    BufReader<std::os::unix::net::UnixStream>,
    std::os::unix::net::UnixStream,
    StrictGeneration,
    String,
) {
    let host_pid = host.id();
    let control = accept_control_or_host_failure(listener, host, Instant::now() + PRODUCT_DEADLINE);
    control
        .set_read_timeout(Some(PRODUCT_DEADLINE))
        .expect("generation control deadline");
    let writer = control.try_clone().expect("generation control writer");
    let mut reader = BufReader::new(control);
    let hello = read_control_line(&mut reader);
    let mut fields = hello.split_whitespace();
    assert_eq!(fields.next(), Some("HELLO"), "{hello}");
    let inner_pid = fields
        .next()
        .expect("generation pid")
        .parse::<u32>()
        .expect("numeric generation pid");
    assert_ne!(inner_pid, 0);
    let link = fields.next().expect("generation app link").to_owned();
    assert!(fields.next().is_none(), "{hello}");
    assert_nonzero_descendant(&read_control_line(&mut reader));
    let generation = wait_for_strict_generation(host_pid, Instant::now() + PRODUCT_DEADLINE);
    (reader, writer, generation, link)
}

// Shared with the early-open negative control: the production host test
// rejects an actual second supervisor preparation, even without a Bun HELLO.
// The host refuses a witness that is group/other-writable, so create it
// owner-only rather than under whatever umask the test runs with.
#[cfg(debug_assertions)]
fn create_private_witness(path: &Path, context: &str) {
    use std::os::unix::fs::OpenOptionsExt as _;
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .expect(context);
}

#[cfg(debug_assertions)]
fn assert_only_initial_supervisor_attempt(path: &Path) {
    let attempts = fs::read_to_string(path).expect("read supervisor attempts");
    assert_eq!(
        attempts, "1\n",
        "an unexpected successor was prepared (even if it never reached control)"
    );
}

/// The exact no-successor oracle above must reject a real prematurely armed
/// recovery gate. This controls the test, not the production gate: no GUI,
/// control socket, HELLO, or Bun process is needed to observe a second prepare.
// The supervisor-attempt witness exists only in debug Linux builds.
#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "an unexpected successor was prepared")]
fn linux_pre_ready_recovery_gate_negative_control_detects_early_successor() {
    let fixture = ProductFixture::new();
    let attempt_path = fixture.root.path().join("early-gate-attempts.log");
    create_private_witness(&attempt_path, "create negative-control attempt witness");
    let config = PrimaryRoleConfig::primary("/bin/sh")
        .args(["-c", "exit 19"])
        .restart_policy(RestartPolicy {
            max_crashes: 3,
            window_secs: 30,
        })
        .with_debug_primary_attempt_witness(&attempt_path)
        .expect("pin private attempt witness");
    let (supervisor, gate) = PrimaryRoleSupervisor::start_with_bound_generations_gated(config)
        .expect("start real primary supervisor");
    assert!(
        gate.arm(),
        "deliberately open the gate before initial Ready"
    );
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let trace = fs::read_to_string(&attempt_path).expect("observe supervisor attempts");
        // A concurrent reader may observe a partially written second line.
        // Wait for the full trace so the only expected panic comes from the
        // shared no-successor oracle, not from this polling loop.
        if trace.starts_with("1\n2\n") {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "early-open gate never produced the expected second prepare: {trace:?}"
        );
        std::thread::yield_now();
    }
    assert!(
        supervisor.try_recv_bound_generation().is_none(),
        "the negative control must not admit an authenticated generation"
    );
    let _ = gate.deny();
    supervisor.shutdown();
    let _ = supervisor.wait_for_outcome();
    // Must panic: same oracle as the real native host test.
    assert_only_initial_supervisor_attempt(&attempt_path);
}

/// The matching real-supervisor positive control: deny recovery after the
/// original child revokes, then prove no second prepare occurred even when
/// the failed child could not send HELLO or reach a control service.
// The supervisor-attempt witness exists only in debug Linux builds.
#[cfg(debug_assertions)]
#[test]
fn linux_pre_ready_recovery_gate_denial_keeps_only_initial_attempt() {
    let fixture = ProductFixture::new();
    let attempt_path = fixture.root.path().join("closed-gate-attempts.log");
    create_private_witness(&attempt_path, "create closed-gate attempt witness");
    let config = PrimaryRoleConfig::primary("/bin/sh")
        .args(["-c", "exit 19"])
        .restart_policy(RestartPolicy {
            max_crashes: 3,
            window_secs: 30,
        })
        .with_debug_primary_attempt_witness(&attempt_path)
        .expect("pin private attempt witness");
    let (supervisor, gate) = PrimaryRoleSupervisor::start_with_bound_generations_gated(config)
        .expect("start real initially unready supervisor");
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if matches!(
            supervisor.try_recv_event(),
            Some(keld_runtime::primary::PrimaryRoleEvent::Revoked { attempt: 1, .. })
        ) {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "original generation never revoked before Ready"
        );
        std::thread::yield_now();
    }
    let _ = gate.deny();
    supervisor.shutdown();
    let _ = supervisor.wait_for_outcome();
    assert_only_initial_supervisor_attempt(&attempt_path);
}

/// GH-1182 R1 on Linux: Bun exits after its authenticated HELLO while the initial
/// window is live and its first navigation is held open ([`HeldRendererRequest`]),
/// so the window cannot be `Ready` first. The pre-Ready recovery gate is still
/// closed, so the host fails startup instead of provisioning a successor
/// (architecture 06 §1).
// The supervisor-attempt witness exists only in debug Linux builds.
#[cfg(debug_assertions)]
#[test]
fn linux_post_hello_pre_ready_exit_fails_startup_without_successor() {
    let fixture = ProductFixture::new();
    let control_path = fixture.root.path().join("post-hello-control.sock");
    let listener = UnixListener::bind(&control_path).expect("bind post-HELLO control");
    listener
        .set_nonblocking(true)
        .expect("nonblocking post-HELLO control");
    let held = HeldRendererRequest::bind();
    held.write_index(&fixture.project);
    let stage = keld_cli::boot::stage_dev_boot(
        &fixture.project,
        Path::new(env!("CARGO_BIN_EXE_keld-host")),
    )
    .expect("stage post-HELLO host");
    // The debug Host creates this exact file inside the protected stage.
    // No inherited path names an append destination.
    let attempt_path = stage.root().join(".keld-debug-primary-attempts");
    let mut host = Command::new(stage.host())
        .current_dir(stage.root())
        .env("KELD_T1B_CONTROL", &control_path)
        .env("KELD_T3_EXIT_AFTER_HELLO", "1")
        .env("KELD_T3_SUPERVISOR_ATTEMPTS", "1")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("launch post-HELLO host");
    let (_reader, mut writer, generation, _link) = accept_generation(&listener, &mut host);
    held.await_connection(&mut host);

    // The initial navigation deadline (`keld_wv::INITIAL_MILESTONE_DEADLINE`)
    // keeps running while the load is held. If it fires first, the host fails
    // with that deadline instead, and the message assertion below rejects it.
    writer
        .write_all(b"EXIT_PRE_READY\n")
        .expect("request post-HELLO exit");
    writer.flush().expect("flush post-HELLO exit");
    let status = wait_child(&mut host, Instant::now() + PRODUCT_DEADLINE);
    assert!(
        !status.success(),
        "post-HELLO pre-Ready exit became success"
    );
    // Prove the sandbox is gone before reading to the end of the host's stderr.
    wait_process_identity_gone(&generation.bun, Instant::now() + PRODUCT_DEADLINE);
    wait_process_identity_gone(&generation.descendant, Instant::now() + PRODUCT_DEADLINE);
    let mut stderr = String::new();
    host.stderr
        .take()
        .expect("captured post-HELLO stderr")
        .read_to_string(&mut stderr)
        .expect("read post-HELLO stderr");
    assert!(
        stderr.contains("Bun terminated before the initial window became ready"),
        "{stderr}"
    );
    assert!(!stderr.contains("KELD-RUNTIME-002"), "{stderr}");
    assert!(
        matches!(
            listener.accept(),
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock
        ),
        "a successor reached the control service"
    );
    // The parent-owned witness records preparations before spawn or HELLO;
    // the socket check above remains an independent, weaker observable.
    assert_only_initial_supervisor_attempt(&attempt_path);
    held.release();
}

/// PR #1300 review (P1) on Linux: after its authenticated HELLO, with the first
/// navigation held, a live Bun shuts down only the write half of its app link
/// (a `node:net` half-open socket; `Bun.connect` would close both halves) and
/// acknowledges on its separate control link. Hold navigation until the Host
/// has latched that link failure. Only then release it, so any later
/// `NavigationReady` cannot publish `Ready` or prepare a successor.
// The supervisor-attempt witness exists only in debug Linux builds.
#[cfg(debug_assertions)]
#[test]
fn linux_pre_ready_write_shutdown_beats_a_released_ready_without_successor() {
    let fixture = ProductFixture::new();
    let control_path = fixture.root.path().join("write-shutdown-control.sock");
    let listener = UnixListener::bind(&control_path).expect("bind write-shutdown control");
    listener
        .set_nonblocking(true)
        .expect("nonblocking write-shutdown control");
    let held = HeldRendererRequest::bind();
    held.write_index(&fixture.project);
    let stage = keld_cli::boot::stage_dev_boot(
        &fixture.project,
        Path::new(env!("CARGO_BIN_EXE_keld-host")),
    )
    .expect("stage write-shutdown host");
    // The debug Host creates this exact file inside the protected stage.
    let attempt_path = stage.root().join(".keld-debug-primary-attempts");
    let stderr_path = fixture.root.path().join("write-shutdown-host.stderr");
    let stderr_file = fs::File::create_new(&stderr_path).expect("create owned Host stderr");
    let mut host = Command::new(stage.host())
        .current_dir(stage.root())
        .env("KELD_T1B_CONTROL", &control_path)
        // Hold after HELLO on a half-open app link (see the fixture).
        .env("KELD_T3_EXIT_AFTER_HELLO", "half-open")
        .env("KELD_T3_SUPERVISOR_ATTEMPTS", "1")
        .stdout(Stdio::piped())
        .stderr(Stdio::from(stderr_file))
        .spawn()
        .expect("launch write-shutdown host");
    let (mut reader, mut writer, generation, _link) = accept_generation(&listener, &mut host);
    held.await_connection(&mut host);

    writer
        .write_all(b"CLOSE_PRE_READY_LINK\n")
        .expect("request pre-Ready write shutdown");
    writer.flush().expect("flush pre-Ready write shutdown");
    assert_eq!(read_control_line(&mut reader), "PRE_READY_WRITE_SHUTDOWN");
    // The Bun acknowledgment proves shutdown at the sender, not observation
    // by the Host reader. Wait for the Host latch before permitting Ready.
    let latch_deadline = Instant::now() + PRODUCT_DEADLINE;
    loop {
        let captured = fs::read(&stderr_path).expect("read owned Host stderr");
        let stderr = String::from_utf8_lossy(&captured);
        if stderr
            .lines()
            .any(|line| line == "KELD_TEST_PRE_READY_LINK_FAILURE_LATCHED")
        {
            break;
        }
        if Instant::now() >= latch_deadline || host.try_wait().expect("observe Host").is_some() {
            let _ = host.kill();
            let _ = host.wait();
            panic!("Host did not latch the pre-Ready link shutdown: {stderr}");
        }
        std::thread::park_timeout(Duration::from_millis(10));
    }
    held.release();

    // A prepared successor keeps the host running, so stop at that witness
    // rather than at the exit deadline, and fail on the pinned oracle.
    let deadline = Instant::now() + PRODUCT_DEADLINE;
    let status = loop {
        if let Some(status) = host.try_wait().expect("observe write-shutdown host") {
            break status;
        }
        if fs::read_to_string(&attempt_path).is_ok_and(|trace| trace.starts_with("1\n2\n")) {
            let _ = host.kill();
            let _ = host.wait();
            // Positive control for the surviving read half: the failed
            // generation was restarted, so its control link ends. Print what
            // it reported after its write shutdown; a Ready the host still
            // delivered shows as READY_AFTER_WRITE_SHUTDOWN.
            let mut late_control = Vec::new();
            let _ = reader.read_to_end(&mut late_control);
            eprintln!(
                "control records after the write shutdown: {:?}",
                String::from_utf8_lossy(&late_control)
            );
            assert_only_initial_supervisor_attempt(&attempt_path);
        }
        assert!(Instant::now() < deadline, "host exit timed out");
        std::thread::park_timeout(Duration::from_millis(10));
    };
    assert!(
        !status.success(),
        "a pre-Ready write shutdown became success"
    );
    wait_process_identity_gone(&generation.bun, Instant::now() + PRODUCT_DEADLINE);
    wait_process_identity_gone(&generation.descendant, Instant::now() + PRODUCT_DEADLINE);
    let stderr = fs::read_to_string(&stderr_path).expect("read write-shutdown stderr");
    // The parent-owned witness records preparations before spawn or HELLO.
    assert_only_initial_supervisor_attempt(&attempt_path);
    // Bun is gone, so its control link ends; any record it sent is complete.
    let mut late_control = String::new();
    reader
        .read_to_string(&mut late_control)
        .expect("read the remaining control records");
    assert!(
        !late_control.contains("READY_AFTER_WRITE_SHUTDOWN"),
        "Ready reached the app after its write shutdown: {late_control:?}\n{stderr}"
    );
    assert!(
        matches!(
            listener.accept(),
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock
        ),
        "a successor reached the control service: {stderr}"
    );
    assert_pre_ready_write_shutdown_cause(&stderr);
}

#[cfg(debug_assertions)]
fn assert_pre_ready_write_shutdown_cause(stderr: &str) {
    // The owner's typed pre-Ready cause is the host's primary error: the first
    // diagnostic line, whatever toolkit output precedes it.
    assert!(
        stderr
            .lines()
            .find(|line| line.starts_with("KELD-"))
            .is_some_and(|line| line.starts_with(concat!(
                "KELD-CORE-037: no-flag host failed during primary generation before Ready ",
                "— Bun terminated before the initial window became ready"
            ))),
        "{stderr}"
    );
    assert!(!stderr.contains("KELD-RUNTIME-002"), "{stderr}");
}
