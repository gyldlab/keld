//! One private-safe summary of captured host output for a failed assertion.
use std::collections::BTreeSet;
use std::process::Output;

/// Exit, sizes and known codes only: the streams can hold private values.
pub(crate) fn output_summary(output: &Output) -> String {
    format!(
        "host_exit_success={} stdout_bytes={} stderr_bytes={} stderr_codes={:?}",
        output.status.success(),
        output.stdout.len(),
        output.stderr.len(),
        known_codes(None, &output.stderr)
    )
}

/// Return only syntactically complete, recognized diagnostic codes, never
/// adjacent untrusted error messages, paths, tokens or application output.
/// `leading_byte` is the byte before `bytes` when they are a clipped tail.
/// These are diagnostic *observations*, not authenticated product receipts.
pub(crate) fn known_codes(leading_byte: Option<u8>, bytes: &[u8]) -> Vec<String> {
    let preceding = |index: usize| {
        index
            .checked_sub(1)
            .map_or(leading_byte, |previous| Some(bytes[previous]))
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
        for (index, window) in bytes.windows(prefix.len() + 3).enumerate() {
            if !window.starts_with(prefix)
                || !window[prefix.len()..].iter().all(u8::is_ascii_digit)
                || preceding(index).is_some_and(identifier_byte)
                || bytes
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

#[test]
fn output_summary_shows_codes_and_withholds_private_values() {
    use std::os::unix::process::ExitStatusExt as _;
    const PRIVATE: &str = "PRIVATE_FIXTURE_VALUE_DO_NOT_LOG";
    let summary = output_summary(&Output {
        status: std::process::ExitStatus::from_raw(1 << 8),
        stdout: PRIVATE.as_bytes().to_vec(),
        stderr: format!("KELD-CORE-033: {PRIVATE}").into_bytes(),
    });
    assert!(summary.contains("host_exit_success=false"));
    assert!(summary.contains("KELD-CORE-033"));
    assert!(!summary.contains(PRIVATE));
}
