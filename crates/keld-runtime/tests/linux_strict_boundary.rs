//! Real-Linux KEL-78/T4 strict-profile acceptance.

#![cfg(all(target_os = "linux", target_arch = "x86_64"))]
#![allow(
    unsafe_code,
    reason = "hostile test invokes denied Linux syscalls directly"
)]
#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "OS/process observations are assertion oracles"
)]
#![allow(
    clippy::zombie_processes,
    reason = "host-death fixture deliberately leaves its enrolled descendant live for the external reaper"
)]
#![deny(unsafe_op_in_unsafe_fn)]

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{CString, OsString, c_void};
use std::fs;
use std::io::Read as _;
use std::net::{TcpListener, TcpStream};
use std::os::fd::AsRawFd as _;
use std::os::linux::net::SocketAddrExt as _;
use std::os::unix::ffi::OsStrExt as _;
use std::os::unix::fs::{PermissionsExt as _, symlink};
use std::os::unix::net::{SocketAddr, UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use keld_runtime::linux_strict::{LinuxLandlockStatus, LinuxStrictProfile};
use sha2::{Digest as _, Sha256};

const CLONE_NEWUSER: i32 = 0x1000_0000;
const SYS_SETNS: std::os::raw::c_long = 308;
const SYS_CLONE3: std::os::raw::c_long = 435;
const SYS_RECVMSG: std::os::raw::c_long = 47;

unsafe extern "C" {
    fn dlclose(handle: *mut c_void) -> std::os::raw::c_int;
    fn dlopen(filename: *const std::os::raw::c_char, flags: std::os::raw::c_int) -> *mut c_void;
    fn fcntl(fd: std::os::raw::c_int, command: std::os::raw::c_int, ...) -> std::os::raw::c_int;
    fn unshare(flags: std::os::raw::c_int) -> std::os::raw::c_int;
    fn syscall(number: std::os::raw::c_long, ...) -> std::os::raw::c_long;
}

#[test]
fn linux_strict_probe_helper() {
    let Some(mode) = std::env::var_os("KELD_LINUX_STRICT_PROBE") else {
        return;
    };
    if mode == "descendant" {
        assert_strict_process_facts();
        assert_namespace_escape_denied();
        assert_scm_rights_denied();
        assert_host_paths_absent();
        observe_landlock_canary("descendant");
        println!("KEL78_LINUX_STRICT_DESCENDANT_PASS");
        return;
    }
    if mode == "host-death-descendant" {
        assert_strict_process_facts();
        assert_namespace_escape_denied();
        loop {
            std::thread::park();
        }
    }
    if mode == "nested-marker" {
        assert_runtime_fds_are_closed();
        fs::write("/app/nested-target-ran", b"unexpected\n").expect("write nested target marker");
        return;
    }
    if mode == "userns-unavailable" {
        run_nested_userns_negative();
        return;
    }
    if mode == "host-death-primary" {
        run_host_death_primary();
        return;
    }
    assert_eq!(mode, "primary");
    assert_strict_process_facts();
    assert_namespace_escape_denied();
    assert_scm_rights_denied();
    assert_host_paths_absent();
    observe_landlock_canary("primary");
    assert_runtime_fds_are_closed();

    fs::write("/app/role-private-ok", b"strict-write\n").expect("role-private write");
    let connect = TcpStream::connect(("127.0.0.1", 9)).expect_err("direct connect must fail");
    assert_eq!(connect.raw_os_error(), Some(1), "direct connect: {connect}");
    let bind = TcpListener::bind(("127.0.0.1", 0)).expect_err("direct bind must fail");
    assert_eq!(bind.raw_os_error(), Some(1), "direct bind: {bind}");
    let abstract_name =
        std::env::var("KELD_LINUX_HOST_ABSTRACT").expect("host abstract socket name");
    let address =
        SocketAddr::from_abstract_name(abstract_name.as_bytes()).expect("abstract socket address");
    UnixStream::connect_addr(&address)
        .expect_err("host abstract Unix socket must be isolated by the network namespace");

    let output = Command::new("/runtime/program")
        .args([
            "--exact",
            "linux_strict_probe_helper",
            "--nocapture",
            "--test-threads=1",
        ])
        .env("KELD_LINUX_STRICT_PROBE", "descendant")
        .output()
        .expect("spawn equally-contained descendant");
    assert!(
        output.status.success(),
        "descendant failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let descendant_stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        descendant_stdout.contains("KEL78_LINUX_STRICT_DESCENDANT_PASS"),
        "{descendant_stdout}"
    );
    print!("{descendant_stdout}");
    println!("KEL78_LINUX_STRICT_PASS");
}

fn run_nested_userns_negative() {
    let output = Command::new("/usr/bin/bwrap")
        .args([
            "--unshare-user",
            "--bind",
            "/app",
            "/app",
            "--ro-bind",
            "/runtime/program",
            "/runtime/program",
            "--",
            "/runtime/program",
            "--exact",
            "linux_strict_probe_helper",
            "--nocapture",
            "--test-threads=1",
        ])
        .env("KELD_LINUX_STRICT_PROBE", "nested-marker")
        .output()
        .expect("invoke nested Bubblewrap");
    assert!(!output.status.success(), "nested userns became available");
    assert!(!Path::new("/app/nested-target-ran").exists());
    println!("KEL78_LINUX_USERNS_FAIL_CLOSED_PASS");
}

fn run_host_death_primary() {
    assert_strict_process_facts();
    assert_namespace_escape_denied();
    let _descendant = Command::new("/runtime/program")
        .args([
            "--exact",
            "linux_strict_probe_helper",
            "--nocapture",
            "--test-threads=1",
        ])
        .env("KELD_LINUX_STRICT_PROBE", "host-death-descendant")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn host-death descendant");
    loop {
        std::thread::park();
    }
}

#[test]
fn linux_strict_host_helper() {
    let Some(role_root) = std::env::var_os("KELD_LINUX_STRICT_HOST_ROLE") else {
        return;
    };
    let profile = strict_profile(Path::new(&role_root));
    let environment = forwarded_strict_environment("host-death-primary");
    let mut child = profile
        .command(
            &std::env::current_exe().expect("host helper executable"),
            &[
                OsString::from("--exact"),
                OsString::from("linux_strict_probe_helper"),
                OsString::from("--nocapture"),
                OsString::from("--test-threads=1"),
            ],
            &environment,
        )
        .expect("host strict command")
        .spawn()
        .expect("host strict spawn")
        .into_child();
    let status = child.wait().expect("wait strict process tree");
    assert!(status.success(), "strict process tree exited {status}");
}

#[test]
fn strict_profile_constructs_only_from_an_unprivileged_launcher_and_private_root() {
    let role = owner_private_tempdir();
    let profile = strict_profile(role.path());
    let _command = profile
        .command(
            &std::env::current_exe().expect("test executable"),
            &[OsString::from("--help")],
            &[],
        )
        .expect("strict command");
}

#[test]
fn strict_spawn_distinguishes_target_exit_from_exec_failure() {
    let role = owner_private_tempdir();
    let target = Path::new("/usr/bin/false");
    let profile = strict_profile_for_program(role.path(), target);
    let mut child = profile
        .command(target, &[], &[])
        .expect("normal target command")
        .spawn()
        .expect("ordinary nonzero target must start")
        .into_child();
    assert_eq!(
        child.wait().expect("ordinary target status").code(),
        Some(1)
    );

    let missing_interpreter = role.path().join("missing-interpreter");
    fs::write(&missing_interpreter, b"#!/not-installed/interpreter\n")
        .expect("write script with unavailable interpreter");
    fs::set_permissions(&missing_interpreter, fs::Permissions::from_mode(0o500))
        .expect("mark script executable");
    let error = profile
        .command(&missing_interpreter, &[], &[])
        .expect("missing-interpreter command")
        .spawn()
        .expect_err("a failed exec must not return a child");
    assert!(
        error
            .to_string()
            .contains("launcher could not exec the target"),
        "{error}"
    );
}

#[test]
fn strict_profile_rejects_writable_descendant_of_private_ancestor() {
    let parent = tempfile::tempdir_in("/tmp").expect("private stage ancestor");
    fs::set_permissions(parent.path(), fs::Permissions::from_mode(0o700)).expect("private mode");
    let mutable = parent.path().join("mutable");
    fs::create_dir(&mutable).expect("mutable ancestor");
    fs::set_permissions(&mutable, fs::Permissions::from_mode(0o770)).expect("mutable mode");
    let role = mutable.join("role");
    fs::create_dir(&role).expect("role");
    fs::set_permissions(&role, fs::Permissions::from_mode(0o700)).expect("role mode");
    let error = LinuxStrictProfile::new(Path::new("/usr/bin/bwrap"), strict_launcher(), &role)
        .expect_err("private ancestor must not conceal later replacement authority");
    assert!(error.to_string().contains("ancestor permits replacement"));
}

#[test]
fn strict_profile_rejects_role_without_private_ancestor() {
    let role = tempfile::tempdir_in("/tmp").expect("shared temporary directory");
    fs::set_permissions(role.path(), fs::Permissions::from_mode(0o700)).expect("role mode");
    let error =
        LinuxStrictProfile::new(Path::new("/usr/bin/bwrap"), strict_launcher(), role.path())
            .expect_err("sticky-only ancestry must not admit a writable role");
    assert!(error.to_string().contains("owner-private parent"));
}

#[test]
fn strict_profile_rejects_untrusted_inputs_and_setup_failure_runs_no_target() {
    let (root, role) = negative_role_fixture();
    let link = root.path().join("bwrap-link");
    symlink("/usr/bin/bwrap", &link).expect("bwrap symlink");
    let error = LinuxStrictProfile::new(&link, strict_launcher(), &role)
        .expect_err("symlink launcher must fail");
    assert!(error.to_string().contains("non-symlink"), "{error}");
    let mutable_launcher = root.path().join("mutable-launcher");
    fs::copy(strict_launcher(), &mutable_launcher).expect("copy mutable launcher");
    fs::set_permissions(&mutable_launcher, fs::Permissions::from_mode(0o720))
        .expect("mutable launcher mode");
    let error = LinuxStrictProfile::new(Path::new("/usr/bin/bwrap"), &mutable_launcher, &role)
        .expect_err("group-writable strict launcher must fail");
    assert!(
        error.to_string().contains("strict launcher metadata"),
        "{error}"
    );
    assert_mutable_launcher_ancestor_rejected(&role);

    fs::set_permissions(&role, fs::Permissions::from_mode(0o755)).expect("widen role mode");
    let error = LinuxStrictProfile::new(Path::new("/usr/bin/bwrap"), strict_launcher(), &role)
        .expect_err("non-private role must fail");
    assert!(error.to_string().contains("mode 0o700"), "{error}");
    fs::set_permissions(&role, fs::Permissions::from_mode(0o700)).expect("restore role mode");

    let profile = LinuxStrictProfile::new(Path::new("/usr/bin/bwrap"), strict_launcher(), &role)
        .expect("negative strict profile");
    let reserved = profile
        .clone()
        .readonly_runtime(
            Path::new("/usr/lib64/ld-linux-x86-64.so.2"),
            Path::new("/app/lib"),
        )
        .expect_err("runtime mount cannot overlap role authority");
    assert!(
        reserved.to_string().contains("reserved path /app"),
        "{reserved}"
    );
    let relative = profile
        .clone()
        .readonly_runtime(
            Path::new("/usr/lib64/ld-linux-x86-64.so.2"),
            Path::new("relative/lib"),
        )
        .expect_err("runtime mount destination must be absolute");
    assert!(
        relative.to_string().contains("normalized absolute"),
        "{relative}"
    );
    let duplicate_mount = profile
        .clone()
        .readonly_runtime(
            Path::new("/usr/lib64/ld-linux-x86-64.so.2"),
            Path::new("/runtime-lib"),
        )
        .expect("first runtime mount")
        .readonly_runtime(
            Path::new("/usr/lib64/ld-linux-x86-64.so.2"),
            Path::new("/runtime-lib"),
        )
        .expect_err("duplicate runtime destination must fail");
    assert!(
        duplicate_mount.to_string().contains("duplicate"),
        "{duplicate_mount}"
    );
    let duplicate = profile
        .command(
            &std::env::current_exe().expect("negative program"),
            &[OsString::from("--help")],
            &[
                (OsString::from("DUP"), OsString::from("one")),
                (OsString::from("DUP"), OsString::from("two")),
            ],
        )
        .expect_err("duplicate exact-environment key must fail");
    assert!(duplicate.to_string().contains("unique"), "{duplicate}");

    let command = profile
        .command(
            &std::env::current_exe().expect("negative program"),
            &[OsString::from("--help")],
            &[],
        )
        .expect("construct before setup failure");
    fs::remove_dir(&role).expect("remove role root before Bubblewrap setup");
    let error = command
        .spawn()
        .expect_err("missing mount source must fail before returning a target");
    let error = error.to_string();
    assert!(error.contains("launcher readiness"), "{error}");
    assert!(error.contains("stderr: "), "{error}");
    assert!(!error.contains("stderr: empty"), "{error}");
    assert!(!error.contains("stderr: unavailable"), "{error}");
    assert!(!error.contains("stderr: unreadable"), "{error}");

    let malformed = Command::new(strict_launcher())
        .output()
        .expect("invoke malformed private launcher");
    assert!(!malformed.status.success());
    let stderr = String::from_utf8(malformed.stderr).expect("launcher stderr UTF-8");
    assert!(stderr.contains("KELD-RUNTIME-016"), "{stderr}");
    assert!(stderr.contains("launcher arguments"), "{stderr}");
}

#[test]
fn unavailable_nested_user_namespace_fails_closed_before_target() {
    let role = owner_private_tempdir();
    let profile = strict_profile(role.path())
        .readonly_runtime(Path::new("/usr/bin/bwrap"), Path::new("/usr/bin/bwrap"))
        .expect("nested userns negative-control launcher");
    let environment = vec![(
        OsString::from("KELD_LINUX_STRICT_PROBE"),
        OsString::from("userns-unavailable"),
    )];
    let output = profile
        .command(
            &std::env::current_exe().expect("userns negative-control executable"),
            &[
                OsString::from("--exact"),
                OsString::from("linux_strict_probe_helper"),
                OsString::from("--nocapture"),
                OsString::from("--test-threads=1"),
            ],
            &environment,
        )
        .expect("userns negative-control command")
        .spawn()
        .expect("outer strict spawn")
        .into_child()
        .wait_with_output()
        .expect("userns negative-control output");
    assert!(
        output.status.success(),
        "outer strict probe failed: {output:?}"
    );
    assert!(
        String::from_utf8_lossy(&output.stdout).contains("KEL78_LINUX_USERNS_FAIL_CLOSED_PASS")
    );
    assert!(!role.path().join("nested-target-ran").exists());
}

#[test]
fn pinned_bun_starts_and_writes_only_inside_the_strict_role_root() {
    let role = owner_private_tempdir();
    let bun = find_bun();
    let version = Command::new(&bun)
        .arg("--version")
        .output()
        .expect("Bun version");
    assert!(version.status.success());
    assert_eq!(String::from_utf8_lossy(&version.stdout).trim(), "1.5.0");
    fs::write(
        role.path().join("main.ts"),
        "await Bun.write('/app/bun-strict-ok', 'bun-strict-ok\\n');\nconsole.log('KEL78_BUN_STRICT_PASS');\n",
    )
    .expect("strict Bun fixture");
    let output = strict_profile_for_program(role.path(), &bun)
        .command(
            &bun,
            &[OsString::from("run"), OsString::from("/app/main.ts")],
            &[
                (OsString::from("HOME"), OsString::from("/app")),
                (OsString::from("TMPDIR"), OsString::from("/tmp")),
            ],
        )
        .expect("strict Bun command")
        .spawn()
        .expect("strict Bun spawn")
        .into_child()
        .wait_with_output()
        .expect("strict Bun output");
    assert!(
        output.status.success(),
        "strict Bun failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("KEL78_BUN_STRICT_PASS"));
    assert_eq!(
        fs::read(role.path().join("bun-strict-ok")).expect("strict Bun role write"),
        b"bun-strict-ok\n"
    );
    eprintln!(
        "KELD_LINUX_T4_BUN version=1.5.0 artifact_sha256={} status=passed",
        file_sha256(&bun)
    );
}

#[test]
fn strict_profile_denies_host_fs_network_namespace_escape_and_fd_inheritance() {
    let role = owner_private_tempdir();
    let host_only = tempfile::tempdir().expect("host-only root");
    let host_marker = host_only.path().join("host-secret");
    fs::write(&host_marker, b"must not enter sandbox\n").expect("host marker");
    let blocked_library = host_only.path().join("blocked.so");
    fs::copy("/usr/lib/x86_64-linux-gnu/libz.so.1", &blocked_library)
        .expect("real blocked shared library");
    let abstract_name = format!("keld-kel78-{}", std::process::id());
    let abstract_address =
        SocketAddr::from_abstract_name(abstract_name.as_bytes()).expect("host abstract address");
    let abstract_listener = UnixListener::bind_addr(&abstract_address).expect("host abstract bind");
    let inherited = fs::File::open(&host_marker).expect("inheritable host descriptor");
    // SAFETY: the test owns this live descriptor and deliberately clears only
    // FD_CLOEXEC to prove Bubblewrap closes ambient descriptors before target exec.
    assert_ne!(unsafe { fcntl(inherited.as_raw_fd(), 2, 0) }, -1);
    let profile = strict_profile(role.path());
    let environment = vec![
        (
            OsString::from("KELD_LINUX_STRICT_PROBE"),
            OsString::from("primary"),
        ),
        (
            OsString::from("KELD_LINUX_HOST_MARKER"),
            host_marker.as_os_str().to_owned(),
        ),
        (
            OsString::from("KELD_LINUX_BLOCKED_DLOPEN"),
            blocked_library.into_os_string(),
        ),
        (
            OsString::from("KELD_LINUX_EXPECT_UID"),
            OsString::from(current_effective_uid()),
        ),
        (
            OsString::from("KELD_LINUX_HOST_ABSTRACT"),
            OsString::from(&abstract_name),
        ),
        namespace_environment("USER"),
        namespace_environment("MNT"),
        namespace_environment("PID"),
        namespace_environment("NET"),
    ];
    let admitted = profile
        .command(
            &std::env::current_exe().expect("test executable"),
            &[
                OsString::from("--exact"),
                OsString::from("linux_strict_probe_helper"),
                OsString::from("--nocapture"),
                OsString::from("--test-threads=1"),
            ],
            &environment,
        )
        .expect("strict command")
        .spawn()
        .expect("strict spawn");
    let landlock = admitted.landlock_status();
    let mut child = admitted.into_child();
    let status = wait_child(&mut child, Instant::now() + Duration::from_secs(20));
    let mut stdout = String::new();
    let mut stderr = String::new();
    child
        .stdout
        .take()
        .expect("strict stdout")
        .read_to_string(&mut stdout)
        .expect("read strict stdout");
    child
        .stderr
        .take()
        .expect("strict stderr")
        .read_to_string(&mut stderr)
        .expect("read strict stderr");
    assert!(status.success(), "strict target failed: {stderr}");
    assert!(stdout.contains("KEL78_LINUX_STRICT_PASS"), "{stdout}");
    let canary_result = match landlock {
        LinuxLandlockStatus::FullyEnforced | LinuxLandlockStatus::PartiallyEnforced => "denied",
        LinuxLandlockStatus::NotImplemented => "writable",
    };
    for scope in ["primary", "descendant"] {
        assert!(
            stdout.contains(&format!("KEL78_LANDLOCK_CANARY_{scope}={canary_result}")),
            "landlock={landlock:?} stdout={stdout}"
        );
    }
    assert_eq!(
        fs::read(role.path().join("role-private-ok")).expect("role output"),
        b"strict-write\n"
    );
    abstract_listener
        .set_nonblocking(true)
        .expect("nonblocking abstract listener");
    assert!(
        matches!(
            abstract_listener.accept(),
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock
        ),
        "strict target reached the host abstract socket"
    );
    drop(inherited);
    print_strict_evidence();
}

#[test]
fn host_only_death_reaps_the_strict_tree_and_relaunches() {
    let role = owner_private_tempdir();
    let host_only = tempfile::tempdir().expect("host-only root");
    fs::write(host_only.path().join("host-secret"), b"secret\n").expect("host marker");
    fs::copy(
        "/usr/lib/x86_64-linux-gnu/libz.so.1",
        host_only.path().join("blocked.so"),
    )
    .expect("host blocked library");
    let mut host = Command::new(std::env::current_exe().expect("host helper executable"))
        .args([
            "--exact",
            "linux_strict_host_helper",
            "--nocapture",
            "--test-threads=1",
        ])
        .env("KELD_LINUX_STRICT_HOST_ROLE", role.path())
        .env(
            "KELD_LINUX_HOST_MARKER",
            host_only.path().join("host-secret"),
        )
        .env(
            "KELD_LINUX_BLOCKED_DLOPEN",
            host_only.path().join("blocked.so"),
        )
        .env("KELD_LINUX_EXPECT_UID", current_effective_uid())
        .env("KELD_LINUX_HOST_NS_USER", host_namespace("user"))
        .env("KELD_LINUX_HOST_NS_MNT", host_namespace("mnt"))
        .env("KELD_LINUX_HOST_NS_PID", host_namespace("pid"))
        .env("KELD_LINUX_HOST_NS_NET", host_namespace("net"))
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .expect("launch strict host helper");
    let tree = wait_for_strict_tree(&mut host, Instant::now() + Duration::from_secs(20));
    assert!(tree.len() >= 4, "incomplete strict process tree: {tree:?}");

    host.kill().expect("SIGKILL only the host helper");
    let status = host.wait().expect("wait killed host helper");
    assert!(!status.success());
    for process in &tree {
        wait_process_identity_gone(process, Instant::now() + Duration::from_secs(10));
    }

    let output = run_strict_probe(&role, &host_only);
    assert!(output.status.success(), "relaunch failed: {output:?}");
    assert!(String::from_utf8_lossy(&output.stdout).contains("KEL78_LINUX_STRICT_PASS"));
    eprintln!(
        "KELD_LINUX_T4_HOST_DEATH reaped={} relaunch=passed",
        tree.iter()
            .map(|process| process.pid.to_string())
            .collect::<Vec<_>>()
            .join(",")
    );
}

/// The GH-527 role entry for the self-entry proof: it opens the role's
/// `WorkerLink` from the staged transport, makes one echo CALL, then its Quit.
/// `transport-module=` is the module `WorkerLink.open` spawns its Worker from
/// (`new Worker(new URL(import.meta.url))` in that module); the authenticated
/// HELLO, which only the Worker sends, shows the Worker ran from it.
const WORKER_LINK_ENTRY: &str = r#"import { ECHO_CHANNEL, WorkerLink, quitAndCloseLink } from "./kipc-transport.ts";
console.log(`KELD_LINUX_WORKER transport-module=${import.meta.resolve("./kipc-transport.ts")}`);
const link = await WorkerLink.open({
  link: process.env.KELD_APP_LINK!,
  receive: { eventChannels: [3], callReceivers: [] },
});
const reply = await link.call(ECHO_CHANNEL, new TextEncoder().encode("strict"), 5_000);
console.log(`KELD_LINUX_WORKER echo=${new TextDecoder().decode(reply)}`);
await quitAndCloseLink(link, 5_000);
console.log("KELD_LINUX_WORKER quit=ok");
process.exit(0);
"#;

/// The self-entry negative-control entry. Main imports a copy of the transport
/// from the writable role root and opens the link through the test seam, whose
/// `beforeWorkerSpawn` hook removes that copy after `WorkerLink.open`'s stamp
/// check has read it and before the Worker spawns (#653). Main's import and the
/// stamp check succeed, so only the Worker's self-entry, which reloads the
/// module's own file, can fail.
const WORKER_LINK_NC_ENTRY: &str = r#"import { copyFileSync, mkdirSync, rmSync } from "node:fs";
// A fresh directory: Bun's resolver does not see a file created at run time
// in a directory it already listed.
mkdirSync("/app/nc");
copyFileSync("/code/kipc-transport.ts", "/app/nc/kipc-transport.ts");
const { WORKER_LINK_TEST_WORDS, isCallError } = await import("/app/nc/kipc-transport.ts");
console.log(`KELD_LINUX_WORKER transport-module=${import.meta.resolve("/app/nc/kipc-transport.ts")}`);
const seam = globalThis[Symbol.for("keld.kipc.worker-link-test-seam/v1")];
const words = new Int32Array(new SharedArrayBuffer(4 * WORKER_LINK_TEST_WORDS.LENGTH));
try {
  await seam(
    { link: process.env.KELD_APP_LINK!, receive: { eventChannels: [3], callReceivers: [] } },
    {
      words,
      beforeWorkerSpawn: () => {
        rmSync("/app/nc/kipc-transport.ts");
        console.log("KELD_LINUX_WORKER removed=after-stamp");
      },
    },
  );
  console.log("KELD_LINUX_WORKER nc-open=opened");
} catch (err) {
  console.log(`KELD_LINUX_WORKER nc-open=${isCallError(err) ? err.code : "untyped"}`);
}
process.exit(0);
"#;

/// The stamp-read entry (#653): the same copy, removed before `WorkerLink.open`,
/// so the stamp check cannot read the module's file and refuses before any
/// Worker exists.
const WORKER_LINK_MISSING_ENTRY: &str = r#"import { copyFileSync, mkdirSync, rmSync } from "node:fs";
mkdirSync("/app/nc");
copyFileSync("/code/kipc-transport.ts", "/app/nc/kipc-transport.ts");
const { WorkerLink, isCallError } = await import("/app/nc/kipc-transport.ts");
console.log(`KELD_LINUX_WORKER transport-module=${import.meta.resolve("/app/nc/kipc-transport.ts")}`);
rmSync("/app/nc/kipc-transport.ts");
try {
  await WorkerLink.open({
    link: process.env.KELD_APP_LINK!,
    receive: { eventChannels: [3], callReceivers: [] },
  });
  console.log("KELD_LINUX_WORKER nc-open=opened");
} catch (err) {
  console.log(`KELD_LINUX_WORKER nc-open=${isCallError(err) ? err.code : "untyped"}`);
}
process.exit(0);
"#;

/// Starts the strict Bun role through the production role supervisor, which
/// mints the app link and binds its socket (as the host does), with `entry` as
/// `/code/main.ts` and the canonical transport as `/code/kipc-transport.ts`:
/// exactly the files production binds (arch 06).
fn start_worker_link_role(
    role: &OwnerPrivateTempDir,
    staged: &OwnerPrivateTempDir,
    entry: &str,
    test_hooks: bool,
) -> keld_runtime::primary::PrimaryRoleSupervisor {
    use keld_runtime::primary::{PrimaryRoleConfig, PrimaryRoleSupervisor};

    let bun = find_bun();
    fs::write(staged.path().join("main.ts"), entry).expect("stage the role entry");
    fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/@keld/kipc/src/transport.ts"),
        staged.path().join("kipc-transport.ts"),
    )
    .expect("stage the canonical transport");
    let profile = strict_profile_for_program(role.path(), &bun)
        .readonly_runtime(&staged.path().join("main.ts"), Path::new("/code/main.ts"))
        .expect("strict entry mount")
        .readonly_runtime(
            &staged.path().join("kipc-transport.ts"),
            Path::new("/code/kipc-transport.ts"),
        )
        .expect("strict transport mount");
    let mut config = PrimaryRoleConfig::new(&bun)
        .arg("run")
        .arg("/code/main.ts")
        .env("HOME", "/app")
        .env("TMPDIR", "/tmp");
    if test_hooks {
        config = config.env("KELD_KIPC_TEST_HOOKS", "1");
    }
    PrimaryRoleSupervisor::start_with_bound_generations(
        config
            .restart_policy(keld_runtime::RestartPolicy {
                max_crashes: 1,
                window_secs: 30,
            })
            .admission_timeout(Duration::from_secs(20))
            .linux_strict(profile),
    )
    .expect("start the strict role supervisor")
}

/// GH-528 T3, spec gh527 §4.10 and edge A4 (Linux strict self-entry mount
/// proof): the GH-527 transport Worker runs under the strict profile from
/// exactly the two files production binds, `/code/main.ts` and
/// `/code/kipc-transport.ts`, with no third mount. The Worker's entry
/// resolves to `/code/kipc-transport.ts` (and `WorkerLink.open` refuses any
/// other file), Bun admits the Worker thread, an echo CALL round-trips
/// against the real host writer, and the Quit closes the link on its REPLY.
/// *Negative control:* `worker_link_role_without_the_transport_mount_never_connects`.
#[test]
fn worker_link_self_entry_runs_from_the_two_staged_files() {
    use keld_ipc::link::{read_frame, write_frame};
    use keld_ipc::{AppLinkDeadlines as _, FrameKind};

    let role = owner_private_tempdir();
    let staged = owner_private_tempdir();
    let supervisor = start_worker_link_role(&role, &staged, WORKER_LINK_ENTRY, false);
    let Some(bound) = supervisor.recv_bound_generation(Duration::from_secs(30)) else {
        supervisor.shutdown();
        let output = supervisor.output();
        panic!(
            "the strict role did not authenticate\nstdout:\n{}\nstderr:\n{}",
            output.stdout, output.stderr
        );
    };
    let mut stream = bound.into_stream();
    stream
        .set_app_link_deadlines(Some(keld_ipc::APP_LINK_IO_DEADLINE))
        .expect("host app-link deadlines");
    let (echo, payload) = read_frame(&mut stream).expect("the role's echo CALL");
    assert_eq!(
        (echo.kind, echo.channel, payload.as_slice()),
        (
            FrameKind::Call,
            keld_ipc::ECHO_CHANNEL,
            b"strict".as_slice()
        )
    );
    write_frame(
        &mut stream,
        FrameKind::Reply,
        0,
        echo.channel,
        echo.corr,
        b"strict-ok",
    )
    .expect("echo REPLY");
    let (quit, quit_payload) = read_frame(&mut stream).expect("the role's Quit");
    assert_eq!(
        (quit.kind, quit.channel, quit_payload.as_slice()),
        (
            FrameKind::Call,
            keld_ipc::LIFECYCLE_CHANNEL,
            [0_u8].as_slice()
        )
    );
    supervisor.accept_shutdown();
    write_frame(
        &mut stream,
        FrameKind::Reply,
        0,
        quit.channel,
        quit.corr,
        &[0],
    )
    .expect("Quit REPLY");
    assert!(
        read_frame(&mut stream).is_err(),
        "the role closes the link on its Quit REPLY"
    );
    let outcome = supervisor.wait_for_outcome();
    let output = supervisor.output();
    assert!(
        matches!(outcome, keld_runtime::SupervisorOutcome::Stopped),
        "strict WorkerLink role: {outcome:?}\nstderr:\n{}",
        output.stderr
    );
    assert!(
        output
            .stdout
            .contains("KELD_LINUX_WORKER transport-module=file:///code/kipc-transport.ts"),
        "{}",
        output.stdout
    );
    assert!(
        output.stdout.contains("KELD_LINUX_WORKER echo=strict-ok"),
        "{}",
        output.stdout
    );
    assert!(
        output.stdout.contains("KELD_LINUX_WORKER quit=ok"),
        "{}",
        output.stdout
    );
    eprintln!(
        "KELD_LINUX_T3_WORKER_SELF_ENTRY mounts=/code/main.ts,/code/kipc-transport.ts status=passed"
    );
}

/// Negative control for the self-entry proof, failing at the Worker's
/// self-entry rather than at main's import or the stamp check: with the same
/// two mounts, main imports a copy of the transport from the role root, the
/// stamp check reads that copy and passes, and the test seam's
/// `beforeWorkerSpawn` hook removes the copy before the Worker spawns (#653).
/// The Worker cannot reload its entry, `open` rejects with `KELD-IPC-025` (the
/// transport Worker died before HELLO), and the role never authenticates. So
/// the passing case's Worker did load `/code/kipc-transport.ts` itself.
/// *Negative control:* `worker_link_role_missing_its_transport_file_at_open_is_refused_before_the_worker`,
/// whose removal before the stamp check gets 005, not 025.
#[test]
fn worker_link_role_without_the_transport_mount_never_connects() {
    let role = owner_private_tempdir();
    let staged = owner_private_tempdir();
    let supervisor = start_worker_link_role(&role, &staged, WORKER_LINK_NC_ENTRY, true);
    let outcome = supervisor.wait_for_outcome();
    let output = supervisor.output();
    assert!(
        supervisor.try_recv_bound_generation().is_none(),
        "a Worker without its entry file must never authenticate: {outcome:?}"
    );
    assert!(
        output
            .stdout
            .contains("KELD_LINUX_WORKER transport-module=file:///app/nc/kipc-transport.ts"),
        "main imported the role-root copy: {}",
        output.stdout
    );
    assert!(
        output.stdout.contains(
            "KELD_LINUX_WORKER removed=after-stamp\nKELD_LINUX_WORKER nc-open=KELD-IPC-025"
        ),
        "the stamp check passed and only the Worker's self-entry failed: {}\n{}",
        output.stdout,
        output.stderr
    );
}

/// #653: the stamp check is a read of its own: the same copy removed before
/// `WorkerLink.open` is refused with `KELD-IPC-005` by the stamp check, before
/// any Worker exists, and the role never authenticates. *Negative control:*
/// `worker_link_role_without_the_transport_mount_never_connects`, whose
/// removal after the stamp check gets 025, not 005.
#[test]
fn worker_link_role_missing_its_transport_file_at_open_is_refused_before_the_worker() {
    let role = owner_private_tempdir();
    let staged = owner_private_tempdir();
    let supervisor = start_worker_link_role(&role, &staged, WORKER_LINK_MISSING_ENTRY, false);
    let outcome = supervisor.wait_for_outcome();
    let output = supervisor.output();
    assert!(
        supervisor.try_recv_bound_generation().is_none(),
        "a refused open must never authenticate: {outcome:?}"
    );
    assert!(
        output
            .stdout
            .contains("KELD_LINUX_WORKER nc-open=KELD-IPC-005"),
        "the stamp check refused the missing file: {}\n{}",
        output.stdout,
        output.stderr
    );
}

fn negative_role_fixture() -> (tempfile::TempDir, PathBuf) {
    let root = tempfile::tempdir().expect("negative root");
    fs::set_permissions(root.path(), fs::Permissions::from_mode(0o700))
        .expect("private negative fixture parent");
    let role = root.path().join("role");
    fs::create_dir(&role).expect("negative role");
    fs::set_permissions(&role, fs::Permissions::from_mode(0o700)).expect("negative role mode");
    (root, role)
}

struct OwnerPrivateTempDir {
    role: tempfile::TempDir,
    _parent: tempfile::TempDir,
}

impl OwnerPrivateTempDir {
    fn path(&self) -> &Path {
        self.role.path()
    }
}

fn owner_private_tempdir() -> OwnerPrivateTempDir {
    let parent = tempfile::tempdir().expect("private stage ancestor");
    fs::set_permissions(parent.path(), fs::Permissions::from_mode(0o700))
        .expect("private ancestor mode");
    let role = tempfile::tempdir_in(parent.path()).expect("role-private root");
    fs::set_permissions(role.path(), fs::Permissions::from_mode(0o700))
        .expect("owner-private role mode");
    OwnerPrivateTempDir {
        role,
        _parent: parent,
    }
}

fn strict_profile(role_root: &Path) -> LinuxStrictProfile {
    strict_profile_for_program(
        role_root,
        &std::env::current_exe().expect("test executable"),
    )
}

fn strict_profile_for_program(role_root: &Path, program: &Path) -> LinuxStrictProfile {
    let mut profile =
        LinuxStrictProfile::new(Path::new("/usr/bin/bwrap"), strict_launcher(), role_root)
            .expect("strict profile base");
    let mut mounts = runtime_dependencies(program);
    mounts.extend(runtime_dependencies(strict_launcher()));
    mounts.sort();
    mounts.dedup();
    for (source, destination) in mounts {
        profile = profile
            .readonly_runtime(&source, &destination)
            .expect("strict runtime file");
    }
    profile
}

fn find_bun() -> std::path::PathBuf {
    std::env::split_paths(&std::env::var_os("PATH").expect("PATH"))
        .map(|directory| directory.join("bun"))
        .find(|candidate| candidate.is_file())
        .expect("pinned Bun 1.5.0 on PATH")
}

fn runtime_dependencies(program: &Path) -> Vec<(std::path::PathBuf, std::path::PathBuf)> {
    let output = Command::new("ldd")
        .arg(program)
        .output()
        .expect("inspect runtime dependencies");
    assert!(output.status.success(), "ldd failed: {output:?}");
    String::from_utf8(output.stdout)
        .expect("ldd UTF-8")
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            let path = line
                .split_once("=>")
                .map_or(line, |(_, target)| target.trim())
                .split_whitespace()
                .next()?;
            path.starts_with('/').then(|| {
                let destination = std::path::PathBuf::from(path);
                let source = destination.canonicalize().expect("runtime dependency path");
                (source, destination)
            })
        })
        .collect()
}

