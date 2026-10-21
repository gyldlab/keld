use crate::support::MARKER;
use crate::support::PROCESS_DEADLINE;
use crate::support::TITLE;
use crate::support::dev_cycle::ShippingDevCycle;
use crate::support::dev_cycle::prepare_keld_dev_helper;
use crate::support::native_window::native_windows;
use crate::support::original_child_custody::disposition_of_original_child;
use crate::support::process::await_process_gone;
use crate::support::product::ProductFixture;
use crate::support::product::dev_stage_count;
use std::io::{self, Read as _, Write};
use std::os::fd::AsRawFd;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Cleanup after an unanswered writer receipt is limited to the exact Host
/// Child owned by this fixture. A HELLO-reported Bun PID never grants group
/// signal authority. The lease writer runs nonblocking on the owning test
/// thread, with no detached JoinHandle or unbounded worker join.
pub(crate) fn kill_owned_host_after_lease_timeout(cycle: &mut crate::support::product::LiveCycle) {
    let _ = disposition_of_original_child(&mut cycle.host);
}

unsafe extern "C" {
    fn fcntl(fd: std::ffi::c_int, command: std::ffi::c_int, ...) -> std::ffi::c_int;
}

/// Write the same complete one-megabyte lease challenge, but keep ownership
/// on the test thread. A blocked pipe cannot strand an outliving writer
/// JoinHandle or defeat the existing single PROCESS_DEADLINE clock.
fn write_lease_bytes_until(
    writer: &mut (impl Write + AsRawFd),
    mut bytes: &[u8],
    deadline: Instant,
) -> io::Result<()> {
    const F_GETFL: std::ffi::c_int = 3;
    const F_SETFL: std::ffi::c_int = 4;
    const O_NONBLOCK: std::ffi::c_int = 4; // Darwin SDK: sys/fcntl.h

    // SAFETY: the ChildStdin still owns this live descriptor. F_GETFL takes
    // no additional vararg and returns flags without changing child state.
    let flags = unsafe { fcntl(writer.as_raw_fd(), F_GETFL) };
    if flags < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: F_SETFL takes this integer mask for the original owned fd;
    // O_NONBLOCK changes only the writer's local file status flags.
    if unsafe { fcntl(writer.as_raw_fd(), F_SETFL, flags | O_NONBLOCK) } < 0 {
        return Err(io::Error::last_os_error());
    }
    while !bytes.is_empty() {
        if Instant::now() >= deadline {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "lease writer did not drain before original five-second deadline",
            ));
        }
        match writer.write(bytes) {
            Ok(0) => return Err(io::Error::from(io::ErrorKind::WriteZero)),
            Ok(n) => bytes = &bytes[n..],
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::Interrupted | io::ErrorKind::WouldBlock
                ) =>
            {
                std::thread::yield_now();
            }
            Err(error) => return Err(error),
        }
    }
    // A final write completion must itself be before the same original clock.
    // Checking only before syscalls could accidentally accept a delayed last
    // write that resumes after the five-second deadline.
    if Instant::now() >= deadline {
        return Err(io::Error::new(
            io::ErrorKind::TimedOut,
            "lease writer completed after original five-second deadline",
        ));
    }
    Ok(())
}

/// Complete the same owned lease-write transaction used by the real
/// dev-lifecycle selector. The test may provide a shorter native falsifier
/// clock; the product selector always supplies the original five seconds.
pub(crate) fn write_lease_for_cycle(
    cycle: &mut crate::support::product::LiveCycle,
    writer: &mut (impl Write + AsRawFd),
    deadline: Instant,
) -> io::Result<()> {
    let result = write_lease_bytes_until(writer, &vec![b'x'; 1024 * 1024], deadline);
    if result.is_err() {
        kill_owned_host_after_lease_timeout(cycle);
    }
    result
}

const LEASE_WRITER_WATCHDOG_ROLE: &str = "KELD_824_UNDRAINED_LEASE_ROLE";
const LEASE_WRITER_KIND: &str = "KELD_824_UNDRAINED_LEASE_KIND";

