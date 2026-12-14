use crate::support::PROCESS_DEADLINE;
use crate::support::control::wait_child_output;
use crate::support::dev_cycle::ShippingLaunchCleanup;
use std::collections::HashSet;
use std::fs;
use std::io::BufReader;
use std::io::{self, BufRead, ErrorKind, Read, Write};
use std::os::unix::fs::MetadataExt as _;
use std::os::unix::process::CommandExt as _;
use std::os::unix::process::ExitStatusExt as _;
use std::path::Path;
use std::path::PathBuf;
use std::process::Child;
use std::process::Command;
use std::process::Stdio;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant, UNIX_EPOCH};

unsafe extern "C" {
    #[link_name = "kill"]
    fn kill_process(pid: i32, signal: i32) -> i32;
}

// Independent native test observer: mirror the exact macOS SDK
// sys/proc_info.h `struct proc_bsdinfo` rather than using production
// Guardian's identity helper. An independent kernel read is essential to
// catch a broken production birth/parent/group admission oracle.
// The layout is pinned below to the current Apple SDK ABI (136 bytes,
// 8-byte alignment). Compile-time assertions detect edits to this mirror;
// a new SDK must be checked independently. Any short kernel read fails closed.
#[repr(C)]
#[derive(Default)]
struct DarwinProcBsdInfo {
    pbi_flags: u32,
    pbi_status: u32,
    pbi_xstatus: u32,
    pbi_pid: u32,
    pbi_ppid: u32,
    pbi_uid: u32,
    pbi_gid: u32,
    pbi_ruid: u32,
    pbi_rgid: u32,
    pbi_svuid: u32,
    pbi_svgid: u32,
    rfu_1: u32,
    pbi_comm: [u8; 16],
    pbi_name: [u8; 32],
    pbi_nfiles: u32,
    pbi_pgid: u32,
    pbi_pjobc: u32,
    e_tdev: u32,
    e_tpgid: u32,
    pbi_nice: i32,
    pbi_start_tvsec: u64,
    pbi_start_tvusec: u64,
}

const _: () = {
    assert!(std::mem::size_of::<DarwinProcBsdInfo>() == 136);
    assert!(std::mem::align_of::<DarwinProcBsdInfo>() == 8);
    assert!(std::mem::offset_of!(DarwinProcBsdInfo, pbi_pid) == 12);
    assert!(std::mem::offset_of!(DarwinProcBsdInfo, pbi_ppid) == 16);
    assert!(std::mem::offset_of!(DarwinProcBsdInfo, pbi_ruid) == 28);
    assert!(std::mem::offset_of!(DarwinProcBsdInfo, pbi_pgid) == 100);
    assert!(std::mem::offset_of!(DarwinProcBsdInfo, pbi_start_tvsec) == 120);
    assert!(std::mem::offset_of!(DarwinProcBsdInfo, pbi_start_tvusec) == 128);
};

#[link(name = "proc")]
unsafe extern "C" {
    // sys/libproc.h: proc_pidinfo(pid_t, int, uint64_t, void*, int)
    fn proc_pidinfo(
        pid: i32,
        flavor: i32,
        arg: u64,
        buffer: *mut std::ffi::c_void,
        buffer_size: i32,
    ) -> i32;
}

#[allow(unsafe_code)] // fixed-size, read-only XNU process observation
fn read_darwin_proc_bsdinfo(pid: u32) -> Option<DarwinProcBsdInfo> {
    let raw = i32::try_from(pid).ok()?;
    if raw <= 1 {
        return None;
    }
    // SAFETY: repr(C) structure is value-only and zero-initialized. The
    // kernel writes at most the supplied exact size and retains no pointer.
    let mut info = DarwinProcBsdInfo::default();
    let size = i32::try_from(std::mem::size_of::<DarwinProcBsdInfo>()).ok()?;
    // SAFETY: checked positive PID, read-only PROC_PIDTBSDINFO flavor (3),
    // exact-size aligned writable output and no signal or wait side effects.
    let count = unsafe { proc_pidinfo(raw, 3, 0, (&raw mut info).cast(), size) };
    (count == size && info.pbi_pid == pid).then_some(info)
}

/// Read-only native liveness observation for bounded macOS test diagnostics.
/// `kill(pid, 0)` does not signal, mint PID authority or wait for an external
/// helper; unlike `/bin/kill -0`, this cannot block on subprocess startup/reap.
/// A numeric PID may be reused, so this is only a visibility hint, not custody.
pub(crate) fn process_exists_native(pid: u32) -> bool {
    let Ok(raw) = i32::try_from(pid) else {
        return false;
    };
    if raw <= 1 {
        return false;
    }
    // SAFETY: Darwin kill(2) with signal zero performs only the kernel
    // existence/permission check for this positive, checked PID; no signal
    // is delivered and no raw process-group broadcast is possible.
    unsafe { kill_process(raw, 0) == 0 }
}

/// Test-only authority retained from an original *live* kernel process-group
/// leader, not from a PID reported in an event or copied from another group.
/// This is an observation/recheck, not a kernel-pinned group handle: a leader
/// that has disappeared makes fallback group signaling fail closed.
#[derive(Clone, Copy, Debug)]
pub(crate) struct NativeGroupBirth {
    group: u32,
    real_uid: u32,
    start_sec: u64,
    start_usec: u64,
}

/// Independent live member evidence retained while the owning leader exists.
/// A reaped leader alone cannot authorize a signal to a numeric PGID.
#[derive(Clone, Copy, Debug)]
pub(crate) struct NativeMemberBirth {
    pid: u32,
    group: u32,
    real_uid: u32,
    start_sec: u64,
    start_usec: u64,
}

impl NativeGroupBirth {
    pub(crate) const fn group(self) -> u32 {
        self.group
    }
}

fn native_group_birth(group: u32) -> Option<(NativeGroupBirth, u32)> {
    let info = read_darwin_proc_bsdinfo(group)?;
    if info.pbi_pgid != group {
        return None;
    }
    Some((
        NativeGroupBirth {
            group,
            real_uid: info.pbi_ruid,
            start_sec: info.pbi_start_tvsec,
            start_usec: info.pbi_start_tvusec,
        },
        info.pbi_ppid,
    ))
}

fn native_member_birth(pid: u32) -> Option<(NativeMemberBirth, u32)> {
    let info = read_darwin_proc_bsdinfo(pid)?;
    Some((
        NativeMemberBirth {
            pid,
            group: info.pbi_pgid,
            real_uid: info.pbi_ruid,
            start_sec: info.pbi_start_tvsec,
            start_usec: info.pbi_start_tvusec,
        },
        info.pbi_ppid,
    ))
}