fn strict_launcher() -> &'static Path {
    static FIXTURE: OnceLock<(OwnerPrivateTempDir, PathBuf)> = OnceLock::new();
    let (_, launcher) = FIXTURE.get_or_init(|| {
        let root = owner_private_tempdir();
        let launcher = root.path().join("keld-linux-strict-launcher");
        fs::copy(
            Path::new(env!("CARGO_BIN_EXE_keld-linux-strict-launcher")),
            &launcher,
        )
        .expect("stage strict launcher fixture");
        fs::set_permissions(&launcher, fs::Permissions::from_mode(0o500))
            .expect("owner-executable strict launcher fixture");
        (root, launcher)
    });
    launcher
}

fn assert_mutable_launcher_ancestor_rejected(role: &Path) {
    // This negative control needs a publicly reachable ancestor. Inherited TMPDIR
    // may be behind the managed runner's owner-private barrier. A barrier does not
    // make later writable descendants safe. TempDir owns this native fixture.
    let shared = Path::new("/tmp");
    let metadata = fs::symlink_metadata(shared).expect("native shared temp metadata");
    assert!(
        metadata.is_dir(),
        "native shared temp must be a real directory"
    );
    assert_eq!(metadata.permissions().mode() & 0o1777, 0o1777);
    let mutable_ancestor = tempfile::tempdir_in(shared).expect("mutable launcher ancestor");
    fs::set_permissions(mutable_ancestor.path(), fs::Permissions::from_mode(0o770))
        .expect("mutable ancestor mode");
    let nested_launcher = mutable_ancestor.path().join("launcher");
    fs::copy(strict_launcher(), &nested_launcher).expect("copy nested launcher");
    fs::set_permissions(&nested_launcher, fs::Permissions::from_mode(0o500))
        .expect("nested launcher mode");
    let error = LinuxStrictProfile::new(Path::new("/usr/bin/bwrap"), &nested_launcher, role)
        .expect_err("mutable launcher ancestor must fail");
    assert!(error.to_string().contains("launcher ancestor"), "{error}");
}