/// Both public native tests run the actual write in a separate original
/// Child. Removing O_NONBLOCK cannot hang the test runner indefinitely.
fn run_bounded_lease_writer_test(kind: &'static str) {
    let mut helper = Command::new(std::env::current_exe().expect("native test binary"))
        .args([
            "--exact",
            "dev_lifecycle::native_undrained_lease_writer_child_role",
            "--ignored",
            "--nocapture",
        ])
        .env(LEASE_WRITER_WATCHDOG_ROLE, "1")
        .env(LEASE_WRITER_KIND, kind)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("launch original Child for bounded native writer test");
    let mut receipt = helper.stdout.take().expect("private native child receipt");
    let deadline = Instant::now() + Duration::from_secs(2);
    let status = loop {
        match helper.try_wait().expect("inspect actual original Child") {
            Some(status) => break Some(status),
            None if Instant::now() < deadline => std::thread::yield_now(),
            None => break None,
        }
    };
    if status.is_none() {
        // A mutation deleting O_NONBLOCK blocks the actual child write. The
        // watchdog reports RED before the original test-suite deadline.
        // Transfer the same original Child for owned disposition. If its
        // direct kill is ineffective, do not block or drop last wait custody.
        let mut original = Some(helper);
        let _ = disposition_of_original_child(&mut original);
        panic!("undrained lease writer did not return within the native watchdog");
    }
    assert!(
        status.is_some_and(|status| status.success()),
        "native writer child must report TimedOut and retire cleanly"
    );
    // The libtest runner can exit zero after selecting *zero* tests. Require
    // the actual child role's unique, post-validation success receipt.
    let mut output = String::new();
    receipt
        .read_to_string(&mut output)
        .expect("native child receipt read");
    let marker = format!("KELD_824_NATIVE_LEASE_VERIFIED_{kind}");
    assert_eq!(
        output.matches(&marker).count(),
        1,
        "native helper role did not run and prove its exact lease writer"
    );
}

#[test]
fn native_undrained_lease_pipe_respects_original_nonblocking_deadline() {
    run_bounded_lease_writer_test("native-pipe");
}

#[test]
fn native_unread_lease_writer_has_independent_original_child_watchdog() {
    run_bounded_lease_writer_test("unix-socket");
}

/// This ignored test executes only as an explicitly supervised original OS
/// Child. Its independent parent performs bounded status inspection/rescue.
#[test]
#[ignore]
fn native_undrained_lease_writer_child_role() {
    if std::env::var_os(LEASE_WRITER_WATCHDOG_ROLE).is_none() {
        return;
    }
    let kind = std::env::var(LEASE_WRITER_KIND).expect("native writer type");
    let began = Instant::now();
    match kind.as_str() {
        "native-pipe" => {
            use std::os::fd::FromRawFd as _;
            unsafe extern "C" {
                fn pipe(descriptors: *mut std::ffi::c_int) -> std::ffi::c_int;
            }
            let mut descriptors = [-1_i32; 2];
            // SAFETY: valid writable pair of descriptors; a successful Darwin
            // pipe(2) owns both ends in this same watchdog-owned helper.
            assert_eq!(unsafe { pipe(descriptors.as_mut_ptr()) }, 0);
            // SAFETY: successful pipe(2) transferred ownership of each unique
            // descriptor to these Files; neither is read or shared elsewhere.
            let _unread = unsafe { std::fs::File::from_raw_fd(descriptors[0]) };
            let mut writer = unsafe { std::fs::File::from_raw_fd(descriptors[1]) };
            let result = write_lease_bytes_until(
                &mut writer,
                &vec![b'x'; 1024 * 1024],
                began + Duration::from_millis(300),
            );
            assert_eq!(
                result.expect_err("unread pipe cannot complete").kind(),
                io::ErrorKind::TimedOut,
                "unread native pipe must respect original write deadline"
            );
        }
        "unix-socket" => {
            let (mut writer, _unread) =
                std::os::unix::net::UnixStream::pair().expect("unread socket owner");
            let result = write_lease_bytes_until(
                &mut writer,
                &vec![b'x'; 1024 * 1024],
                began + Duration::from_millis(300),
            );
            assert_eq!(
                result
                    .expect_err("unread native socket cannot complete")
                    .kind(),
                io::ErrorKind::TimedOut,
                "native socket backpressure must respect original deadline"
            );
        }
        _ => panic!("invalid fixed native writer-test selection"),
    }
    assert!(
        began.elapsed() < PROCESS_DEADLINE,
        "native child exceeded original five-second writer budget"
    );
    println!("KELD_824_NATIVE_LEASE_VERIFIED_{kind}");
}