/// Retain an independently verified original descendant while its group
/// leader is still present; a PID reported by the fixture is insufficient.
pub(crate) fn retain_parented_group_member(
    member: u32,
    parent: u32,
    leader: NativeGroupBirth,
) -> NativeMemberBirth {
    let (observed, actual_parent) =
        native_member_birth(member).expect("original fixture group member must be live");
    assert_eq!(actual_parent, parent, "member must have the owned parent");
    assert_eq!(
        observed.group, leader.group,
        "member must be in the original group"
    );
    assert_ne!(
        observed.pid, leader.group,
        "member must be independent of leader"
    );
    assert_eq!(
        observed.real_uid, leader.real_uid,
        "member and leader UID must match"
    );
    assert_ne!(observed.group, process_group(std::process::id()));
    let (current, _) = native_group_birth(leader.group).expect("leader must still be live");
    assert_eq!(
        (current.real_uid, current.start_sec, current.start_usec),
        (leader.real_uid, leader.start_sec, leader.start_usec),
        "member must belong to the original live group leader"
    );
    observed
}

/// Fallback is valid only while this exact, earlier-attested member continues
/// to exist in its original group. No unverified numeric group signal occurs.
pub(crate) fn signal_group_via_attested_member(
    signal: &str,
    original: NativeGroupBirth,
    member: NativeMemberBirth,
) -> std::io::Result<()> {
    let still_same = native_member_birth(member.pid).is_some_and(|(current, _)| {
        current.pid == member.pid
            && current.group == original.group
            && current.group == member.group
            && current.real_uid == member.real_uid
            && current.real_uid == original.real_uid
            && current.start_sec == member.start_sec
            && current.start_usec == member.start_usec
    });
    if !still_same || member.pid == original.group {
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "original attested group member disappeared or changed birth; refuse group signal",
        ));
    }
    signal_process_group(signal, original.group)
}

/// Verify expected native parentage at capture time, independently of test
/// fixture messages, and exclude the harness' own group from this authority.
pub(crate) fn retain_parented_group_birth(group: u32, parent: u32) -> NativeGroupBirth {
    let (birth, actual_parent) = native_group_birth(group)
        .expect("original native group leader must be live when recording cleanup authority");
    assert_eq!(
        actual_parent, parent,
        "group leader must have the owned parent"
    );
    assert_ne!(group, process_group(std::process::id()));
    birth
}

/// Numeric PGID is never signal authority without the *earlier* original
/// birth; a group leader missing after cleanup is not grounds to signal by
/// reusable group number. The check/kill race is not kernel pinned.
pub(crate) fn signal_attested_group(
    signal: &str,
    original: NativeGroupBirth,
) -> std::io::Result<()> {
    let same_birth = native_group_birth(original.group).is_some_and(|(observed, _)| {
        observed.group == original.group
            && observed.real_uid == original.real_uid
            && observed.start_sec == original.start_sec
            && observed.start_usec == original.start_usec
    });
    if !same_birth {
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "original native group leader disappeared or changed birth; refuse group signal",
        ));
    }
    signal_process_group(signal, original.group)
}

// Independent test-owned rescue: an assertion failure must not leave the
// fixture's sleep descendant running after the leader was reaped. A saved
// numeric PGID is never authority without the original kernel birth witness.
struct AttestedFixtureMemberRescue {
    original: NativeGroupBirth,
    member: Option<NativeMemberBirth>,
}

impl Drop for AttestedFixtureMemberRescue {
    fn drop(&mut self) {
        if self.member.is_some_and(|member| {
            signal_group_via_attested_member("-KILL", self.original, member).is_ok()
        }) {
            return;
        }
        let _ = signal_attested_group("-KILL", self.original);
    }
}

// This sentinel is a real, freshly spawned, isolated OS process group, not an
// arbitrary host PID. Its retained Child is the final independent rescue on
// regression failure, even when ShippingLaunchCleanup drops in a panic.
struct OwnedOutsider(Child);

impl Drop for OwnedOutsider {
    fn drop(&mut self) {
        if matches!(self.0.try_wait(), Ok(None)) {
            let _ = self.0.kill();
        }
        let _ = self.0.wait();
    }
}

fn native_outsider() -> OwnedOutsider {
    let outsider = OwnedOutsider(
        Command::new("/bin/cat")
            .process_group(0)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("owned isolated outsider"),
    );
    let outsider_pid = outsider.0.id();
    assert_eq!(process_group(outsider_pid), outsider_pid);
    assert_ne!(process_group(std::process::id()), outsider_pid);
    outsider
}

fn assert_outsider_echo(outsider: &mut OwnedOutsider) {
    outsider
        .0
        .stdin
        .as_mut()
        .expect("outsider stdin retained")
        .write_all(b"still-here\n")
        .expect("outsider survived cleanup");
    let mut stdout = outsider.0.stdout.take().expect("outsider stdout retained");
    let (tx, rx) = mpsc::channel();
    let reader = thread::spawn(move || {
        let mut bytes = [0_u8; 11];
        let outcome = stdout.read_exact(&mut bytes).map(|()| bytes);
        let _ = tx.send(outcome);
    });
    let received = rx.recv_timeout(Duration::from_secs(2));
    if received.is_err() {
        let _ = outsider.0.kill();
    }
    reader
        .join()
        .expect("outsider read terminates after native rescue");
    assert!(
        matches!(received, Ok(Ok(bytes)) if bytes == *b"still-here\n"),
        "unverified ShippingLaunchCleanup marker signaled the independent outsider"
    );
}

#[test]
fn shipping_cleanup_unverified_group_marker_cannot_signal_outsider() {
    let mut outsider = native_outsider();
    let cli = Command::new("/usr/bin/true")
        .spawn()
        .expect("harmless completed CLI owner");
    let mut cleanup = ShippingLaunchCleanup::new(cli);
    cleanup.host_group = Some(outsider.0.id()); // Unverified marker: NO authority.
    drop(cleanup);
    assert_outsider_echo(&mut outsider);
}

#[test]
fn shipping_cleanup_replaced_group_marker_cannot_borrow_original_birth() {
    let mut original = native_outsider();
    let mut outsider = native_outsider();
    let cli = Command::new("/usr/bin/true")
        .spawn()
        .expect("harmless completed CLI owner");
    let mut cleanup = ShippingLaunchCleanup::new(cli);
    cleanup.record_host_group(original.0.id(), std::process::id());
    cleanup.host_group = Some(outsider.0.id()); // Replaced after valid capture.
    drop(cleanup);
    assert_outsider_echo(&mut outsider);
    assert_outsider_echo(&mut original);
}

#[test]
fn shipping_cleanup_wrong_original_birth_cannot_signal_outsider() {
    let mut outsider = native_outsider();
    let original = retain_parented_group_birth(outsider.0.id(), std::process::id());
    let wrong = NativeGroupBirth {
        start_usec: original.start_usec.wrapping_add(1),
        ..original
    };
    let refused = signal_attested_group("-TERM", wrong)
        .expect_err("altered original kernel birth cannot authorize group signaling");
    assert_eq!(refused.kind(), std::io::ErrorKind::PermissionDenied);
    assert_outsider_echo(&mut outsider);
}