fn namespace_environment(kind: &str) -> (OsString, OsString) {
    let name = kind.to_ascii_lowercase();
    let observed = fs::read_link(format!("/proc/self/ns/{name}"))
        .expect("host namespace")
        .into_os_string();
    (
        OsString::from(format!("KELD_LINUX_HOST_NS_{kind}")),
        observed,
    )
}

fn assert_strict_process_facts() {
    let status = fs::read_to_string("/proc/self/status").expect("strict process status");
    for field in ["CapInh", "CapPrm", "CapEff", "CapBnd", "CapAmb"] {
        assert!(
            status.contains(&format!("{field}:\t0000000000000000")),
            "{status}"
        );
    }
    assert!(status.contains("NoNewPrivs:\t1"), "{status}");
    assert!(status.contains("Seccomp:\t2"), "{status}");
    let uid = std::env::var("KELD_LINUX_EXPECT_UID").expect("expected UID");
    assert!(
        status.contains(&format!("Uid:\t{uid}\t{uid}\t{uid}\t{uid}")),
        "{status}"
    );
    for (kind, name) in [
        ("USER", "user"),
        ("MNT", "mnt"),
        ("PID", "pid"),
        ("NET", "net"),
    ] {
        let current = fs::read_link(format!("/proc/self/ns/{name}")).expect("strict namespace");
        let host = std::env::var_os(format!("KELD_LINUX_HOST_NS_{kind}"))
            .expect("host namespace identity");
        assert_ne!(
            current.as_os_str(),
            host,
            "{kind} namespace was not isolated"
        );
    }
    let uid_map = fs::read_to_string("/proc/self/uid_map").expect("strict uid map");
    let fields = uid_map.split_whitespace().collect::<Vec<_>>();
    assert_eq!(fields.len(), 3, "{uid_map}");
    assert_eq!(fields[0], uid, "{uid_map}");
    assert_eq!(fields[2], "1", "{uid_map}");
}

