use crate::support::DARK_BG;
use crate::support::EVENT_DEADLINE;
use crate::support::MARKER;
use crate::support::TITLE;
use crate::support::control::accept_before;
use crate::support::control::parse_pid;
use crate::support::control::wait_child_output_observing;
use crate::support::native_window::NativeWindowObserver;
use crate::support::native_window::compile_native_window_census;
use crate::support::original_child_custody::disposition_of_original_child;
use crate::support::process::parent_process;
use crate::support::process::process_group;
use crate::support::renderer::Beacon;
use crate::support::unix_descriptors::unix_sockets_not_inherited_from_harness;
use std::fs;
use std::io::BufRead;
use std::io::BufReader;
use std::os::unix::net::UnixListener;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::path::PathBuf;
use std::process::Child;
use std::process::ChildStdin;
use std::process::Command;
use std::process::Output;
use std::process::Stdio;
use std::sync::OnceLock;
use std::time::Instant;

pub(crate) fn dev_stage_count(project: &Path) -> usize {
    fs::read_dir(project.join(".keld/dev"))
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter(|entry| entry.path().is_dir())
        .count()
}

fn bundle_t1b_entry(repo: &Path, project: &Path, harness: &str) -> String {
    let source = project.join("src/t1b-entry.ts");
    let bundled = project.join("src/t1b-entry.bundle.js");
    let api_link = serde_json::to_string(
        &repo
            .join("packages/@keld/api/src/link.ts")
            .to_string_lossy(),
    )
    .expect("encode canonical @keld/api link path");
    let kipc = serde_json::to_string(
        &repo
            .join("packages/@keld/kipc/src/transport.ts")
            .to_string_lossy(),
    )
    .expect("encode canonical @keld/kipc transport path");
    let prelude = format!(
        "import {{ DrainSignal, FrameKind, FrameReader, LIFECYCLE_CHANNEL, WriteQueue, errorFromErrFrame, isWin32PipeEndpoint, parseAppLink, withIoDeadline }} from {api_link};\n\
         import {{ parseWin32DiagnosticPort }} from {kipc};\n"
    );
    fs::write(&source, format!("{prelude}{harness}")).expect("write T1b bundle entry");
    let output = Command::new("bun")
        .arg("build")
        .arg(&source)
        .args(["--target=bun", "--format=esm", "--outfile"])
        .arg(&bundled)
        .output()
        .expect("bundle T1b fixture through canonical @keld/api owner");
    assert!(output.status.success(), "T1b API bundle failed: {output:?}");
    let entry = fs::read_to_string(&bundled).expect("read bundled T1b entry");
    fs::remove_file(source).expect("remove temporary T1b source");
    fs::remove_file(bundled).expect("remove temporary T1b bundle");
    entry
}

pub(crate) struct ProductFixture {
    pub(crate) root: tempfile::TempDir,
    pub(crate) project: PathBuf,
    pub(crate) entry_source: String,
    pub(crate) native_census: OnceLock<PathBuf>,
}

impl ProductFixture {
    pub(crate) fn new(name: &str) -> Self {
        let root = tempfile::tempdir().expect("fixture root");
        let project = root.path().join(name);
        fs::create_dir_all(project.join("src")).expect("fixture source directory");
        let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(Path::parent)
            .expect("keld-host crate beneath workspace");
        let entry_source = bundle_t1b_entry(
            repo,
            &project,
            include_str!("../../../fixtures/t1b_harness.ts"),
        );
        Self {
            root,
            project,
            entry_source,
            native_census: OnceLock::new(),
        }
    }

    pub(crate) fn observe_initial_window(&self) -> NativeWindowObserver {
        let executable = self
            .native_census
            .get_or_init(|| compile_native_window_census(self.root.path()));
        NativeWindowObserver::arm(executable)
    }

    pub(crate) fn stage(&self) -> keld_cli::boot::DevBootStage {
        fs::write(self.project.join("src/main.ts"), &self.entry_source)
            .expect("bundled fixture entry");
        if !self.project.join("index.html").exists() {
            fs::write(
                self.project.join("index.html"),
                format!(
                    "<!doctype html>{DARK_BG}<title>{TITLE}</title><p id=marker>{MARKER}</p>\n"
                ),
            )
            .expect("fallback renderer");
        }
        fs::write(
            self.project.join("keld.config.ts"),
            format!(
                "export default {{\n  name: \"{TITLE}\",\n  entry: \"src/main.ts\",\n  renderer: \"index.html\",\n}} as const;\n"
            ),
        )
        .expect("fixture config");
        keld_cli::boot::stage_dev_boot(&self.project, Path::new(env!("CARGO_BIN_EXE_keld-host")))
            .expect("compile owner-private no-flag stage")
    }

