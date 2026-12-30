//! Source-owned diagnostics for an uncompleted public auth Quit on the actual shipping CLI.
use super::{Case, Observation};
use crate::support::EVENT_DEADLINE;
use crate::support::control::wait_child_output_observing;
use crate::support::process::process_exists_native;
use std::collections::BTreeSet;
use std::fs;
use std::io::{Read as _, Seek as _, SeekFrom, Write as _};
use std::path::Path;
use std::process::{Child, Output};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

struct CliTail {
    bytes: Vec<u8>,
    leading_byte: Option<u8>,
}

impl CliTail {
    fn preceding(&self, index: usize) -> Option<u8> {
        index
            .checked_sub(1)
            .map_or(self.leading_byte, |previous| Some(self.bytes[previous]))
    }
}

/// Scan at most 64 KiB of redirected CLI output, reading one extra byte only
/// to establish the real leading boundary when the tail is clipped. These
/// untrusted bytes must never be printed or persisted in a diagnostic summary.
fn cli_tail(path: &Path) -> Option<CliTail> {
    let Ok(mut file) = fs::File::open(path) else {
        return None;
    };
    let Ok(length) = file.metadata().map(|metadata| metadata.len()) else {
        return None;
    };
    let start = length.saturating_sub(64 * 1024);
    if file.seek(SeekFrom::Start(start.saturating_sub(1))).is_err() {
        return None;
    }
    let leading_byte = if start == 0 {
        None
    } else {
        let mut byte = [0];
        file.read_exact(&mut byte).ok()?;
        Some(byte[0])
    };
    let mut tail = Vec::new();
    if file.take(64 * 1024).read_to_end(&mut tail).is_err() {
        return None;
    }
    Some(CliTail {
        bytes: tail,
        leading_byte,
    })
}

/// Look for one exact, nonsecret marker in a bounded tail of the actual CLI
/// redirect. Never print the file's untrusted paths, credentials, or log text.
fn cli_tail_contains_marker(path: &Path, marker: &[u8]) -> bool {
    let Some(tail) = cli_tail(path) else {
        return false;
    };
    // The real line can appear in a quoted wrapper, but a longer name such
    // as KELD_KEL89_PUBLIC_QUIT_REQUEST_FORGED is not the same event. Count
    // only an independent token, never an attacker-controlled prefix match.
    let boundary = |byte: u8| byte.is_ascii_whitespace() || matches!(byte, b'"' | b'\'');
    tail.bytes
        .windows(marker.len())
        .enumerate()
        .any(|(at, token)| {
            token == marker
                && tail.preceding(at).is_none_or(boundary)
                && tail
                    .bytes
                    .get(at + marker.len())
                    .is_none_or(|byte| boundary(*byte))
        })
}

fn marker_seen_for_case(project: &Path, marker: &str, case: &str) -> bool {
    let qualified = format!("{marker} {case}");
    ["cli.stderr", "cli.stdout"]
        .into_iter()
        .any(|name| cli_tail_contains_marker(&project.join(name), qualified.as_bytes()))
}

/// Return only syntactically complete, recognized diagnostic codes, never
/// adjacent untrusted error messages, paths, tokens or application output.
/// These are diagnostic *observations*, not authenticated product receipts.
pub(super) fn cli_tail_known_codes(path: &Path) -> Vec<String> {
    let Some(tail) = cli_tail(path) else {
        return Vec::new();
    };
    let mut codes = BTreeSet::new();
    let identifier_byte = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'_';
    for prefix in [
        b"KELD-CLI-".as_slice(),
        b"KELD-CORE-",
        b"KELD-IPC-",
        b"KELD-RUNTIME-",
        b"KELD-AUTH-",
        b"KELD-GUARD-",
        b"KELD-GUARD",
        b"KELD-COMPAT-",
        b"KELD-WV-",
    ] {
        for (index, window) in tail.bytes.windows(prefix.len() + 3).enumerate() {
            if !window.starts_with(prefix)
                || !window[prefix.len()..].iter().all(u8::is_ascii_digit)
                || tail.preceding(index).is_some_and(identifier_byte)
                || tail
                    .bytes
                    .get(index + prefix.len() + 3)
                    .is_some_and(|next| identifier_byte(*next))
            {
                continue;
            }
            // Only ASCII fixed-shape identifiers are reconstructed, never
            // log text supplied by the child or the provider.
            if let Ok(code) = std::str::from_utf8(window) {
                codes.insert(code.to_owned());
            }
        }
    }
    codes.into_iter().take(12).collect()
}

#[derive(Default)]
struct LiveQuitProgress {
    stage: Option<u8>,
    family_visible: Option<[bool; 4]>,
}

fn sample_before_deadline<T>(
    deadline: Instant,
    mut now: impl FnMut() -> Instant,
    probe: impl FnOnce() -> T,
) -> Option<T> {
    if now() >= deadline {
        return None;
    }
    let observed = probe();
    (now() < deadline).then_some(observed)
}