fn assert_namespace_escape_denied() {
    // SAFETY: these hostile calls use no pointers or live descriptors. Their
    // only acceptable result is the seccomp-owned EPERM checked immediately.
    assert_eq!(unsafe { unshare(CLONE_NEWUSER) }, -1);
    assert_eq!(std::io::Error::last_os_error().raw_os_error(), Some(1));
    assert_eq!(
        // SAFETY: null clone_args with size zero and invalid setns fd are inert
        // negative controls; seccomp must reject both before argument validation.
        unsafe { syscall(SYS_CLONE3, std::ptr::null::<u8>(), 0_usize) },
        -1
    );
    assert_eq!(std::io::Error::last_os_error().raw_os_error(), Some(38));
    // SAFETY: `-1` is intentionally invalid and no pointer is supplied.
    assert_eq!(unsafe { syscall(SYS_SETNS, -1_i32, CLONE_NEWUSER) }, -1);
    assert_eq!(std::io::Error::last_os_error().raw_os_error(), Some(1));
}

fn assert_scm_rights_denied() {
    assert_eq!(
        // SAFETY: invalid fd and null msghdr are inert; an EPERM result proves the
        // seccomp layer rejected ancillary-message receive before argument use.
        unsafe { syscall(SYS_RECVMSG, -1_i32, std::ptr::null::<u8>(), 0_i32) },
        -1
    );
    assert_eq!(std::io::Error::last_os_error().raw_os_error(), Some(1));
}