    pub(crate) fn launch_cycle(&self, cycle: &str) -> LiveCycle {
        self.launch_cycle_inner(cycle)
    }

    pub(crate) fn launch_leased_cycle(&self, cycle: &str) -> (LiveCycle, ChildStdin) {
        let mut cycle = self.launch_cycle_inner(cycle);
        let lease = cycle.dev_lease_writer.take().expect("leased cycle writer");
        (cycle, lease)
    }

    pub(crate) fn launch_cycle_inner(&self, cycle: &str) -> LiveCycle {
        let beacon = Beacon::bind(MARKER);
        fs::write(
            self.project.join("index.html"),
            format!(
                "<!doctype html>{DARK_BG}<title>{TITLE}</title><p id=marker>{MARKER}</p><img src=\"http://127.0.0.1:{}/{MARKER}\">\n",
                beacon.port()
            ),
        )
        .expect("renderer with exact beacon");
        let stage = self.stage();
        let control_path = self.root.path().join(format!("{cycle}.sock"));
        let listener = UnixListener::bind(&control_path).expect("bind fixture control");
        listener
            .set_nonblocking(true)
            .expect("nonblocking fixture control");
        let substitution_cwd = self.root.path().join("substitution-cwd");
        fs::create_dir_all(&substitution_cwd).expect("substitution cwd");
        fs::write(
            substitution_cwd.join("keld.boot.json"),
            b"environment and cwd must not select this descriptor",
        )
        .expect("substitution descriptor");
        let mut command = Command::new(stage.host());
        command
            .current_dir(&substitution_cwd)
            .env("KELD_T1B_CONTROL", &control_path)
            .env("KELD_BOOT_PATH", substitution_cwd.join("keld.boot.json"))
            .env("KELD_DEV_LEASE", "stdin-v1")
            .env("KELD_T2_EXIT_ON_LINK_EOF", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let presentation = self.observe_initial_window();
        let mut child = command.spawn().expect("launch staged no-flag host");
        let dev_lease_writer = child.stdin.take();
        let host_pid = child.id();
        let control = accept_before(&listener, Instant::now() + EVENT_DEADLINE);
        control
            .set_read_timeout(Some(EVENT_DEADLINE))
            .expect("control read deadline");
        let control_reader = BufReader::new(control.try_clone().expect("control reader clone"));
        let mut cycle = LiveCycle {
            host: Some(child),
            dev_lease_writer,
            host_pid,
            guardian_pid: 0,
            bun_pid: 0,
            descendant_pid: 0,
            session_dir: PathBuf::new(),
            control_reader,
            control_writer: control,
            beacon: Some(beacon),
            presentation: Some(presentation),
            group_gone: false,
        };
        let hello = cycle.next_line();
        let mut fields = hello.split_whitespace();
        assert_eq!(fields.next(), Some("HELLO"), "{hello}");
        cycle.bun_pid = parse_pid(fields.next(), &hello);
        let app_link = fields
            .next()
            .unwrap_or_else(|| panic!("missing app link: {hello}"));
        let endpoint = PathBuf::from(
            app_link
                .rsplit_once('#')
                .unwrap_or_else(|| panic!("invalid app link: {hello}"))
                .0,
        );
        cycle.session_dir = endpoint.parent().expect("session directory").to_path_buf();
        cycle.guardian_pid = parent_process(cycle.bun_pid);
        let descendant = cycle.next_line();
        let mut descendant_fields = descendant.split_whitespace();
        assert_eq!(descendant_fields.next(), Some("DESCENDANT"), "{descendant}");
        cycle.descendant_pid = parse_pid(descendant_fields.next(), &descendant);
        cycle.expect_line("READY");
        cycle.expect_line("ECHO1");
        cycle.expect_line("ECHO2");
        cycle.beacon.take().expect("beacon owner").assert_exact();
        cycle
    }
}

pub(crate) struct LiveCycle {
    pub(crate) host: Option<Child>,
    pub(crate) dev_lease_writer: Option<ChildStdin>,
    pub(crate) host_pid: u32,
    pub(crate) guardian_pid: u32,
    pub(crate) bun_pid: u32,
    pub(crate) descendant_pid: u32,
    pub(crate) session_dir: PathBuf,
    pub(crate) control_reader: BufReader<UnixStream>,
    pub(crate) control_writer: UnixStream,
    pub(crate) beacon: Option<Beacon>,
    pub(crate) presentation: Option<NativeWindowObserver>,
    pub(crate) group_gone: bool,
}

/// Native kernel presence of the already-attested Guardian process after Q.
/// Present includes a zombie or a reused PID; only ESRCH is affirmative proof
/// that the original process number is no longer in the kernel process table.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum GuardianPidStage {
    Present,
    Absent,
    Unproved,
}