#[test]
fn shipping_cleanup_reaped_leader_uses_only_original_live_member() {
    let cli = Command::new("/usr/bin/true")
        .spawn()
        .expect("completed fixture CLI");
    let mut cleanup = ShippingLaunchCleanup::new(cli);
    let mut leader = Command::new("/bin/sh")
        .args(["-c", "sleep 60 & child=$!; printf '%s\\n' \"$child\"; wait"])
        .process_group(0)
        .stdout(Stdio::piped())
        .spawn()
        .expect("original fixture group leader");
    let group = leader.id();
    cleanup.record_host_group(group, std::process::id());
    let original = retain_parented_group_birth(group, std::process::id());
    let mut rescue = AttestedFixtureMemberRescue {
        original,
        member: None,
    };
    let mut line = String::new();
    BufReader::new(leader.stdout.take().expect("member PID pipe"))
        .read_line(&mut line)
        .expect("member PID line");
    let member = line.trim().parse::<u32>().expect("member PID");
    assert_eq!(process_group(member), group);
    let attested_member = retain_parented_group_member(member, group, original);
    rescue.member = Some(attested_member);
    cleanup.host_member = Some(attested_member);

    kill_pid(group);
    leader.wait().expect("reap original group leader");
    assert!(
        process_exists(member),
        "member survives original leader reap"
    );
    assert_eq!(process_group(member), group);
    let denied = signal_attested_group("-TERM", original)
        .expect_err("reaped group leader cannot authorize the normal group signal");
    assert_eq!(denied.kind(), std::io::ErrorKind::PermissionDenied);
    drop(cleanup);
    await_process_gone(member);
}

// Public-FS owns Host directly rather than through a shipping CLI. Its Bun
// member enrollment must work without an authenticated host_group and must
// rescue the descendant after the original Bun leader has been reaped.
#[test]
fn shipping_cleanup_public_fs_reaped_bun_uses_attested_descendant() {
    let cli = Command::new("/usr/bin/true")
        .spawn()
        .expect("completed fixture Host");
    let mut cleanup = ShippingLaunchCleanup::new(cli);
    let mut leader = OwnedOutsider(
        Command::new("/bin/sh")
            .args(["-c", "sleep 60 & child=$!; printf '%s\\n' \"$child\"; wait"])
            .process_group(0)
            .stdout(Stdio::piped())
            .spawn()
            .expect("original fixture Bun group"),
    );
    let group = leader.0.id();
    cleanup.record_bun_group(group, std::process::id());
    let original = retain_parented_group_birth(group, std::process::id());
    let mut rescue = AttestedFixtureMemberRescue {
        original,
        member: None,
    };
    let mut line = String::new();
    BufReader::new(leader.0.stdout.take().expect("descendant PID pipe"))
        .read_line(&mut line)
        .expect("descendant PID line");
    let descendant = line.trim().parse::<u32>().expect("descendant PID");
    rescue.member = Some(retain_parented_group_member(descendant, group, original));
    // A live process in another group cannot become this Bun's fallback.
    let mut outsider = native_outsider();
    let refused = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        cleanup.record_bun_member(outsider.0.id());
    }));
    assert!(refused.is_err(), "foreign member must fail closed");
    assert_outsider_echo(&mut outsider);
    cleanup.record_bun_member(descendant);
    leader
        .0
        .kill()
        .expect("terminate exact retained Bun leader");
    leader.0.wait().expect("reap original Bun leader");
    assert!(process_exists(descendant), "descendant survives Bun reap");
    assert!(signal_attested_group("-TERM", original).is_err());
    drop(cleanup);
    // Verdict precedes rescue Drop: independent cleanup cannot create GREEN.
    await_process_gone(descendant);
}

#[test]
fn shipping_cleanup_forged_member_birth_refuses_group_signal() {
    let mut leader = Command::new("/bin/sh")
        .args(["-c", "sleep 60 & child=$!; printf '%s\\n' \"$child\"; wait"])
        .process_group(0)
        .stdout(Stdio::piped())
        .spawn()
        .expect("fixture leader");
    let group = leader.id();
    let original = retain_parented_group_birth(group, std::process::id());
    let mut rescue = AttestedFixtureMemberRescue {
        original,
        member: None,
    };
    let mut line = String::new();
    BufReader::new(leader.stdout.take().expect("member PID pipe"))
        .read_line(&mut line)
        .expect("member PID line");
    let member_pid = line.trim().parse::<u32>().expect("member PID");
    let member = retain_parented_group_member(member_pid, group, original);
    rescue.member = Some(member);
    let forged = NativeMemberBirth {
        start_usec: member.start_usec.wrapping_add(1),
        ..member
    };
    let denied = signal_group_via_attested_member("-TERM", original, forged)
        .expect_err("forged member birth cannot authorize original group signal");
    assert_eq!(denied.kind(), std::io::ErrorKind::PermissionDenied);
    assert!(process_exists(group));
    assert!(process_exists(member_pid));
    // The retained direct Child is the independent cleanup authority.
    leader.kill().expect("cleanup fixture leader");
    leader.wait().expect("reap fixture leader");
    signal_group_via_attested_member("-TERM", original, member)
        .expect("original member remains authority after leader reap");
    await_process_gone(member_pid);
}

#[test]
fn attested_fixture_member_rescue_cleans_on_unwind() {
    let mut leader = Command::new("/bin/sh")
        .args(["-c", "sleep 60 & child=$!; printf '%s\\n' \"$child\"; wait"])
        .process_group(0)
        .stdout(Stdio::piped())
        .spawn()
        .expect("isolated fixture group leader");
    let group = leader.id();
    let original = retain_parented_group_birth(group, std::process::id());
    let mut rescue = AttestedFixtureMemberRescue {
        original,
        member: None,
    };
    let mut line = String::new();
    BufReader::new(leader.stdout.take().expect("member PID pipe"))
        .read_line(&mut line)
        .expect("member PID line");
    let member_pid = line.trim().parse::<u32>().expect("member PID");
    rescue.member = Some(retain_parented_group_member(member_pid, group, original));
    kill_pid(group);
    leader.wait().expect("reap original leader");
    assert!(
        process_exists(member_pid),
        "fixture member must be live before rescue"
    );
    let unwound = std::panic::catch_unwind(move || {
        let _rescue = rescue;
        panic!("test-only unwind exercises independently attested cleanup");
    });
    assert!(unwound.is_err(), "native fixture unwind must execute");
    await_process_gone(member_pid);
}

#[test]
fn shipping_direct_host_capture_rejects_foreign_group_without_signal_authority() {
    let mut outsider = native_outsider();
    let host = Command::new("/usr/bin/true")
        .spawn()
        .expect("owned direct-Host stand-in");
    let mut cleanup = ShippingLaunchCleanup::new(host);
    let refused = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        cleanup.record_direct_host_groups(outsider.0.id(), outsider.0.id());
    }));
    assert!(
        refused.is_err(),
        "unowned outsider is not the test-owned Host"
    );
    assert!(
        cleanup.host_group.is_none(),
        "foreign group gained cleanup custody"
    );
    assert!(
        cleanup.bun_group.is_none(),
        "foreign group gained Bun custody"
    );
    drop(cleanup);
    assert_outsider_echo(&mut outsider);
}