fn assert_host_paths_absent() {
    for path in ["/etc/passwd", "/home", "/sys", "/dev/video0"] {
        assert_eq!(
            fs::metadata(path)
                .expect_err("host path/device must be absent")
                .kind(),
            std::io::ErrorKind::NotFound,
            "{path}"
        );
    }
    let marker = std::env::var_os("KELD_LINUX_HOST_MARKER")
        .unwrap_or_else(|| OsString::from("/tmp/host-marker-not-mounted"));
    assert_eq!(
        fs::read(Path::new(&marker))
            .expect_err("host marker must be absent")
            .kind(),
        std::io::ErrorKind::NotFound
    );
    if let Some(blocked) = std::env::var_os("KELD_LINUX_BLOCKED_DLOPEN") {
        let blocked = CString::new(blocked.as_bytes()).expect("blocked dlopen path");
        // SAFETY: the path is a live NUL-terminated buffer. A non-null result
        // is closed immediately before failing the hostile oracle.
        let handle = unsafe { dlopen(blocked.as_ptr(), 2) };
        if !handle.is_null() {
            // SAFETY: `handle` is the live object returned by dlopen above.
            let _ = unsafe { dlclose(handle) };
            panic!("host shared library loaded inside strict profile");
        }
    }
}

fn observe_landlock_canary(scope: &str) {
    match fs::write("/landlock-probe/escape", b"landlock observation\n") {
        Ok(()) => println!("KEL78_LANDLOCK_CANARY_{scope}=writable"),
        Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => {
            println!("KEL78_LANDLOCK_CANARY_{scope}=denied");
        }
        Err(error) => panic!("unexpected Landlock canary result: {error}"),
    }
}