#[test]
fn shipping_keld_dev_delegates_to_host_and_cli_death_reaps_the_session() {
    let fixture = ProductFixture::new("t2-cli-delegation");
    let _prepared_project = fixture.stage();
    let helper = prepare_keld_dev_helper(&fixture);
    let baseline_stages = dev_stage_count(&fixture.project);

    let mut killed = ShippingDevCycle::launch(&fixture, &helper, "t2-cli");
    let killed_evidence = killed.evidence();
    killed.kill_cli_and_expect_lease_shutdown();
    assert_eq!(dev_stage_count(&fixture.project), baseline_stages);

    let mut signaled = ShippingDevCycle::launch(&fixture, &helper, "t2-cli-sigint");
    let signaled_evidence = signaled.evidence();
    signaled.signal_cli_group_and_expect_lease_shutdown("INT", 2);
    assert_eq!(dev_stage_count(&fixture.project), baseline_stages);

    let mut hung_up = ShippingDevCycle::launch(&fixture, &helper, "t2-cli-sighup");
    let hung_up_evidence = hung_up.evidence();
    hung_up.signal_cli_group_and_expect_lease_shutdown("HUP", 1);
    assert_eq!(dev_stage_count(&fixture.project), baseline_stages);

    let mut failed = ShippingDevCycle::launch(&fixture, &helper, "t2-cli-host-failure");
    let failed_evidence = failed.evidence();
    failed.self_terminate_and_expect_verbatim_error();
    assert_eq!(dev_stage_count(&fixture.project), baseline_stages);

    let stages_before_orderly = dev_stage_count(&fixture.project);
    let mut orderly = ShippingDevCycle::launch(&fixture, &helper, "t2-cli-relaunch");
    assert_eq!(dev_stage_count(&fixture.project), stages_before_orderly + 1);
    let orderly_evidence = orderly.evidence();
    orderly.quit_and_expect_success();
    assert_eq!(dev_stage_count(&fixture.project), stages_before_orderly);

    eprintln!(
        "KEL96_T2_EVIDENCE killed={killed_evidence} sigint={signaled_evidence} sighup={hung_up_evidence} failed={failed_evidence} relaunch={orderly_evidence} marker={MARKER}"
    );
}

#[test]
fn shipping_keld_dev_lease_loss_reaps_the_recovered_generation() {
    let fixture = ProductFixture::new("t3-cli-lease-after-recovery");
    let _prepared_project = fixture.stage();
    let helper = prepare_keld_dev_helper(&fixture);
    let baseline_stages = dev_stage_count(&fixture.project);
    let mut cycle = ShippingDevCycle::launch(&fixture, &helper, "t3-cli-recovery");
    cycle.crash_and_recover();
    cycle.kill_cli_and_expect_recovered_lease_shutdown();
    assert_eq!(dev_stage_count(&fixture.project), baseline_stages);
}

#[test]
fn dev_lease_bytes_are_non_authority_and_only_eof_stops_the_host() {
    let fixture = ProductFixture::new("dev-lease-data");
    let (mut cycle, mut lease_writer) = fixture.launch_leased_cycle("lease-data");
    cycle.assert_live_product();
    let write_deadline = Instant::now() + PROCESS_DEADLINE;
    write_lease_for_cycle(&mut cycle, &mut lease_writer, write_deadline)
        .unwrap_or_else(|error| panic!("host did not drain liveness-only bytes: {error}"));
    cycle
        .control_writer
        .write_all(b"ECHO3\n")
        .expect("request post-data echo");
    cycle.expect_line("ECHO3");

    drop(lease_writer);
    cycle.expect_line("LINK_EOF");
    let output = cycle.wait_host();
    assert!(output.status.success(), "lease-loss shutdown: {output:?}");
    await_process_gone(cycle.bun_pid);
    await_process_gone(cycle.descendant_pid);
    await_process_gone(cycle.guardian_pid);
    assert_eq!(native_windows(cycle.host_pid, TITLE), [] as [u32; 0]);
    cycle.group_gone = true;
}
