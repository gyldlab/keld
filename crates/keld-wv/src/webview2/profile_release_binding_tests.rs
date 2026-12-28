//! Focused tests for controller identity binding and release receipt ownership.
use super::*;
use std::os::windows::io::OwnedHandle;
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc;
use std::time::Duration;

fn alive_process_handle() -> OwnedHandle {
    open_browser_process(std::process::id()).expect("open current process for SYNCHRONIZE")
}

fn exited_process() -> (u32, OwnedHandle) {
    let mut child = Command::new("cmd.exe")
        .args(["/C", "exit", "0"])
        .spawn()
        .expect("spawn a short-lived process");
    let pid = child.id();
    let handle = open_browser_process(pid).expect("open child process before it exits");
    let status = child.wait().expect("wait for child process");
    assert!(status.success());
    assert!(
        browser_process_handle_signaled(&handle).expect("query child process handle"),
        "child process handle must be signaled before the rebind control"
    );
    (pid, handle)
}

fn release_channel() -> (
    mpsc::Sender<Result<(), WvError>>,
    mpsc::Receiver<Result<(), WvError>>,
) {
    mpsc::channel()
}

#[test]
fn first_controller_binding_requires_observer_and_live_process_handle() {
    let pid = std::process::id();
    let expected_pid = AtomicU32::new(0);
    let mut browser_process_expected = false;
    let mut browser_process_handle = None;
    let mut browser_process_fault = None;

    assert_eq!(
        record_browser_process_binding(
            &expected_pid,
            &mut browser_process_expected,
            &mut browser_process_handle,
            &mut browser_process_fault,
            false,
            Some(pid),
            open_browser_process,
        ),
        Err(ProfileReleaseFault::ObserverDropped),
    );
    assert!(browser_process_expected);
    assert_eq!(expected_pid.load(Ordering::Acquire), 0);
    assert!(browser_process_handle.is_none());
    assert_eq!(
        browser_process_fault,
        Some(ProfileReleaseFault::ObserverDropped)
    );

    let expected_pid = AtomicU32::new(0);
    let mut browser_process_expected = false;
    let mut browser_process_handle = None;
    let mut browser_process_fault = None;
    let (_sender, receiver) = release_channel();
    record_browser_process_binding(
        &expected_pid,
        &mut browser_process_expected,
        &mut browser_process_handle,
        &mut browser_process_fault,
        true,
        Some(pid),
        open_browser_process,
    )
    .expect("the current process has a live SYNCHRONIZE handle");
    assert!(browser_process_expected);
    assert_eq!(expected_pid.load(Ordering::Acquire), pid);
    assert!(browser_process_handle.is_some());
    assert_eq!(browser_process_fault, None);
    drop(receiver);
}

#[test]
fn same_pid_reuses_only_the_original_unsignaled_handle() {
    let pid = std::process::id();
    let expected_pid = AtomicU32::new(0);
    let mut browser_process_expected = false;
    let mut browser_process_handle = None;
    let mut browser_process_fault = None;
    let (_sender, receiver) = release_channel();

    record_browser_process_binding(
        &expected_pid,
        &mut browser_process_expected,
        &mut browser_process_handle,
        &mut browser_process_fault,
        true,
        Some(pid),
        open_browser_process,
    )
    .expect("first controller binds the current process");
    record_browser_process_binding(
        &expected_pid,
        &mut browser_process_expected,
        &mut browser_process_handle,
        &mut browser_process_fault,
        true,
        Some(pid),
        |_| panic!("same live PID must reuse its original handle"),
    )
    .expect("same PID with unsignaled handle is the same browser instance");
    assert_eq!(expected_pid.load(Ordering::Acquire), pid);
    assert_eq!(browser_process_fault, None);
    assert!(browser_process_handle.is_some());
    drop(receiver);
}

#[test]
fn same_pid_with_signaled_handle_is_ambiguous_and_credits_no_receipt() {
    let (pid, handle) = exited_process();
    let (sender, receiver) = release_channel();
    sender.send(Ok(())).expect("queue the old normal receipt");
    let expected_pid = AtomicU32::new(pid);
    let mut browser_process_expected = true;
    let mut browser_process_handle = Some(handle);
    let mut browser_process_fault = None;

    assert_eq!(
        record_browser_process_binding(
            &expected_pid,
            &mut browser_process_expected,
            &mut browser_process_handle,
            &mut browser_process_fault,
            true,
            Some(pid),
            |_| panic!("a signaled same-PID handle must fail before reopening it"),
        ),
        Err(ProfileReleaseFault::RebindUnproven),
    );
    assert_eq!(expected_pid.load(Ordering::Acquire), pid);
    assert!(browser_process_handle.is_some());
    assert_eq!(
        browser_process_fault,
        Some(ProfileReleaseFault::RebindUnproven)
    );
    assert!(
        matches!(receiver.try_recv(), Ok(Ok(()))),
        "no receipt is credited on ambiguity"
    );
}

