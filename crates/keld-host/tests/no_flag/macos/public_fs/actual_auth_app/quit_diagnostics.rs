//! Source-owned diagnostics for an uncompleted public auth Quit on the actual shipping CLI.
use super::{AuthReceipts, Case, Observation};
use crate::support::EVENT_DEADLINE;
use crate::support::control::wait_child_output_observing;
use crate::support::process::ProcessExitObserver;
use crate::support::process::process_exists;
use std::fs;
use std::io::{self, Read as _, Seek as _, SeekFrom, Write as _};
use std::path::Path;
use std::process::{Child, ExitStatus, Output};
use std::sync::atomic::Ordering;
use std::time::Instant;

const CLI_TAIL_LIMIT: u64 = 64 * 1024;

/// Take one bounded snapshot of the actual CLI redirect. Never print the
/// file's untrusted paths, credentials, or log text.
fn read_cli_tail(path: &Path) -> Option<Vec<u8>> {
    let mut file = fs::File::open(path).ok()?;
    let length = file.metadata().ok()?.len();
    file.seek(SeekFrom::Start(length.saturating_sub(CLI_TAIL_LIMIT)))
        .ok()?;
    let mut tail = Vec::new();
    file.take(CLI_TAIL_LIMIT).read_to_end(&mut tail).ok()?;
    Some(tail)
}

fn cli_tail_contains_marker(path: &Path, marker: &[u8]) -> bool {
    read_cli_tail(path).is_some_and(|tail| tail_contains_marker(&tail, marker))
}

fn tail_contains_marker(tail: &[u8], marker: &[u8]) -> bool {
    // The real line can appear in a quoted wrapper, but a longer name such
    // as KELD_KEL89_PUBLIC_QUIT_REQUEST_FORGED is not the same event. Count
    // only an independent token, never an attacker-controlled prefix match.
    let boundary = |byte: u8| byte.is_ascii_whitespace() || matches!(byte, b'"' | b'\'');
    tail.windows(marker.len()).enumerate().any(|(at, token)| {
        token == marker
            && (at == 0 || boundary(tail[at - 1]))
            && tail
                .get(at + marker.len())
                .is_none_or(|byte| boundary(*byte))
    })
}

/// Textual debug phases are supplementary. They are readable from the exact
/// opt-in CLI redirect, but are not authenticated events or OS liveness proof.
pub(super) fn observed_wv_tail_text_stage(path: &Path) -> &'static str {
    read_cli_tail(path).map_or("no_text_phase", |tail| wv_tail_text_stage(&tail))
}

fn wv_tail_text_stage(tail: &[u8]) -> &'static str {
    // The bridge join follows both owner outcomes. It cannot hide an
    // explicit failure to prove main-owner drain in the same snapshot.
    for (marker, stage) in [
        (
            b"KELD_KEL89_WV_TAIL_STAGE stage=main_owner_unproved".as_slice(),
            "main_owner_unproved",
        ),
        (
            b"KELD_KEL89_WV_TAIL_STAGE stage=profile_shutdown_returned".as_slice(),
            "profile_shutdown_returned",
        ),
        (
            b"KELD_KEL89_WV_TAIL_STAGE stage=wake_bridges_joined".as_slice(),
            "wake_bridges_joined",
        ),
        (
            b"KELD_KEL89_WV_TAIL_STAGE stage=main_owner_drained".as_slice(),
            "main_owner_drained",
        ),
        (
            b"KELD_KEL89_WV_TAIL_STAGE stage=loop_returned".as_slice(),
            "loop_returned",
        ),
        (
            b"KELD_KEL89_WV_TAIL_STAGE stage=terminal_intent_seen".as_slice(),
            "terminal_intent_seen",
        ),
        (
            b"KELD_KEL89_WV_TAIL_STAGE stage=wake_bridge_quit_received".as_slice(),
            "wake_bridge_quit_received",
        ),
    ] {
        if tail_contains_marker(tail, marker) {
            return stage;
        }
    }
    "no_text_phase"
}

// A prearmed kernel watcher observes only the exact originally registered
// process. Neither a missing event nor an error grants liveness or signal
// authority; all labels are fixed and contain no PIDs or private log bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ExitPhase {
    NotSampled,
    NoEvent,
    Interrupted,
    Observed,
    Unproved,
}