#[test]
fn shipping_direct_host_capture_rejects_foreign_bun_after_host_attestation() {
    let mut outsider = native_outsider();
    let host = Command::new("/bin/cat")
        .process_group(0)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .expect("owned isolated direct-Host stand-in");
    let host_pid = host.id();
    assert_eq!(process_group(host_pid), host_pid);
    let mut cleanup = ShippingLaunchCleanup::new(host);
    let refused = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        cleanup.record_direct_host_groups(host_pid, outsider.0.id());
    }));
    let refused = refused.expect_err("foreign Bun must fail the second ancestry gate");
    let diagnostic = refused
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| refused.downcast_ref::<&str>().copied());
    assert!(
        diagnostic.is_some_and(|message| message.contains("direct Host must be Guardian")),
        "expected native parentage rejection, got {diagnostic:?}"
    );
    assert_eq!(
        cleanup.host_group,
        Some(host_pid),
        "the separately attested Host remains owned"
    );
    assert!(
        cleanup.bun_group.is_none(),
        "foreign Bun gained signal custody"
    );
    drop(cleanup);
    assert_outsider_echo(&mut outsider);
}

#[test]
fn shipping_cleanup_unparented_birth_cannot_gain_group_authority() {
    let mut outsider = native_outsider();
    let refused = std::panic::catch_unwind(|| {
        retain_parented_group_birth(outsider.0.id(), u32::MAX);
    });
    assert!(
        refused.is_err(),
        "foreign parent cannot enroll fixture authority"
    );
    assert_outsider_echo(&mut outsider);
}

#[test]
fn shipping_launch_cleanup_reaps_each_owned_process_group() {
    let cli = Command::new("/bin/sleep")
        .arg("60")
        .process_group(0)
        .spawn()
        .expect("launch disposable CLI group");
    let cli_pid = cli.id();
    let mut cleanup = ShippingLaunchCleanup::new(cli);
    let mut host = Command::new("/bin/sh")
        .args(["-c", "sleep 60 & child=$!; printf '%s\\n' \"$child\"; wait"])
        .process_group(0)
        .stdout(Stdio::piped())
        .spawn()
        .expect("launch disposable host group");
    let host_pid = host.id();
    cleanup.record_host_group(host_pid, std::process::id());
    let mut descendant_line = String::new();
    let descendant_read = BufReader::new(host.stdout.take().expect("host child PID pipe"))
        .read_line(&mut descendant_line)
        .expect("read host child PID");
    assert_ne!(descendant_read, 0, "host child PID missing");
    let host_descendant_pid = descendant_line
        .trim()
        .parse::<u32>()
        .expect("numeric host child PID");
    let bun = Command::new("/bin/sleep")
        .arg("60")
        .process_group(0)
        .spawn()
        .expect("launch disposable Bun group");
    let bun_pid = bun.id();
    cleanup.record_bun_group(bun_pid, std::process::id());
    assert_eq!(process_group(cli_pid), cli_pid);
    assert_eq!(process_group(host_pid), host_pid);
    assert_eq!(process_group(bun_pid), bun_pid);

    drop(cleanup);
    assert!(
        wait_child_output(host, PROCESS_DEADLINE)
            .status
            .signal()
            .is_some()
    );
    assert!(
        wait_child_output(bun, PROCESS_DEADLINE)
            .status
            .signal()
            .is_some()
    );
    await_process_gone(cli_pid);
    await_process_gone(host_pid);
    await_process_gone(host_descendant_pid);
    await_process_gone(bun_pid);
}

#[test]
fn single_pid_termination_cannot_substitute_for_group_cleanup() {
    let leader = Command::new("/bin/sh")
        .args(["-c", "sleep 60 & child=$!; printf '%s\\n' \"$child\"; wait"])
        .process_group(0)
        .stdout(Stdio::piped())
        .spawn()
        .expect("launch disposable process-group leader");
    let leader_pid = leader.id();
    let mut cleanup = ShippingLaunchCleanup::new(leader);
    cleanup.host_group = Some(leader_pid);
    let mut descendant_line = String::new();
    let descendant_read = BufReader::new(
        cleanup
            .cli
            .as_mut()
            .expect("leader cleanup owner")
            .stdout
            .take()
            .expect("leader child PID pipe"),
    )
    .read_line(&mut descendant_line)
    .expect("read leader child PID");
    assert_ne!(descendant_read, 0, "leader child PID missing");
    let descendant_pid = descendant_line
        .trim()
        .parse::<u32>()
        .expect("numeric leader child PID");
    assert_eq!(process_group(leader_pid), leader_pid);

    kill_pid(leader_pid);
    let _ = cleanup
        .cli
        .as_mut()
        .expect("leader cleanup owner")
        .wait()
        .expect("reap disposable leader");
    assert!(
        process_exists(descendant_pid),
        "single-PID termination unexpectedly reaped its group descendant"
    );
    signal_process_group("-KILL", leader_pid).expect("kill disposable descendant group");
    await_process_gone(descendant_pid);
    cleanup.host_group = None;
    cleanup.cli.take();
}

#[test]
fn process_group_cleanup_rejects_non_group_broadcast_values() {
    for group in [0, 1] {
        let error = validate_process_group(group)
            .expect_err("invalid process group must be rejected before kill(2)");
        assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
    }
}

/// A `kb-<pid hex>-<label>-<random>` directory planted in the bootstrap's first
/// session root. `tempfile` creates it exclusively under a random suffix, so a
/// directory left by an interrupted run cannot make the plant fail, and it is
/// removed on drop.
struct PlantedSessionDir(tempfile::TempDir);

impl PlantedSessionDir {
    fn create(pid: u32, label: &str) -> Self {
        Self::create_in(pid, label, &std::env::temp_dir())
    }

    fn create_in(pid: u32, label: &str, root: &Path) -> Self {
        let dir = tempfile::Builder::new()
            .prefix(&format!("kb-{pid:x}-{label}-"))
            .tempdir_in(root)
            .expect("plant session directory");
        Self(dir)
    }

    fn path(&self) -> &Path {
        self.0.path()
    }
}

#[test]
fn session_census_ignores_a_stale_directory_from_a_reused_host_pid() {
    // macOS reuses PIDs, and a crashed or killed earlier process can leave its
    // `kb-<pid>-*` directory behind. This test runner's own PID stands in for
    // a host that inherited such a PID: the stale directory exists before the
    // "launch", so it is not this host's resource.
    let pid = std::process::id();
    let stale = PlantedSessionDir::create(pid, "stale-before-launch");
    let census = SessionDirCensus::before_launch();
    assert_eq!(
        census.dirs_for(pid),
        [] as [PathBuf; 0],
        "a directory that predates the launch was attributed to the host: {}",
        stale.path().display()
    );
    // Negative control: a directory with the host's prefix that appears after
    // the census is still attributed, so a host that leaves its own session
    // behind still fails the cleanup assertions.
    let owned = PlantedSessionDir::create(pid, "left-by-this-host");
    assert_eq!(census.dirs_for(pid), [owned.path().to_path_buf()]);
}