#[test]
fn legacy_binding_refuses_a_changed_pid_even_with_old_receipt_and_signaled_handle() {
    let (old_pid, old_handle) = exited_process();
    let new_pid = std::process::id();
    assert_ne!(old_pid, new_pid);
    let (sender, receiver) = release_channel();
    sender.send(Ok(())).expect("queue the old normal receipt");
    let expected_pid = AtomicU32::new(old_pid);
    let mut browser_process_expected = true;
    let mut browser_process_handle = Some(old_handle);
    let mut browser_process_fault = None;

    assert_eq!(
        record_browser_process_binding(
            &expected_pid,
            &mut browser_process_expected,
            &mut browser_process_handle,
            &mut browser_process_fault,
            true,
            Some(new_pid),
            |_| panic!("the legacy single-binding path must not rebind"),
        ),
        Err(ProfileReleaseFault::RebindUnproven),
    );
    assert_eq!(expected_pid.load(Ordering::Acquire), old_pid);
    assert!(browser_process_handle.is_some());
    assert_eq!(
        browser_process_fault,
        Some(ProfileReleaseFault::RebindUnproven)
    );
    assert!(
        matches!(receiver.try_recv(), Ok(Ok(()))),
        "the old receipt remains uncredited"
    );
}

#[test]
fn first_binding_rejects_an_already_signaled_process_handle() {
    let (pid, handle) = exited_process();
    let expected_pid = AtomicU32::new(0);
    let mut browser_process_expected = false;
    let mut browser_process_handle = None;
    let mut browser_process_fault = None;
    let (_sender, receiver) = release_channel();

    assert_eq!(
        record_browser_process_binding(
            &expected_pid,
            &mut browser_process_expected,
            &mut browser_process_handle,
            &mut browser_process_fault,
            true,
            Some(pid),
            move |_| Some(handle),
        ),
        Err(ProfileReleaseFault::RebindUnproven),
    );
    assert_eq!(expected_pid.load(Ordering::Acquire), pid);
    assert!(browser_process_handle.is_none());
    assert_eq!(
        browser_process_fault,
        Some(ProfileReleaseFault::RebindUnproven)
    );
    drop(receiver);
}

#[test]
fn abnormal_host_receipts_are_queued_for_any_pid_including_prebind() {
    assert!(should_queue_browser_exit(ReleaseSite::Host, 0, 9001, false));
    assert!(should_queue_browser_exit(
        ReleaseSite::Host,
        9000,
        9001,
        false
    ));
    assert!(should_queue_browser_exit(
        ReleaseSite::Host,
        9001,
        9001,
        true
    ));
    assert!(!should_queue_browser_exit(ReleaseSite::Host, 0, 9001, true));
    assert!(!should_queue_browser_exit(
        ReleaseSite::Probe,
        0,
        9001,
        false
    ));
    assert!(!should_queue_browser_exit(
        ReleaseSite::Probe,
        9000,
        9001,
        false
    ));
    assert!(should_queue_browser_exit(
        ReleaseSite::Probe,
        9001,
        9001,
        false
    ));
}

#[test]
fn abnormal_receipt_queued_after_normal_credit_is_still_latched() {
    let (sender, receiver) = release_channel();
    sender.send(Ok(())).expect("queue normal release receipt");
    sender
        .send(Err(WvError::EventLoop(String::from(
            "abnormal foreign exit",
        ))))
        .expect("queue abnormal session receipt after normal credit");
    let release = ProfileReleaseWait::with_bounds(
        Some(receiver),
        Some(alive_process_handle()),
        ReleaseSite::Host,
        Duration::from_secs(60),
        Duration::from_secs(60),
    );
    release.arm();
    assert!(
        release.observed.get(),
        "the normal receipt still credits this process"
    );
    assert_eq!(release.fault(), Some(ProfileReleaseFault::AbnormalExit));
    assert!(release.exit_ready(true));
    drop(sender);
}