/// This observation is after the CLI wait/reap. Never infer a deadline-time
/// process state or that a sampled PID retained its birth from this output.
fn emit_quit_boundary(
    project: &Path,
    case: &Case,
    observation: &Observation,
    family: [u32; 4],
    phase: &'static str,
    cli_exit_code: Option<i32>,
    live: &LiveQuitProgress,
) {
    let seen = |marker| marker_seen_for_case(project, marker, case.name);
    let codes = cli_tail_known_codes(&project.join("cli.stderr"));
    let _ = writeln!(
        std::io::stderr().lock(),
        "KELD_KEL89_QUIT_BOUNDARY case={} phase={} cli_exit_code={:?} http_quit_stage={} http_quit_stage_while_cli_live={:?} pre_cleanup_family_visible={:?} http_headers_seen={} http_body_seen={} http_failure_seen={} cli_quit_marker_seen={} app_quit_ack_seen={} cli_stderr_known_codes={:?} post_cli_cleanup_host_pid_visible={} post_cli_cleanup_guardian_pid_visible={} post_cli_cleanup_bun_pid_visible={} post_cli_cleanup_descendant_pid_visible={}",
        case.name,
        phase,
        cli_exit_code,
        observation.quit_progress.load(Ordering::Acquire),
        live.stage,
        live.family_visible,
        seen("KELD_KEL89_QUIT_HTTP_HEADERS"),
        seen("KELD_KEL89_QUIT_HTTP_BODY"),
        seen("KELD_KEL89_QUIT_HTTP_FAILURE"),
        seen("KELD_KEL89_PUBLIC_QUIT_REQUEST"),
        seen("KELD_KEL89_QUIT_API_ACK"),
        codes,
        process_exists_native(family[0]),
        process_exists_native(family[1]),
        process_exists_native(family[2]),
        process_exists_native(family[3]),
    );
}