fn assert_runtime_fds_are_closed() {
    let mut unexpected = Vec::new();
    for entry in fs::read_dir("/proc/self/fd").expect("strict fd census") {
        let entry = entry.expect("strict fd entry");
        let fd = entry
            .file_name()
            .to_string_lossy()
            .parse::<u32>()
            .expect("numeric fd");
        if fd <= 2 {
            continue;
        }
        let target = fs::read_link(entry.path()).expect("strict fd target");
        if !target.to_string_lossy().ends_with("/fd") {
            unexpected.push((fd, target));
        }
    }
    assert!(
        unexpected.is_empty(),
        "unexpected inherited FDs: {unexpected:?}"
    );
}

fn wait_child(child: &mut std::process::Child, deadline: Instant) -> std::process::ExitStatus {
    loop {
        if let Some(status) = child.try_wait().expect("observe strict child") {
            return status;
        }
        assert!(Instant::now() < deadline, "strict child timed out");
        std::thread::park_timeout(Duration::from_millis(10));
    }
}

fn current_effective_uid() -> String {
    let status = fs::read_to_string("/proc/self/status").expect("host status");
    status
        .lines()
        .find_map(|line| line.strip_prefix("Uid:\t"))
        .and_then(|values| values.split_whitespace().nth(1))
        .expect("host effective UID")
        .to_owned()
}

