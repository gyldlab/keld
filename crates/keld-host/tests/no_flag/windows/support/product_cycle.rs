//! Shared existing ordered product-cycle observer and returned evidence.

use std::fs;
use std::io::{BufReader, Read as _, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::process::{Child, Stdio};
use std::time::Instant;

use windows_sys::Win32::Foundation::WAIT_OBJECT_0;

use super::control::{accept_control_or_host_failure, parse_descendant_pid, read_control_line};
use super::process::{
    PIPE_DRAIN_KILL_SWITCH, PipeText, open_process_for_wait, pipe_text_by, read_pipe_on_thread,
    wait_for_process_signal,
};
use super::product::ProductFixture;
use super::renderer::{spawn_renderer_beacon, try_expect_renderer_beacon};
use crate::{
    DARK_BG, PRODUCT_DEADLINE, PRODUCT_TITLE, dev_stage_command, process_exists,
    startup_kill_switch, ui_end_kill_switch, wait_child, wait_for_host_window,
};

pub(crate) struct ProductEvidence {
    pub(crate) host_pid: u32,
    pub(crate) bun_pid: u32,
    pub(crate) app_link: String,
}

fn verify_owned_stage(fixture: &ProductFixture, stage: &keld_cli::boot::DevBootStage, label: &str) {
    if std::env::var_os("KELD_TEST_OWNED_TMP_ROOT").is_none() {
        return;
    }
    let fixture_root = fixture
        .root
        .path()
        .canonicalize()
        .expect("owned fixture root");
    let stage_root = stage.root().canonicalize().expect("owned stage root");
    assert!(
        stage_root.starts_with(&fixture_root),
        "stage escaped fixture root"
    );
    let staged_host = stage.host().canonicalize().expect("staged host");
    assert!(
        staged_host.starts_with(&stage_root),
        "host escaped stage root"
    );
    assert!(
        fs::read(&staged_host).expect("staged host bytes")
            == fs::read(env!("CARGO_BIN_EXE_keld-host")).expect("built host bytes"),
        "staged host must be the selected built image"
    );
    println!("KELD_HOST_OWNED_STAGE {label}");
}

fn verify_owned_profile(stdout: Option<&PipeText>, stderr: Option<&PipeText>, label: &str) {
    let Some(expected) = std::env::var_os("KELD_TEST_OWNED_PROFILE_ROOT") else {
        return;
    };
    let output = pipe_text_by(
        stdout.expect("host stdout capture"),
        Instant::now() + PIPE_DRAIN_KILL_SWITCH,
    );
    assert!(!output.contains("<pipe still open at its kill switch>"));
    assert!(!output.contains("<pipe read failed:"));
    let errors = pipe_text_by(
        stderr.expect("host stderr capture"),
        Instant::now() + PIPE_DRAIN_KILL_SWITCH,
    );
    assert!(!errors.contains("<pipe still open at its kill switch>"));
    assert!(!errors.contains("<pipe read failed:"));
    let expected = Path::new(&expected);
    let selected = output
        .lines()
        .filter_map(|line| line.strip_prefix("KELD_PROFILE_TEST_ROOT_SELECTED "))
        .any(|path| Path::new(path) == expected);
    let prepared = output
        .lines()
        .filter_map(|line| line.strip_prefix("KELD_PROFILE_TEST_PREPARED "))
        .any(|path| Path::new(path).starts_with(expected));
    assert!(
        selected && prepared,
        "Host did not witness the owned profile root"
    );
    println!("KELD_HOST_OWNED_PROFILE {label}");
}

fn assert_control_closed(reader: &mut BufReader<TcpStream>) {
    let mut trailing = String::new();
    match reader.read_to_string(&mut trailing) {
        Ok(_) => {}
        Err(error) if error.kind() == std::io::ErrorKind::ConnectionReset => {}
        Err(error) => panic!("control stream after Bun exit: {error}"),
    }
    assert!(
        trailing.is_empty(),
        "a renderer boot wrote a frame after Quit: {trailing}"
    );
}

pub(crate) fn run_product_cycle(fixture: &ProductFixture, label: &str) -> ProductEvidence {
    let control_listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind control listener");
    let control_port = control_listener
        .local_addr()
        .expect("control address")
        .port();
    let beacon_listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind beacon listener");
    let beacon_port = beacon_listener.local_addr().expect("beacon address").port();
    let beacon = spawn_renderer_beacon(beacon_listener);
    fs::write(
        fixture.project.join("index.html"),
        format!(
            "<!doctype html>{DARK_BG}<title>{PRODUCT_TITLE}</title><p id=exact>{label}</p><img src=\"http://127.0.0.1:{beacon_port}/ready.png\">\n"
        ),
    )
    .expect("write renderer");
    let stage = keld_cli::boot::stage_dev_boot(
        &fixture.project,
        Path::new(env!("CARGO_BIN_EXE_keld-host")),
    )
    .expect("stage Windows product host");
    verify_owned_stage(fixture, &stage, label);
    let mut child = dev_stage_command(stage.root(), stage.host())
        .env("KELD_T1B_CONTROL", control_port.to_string())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("launch staged no-flag Windows host");
    let stdout_capture = std::env::var_os("KELD_TEST_OWNED_PROFILE_ROOT")
        .map(|_| read_pipe_on_thread(child.stdout.take().expect("captured host stdout")));
    let stderr_capture = std::env::var_os("KELD_TEST_OWNED_PROFILE_ROOT")
        .map(|_| read_pipe_on_thread(child.stderr.take().expect("captured host stderr")));
    let host_pid = child.id();
    let control = accept_control_or_host_failure(
        &control_listener,
        &mut child,
        Instant::now() + PRODUCT_DEADLINE,
    );
    control
        .set_read_timeout(Some(PRODUCT_DEADLINE))
        .expect("control read deadline");
    let mut writer = control.try_clone().expect("control writer clone");
    let mut reader = BufReader::new(control);

    let hello = read_control_line(&mut reader);
    let mut hello_fields = hello.split_whitespace();
    assert_eq!(hello_fields.next(), Some("HELLO"), "{hello}");
    let bun_pid = hello_fields
        .next()
        .expect("HELLO pid")
        .parse::<u32>()
        .expect("numeric Bun pid");
    let app_link = hello_fields.next().expect("HELLO app link").to_owned();
    assert!(hello_fields.next().is_none(), "{hello}");
    // Bun is live while it sends HELLO, so this handle pins its exact kernel process
    // object; the bare PID names it only until it terminates.
    let bun = open_process_for_wait(bun_pid, false);
    let descendant_record = read_control_line(&mut reader);
    assert_eq!(parse_descendant_pid(&descendant_record), 0);

    // The beacon is the initial navigation's own request, so this wait spans the
    // host's WebView2 startup (READY has not been read yet).
    if let Err(beacon_error) = try_expect_renderer_beacon(
        beacon,
        startup_kill_switch(),
        "WebView2 renderer requested the exact beacon",
    ) {
        fail_renderer_beacon_cycle(
            &mut child,
            host_pid,
            bun_pid,
            &beacon_error,
            stdout_capture.as_ref(),
            stderr_capture.as_ref(),
        );
    }
    assert_eq!(read_control_line(&mut reader), "READY");
    assert_eq!(read_control_line(&mut reader), "ECHO1");
    assert_eq!(read_control_line(&mut reader), "ECHO2");
    let window = wait_for_host_window(host_pid, Instant::now() + PRODUCT_DEADLINE);
    assert_ne!(window["handle"].as_u64(), Some(0), "{window}");
    assert_eq!(window["title"], PRODUCT_TITLE, "{window}");

    writer.write_all(b"QUIT\n").expect("request lifecycle Quit");
    writer.flush().expect("flush lifecycle Quit");
    assert_eq!(read_control_line(&mut reader), "QUIT_REPLY");
    assert_eq!(read_control_line(&mut reader), "LINK_EOF");
    let status = wait_child(&mut child, Instant::now() + ui_end_kill_switch());
    assert!(status.success(), "host exited with {status}");
    // Quit kill-waits Bun before the UI loop exits (architecture 02, Quit), so the
    // exact Bun process is already signaled when the host exit is observed. The zero
    // timeout is that contract; any grace would also accept the host Job's
    // kill-on-close reaping Bun only after host death.
    assert_eq!(
        wait_for_process_signal(&bun, 0),
        WAIT_OBJECT_0,
        "Bun {bun_pid} survived orderly host exit"
    );
    verify_owned_profile(stdout_capture.as_ref(), stderr_capture.as_ref(), label);
    // The fixture's frame loop reports any frame it does not own, a channel-5 frame
    // included, as an `ERROR` record: a renderer boot's stream ends here with none.
    assert_control_closed(&mut reader);

    ProductEvidence {
        host_pid,
        bun_pid,
        app_link,
    }
}

fn fail_renderer_beacon_cycle(
    child: &mut Child,
    host_pid: u32,
    bun_pid: u32,
    beacon_error: &str,
    stdout_capture: Option<&PipeText>,
    stderr_capture: Option<&PipeText>,
) -> ! {
    let host_status_before_cleanup = child
        .try_wait()
        .expect("observe host after beacon deadline");
    let host_was_live = host_status_before_cleanup.is_none();
    if host_was_live
        && let Err(kill_error) = child.kill()
        && child
            .try_wait()
            .expect("recheck host after failed emergency kill")
            .is_none()
    {
        panic!(
            "renderer beacon failed ({beacon_error}); host {host_pid} remained live after cleanup request: {kill_error}"
        );
    }
    let cleanup_status = wait_child(child, Instant::now() + PRODUCT_DEADLINE);
    let bun_alive_after_cleanup = process_exists(bun_pid);
    let (stdout, stderr) = if bun_alive_after_cleanup {
        (
            String::from("not drained: Bun still owns the inherited output path"),
            String::from("not drained: Bun still owns the inherited output path"),
        )
    } else {
        let mut stdout = String::new();
        let mut stderr = String::new();
        if let Some(capture) = stdout_capture {
            stdout = pipe_text_by(capture, Instant::now() + PIPE_DRAIN_KILL_SWITCH);
        } else {
            child
                .stdout
                .take()
                .expect("captured host stdout")
                .read_to_string(&mut stdout)
                .expect("read failed-cycle host stdout");
        }
        if let Some(capture) = stderr_capture {
            stderr = pipe_text_by(capture, Instant::now() + PIPE_DRAIN_KILL_SWITCH);
        } else {
            child
                .stderr
                .take()
                .expect("captured host stderr")
                .read_to_string(&mut stderr)
                .expect("read failed-cycle host stderr");
        }
        (stdout, stderr)
    };
    panic!(
        "renderer beacon failed ({beacon_error}); host_alive_before_cleanup={host_was_live}; host_status_before_cleanup={host_status_before_cleanup:?}; host_status_after_cleanup={cleanup_status}; bun_alive_after_cleanup={bun_alive_after_cleanup}\nstdout:\n{stdout}\nstderr:\n{stderr}"
    );
}