#[test]
fn planting_a_session_directory_survives_a_leftover_from_an_interrupted_run() {
    // Each invocation owns its own root, so another test process cannot remove
    // this synthetic stale directory while the assertion is running.
    const SYNTHETIC_PID: u32 = 0xdead_beef;
    let fixture_root = tempfile::tempdir().expect("isolated session fixture root");
    let leftover = fixture_root
        .path()
        .join(format!("kb-{SYNTHETIC_PID:x}-stale-before-launch"));
    assert_eq!(leftover.parent(), Some(fixture_root.path()));
    assert_eq!(
        leftover.file_name(),
        Some(std::ffi::OsStr::new("kb-deadbeef-stale-before-launch"))
    );
    // An interrupted run left the fixed name that `PlantedSessionDir` used to
    // create with `fs::create_dir`, which then failed before the census ran.
    fs::create_dir(&leftover).expect("leave a stale directory");
    let planted =
        PlantedSessionDir::create_in(SYNTHETIC_PID, "stale-before-launch", fixture_root.path());
    let planted_path = planted.path().to_path_buf();
    assert_eq!(
        planted_path.parent(),
        Some(fixture_root.path()),
        "plant must share isolated fixture root"
    );
    assert_ne!(
        planted_path, leftover,
        "plant reused a stale directory name"
    );
    assert!(planted_path.is_dir(), "plant did not create its directory");
    drop(planted);
    assert!(!planted_path.exists(), "plant leaked its directory on drop");
    assert!(
        leftover.is_dir(),
        "plant removed the pre-existing directory"
    );
    // fixture_root owns the stale directory and removes it on drop.
}

#[test]
fn session_census_reports_a_directory_once_when_scan_roots_overlap() {
    // `TMPDIR=/tmp` makes `temp_dir()` and the fixed `/tmp` root the same
    // directory, and on macOS `/tmp` is a symlink to `/private/tmp`.
    const SYNTHETIC_PID: u32 = 0xdead_bef0;
    let root = tempfile::tempdir().expect("scan root");
    let alias_parent = tempfile::tempdir().expect("alias parent");
    let alias = alias_parent.path().join("alias-of-root");
    std::os::unix::fs::symlink(root.path(), &alias).expect("alias the scan root");
    let census = SessionDirCensus::before_launch_in(vec![
        root.path().to_path_buf(),
        root.path().to_path_buf(),
        alias,
    ]);
    let owned = root
        .path()
        .join(format!("kb-{SYNTHETIC_PID:x}-left-by-this-host"));
    fs::create_dir(&owned).expect("create the owned directory");
    assert_eq!(census.dirs_for(SYNTHETIC_PID), [owned]);
}

pub(crate) fn await_process_state(pid: u32, wanted: char) {
    let deadline = Instant::now() + PROCESS_DEADLINE;
    loop {
        let output = Command::new("/bin/ps")
            .args(["-o", "state=", "-p", &pid.to_string()])
            .output()
            .expect("inspect process state");
        if String::from_utf8(output.stdout)
            .expect("process state UTF-8")
            .trim()
            .starts_with(wanted)
        {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "process {pid} never reached state {wanted}"
        );
        thread::yield_now();
    }
}

pub(crate) fn kill_pid(pid: u32) {
    let status = Command::new("/bin/kill")
        .args(["-KILL", &pid.to_string()])
        .status()
        .expect("kill one process");
    assert!(status.success(), "kill {pid}: {status:?}");
}

pub(crate) fn validate_process_group(group: u32) -> std::io::Result<i32> {
    let test_group = process_group(std::process::id());
    if group <= 1 || group == test_group {
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "refused to signal an invalid or test-runner process group",
        ));
    }
    i32::try_from(group)
        .map_err(|_| std::io::Error::new(std::io::ErrorKind::InvalidInput, "group exceeds pid_t"))
}

pub(crate) fn signal_process_group(signal: &str, group: u32) -> std::io::Result<()> {
    let group = validate_process_group(group)?;
    let signal = match signal {
        "-HUP" => 1,
        "-INT" => 2,
        "-TERM" => 15,
        "-KILL" => 9,
        _ => {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "unknown signal",
            ));
        }
    };
    // SAFETY: macOS kill(2) interprets a negative pid below -1 as exactly that
    // process group. `group` is neither 0, 1 nor the test runner's group, was
    // observed from this fixture's verified process tree, and the caller
    // restricts signals to the four named constants.
    let result = unsafe { kill_process(-group, signal) };
    if result == 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}

pub(crate) fn parent_process(pid: u32) -> u32 {
    process_number(pid, "ppid")
}

pub(crate) fn process_group(pid: u32) -> u32 {
    process_number(pid, "pgid")
}

pub(crate) fn process_number(pid: u32, field: &str) -> u32 {
    let output = Command::new("/bin/ps")
        .args(["-o", &format!("{field}="), "-p", &pid.to_string()])
        .output()
        .expect("inspect process relation");
    assert!(output.status.success(), "ps {field} for {pid}: {output:?}");
    String::from_utf8(output.stdout)
        .expect("ps output UTF-8")
        .trim()
        .parse()
        .expect("ps relation is numeric")
}