unsafe extern "C" {
    #[link_name = "kill"]
    fn probe_pid_zero(pid: i32, signal: i32) -> i32;
}

/// Read native process presence without signaling it or trusting a stale PID
/// as authority. Only ESRCH proves that this process number is absent.
pub(crate) fn guardian_pid_stage(pid: u32) -> GuardianPidStage {
    let Ok(pid) = i32::try_from(pid) else {
        return GuardianPidStage::Unproved;
    };
    if pid <= 1 || i32::try_from(std::process::id()).ok() == Some(pid) {
        return GuardianPidStage::Unproved;
    }
    // SAFETY: kill(pid, 0) checks existence/permission without delivering a
    // signal. The T1B caller first attests the Guardian's actual Host parent;
    // the syscall never gains process-kill or process-group authority.
    if unsafe { probe_pid_zero(pid, 0) } == 0 {
        GuardianPidStage::Present
    } else if std::io::Error::last_os_error().raw_os_error() == Some(3) {
        // Darwin's ESRCH=3: the process entry is absent. Other errors such as
        // EPERM are never rewritten as successful retirement.
        GuardianPidStage::Absent
    } else {
        GuardianPidStage::Unproved
    }
}

impl LiveCycle {
    pub(crate) fn assert_live_product(&mut self) {
        assert_ne!(self.host_pid, self.guardian_pid);
        assert_ne!(self.guardian_pid, self.bun_pid);
        assert_eq!(parent_process(self.guardian_pid), self.host_pid);
        assert_eq!(parent_process(self.bun_pid), self.guardian_pid);
        assert_eq!(process_group(self.bun_pid), self.bun_pid);
        assert_eq!(process_group(self.descendant_pid), self.bun_pid);
        let windows = self
            .presentation
            .take()
            .expect("prearmed initial-presentation observer")
            .expect_initial(self.host_pid, "initial-presentation");
        assert_eq!(
            windows.len(),
            1,
            "exact host-owned native window: {windows:?}"
        );
        assert!(
            !unix_sockets_not_inherited_from_harness(self.host_pid).is_empty(),
            "host owns no authenticated Unix app-link descriptor"
        );
        assert!(
            !unix_sockets_not_inherited_from_harness(self.bun_pid).is_empty(),
            "Bun owns no authenticated Unix app-link descriptor"
        );
        assert!(
            !self.session_dir.exists(),
            "authenticated one-use app-link locator must already be revoked"
        );
        eprintln!(
            "KEL96_T1B_EVIDENCE host={} window={} guardian={} bun={} descendant={} pgid={} link_dir={} marker={}",
            self.host_pid,
            windows[0],
            self.guardian_pid,
            self.bun_pid,
            self.descendant_pid,
            process_group(self.bun_pid),
            self.session_dir.display(),
            MARKER
        );
    }

    pub(crate) fn next_line(&mut self) -> String {
        let mut line = String::new();
        let read = self
            .control_reader
            .read_line(&mut line)
            .expect("read fixture observation");
        assert_ne!(read, 0, "fixture control reached EOF before expected event");
        let line = line.trim_end().to_owned();
        assert!(!line.starts_with("ERROR "), "fixture error: {line}");
        line
    }

    pub(crate) fn expect_line(&mut self, expected: &str) {
        assert_eq!(self.next_line(), expected);
    }

    pub(crate) fn wait_host(&mut self) -> Output {
        self.wait_host_observing(|| {})
    }

    pub(crate) fn wait_host_observing(&mut self, observe: impl FnMut()) -> Output {
        let output = wait_child_output_observing(
            self.host.take().expect("live host"),
            EVENT_DEADLINE,
            observe,
        );
        // Waiting must not inject CLI death before the observed host exit.
        // Explicit lease-loss scenarios release their separate writer first.
        drop(self.dev_lease_writer.take());
        output
    }
}

impl Drop for LiveCycle {
    fn drop(&mut self) {
        let _ = disposition_of_original_child(&mut self.host);
        // Bun PID is only a reported process-family observation. The Host
        // owner has no original Bun Child or birth-issued group capability;
        // signaling this stored number after Host wait could hit a reused PGID.
        // Fail closed. Independent surviving group cleanup is a product
        // Guardian/owner responsibility, not authority minted by this fixture.
    }
}