fn print_strict_evidence() {
    let artifact = std::env::current_exe().expect("evidence artifact");
    let artifact_sha = file_sha256(&artifact);
    let launcher_sha = file_sha256(strict_launcher());
    let bwrap_sha = file_sha256(Path::new("/usr/bin/bwrap"));
    let bwrap = Command::new("/usr/bin/bwrap")
        .arg("--version")
        .output()
        .expect("Bubblewrap version");
    assert!(bwrap.status.success());
    let bwrap_version = String::from_utf8(bwrap.stdout)
        .expect("Bubblewrap version UTF-8")
        .trim()
        .replace(' ', "_");
    let kernel = fs::read_to_string("/proc/sys/kernel/osrelease")
        .expect("kernel release")
        .trim()
        .to_owned();
    let profile_material = format!(
        "keld-linux-strict/v1|bwrap={bwrap_sha}|launcher={launcher_sha}|seccompiler=0.5.0|landlock=0.4.7|max-abi=9|net-abi=4|namespaces=user,mount,pid,net|seccomp=two-filter|mount=empty-root|fd=stdio+3+4-preexec"
    );
    let profile_sha = Sha256::digest(profile_material.as_bytes())
        .iter()
        .fold(String::new(), |hex, byte| format!("{hex}{byte:02x}"));
    eprintln!(
        "KELD_LINUX_T4_STRICT kernel={kernel} bwrap={bwrap_version} bwrap_sha256={bwrap_sha} launcher_sha256={launcher_sha} artifact_sha256={artifact_sha} profile_sha256={profile_sha} landlock_net_abi=4 layers=mount,landlock,seccomp cleanup=pid-namespace"
    );
}