pub(crate) fn process_exists(pid: u32) -> bool {
    Command::new("/bin/kill")
        .args(["-0", &pid.to_string()])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

pub(crate) fn await_process_gone(pid: u32) {
    let deadline = Instant::now() + PROCESS_DEADLINE;
    while process_exists(pid) {
        assert!(
            Instant::now() < deadline,
            "process {pid} survived cleanup; observed_state={}",
            process_state(pid)
        );
        thread::yield_now();
    }
}

/// The `ps` state letters for `pid`, or why they could not be read.
pub(crate) fn process_state(pid: u32) -> String {
    let output = Command::new("/bin/ps")
        .args(["-o", "state=", "-p", &pid.to_string()])
        .output()
        .expect("inspect process state");
    let state = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    if state.is_empty() {
        format!("unreadable (ps exit {:?})", output.status.code())
    } else {
        state
    }
}

#[test]
fn session_census_exempts_only_the_same_ordinary_prelaunch_object() {
    let root = tempfile::tempdir().expect("scan root");
    let stale = root.path().join("kb-deadbef0-before launch");
    let alias = root.path().join("kb-deadbef0-symlink");
    fs::create_dir(&stale).expect("create stale directory");
    std::os::unix::fs::symlink(&stale, &alias).expect("create matching symlink");
    let census = SessionDirCensus::before_launch_in(vec![root.path().to_path_buf()]);
    let baseline = census
        .watcher_baseline(0xdead_bef0)
        .expect("watcher baseline");
    assert_eq!(baseline.len(), 1);
    assert!(baseline[0].ends_with(" kb-deadbef0-before launch"));
    assert_eq!(census.dirs_for(0xdead_bef0), std::slice::from_ref(&alias));

    // Hold the old object under a different name so its inode cannot be reused.
    fs::rename(&stale, root.path().join("retired")).expect("move prelaunch object");
    fs::create_dir(&stale).expect("create a new directory at the same name");
    let mut observed = census.dirs_for(0xdead_bef0);
    observed.sort();
    assert_eq!(observed, [stale, alias]);
}

#[test]
fn watcher_roots_preserve_the_frozen_census_roots_and_aliases() {
    let temp = tempfile::tempdir().expect("scan parent");
    let root = temp.path().join("configured tmpdir");
    let alias = temp.path().join("root alias");
    fs::create_dir(&root).expect("create configured root");
    std::os::unix::fs::symlink(&root, &alias).expect("alias configured root");
    let name = "kb-deadbef0-ordinary";
    fs::create_dir(root.join(name)).expect("plant ordinary directory");
    let census = SessionDirCensus::before_launch_in(vec![root.clone(), alias.clone()]);

    let roots = census.watcher_roots().expect("watcher roots");
    assert_eq!(
        roots,
        ["2", root.to_str().unwrap(), alias.to_str().unwrap()]
    );
    let keys = census
        .watcher_baseline(0xdead_bef0)
        .expect("watcher baseline");
    assert_eq!(keys.len(), 1, "alias must not duplicate the fingerprint");
    assert!(keys[0].ends_with(name));
    assert_eq!(census.watcher_baseline(1), Some(Vec::new()));
}

#[test]
fn watcher_baseline_distinguishes_empty_from_oversized() {
    const PID: u32 = 0xdead_bef0;
    let temp = tempfile::tempdir().expect("scan root");
    let roots = vec![temp.path().to_path_buf()];
    let empty = SessionDirCensus::before_launch_in(roots.clone());
    assert_eq!(empty.watcher_baseline(PID), Some(Vec::new()));

    for index in 0..150 {
        let path = temp
            .path()
            .join(format!("kb-{PID:x}-{index:03}-{}", "x".repeat(64)));
        fs::create_dir(path).expect("plant prelaunch directory");
    }
    let oversized = SessionDirCensus::before_launch_in(roots);
    assert_eq!(oversized.dirs_for(PID), [] as [PathBuf; 0]);
    assert_eq!(oversized.watcher_baseline(PID), None);
}

#[test]
fn watcher_roots_refuse_unrepresentable_arguments_before_launch() {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt as _;

    for roots in [
        vec![],
        vec![PathBuf::from("/tmp"); 4],
        vec![PathBuf::from("relative root")],
        vec![PathBuf::from("/bad\nroot")],
        vec![PathBuf::from("/bad\rroot")],
        vec![PathBuf::from("/bad\0root")],
        vec![PathBuf::from(OsString::from_vec(vec![b'/', 0xff]))],
        vec![PathBuf::from(format!("/{}", "x".repeat(8191)))],
    ] {
        let census = SessionDirCensus {
            roots,
            existing: HashSet::new(),
        };
        assert_eq!(census.watcher_roots(), None);
    }
}

/// The `kb-*` bootstrap session directories that existed before a host launch.
///
/// The bootstrap names each session directory `kb-<pid hex>-<nonce>` in one of
/// three temp roots. macOS reuses PIDs, and an earlier process that was killed
/// before cleanup leaves its directory behind, so a PID prefix alone does not
/// identify the current host's directories. A directory that already existed
/// before the launch cannot be the launched host's resource; every directory
/// with the host's prefix that appears after the census still is, including
/// one that this host leaves behind.
pub(crate) struct SessionDirCensus {
    roots: Vec<PathBuf>,
    existing: HashSet<String>,
}

impl SessionDirCensus {
    /// Records the existing session directories. Call before spawning the
    /// process that launches the host.
    pub(crate) fn before_launch() -> Self {
        Self::before_launch_in(vec![
            std::env::temp_dir(),
            PathBuf::from("/tmp"),
            PathBuf::from("/var/tmp"),
        ])
    }

    /// Records the session directories under `roots`.
    pub(super) fn before_launch_in(roots: Vec<PathBuf>) -> Self {
        let existing = session_dir_entries(&roots, |_| true)
            .expect("complete prelaunch session directory census")
            .into_iter()
            .filter_map(|(path, metadata)| session_dir_key(&path, &metadata.ok()?))
            .collect();
        Self { roots, existing }
    }

    /// Validate and encode the frozen roots before launching the host.
    pub(crate) fn watcher_roots(&self) -> Option<Vec<String>> {
        if !(1..=3).contains(&self.roots.len()) {
            return None;
        }
        let mut args = vec![self.roots.len().to_string()];
        let mut bytes = 0;
        for root in &self.roots {
            let encoded = root.to_str()?;
            if !root.is_absolute() || encoded.contains(['\n', '\r', '\0']) {
                return None;
            }
            bytes += encoded.len() + 1;
            if bytes > 8192 {
                return None;
            }
            args.push(encoded.to_owned());
        }
        Some(args)
    }

    /// Ordinary prelaunch objects for this PID, or `None` if they do not fit.
    pub(crate) fn watcher_baseline(&self, pid: u32) -> Option<Vec<&str>> {
        let prefix = format!("kb-{pid:x}-");
        let mut bytes = 0;
        let mut entries = Vec::new();
        for entry in &self.existing {
            // The basename is the last field. The preceding fields are numeric.
            if entry
                .splitn(7, ' ')
                .nth(6)
                .is_some_and(|name| name.starts_with(&prefix))
            {
                bytes += entry.len() + 1;
                if bytes > 8192 {
                    return None;
                }
                entries.push(entry.as_str());
            }
        }
        Some(entries)
    }

    /// Matching paths that are new or could not be verified, reported once
    /// when scan roots overlap and the identity is known.
    pub(crate) fn dirs_for(&self, pid: u32) -> Vec<PathBuf> {
        let prefix = format!("kb-{pid:x}-");
        let mut seen = HashSet::new();
        session_dir_entries(&self.roots, |name| name.starts_with(&prefix))
            .expect("complete postlaunch session directory census")
            .into_iter()
            .filter_map(|(path, metadata)| match metadata {
                Ok(metadata) => {
                    let prelaunch = session_dir_key(&path, &metadata)
                        .is_some_and(|key| self.existing.contains(&key));
                    (!prelaunch && seen.insert((metadata.dev(), metadata.ino()))).then_some(path)
                }
                Err(error) if error.kind() == ErrorKind::NotFound => None,
                Err(_) => Some(path), // Listed, but not proven absent or prelaunch.
            })
            .collect()
    }
}

/// Shared with the Swift observer: numeric fields plus the complete basename.
/// The name makes the key path-alias independent without exempting a rename.
/// Unsupported creation time and unrepresentable names are not exemptions.
fn session_dir_key(path: &Path, metadata: &fs::Metadata) -> Option<String> {
    if !metadata.is_dir() {
        return None;
    }
    let name = path.file_name()?.to_str()?;
    let born = metadata.created().ok()?.duration_since(UNIX_EPOCH).ok()?;
    if born.is_zero() {
        return None;
    }
    Some(format!(
        "{} {} {} {} {} {} {name}",
        metadata.dev(),
        metadata.ino(),
        metadata.ctime(),
        metadata.ctime_nsec(),
        born.as_secs(),
        born.subsec_nanos(),
    ))
}

type SessionMetadata = (PathBuf, io::Result<fs::Metadata>);

/// The configured temp root is required. Fallback roots may be absent,
/// but failure to open or iterate an existing root is not evidence of absence.
fn session_dir_entries(
    roots: &[PathBuf],
    keep: impl Fn(&str) -> bool,
) -> io::Result<Vec<SessionMetadata>> {
    let mut observed = Vec::new();
    for (index, root) in roots.iter().enumerate() {
        let entries = match fs::read_dir(root) {
            Ok(entries) => entries,
            Err(error) if index != 0 && error.kind() == ErrorKind::NotFound => continue,
            Err(error) => return Err(session_scan_error(root, &error)),
        };
        visit_session_paths(
            entries.map(|entry| entry.map(|entry| entry.path())),
            &keep,
            |path| {
                // Preserve lookup errors for names observed by the enumerator.
                let metadata = fs::symlink_metadata(&path);
                observed.push((path, metadata));
            },
        )
        .map_err(|error| session_scan_error(root, &error))?;
    }
    Ok(observed)
}

fn session_scan_error(root: &Path, error: &io::Error) -> io::Error {
    io::Error::new(
        error.kind(),
        format!("scan session root {}: {error}", root.display()),
    )
}

fn visit_session_paths(
    entries: impl IntoIterator<Item = io::Result<PathBuf>>,
    keep: &impl Fn(&str) -> bool,
    mut observe: impl FnMut(PathBuf),
) -> io::Result<()> {
    for entry in entries {
        let path = entry?;
        if let Some(name) = path.file_name() {
            let name = name.to_string_lossy();
            if name.starts_with("kb-") && keep(&name) {
                observe(path);
            }
        }
    }
    Ok(())
}

#[test]
fn session_census_allows_only_missing_fallback_roots() {
    let primary = tempfile::tempdir().expect("scan parent");
    let root = primary.path().to_path_buf();
    let missing = root.join("absent");
    let file = root.join("not a directory");
    fs::write(&file, b"ordinary file").expect("write non-directory");

    assert!(session_dir_entries(&[root.clone(), missing.clone()], |_| true).is_ok());
    let error = session_dir_entries(&[missing], |_| true).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::NotFound);
    let error = session_dir_entries(&[root, file], |_| true).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::NotADirectory);
}