impl ExitPhase {
    fn label(self) -> &'static str {
        match self {
            Self::NotSampled => "not_sampled",
            Self::NoEvent => "no_event",
            Self::Interrupted => "kernel_read_interrupted",
            Self::Observed => "original_kernel_exit_observed",
            Self::Unproved => "kernel_read_unproved",
        }
    }
}

fn classify_original_kernel_read(read: io::Result<Option<ExitStatus>>) -> ExitPhase {
    match read {
        Ok(Some(_)) => ExitPhase::Observed,
        Ok(None) => ExitPhase::NoEvent,
        Err(error) if error.kind() == io::ErrorKind::Interrupted => ExitPhase::Interrupted,
        Err(_) => ExitPhase::Unproved,
    }
}

fn sample_original_kernel_exit(witness: &mut ProcessExitObserver) -> ExitPhase {
    // The retry helper combines interruption and a completed empty read.
    classify_original_kernel_read(witness.try_read_exit())
}

fn resample_original_kernel_exit(stage: ExitPhase) -> bool {
    matches!(
        stage,
        ExitPhase::NotSampled | ExitPhase::NoEvent | ExitPhase::Interrupted
    )
}

fn retain_original_kernel_sample(previous: ExitPhase, next: ExitPhase) -> ExitPhase {
    // An empty retry cannot turn an interrupted read into a completed one.
    match (previous, next) {
        (ExitPhase::Interrupted, ExitPhase::NoEvent) => ExitPhase::Interrupted,
        (_, next) => next,
    }
}

fn safe_quit_http_label(stage: Option<u8>) -> &'static str {
    match stage {
        None => "not_sampled",
        Some(0) => "no_http_quit_observed",
        Some(1) => "http_quit_received",
        Some(2) => "observer_response_written",
        Some(_) => "unproved_http_stage",
    }
}

pub(super) fn initial_bun_body_stage(armed: bool) -> &'static str {
    if armed {
        "armed_not_sampled"
    } else {
        "not_armed"
    }
}