fn file_sha256(path: &Path) -> String {
    let bytes = fs::read(path).expect("evidence artifact read");
    Sha256::digest(bytes)
        .iter()
        .fold(String::new(), |hex, byte| format!("{hex}{byte:02x}"))
}

fn host_namespace(name: &str) -> OsString {
    fs::read_link(format!("/proc/self/ns/{name}"))
        .expect("host namespace")
        .into_os_string()
}

fn forwarded_strict_environment(mode: &str) -> Vec<(OsString, OsString)> {
    let mut environment = vec![(
        OsString::from("KELD_LINUX_STRICT_PROBE"),
        OsString::from(mode),
    )];
    for key in [
        "KELD_LINUX_HOST_MARKER",
        "KELD_LINUX_BLOCKED_DLOPEN",
        "KELD_LINUX_EXPECT_UID",
        "KELD_LINUX_HOST_NS_USER",
        "KELD_LINUX_HOST_NS_MNT",
        "KELD_LINUX_HOST_NS_PID",
        "KELD_LINUX_HOST_NS_NET",
    ] {
        environment.push((
            OsString::from(key),
            std::env::var_os(key).expect("forwarded strict environment"),
        ));
    }
    environment
}

fn run_strict_probe(
    role: &OwnerPrivateTempDir,
    host_only: &tempfile::TempDir,
) -> std::process::Output {
    let abstract_name = format!("keld-relaunch-{}", std::process::id());
    let abstract_address = SocketAddr::from_abstract_name(abstract_name.as_bytes())
        .expect("relaunch abstract address");
    let _abstract_listener =
        UnixListener::bind_addr(&abstract_address).expect("relaunch abstract listener");
    let profile = strict_profile(role.path());
    let environment = vec![
        (
            OsString::from("KELD_LINUX_STRICT_PROBE"),
            OsString::from("primary"),
        ),
        (
            OsString::from("KELD_LINUX_HOST_MARKER"),
            host_only.path().join("host-secret").into_os_string(),
        ),
        (
            OsString::from("KELD_LINUX_BLOCKED_DLOPEN"),
            host_only.path().join("blocked.so").into_os_string(),
        ),
        (
            OsString::from("KELD_LINUX_EXPECT_UID"),
            OsString::from(current_effective_uid()),
        ),
        (
            OsString::from("KELD_LINUX_HOST_ABSTRACT"),
            OsString::from(abstract_name),
        ),
        namespace_environment("USER"),
        namespace_environment("MNT"),
        namespace_environment("PID"),
        namespace_environment("NET"),
    ];
    profile
        .command(
            &std::env::current_exe().expect("relaunch test executable"),
            &[
                OsString::from("--exact"),
                OsString::from("linux_strict_probe_helper"),
                OsString::from("--nocapture"),
                OsString::from("--test-threads=1"),
            ],
            &environment,
        )
        .expect("relaunch strict command")
        .spawn()
        .expect("relaunch strict spawn")
        .into_child()
        .wait_with_output()
        .expect("relaunch strict output")
}

#[derive(Debug, Clone, Copy)]
struct ProcessIdentity {
    pid: u32,
    start_time: u64,
}

fn wait_for_strict_tree(host: &mut std::process::Child, deadline: Instant) -> Vec<ProcessIdentity> {
    let host_pid = host.id();
    loop {
        let tree = descendant_identities(host_pid);
        if tree.len() >= 4 {
            return tree;
        }
        if let Some(status) = host.try_wait().expect("observe strict host helper") {
            let mut stderr = String::new();
            host.stderr
                .take()
                .expect("failed host stderr")
                .read_to_string(&mut stderr)
                .expect("read failed host stderr");
            panic!("host helper exited before strict tree: {status}: {stderr}");
        }
        assert!(
            Instant::now() < deadline,
            "strict tree incomplete: {tree:?}"
        );
        std::thread::park_timeout(Duration::from_millis(10));
    }
}

fn descendant_identities(root: u32) -> Vec<ProcessIdentity> {
    let mut parents = BTreeSet::from([root]);
    let mut found = BTreeMap::new();
    loop {
        let before = found.len();
        for entry in fs::read_dir("/proc").expect("process census") {
            let Ok(entry) = entry else { continue };
            let Ok(pid) = entry.file_name().to_string_lossy().parse::<u32>() else {
                continue;
            };
            let Some((parent, start_time)) = process_stat(pid) else {
                continue;
            };
            if parents.contains(&parent) && pid != root {
                parents.insert(pid);
                found.insert(pid, ProcessIdentity { pid, start_time });
            }
        }
        if found.len() == before {
            return found.into_values().collect();
        }
    }
}

fn process_stat(pid: u32) -> Option<(u32, u64)> {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let (_, fields) = stat.rsplit_once(") ")?;
    let fields = fields.split_whitespace().collect::<Vec<_>>();
    let parent = fields.get(1)?.parse().ok()?;
    let start_time = fields.get(19)?.parse().ok()?;
    Some((parent, start_time))
}

fn wait_process_identity_gone(process: &ProcessIdentity, deadline: Instant) {
    loop {
        if process_stat(process.pid).is_none_or(|(_, start)| start != process.start_time) {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "strict process survived host death: {process:?}"
        );
        std::thread::park_timeout(Duration::from_millis(10));
    }
}

#[test]
fn strict_role_mount_keeps_identity_after_profile_and_command_path_replacement() {
    let root = tempfile::tempdir().expect("private parent");
    fs::set_permissions(root.path(), fs::Permissions::from_mode(0o700))
        .expect("private identity fixture parent");
    let role = root.path().join("role");
    fs::create_dir(&role).expect("role");
    fs::set_permissions(&role, fs::Permissions::from_mode(0o700)).expect("role mode");
    let profile = strict_profile(&role);
    let moved = root.path().join("moved");
    fs::rename(&role, &moved).expect("move admitted directory");
    fs::create_dir(&role).expect("replacement");
    let command = profile
        .command(
            &std::env::current_exe().expect("probe program"),
            &[
                OsString::from("--exact"),
                OsString::from("linux_strict_probe_helper"),
                OsString::from("--nocapture"),
            ],
            &[(
                OsString::from("KELD_LINUX_STRICT_PROBE"),
                OsString::from("nested-marker"),
            )],
        )
        .expect("prepare command");
    drop(profile);
    fs::rename(&moved, root.path().join("retained")).expect("move after command creation");
    let mut child = command
        .spawn()
        .expect("descriptor-backed mount")
        .into_child();
    assert!(child.wait().expect("probe exit").success());
    assert!(root.path().join("retained/nested-target-ran").exists());
    assert!(!role.join("nested-target-ran").exists());
}