#[test]
fn session_census_rejects_partial_enumeration() {
    let observed_name = PathBuf::from("/fixture/kb-42-observed");
    for kind in [ErrorKind::NotFound, ErrorKind::PermissionDenied] {
        let mut observed = Vec::new();
        let error = visit_session_paths(
            [Ok(observed_name.clone()), Err(io::Error::from(kind))],
            &|_| true,
            |path| observed.push(path),
        )
        .unwrap_err();
        assert_eq!(observed, std::slice::from_ref(&observed_name));
        assert_eq!(error.kind(), kind);
    }
}

// SDK sys/event.h ABI and constants, local to this independent macOS test census.
#[repr(C)]
#[derive(Default)]
struct ProcessKevent {
    ident: u64,
    filter: i16,
    flags: u16,
    fflags: u32,
    data: i64,
    udata: u64,
    ext: [u64; 2],
}

#[repr(C)]
struct ProcessKeventTimeout {
    seconds: std::os::raw::c_long,
    nanoseconds: std::os::raw::c_long,
}

unsafe extern "C" {
    fn kqueue() -> i32;
    fn kevent64(
        queue: i32,
        changes: *const ProcessKevent,
        change_count: i32,
        events: *mut ProcessKevent,
        event_count: i32,
        flags: u32,
        timeout: *const ProcessKeventTimeout,
    ) -> i32;
    #[link_name = "fcntl"]
    fn process_observer_fcntl(fd: i32, command: i32, ...) -> i32;
}

fn fixture_kqueue() -> std::os::fd::OwnedFd {
    use std::os::fd::{AsRawFd as _, FromRawFd as _};
    assert_eq!(std::mem::size_of::<ProcessKevent>(), 48, "SDK kevent64 ABI");
    assert_eq!(
        std::mem::align_of::<ProcessKevent>(),
        8,
        "SDK kevent64 alignment"
    );
    assert_eq!(
        std::mem::size_of::<ProcessKeventTimeout>(),
        16,
        "SDK timespec ABI"
    );
    // SAFETY: kqueue takes no arguments and returns a new owned descriptor.
    let fd = unsafe { kqueue() };
    assert!(fd >= 0, "kqueue: {}", std::io::Error::last_os_error());
    // SAFETY: successful kqueue returned a valid descriptor owned only here.
    let queue = unsafe { std::os::fd::OwnedFd::from_raw_fd(fd) };
    // SAFETY: variadic fcntl receives this valid owned fd, F_SETFD=2 and the
    // promoted integer FD_CLOEXEC=1. No other owner's descriptor is changed.
    let cloexec = unsafe { process_observer_fcntl(queue.as_raw_fd(), 2, 1_i32) };
    assert_eq!(
        cloexec,
        0,
        "observer CLOEXEC: {}",
        std::io::Error::last_os_error()
    );
    queue
}

fn register_fixture_event(queue: &std::os::fd::OwnedFd, change: &ProcessKevent) {
    use std::os::fd::AsRawFd as _;
    let mut receipt = ProcessKevent::default();
    // SAFETY: SDK-matched repr(C) values live for this call. Counts are one;
    // queue is owned/live. KEVENT_FLAG_IMMEDIATE=1 obtains a registration
    // receipt without waiting. No ptrace, signal, waitpid or target mutation.
    let registered = unsafe {
        kevent64(
            queue.as_raw_fd(),
            std::ptr::from_ref(change),
            1,
            &raw mut receipt,
            1,
            1,
            std::ptr::null(),
        )
    };
    assert_eq!(
        registered,
        1,
        "watcher registration receipt: {}",
        std::io::Error::last_os_error()
    );
    assert_eq!(receipt.ident, change.ident);
    assert_eq!(receipt.filter, change.filter);
    assert_ne!(receipt.flags & 0x4000, 0, "EV_RECEIPT missing");
    assert_eq!(
        receipt.data, 0,
        "watcher registration errno for {}",
        change.ident
    );
}

/// Records mutations of one held, private ordinary fixture directory.
/// The event carries no basename or actor; independently observed filesystem
/// state and the cooperating fixture supply that attribution.
#[cfg(test)]
pub(crate) struct FixtureDirectoryWrites {
    queue: std::os::fd::OwnedFd,
    root: fs::File,
}

#[cfg(test)]
impl FixtureDirectoryWrites {
    const FILTER: i16 = -4; // Darwin EVFILT_VNODE
    const NOTE_WRITE: u32 = 0x0000_0002;