fn safe_post_reply_label(armed: bool, sampled: Option<&str>) -> &'static str {
    match (armed, sampled) {
        (false, _) => "not_armed",
        (true, None) => "not_sampled",
        (true, Some("bun_body_verified")) => "native_post_quit_ack_written",
        (true, Some("invalid_bun_receipt")) => "invalid_post_quit_ack",
        (true, Some("no_bun_body_receipt")) => "no_post_quit_ack",
        (true, Some(_)) => "unproved_post_quit_ack",
    }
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
    native_exits: &mut [ProcessExitObserver; 4],
    receipts: AuthReceipts<'_>,
) -> (Output, Instant) {
    let AuthReceipts {
        body: mut native_receipt,
        post_reply: mut post_reply_receipt,
    } = receipts;
    let mut last_live_http = None;
    let mut last_live_bun_body = initial_bun_body_stage(native_receipt.is_some());
    let post_reply_armed = post_reply_receipt.is_some();
    let mut last_live_post_reply = None;
    let native_receipt_deadline = Instant::now() + EVENT_DEADLINE;
    let mut last_live_kernel = [ExitPhase::NotSampled; 4];
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        wait_child_output_observing(cli_child, EVENT_DEADLINE, || {
            // The latest poll has not observed this exact CLI Child exit.
            // The child can exit before sampling; the original 20-second
            // exit/output deadline is checked after this callback.
            last_live_http = Some(observation.quit_progress.load(Ordering::Acquire));
            if let Some(receipt) = native_receipt.as_deref_mut() {
                receipt.poll(native_receipt_deadline);
                last_live_bun_body = receipt.stage();
            }
            if let Some(receipt) = post_reply_receipt.as_deref_mut() {
                receipt.poll(native_receipt_deadline);
                last_live_post_reply = Some(receipt.stage());
            }
            for (stage, witness) in last_live_kernel.iter_mut().zip(native_exits.iter_mut()) {
                // Retain a genuine read failure or an observed original exit.
                // An interrupted read is not a completed observation and may
                // be retried during the next existing live callback.
                if resample_original_kernel_exit(*stage) {
                    let next = sample_original_kernel_exit(witness);
                    *stage = retain_original_kernel_sample(*stage, next);
                }
            }
        })
    }));
    // Original CLI deadline/panic always wins: even failure to write this
    // optional redacted diagnostic must not replace the first source error.
    let _ = writeln!(
        std::io::stderr().lock(),
        "KELD_KEL89_ORIGINAL_KERNEL_QUIT_PHASE cli_outcome={} last_live_http_stage={} bun_body_stage={} bun_post_quit_stage={} host_exit={} guardian_exit={} bun_exit={} descendant_exit={}",
        if result.is_ok() {
            "cli_exited"
        } else {
            "cli_deadline_or_capture_failed"
        },
        safe_quit_http_label(last_live_http),
        last_live_bun_body,
        safe_post_reply_label(post_reply_armed, last_live_post_reply),
        last_live_kernel[0].label(),
        last_live_kernel[1].label(),
        last_live_kernel[2].label(),
        last_live_kernel[3].label(),
    );
    match result {
        Ok(output) => (output, native_receipt_deadline),
        Err(original) => {
            // CLI stdout/stderr were redirected to project files. Thus its
            // captured stderr_bytes=0 is not a Bun/Host logging observation.
            // Never echo any contents, private paths, endpoints or tokens.
            let marker = b"KELD_KEL89_PUBLIC_QUIT_REQUEST";
            let stderr_tail = read_cli_tail(&project.join("cli.stderr"));
            let cli_quit_marker_seen = stderr_tail
                .as_deref()
                .is_some_and(|tail| tail_contains_marker(tail, marker))
                || cli_tail_contains_marker(&project.join("cli.stdout"), marker);
            let wv_tail_stage = stderr_tail
                .as_deref()
                .map_or("no_text_phase", wv_tail_text_stage);
            let _ = writeln!(
                std::io::stderr().lock(),
                "KELD_KEL89_QUIT_BOUNDARY case={} http_quit_stage={} cli_quit_marker_seen={} wv_tail_text_stage={} post_cli_cleanup_host_pid_visible={} post_cli_cleanup_guardian_pid_visible={} post_cli_cleanup_bun_pid_visible={} post_cli_cleanup_descendant_pid_visible={}",
                case.name,
                observation.quit_progress.load(Ordering::Acquire),
                cli_quit_marker_seen,
                wv_tail_stage,
                process_exists(family[0]),
                process_exists(family[1]),
                process_exists(family[2]),
                process_exists(family[3]),
            );
            std::panic::resume_unwind(original);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ExitPhase, classify_original_kernel_read, cli_tail_contains_marker,
        resample_original_kernel_exit, retain_original_kernel_sample, safe_post_reply_label,
        safe_quit_http_label, sample_original_kernel_exit, wv_tail_text_stage,
    };
    use crate::support::PROCESS_DEADLINE;
    use crate::support::process::ProcessExitObserver;
    use std::io;
    use std::os::unix::process::ExitStatusExt as _;
    use std::process::{Child, Command, ExitStatus, Stdio};
    use std::time::Instant;

    struct OwnedNativeChild(Child);
    impl Drop for OwnedNativeChild {
        fn drop(&mut self) {
            if matches!(self.0.try_wait(), Ok(None)) {
                let _ = self.0.kill();
            }
            let _ = self.0.wait();
        }
    }

    #[test]
    fn post_reply_label_distinguishes_armed_unsampled_from_no_ack() {
        assert_eq!(safe_post_reply_label(false, None), "not_armed");
        assert_eq!(safe_post_reply_label(true, None), "not_sampled");
        assert_eq!(
            safe_post_reply_label(true, Some("no_bun_body_receipt")),
            "no_post_quit_ack"
        );
        assert_eq!(
            safe_post_reply_label(true, Some("bun_body_verified")),
            "native_post_quit_ack_written"
        );
        assert_eq!(
            safe_post_reply_label(true, Some("invalid_bun_receipt")),
            "invalid_post_quit_ack"
        );
        assert_eq!(
            safe_post_reply_label(true, Some("unrecognized")),
            "unproved_post_quit_ack"
        );
    }

    #[test]
    fn unsampled_http_is_distinct_from_sampled_zero() {
        assert_eq!(safe_quit_http_label(None), "not_sampled");
        assert_eq!(safe_quit_http_label(Some(0)), "no_http_quit_observed");
        assert_eq!(safe_quit_http_label(Some(1)), "http_quit_received");
        assert_eq!(safe_quit_http_label(Some(2)), "observer_response_written");
        assert_eq!(safe_quit_http_label(Some(3)), "unproved_http_stage");
    }

    #[test]
    fn interrupted_kernel_read_is_distinct_from_completed_empty() {
        let interrupted =
            classify_original_kernel_read(Err(io::Error::from(io::ErrorKind::Interrupted)));
        let empty = classify_original_kernel_read(Ok(None));
        let observed = classify_original_kernel_read(Ok(Some(ExitStatus::from_raw(23 << 8))));
        let unproved =
            classify_original_kernel_read(Err(io::Error::from(io::ErrorKind::InvalidData)));

        assert_eq!(interrupted, ExitPhase::Interrupted);
        assert_eq!(interrupted.label(), "kernel_read_interrupted");
        assert_eq!(empty, ExitPhase::NoEvent);
        assert_eq!(empty.label(), "no_event");
        assert_eq!(observed, ExitPhase::Observed);
        assert_eq!(observed.label(), "original_kernel_exit_observed");
        assert_eq!(unproved, ExitPhase::Unproved);
        assert_eq!(unproved.label(), "kernel_read_unproved");
    }

    #[test]
    fn empty_retry_preserves_interruption_until_positive_evidence() {
        let mut phase = ExitPhase::NotSampled;
        for (next, expected) in [
            (ExitPhase::NoEvent, ExitPhase::NoEvent),
            (ExitPhase::Interrupted, ExitPhase::Interrupted),
            (ExitPhase::NoEvent, ExitPhase::Interrupted),
            (ExitPhase::NoEvent, ExitPhase::Interrupted),
            (ExitPhase::Observed, ExitPhase::Observed),
        ] {
            phase = retain_original_kernel_sample(phase, next);
            assert_eq!(phase, expected);
        }
        assert_eq!(
            retain_original_kernel_sample(ExitPhase::Interrupted, ExitPhase::Unproved),
            ExitPhase::Unproved
        );
    }

    #[test]
    fn native_observer_refusal_can_never_be_overwritten_by_later_no_event() {
        assert!(resample_original_kernel_exit(ExitPhase::NotSampled));
        assert!(resample_original_kernel_exit(ExitPhase::NoEvent));
        assert!(resample_original_kernel_exit(ExitPhase::Interrupted));
        assert!(!resample_original_kernel_exit(ExitPhase::Unproved));
        assert!(!resample_original_kernel_exit(ExitPhase::Observed));
    }

    #[test]
    fn original_live_native_child_cannot_forge_kernel_exit_before_actual_status() {
        let mut child = OwnedNativeChild(
            Command::new("/bin/sh")
                .args(["-c", "IFS= read -r line; exit 23"])
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .expect("owned native waiting shell"),
        );
        let mut witness = ProcessExitObserver::arm(child.0.id());
        assert!(
            child
                .0
                .try_wait()
                .expect("original child before release")
                .is_none(),
            "direct Child must remain live while its exact stdin owner is held"
        );
        let deadline = Instant::now() + PROCESS_DEADLINE;
        loop {
            match sample_original_kernel_exit(&mut witness) {
                ExitPhase::NoEvent => break,
                ExitPhase::Interrupted if Instant::now() < deadline => std::thread::yield_now(),
                _ => panic!("expected a completed empty kernel read from the live original Child"),
            }
        }
        drop(child.0.stdin.take());
        loop {
            match sample_original_kernel_exit(&mut witness) {
                ExitPhase::Observed => break,
                ExitPhase::NoEvent | ExitPhase::Interrupted if Instant::now() < deadline => {
                    std::thread::yield_now();
                }
                _ => panic!("owned native process exit event missing before original deadline"),
            }
        }
        assert_eq!(
            child.0.wait().expect("reap exact owned shell").code(),
            Some(23)
        );
    }

    #[test]
    fn wv_tail_diagnostic_keeps_explicit_unproved_owner_visible() {
        let tail = b"KELD_KEL89_WV_TAIL_STAGE stage=main_owner_unproved\n\
                     KELD_KEL89_WV_TAIL_STAGE stage=wake_bridges_joined\n";
        assert_eq!(wv_tail_text_stage(tail), "main_owner_unproved");
        assert_eq!(
            wv_tail_text_stage(
                b"KELD_KEL89_WV_TAIL_STAGE stage=main_owner_drained\n\
                  KELD_KEL89_WV_TAIL_STAGE stage=profile_shutdown_returned\n"
            ),
            "profile_shutdown_returned"
        );
        assert_eq!(
            wv_tail_text_stage(b"KELD_KEL89_WV_TAIL_STAGE stage=main_owner_unproved_suffix\n"),
            "no_text_phase"
        );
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
}
