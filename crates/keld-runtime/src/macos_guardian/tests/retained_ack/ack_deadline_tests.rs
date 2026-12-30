//! Native KGR1 withheld-ACK gate; the source clock must bound every real R byte.
use super::await_ack_release_with_hooks;
use std::io::{self, Write as _};
use std::os::unix::net::UnixStream;
use std::thread;
use std::time::{Duration, Instant};

#[test]
fn native_release_byte_read_after_timely_precheck_must_not_authorize_expired_ack() {
    let (mut guardian, mut controller) = UnixStream::pair().expect("own native ACK endpoints");
    guardian
        .set_nonblocking(true)
        .expect("bound native gate read");
    let deadline = Instant::now() + Duration::from_millis(250);
    let mut prechecked = None;
    let mut sent = None;
    let mut consumed = None;
    let result = await_ack_release_with_hooks(
        &mut guardian,
        deadline,
        || {
            if prechecked.is_none() {
                prechecked = Some(Instant::now());
                // Only the test owns this native peer. Send the real release
                // after the helper's successful pre-read clock check expires.
                #[allow(
                    clippy::disallowed_methods,
                    reason = "test deliberately crosses the original deadline after a native observation"
                )]
                thread::sleep(deadline.saturating_duration_since(Instant::now()));
                sent = Some(Instant::now());
                controller.write_all(b"R").expect("send actual late R");
            }
        },
        |byte| consumed = Some((byte, Instant::now())),
    );
    assert!(prechecked.is_some_and(|at| at < deadline));
    assert!(sent.is_some_and(|at| at >= deadline));
    assert!(consumed.is_some_and(|(byte, at)| byte == b'R' && at >= deadline));
    assert!(result.is_err_and(|error| error.kind() == io::ErrorKind::TimedOut));
}

#[test]
fn expired_original_ack_clock_rejects_already_queued_native_release() {
    let (mut guardian, mut controller) = UnixStream::pair().expect("own real ACK pair");
    guardian
        .set_nonblocking(true)
        .expect("native release nonblocking");
    controller
        .write_all(b"R")
        .expect("queue real positive native release");
    let deadline = Instant::now()
        .checked_sub(Duration::from_millis(1))
        .expect("monotonic native test instant must admit one-millisecond subtraction");
    let result = await_ack_release_with_hooks(&mut guardian, deadline, || {}, |_| {});
    assert!(
        result.is_err_and(|error| error.kind() == io::ErrorKind::TimedOut),
        "originally expired native ACK must not authorize host retention"
    );
}

#[test]
fn native_release_within_original_budget_remains_valid() {
    let (mut guardian, mut controller) = UnixStream::pair().expect("own native valid ACK");
    guardian
        .set_nonblocking(true)
        .expect("native release nonblocking");
    controller
        .write_all(b"R")
        .expect("send timely real native R");
    await_ack_release_with_hooks(
        &mut guardian,
        Instant::now() + Duration::from_secs(1),
        || {},
        |_| {},
    )
    .expect("valid native ACK remains permitted inside its original budget");
}
