use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

pub(crate) struct NativeAbsenceWatcher {
    executable: PathBuf,
}

pub(crate) struct PolicyReadFault {
    pub(crate) library: PathBuf,
    pub(crate) marker: PathBuf,
}

impl PolicyReadFault {
    pub(crate) fn compile(root: &Path) -> Self {
        const SOURCE: &str = r#"
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <stdlib.h>
#include <string.h>
#include <sys/syscall.h>
#include <unistd.h>

#define DYLD_INTERPOSE(replacement, replacee) \
  __attribute__((used)) static struct { const void *replacement_ptr; const void *replacee_ptr; } \
  interpose_##replacee __attribute__((section("__DATA,__interpose"))) = { \
    (const void *)(unsigned long)&replacement, (const void *)(unsigned long)&replacee \
  };

static ssize_t fault_read(int fd, void *buffer, size_t count) {
  char path[PATH_MAX];
  const char *suffix = "/keld.permissions.jsonc";
  if (fcntl(fd, F_GETPATH, path) == 0) {
    size_t path_len = strlen(path);
    size_t suffix_len = strlen(suffix);
    if (path_len >= suffix_len && strcmp(path + path_len - suffix_len, suffix) == 0) {
      const char *marker = getenv("KELD_T2_READ_FAULT_MARKER");
      if (marker != NULL) {
        int marker_fd = open(marker, O_WRONLY | O_CREAT | O_TRUNC, 0600);
        if (marker_fd >= 0) {
          (void)write(marker_fd, "faulted\n", 8);
          (void)close(marker_fd);
        }
      }
      errno = EIO;
      return -1;
    }
  }
  return (ssize_t)syscall(SYS_read, fd, buffer, count);
}

DYLD_INTERPOSE(fault_read, read)
"#;
        let source = root.join("kel102-policy-read-fault.c");
        let library = root.join("kel102-policy-read-fault.dylib");
        let marker = root.join("kel102-policy-read-fault.marker");
        fs::write(&source, SOURCE).expect("write policy read-fault interposer");
        let output = Command::new("/usr/bin/clang")
            .args(["-dynamiclib", "-O2", "-o"])
            .arg(&library)
            .arg(&source)
            .output()
            .expect("compile policy read-fault interposer");
        assert!(output.status.success(), "compile interposer: {output:?}");
        Self { library, marker }
    }
}

impl NativeAbsenceWatcher {
    const SOURCE: &str = r#"
import CoreGraphics
import Darwin
import Foundation

let target = Int32(CommandLine.arguments[1])!
let prefix = "kb-" + String(target, radix: 16) + "-"
let roots = [FileManager.default.temporaryDirectory.path, "/tmp", "/var/tmp"]
var windows = Set<UInt32>()
var children = Set<Int>()
var sessions = Set<String>()

func unavailable(_ reason: String) -> Never {
  FileHandle.standardError.write(Data("UNVERIFIED native absence: \(reason)\n".utf8))
  exit(1)
}

func sample() {
  guard let rows = CGWindowListCopyWindowInfo([.excludeDesktopElements], kCGNullWindowID) as? [[String: Any]] else {
    unavailable("window census unavailable")
  }
  for row in rows {
    guard let owner = (row[kCGWindowOwnerPID as String] as? NSNumber)?.int32Value,
          let number = row[kCGWindowNumber as String] as? NSNumber else {
      unavailable("window census row lacks owner or window identity")
    }
    if owner == target {
      windows.insert(number.uint32Value)
    }
  }
  for root in roots {
    // ENOENT from the actual pathname lookup is a legitimately absent root.
    // An existing but unreadable/dangling root, or a failed enumeration,
    // is unavailable observation, never a successful empty sample.
    var metadata = stat()
    if lstat(root, &metadata) != 0 {
      let failure = errno
      if failure == ENOENT { continue }
      unavailable("session root lookup \(root): errno \(failure)")
    }
    let names: [String]
    do {
      names = try FileManager.default.contentsOfDirectory(atPath: root)
    } catch {
      unavailable("session root enumeration \(root): \(error)")
    }
    for name in names where name.hasPrefix(prefix) {
      sessions.insert(root + "/" + name)
    }
  }
  let task = Process()
  task.executableURL = URL(fileURLWithPath: "/bin/ps")
  task.arguments = ["-axo", "ppid=,pid="]
  let pipe = Pipe()
  task.standardOutput = pipe
  task.standardError = pipe
  do { try task.run() } catch { unavailable("process census launch: \(error)") }
  // Drain before waiting so a large process census cannot fill the pipe.
  let bytes = pipe.fileHandleForReading.readDataToEndOfFile()
  task.waitUntilExit()
  guard task.terminationReason == .exit && task.terminationStatus == 0 else {
    unavailable("process census exit status \(task.terminationStatus)")
  }
  guard let text = String(data: bytes, encoding: .utf8) else {
    unavailable("process census encoding")
  }
  var observedSelf = false
  for line in text.split(separator: "\n") {
    let fields = line.split(whereSeparator: { $0 == " " || $0 == "\t" })
    guard fields.count == 2, let parent = Int(fields[0]), let child = Int(fields[1]),
          parent >= 0 && child > 0 else {
      unavailable("malformed process census row")
    }
    if child == Int(getpid()) { observedSelf = true }
    if parent == Int(target) {
      children.insert(child)
    }
  }
  guard observedSelf else { unavailable("process census omitted live observer") }
}

sample()
print("READY")
fflush(stdout)
guard kill(target, SIGCONT) == 0 else {
  unavailable("resume stopped target: errno \(errno)")
}
while true {
  if kill(target, 0) != 0 {
    let failure = errno
    guard failure == ESRCH else { unavailable("target census: errno \(failure)") }
    break
  }
  sample()
}
sample()
for value in windows.sorted() { print("WINDOW \(value)") }
for value in children.sorted() { print("CHILD \(value)") }
for value in sessions.sorted() { print("SESSION \(value)") }
print("DONE")
"#;
    pub(crate) fn compile(root: &Path) -> Self {
        Self::compile_source(root, Self::SOURCE)
    }