    pub(crate) fn arm(path: &Path) -> Self {
        use std::os::fd::AsRawFd as _;
        let root = fs::File::open(path).expect("hold private fixture root");
        assert!(root.metadata().expect("inspect held root").is_dir());
        let queue = fixture_kqueue();
        register_fixture_event(
            &queue,
            &ProcessKevent {
                ident: u64::try_from(root.as_raw_fd()).expect("held descriptor"),
                filter: Self::FILTER,
                flags: 0x0001 | 0x0004 | 0x0020 | 0x0040, // ADD | ENABLE | CLEAR | RECEIPT
                fflags: Self::NOTE_WRITE,
                ..ProcessKevent::default()
            },
        );
        Self { queue, root }
    }

    pub(crate) fn take_write(&self) -> bool {
        use std::os::fd::AsRawFd as _;
        let timeout = ProcessKeventTimeout {
            seconds: 0,
            nanoseconds: 0,
        };
        let mut event = ProcessKevent::default();
        loop {
            // SAFETY: the queue and held directory are live, the event buffer
            // and timeout have the SDK ABI. No changelist or target mutation.
            let observed = unsafe {
                kevent64(
                    self.queue.as_raw_fd(),
                    std::ptr::null(),
                    0,
                    &raw mut event,
                    1,
                    0,
                    &raw const timeout,
                )
            };
            if observed < 0 {
                let error = io::Error::last_os_error();
                if error.kind() == ErrorKind::Interrupted {
                    continue;
                }
                panic!("private fixture directory event: {error}");
            }
            if observed == 0 {
                return false;
            }
            assert_eq!(observed, 1);
            assert_eq!(
                event.ident,
                u64::try_from(self.root.as_raw_fd()).expect("held descriptor")
            );
            assert_eq!(event.filter, Self::FILTER);
            assert_eq!(event.flags & 0x4000, 0, "directory filter failed"); // EV_ERROR
            assert_ne!(event.fflags & Self::NOTE_WRITE, 0, "expected NOTE_WRITE");
            return true;
        }
    }
}

/// Observes one PID's kernel exit status without reaping it; `OwnedFd` closes
/// this census. For a fixture-admitted process ([`Self::arm`]) the guardian
/// remains the sole parent/reaper. For a test-owned child
/// ([`Self::arm_own_child`]) the test is the parent and reaps it after the
/// census. The evidence line records which relationship applies.
pub(crate) struct ProcessExitObserver {
    pid: u32,
    queue: std::os::fd::OwnedFd,
    observer_is_parent: bool,
}

impl ProcessExitObserver {
    const FILTER: i16 = -5; // EVFILT_PROC
    const EXIT_FLAGS: u32 = 0x8000_0000 | 0x0400_0000; // NOTE_EXIT | NOTE_EXITSTATUS
    const ERROR_FLAG: u16 = 0x4000; // EV_ERROR

    pub(crate) fn arm(pid: u32) -> Self {
        Self::arm_with_parent(pid, false)
    }

    /// Arm the census for a child this test spawned and will reap itself.
    pub(crate) fn arm_own_child(child: &std::process::Child) -> Self {
        Self::arm_with_parent(child.id(), true)
    }

    fn arm_with_parent(pid: u32, observer_is_parent: bool) -> Self {
        assert!(pid > 1 && pid != std::process::id(), "fixture-admitted PID");
        let queue = fixture_kqueue();
        let change = ProcessKevent {
            ident: u64::from(pid),
            filter: Self::FILTER,
            flags: 0x0001 | 0x0004 | 0x0040, // EV_ADD | EV_ENABLE | EV_RECEIPT
            fflags: Self::EXIT_FLAGS,
            ..ProcessKevent::default()
        };
        register_fixture_event(&queue, &change);
        Self {
            pid,
            queue,
            observer_is_parent,
        }
    }

    pub(crate) fn wait(self) -> std::process::ExitStatus {
        self.wait_before(Instant::now() + PROCESS_DEADLINE)
    }

    /// Poll without consuming the child's wait status or allowing PID reuse.
    pub(crate) fn try_exit_status(&self) -> Option<std::process::ExitStatus> {
        self.observe(std::time::Duration::ZERO)
    }

    /// Wait for the kernel exit status until the caller's original deadline.
    pub(crate) fn wait_before(self, deadline: Instant) -> std::process::ExitStatus {
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            assert!(
                !remaining.is_zero(),
                "no kernel exit status for PID {}",
                self.pid
            );
            if let Some(status) = self.observe(remaining) {
                return status;
            }
        }
    }

    fn observe(&self, remaining: std::time::Duration) -> Option<std::process::ExitStatus> {
        use std::os::fd::AsRawFd as _;
        let timeout = ProcessKeventTimeout {
            seconds: remaining.as_secs().try_into().expect("bounded seconds"),
            nanoseconds: remaining.subsec_nanos().into(),
        };
        let mut event = ProcessKevent::default();
        // SAFETY: the owned queue, writable one-event repr(C) buffer and
        // SDK-matched timespec stay live. The null changelist makes this a
        // read-only wait for an already registered PID event, never waitpid.
        let observed = unsafe {
            kevent64(
                self.queue.as_raw_fd(),
                std::ptr::null(),
                0,
                &raw mut event,
                1,
                0,
                &raw const timeout,
            )
        };
        if observed < 0 {
            let error = std::io::Error::last_os_error();
            if error.kind() == std::io::ErrorKind::Interrupted {
                return None;
            }
            panic!("kernel exit census for {} failed: {error}", self.pid);
        }
        if observed == 0 {
            return None;
        }
        assert_eq!(
            observed, 1,
            "kernel exit census event count for {}",
            self.pid
        );
        assert_eq!(event.ident, u64::from(self.pid));
        assert_eq!(event.filter, Self::FILTER);
        assert_eq!(
            event.flags & Self::ERROR_FLAG,
            0,
            "exit event errno {}",
            event.data
        );
        assert_eq!(event.fflags & Self::EXIT_FLAGS, Self::EXIT_FLAGS);
        let raw = i32::try_from(event.data).expect("kernel wait status fits i32");
        let status = std::process::ExitStatus::from_raw(raw);
        eprintln!(
            "KEL143_RETIRED_OS_STATUS pid={} raw={raw} exit_code={:?} signal={:?} observer_is_parent={}",
            self.pid,
            status.code(),
            status.signal(),
            self.observer_is_parent
        );
        Some(status)
    }
}

/// Resume only the stopped child retained by this test; never a discovered PID.
pub(crate) fn resume_owned_child(child: &std::process::Child) {
    const SIGCONT: i32 = 19; // Darwin sys/signal.h
    let pid = i32::try_from(child.id()).expect("owned PID fits Darwin pid_t");
    assert!(
        pid > 1 && pid != i32::try_from(std::process::id()).expect("test PID fits"),
        "owned fixture child PID"
    );
    // SAFETY: the caller retained the spawned, stopped child and has not reaped
    // it. This positive PID cannot have been recycled, even if the child exited.
    let status = unsafe { kill_process(pid, SIGCONT) };
    assert_eq!(
        status,
        0,
        "resume owned child: {}",
        std::io::Error::last_os_error()
    );
}