/// Preserve the fatal child deadline while providing only fixed-name observer
/// receipts on a timeout. PID visibility is sampled AFTER the child wait's
/// forced CLI reap and is neither the deadline snapshot nor proof against a
/// zombie or recycled PID.
pub(super) fn wait_for_auth_cli_quit(
    cli_child: Child,
    observation: &Observation,
    project: &Path,
    case: &Case,
    family: [u32; 4],
) -> Output {
    let deadline = Instant::now() + EVENT_DEADLINE;
    let mut live = LiveQuitProgress::default();
    let mut attempted_sample = false;
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        wait_child_output_observing(cli_child, EVENT_DEADLINE, || {
            let now = Instant::now();
            if now >= deadline {
                return;
            }
            // The existing waiter invokes this callback only while the CLI is owned/live.
            if let Some(stage) = sample_before_deadline(deadline, Instant::now, || {
                observation.quit_progress.load(Ordering::Acquire)
            }) {
                live.stage = Some(stage);
            }
            if !attempted_sample && deadline - now <= Duration::from_millis(200) {
                attempted_sample = true;
                live.family_visible = sample_before_deadline(deadline, Instant::now, || {
                    family.map(process_exists_native)
                });
            }
        })
    })) {
        Ok(output) => {
            if !output.status.success() {
                emit_quit_boundary(
                    project,
                    case,
                    observation,
                    family,
                    "cli-nonzero",
                    output.status.code(),
                    &live,
                );
            }
            output
        }
        Err(original) => {
            // CLI stdout/stderr were redirected to project files. Thus its
            // captured stderr_bytes=0 is not a Bun/Host logging observation.
            // Never echo any contents, private paths, endpoints or tokens.
            emit_quit_boundary(
                project,
                case,
                observation,
                family,
                "cli-timeout",
                None,
                &live,
            );
            std::panic::resume_unwind(original);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Duration, Instant, cli_tail_contains_marker, cli_tail_known_codes, marker_seen_for_case,
        sample_before_deadline,
    };

    #[test]
    fn quit_checkpoint_matches_only_its_case_and_marker_type() {
        let temp = tempfile::tempdir().expect("private checkpoint fixture");
        let log = temp.path().join("cli.stderr");
        let marker = "KELD_KEL89_QUIT_API_ACK";
        std::fs::write(&log, format!("{marker} original-other\n")).expect("wrong-case checkpoint");
        assert!(!marker_seen_for_case(temp.path(), marker, "original"));
        std::fs::write(&log, format!("{marker} original\n")).expect("qualified checkpoint");
        assert!(marker_seen_for_case(temp.path(), marker, "original"));
        assert!(!marker_seen_for_case(
            temp.path(),
            "KELD_KEL89_QUIT_HTTP_BODY",
            "original"
        ));
    }

    #[test]
    fn live_family_sample_must_start_and_finish_before_deadline() {
        let before = Instant::now();
        let deadline = before + Duration::from_secs(1);
        let mut times = [before, deadline].into_iter();
        assert!(sample_before_deadline(deadline, || times.next().expect("clock"), || 1).is_none());
        assert!(
            sample_before_deadline(deadline, || deadline, || -> u8 { panic!("late probe ran") })
                .is_none()
        );
        let timely = sample_before_deadline(
            deadline,
            || before,
            || {
                [std::process::id(), 0, std::process::id(), u32::MAX]
                    .map(crate::support::process::process_exists_native)
            },
        );
        assert_eq!(timely, Some([true, false, true, false]));
    }

    #[test]
    fn bounded_cli_diagnostic_detects_only_literal_quit_marker() {
        let temp = tempfile::tempdir().expect("private redacted CLI marker fixture");
        let log = temp.path().join("cli.stderr");
        let mut bytes = vec![b'x'; 64 * 1024 + 128];
        bytes.extend_from_slice(
            b"\nUNTRUSTED_ACCOUNT_TOKEN=/private/secret\nKELD_KEL89_PUBLIC_QUIT_REQUEST_FORGED\n",
        );
        std::fs::write(&log, &bytes).expect("large private stderr with false prefix");
        assert!(!cli_tail_contains_marker(
            &log,
            b"KELD_KEL89_PUBLIC_QUIT_REQUEST"
        ));
        bytes.extend_from_slice(b"KELD_KEL89_PUBLIC_QUIT_REQUEST missing-client\n");
        std::fs::write(&log, &bytes).expect("complete exact marker at EOF");
        assert!(cli_tail_contains_marker(
            &log,
            b"KELD_KEL89_PUBLIC_QUIT_REQUEST"
        ));
        assert!(!cli_tail_contains_marker(
            &log,
            b"KELD_KEL89_PUBLIC_QUIT_REQUEST_NEVER_EMITTED"
        ));
    }

    #[test]
    fn bounded_cli_codes_exclude_untrusted_messages_and_partial_identifiers() {
        let temp = tempfile::tempdir().expect("private bounded error code test");
        let log = temp.path().join("cli.stderr");
        std::fs::write(
            &log,
            b"UNTRUSTED_ACCOUNT_TOKEN=/private/secret\nKELD-CORE-033: private\nKELD-IPC-022 unknown\nKELD-CORE-033X\nKELD-CLI-031_UNTRUSTED\n",
        )
        .expect("fixture-only private log");
        assert_eq!(
            cli_tail_known_codes(&log),
            ["KELD-CORE-033".to_owned(), "KELD-IPC-022".to_owned()]
        );
    }

    #[test]
    fn bounded_cli_codes_require_a_leading_identifier_boundary() {
        let temp = tempfile::tempdir().expect("private diagnostic boundary fixture");
        let log = temp.path().join("cli.stderr");
        std::fs::write(
            &log,
            b"KELD-IPC-022 printf example\nwordKELD-CORE-033 WORD_KELD-CLI-031 7KELD-WV-014 (KELD-AUTH-001)\n",
        )
        .expect("ordinary fixture text");
        assert_eq!(
            cli_tail_known_codes(&log),
            ["KELD-AUTH-001".to_owned(), "KELD-IPC-022".to_owned()]
        );
    }

    fn write_clipped_token(log: &std::path::Path, preceding: u8, token: &[u8]) {
        let mut bytes = vec![preceding];
        bytes.extend_from_slice(token);
        bytes.resize(1 + 64 * 1024, b' ');
        std::fs::write(log, &bytes).expect("token exactly at clipped tail start");
    }

    #[test]
    fn clipped_cli_tail_preserves_the_actual_marker_boundary() {
        let temp = tempfile::tempdir().expect("private clipped diagnostic fixture");
        let log = temp.path().join("cli.stderr");
        let marker = b"KELD_KEL89_PUBLIC_QUIT_REQUEST";
        for (preceding, allowed) in [
            (b'X', false),
            (b'_', false),
            (b'7', false),
            (b' ', true),
            (b'\n', true),
            (b'"', true),
            (b'.', false),
        ] {
            write_clipped_token(&log, preceding, marker);
            assert_eq!(
                cli_tail_contains_marker(&log, marker),
                allowed,
                "marker predecessor {preceding:?}"
            );
        }
        std::fs::write(&log, marker).expect("marker at true beginning of file");
        assert!(cli_tail_contains_marker(&log, marker));
    }

    #[test]
    fn clipped_cli_tail_preserves_the_actual_code_boundary() {
        let temp = tempfile::tempdir().expect("private clipped diagnostic fixture");
        let log = temp.path().join("cli.stderr");
        let code = b"KELD-CORE-033";
        for (preceding, allowed) in [
            (b'X', false),
            (b'_', false),
            (b'7', false),
            (b' ', true),
            (b'\n', true),
            (b'"', true),
            (b'.', true),
        ] {
            write_clipped_token(&log, preceding, code);
            assert_eq!(
                cli_tail_known_codes(&log),
                if allowed {
                    vec!["KELD-CORE-033".to_owned()]
                } else {
                    Vec::new()
                },
                "code predecessor {preceding:?}"
            );
        }
        std::fs::write(&log, code).expect("code at true beginning of file");
        assert_eq!(cli_tail_known_codes(&log), ["KELD-CORE-033"]);
    }
}