    fn compile_source(root: &Path, source_bytes: &str) -> Self {
        let source = root.join("kel96-native-absence.swift");
        let executable = root.join("kel96-native-absence");
        fs::write(&source, source_bytes).expect("write native absence watcher");
        let output = Command::new("/usr/bin/xcrun")
            .args([
                "swiftc",
                "-O",
                source.to_str().expect("watcher source UTF-8"),
                "-o",
            ])
            .arg(&executable)
            .output()
            .expect("compile native absence watcher");
        assert!(output.status.success(), "compile watcher: {output:?}");
        Self { executable }
    }

    pub(crate) fn spawn(&self, pid: u32) -> Child {
        Command::new(&self.executable)
            .arg(pid.to_string())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("start native absence watcher")
    }
}

#[test]
fn native_absence_census_distinguishes_empty_absent_and_unavailable() {
    use crate::support::control::{ReapOnDrop, wait_child_output_observing};
    use crate::support::process::await_process_state;
    use std::os::unix::fs::PermissionsExt;
    use std::time::Duration;

    let owned = tempfile::tempdir().expect("owned observer fault controls");
    let empty = owned.path().join("empty");
    let inaccessible = owned.path().join("unreadable");
    let absent = owned.path().join("absent");
    fs::create_dir(&empty).expect("empty census root");
    fs::create_dir(&inaccessible).expect("fault census root");
    for (case, root, ps, expected_error) in [
        ("empty", &empty, "/bin/ps", None),
        ("absent", &absent, "/bin/ps", None),
        (
            "unreadable",
            &inaccessible,
            "/bin/ps",
            Some("session root enumeration"),
        ),
        (
            "ps-failed",
            &empty,
            "/usr/bin/false",
            Some("process census exit status"),
        ),
    ] {
        let build = owned.path().join(format!("build-{case}"));
        fs::create_dir(&build).expect("independent watcher build root");
        let roots =
            "let roots = [FileManager.default.temporaryDirectory.path, \"/tmp\", \"/var/tmp\"]";
        assert_eq!(NativeAbsenceWatcher::SOURCE.matches(roots).count(), 1);
        assert_eq!(
            NativeAbsenceWatcher::SOURCE.matches("\"/bin/ps\"").count(),
            1
        );
        let literal = serde_json::to_string(root).expect("fixture root literal");
        let source = NativeAbsenceWatcher::SOURCE
            .replace(roots, &format!("let roots = [{literal}]"))
            .replace("\"/bin/ps\"", &format!("\"{ps}\""));
        let watcher = NativeAbsenceWatcher::compile_source(&build, &source);
        let mut child = ReapOnDrop(
            Command::new("/bin/sh")
                .args(["-c", "kill -STOP $$; exit 0"])
                .spawn()
                .expect("start inert suspended fixture"),
        );
        await_process_state(child.0.id(), 'T');
        if case == "unreadable" {
            fs::set_permissions(root, fs::Permissions::from_mode(0o000))
                .expect("inject directory permission fault");
            assert_eq!(
                fs::read_dir(root)
                    .expect_err("directory must be inaccessible")
                    .kind(),
                std::io::ErrorKind::PermissionDenied
            );
        }
        let output = wait_child_output_observing(
            watcher.spawn(child.0.id()),
            Duration::from_secs(10),
            || {
                let _ = child.0.try_wait().expect("reap inert target if exited");
            },
        );
        if case == "unreadable" {
            fs::set_permissions(root, fs::Permissions::from_mode(0o700))
                .expect("restore owned fixture permissions");
        }
        if let Some(error) = expected_error {
            assert!(
                !output.status.success(),
                "{case}: observation failure passed"
            );
            assert!(
                String::from_utf8_lossy(&output.stderr).contains(error),
                "{case}: {output:?}"
            );
            assert!(
                !String::from_utf8_lossy(&output.stdout).contains("DONE"),
                "{case}: {output:?}"
            );
        } else {
            assert!(output.status.success(), "{case}: {output:?}");
            assert_eq!(output.stdout, b"READY\nDONE\n", "{case}: {output:?}");
            assert!(output.stderr.is_empty(), "{case}: {output:?}");
        }
    }
}
