//! Failure-first real Unix socket oracles for one original retained-ACK cut clock.
//! No simulated event is used: the listener accepts an actual kernel peer and
//! the exact LF is read by the code whose post-read fence the test protects.
use super::{assert_deadline_panic, receive_event, receive_event_with_hooks};
use std::io::Write as _;
use std::os::unix::net::{UnixListener, UnixStream};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::thread;
use std::time::{Duration, Instant};

#[test]
fn native_late_lf_after_timely_precheck_cannot_complete_retained_ack_receipt() {
    const PREFIX: &[u8] = b"RETAINED 123 456";
    let root = tempfile::tempdir_in("/tmp").expect("own native event socket");
    let socket = root.path().join("retained-ack.sock");
    let listener = UnixListener::bind(&socket).expect("own native event listener");
    listener.set_nonblocking(true).expect("bound native accept");
    let mut peer = UnixStream::connect(&socket).expect("own event peer");
    peer.write_all(PREFIX)
        .expect("queue prefix without final LF");

    let deadline = Instant::now() + Duration::from_millis(250);
    let mut prechecked = None;
    let mut sent = None;
    let mut native_lf = None;
    let result = catch_unwind(AssertUnwindSafe(|| {
        receive_event_with_hooks(
            &listener,
            deadline,
            |bytes| {
                if bytes == PREFIX.len() && prechecked.is_none() {
                    prechecked = Some(Instant::now());
                    #[allow(
                        clippy::disallowed_methods,
                        reason = "test deliberately crosses the original deadline after a native observation"
                    )]
                    thread::sleep(deadline.saturating_duration_since(Instant::now()));
                    sent = Some(Instant::now());
                    peer.write_all(b"\n").expect("send actual late LF");
                }
            },
            |byte| {
                if byte == b'\n' {
                    native_lf = Some(Instant::now());
                }
            },
        )
    }));
    assert!(prechecked.is_some_and(|at| at < deadline));
    assert!(sent.is_some_and(|at| at >= deadline));
    assert!(native_lf.is_some_and(|at| at >= deadline));
    assert_deadline_panic(
        result,
        "original retained-ACK event deadline expired after native read",
    );
}

#[test]
fn expired_caller_deadline_cannot_accept_already_queued_native_receipt() {
    let root = tempfile::tempdir_in("/tmp").expect("own queued event socket");
    let socket = root.path().join("preexpired.sock");
    let listener = UnixListener::bind(&socket).expect("real native listener");
    listener
        .set_nonblocking(true)
        .expect("real nonblocking accept");
    let mut peer = UnixStream::connect(&socket).expect("queue owned native peer");
    peer.write_all(b"RETAINED 123 456\n")
        .expect("complete kernel-queued receipt");
    let past = Instant::now()
        .checked_sub(Duration::from_millis(1))
        .expect("monotonic native test instant must admit one-millisecond subtraction");
    let result = catch_unwind(AssertUnwindSafe(|| receive_event(&listener, past)));
    drop(peer);
    assert_deadline_panic(
        result,
        "original retained-ACK event deadline expired before native accept",
    );
}

#[test]
fn timely_native_receipt_still_accepted_without_changing_protocol_bytes() {
    let root = tempfile::tempdir_in("/tmp").expect("own valid native event socket");
    let socket = root.path().join("timely.sock");
    let listener = UnixListener::bind(&socket).expect("real valid listener");
    listener
        .set_nonblocking(true)
        .expect("bounded native accept");
    let mut peer = UnixStream::connect(&socket).expect("real valid peer");
    peer.write_all(b"RETAINED 123 456\n")
        .expect("send native valid receipt");
    let (accepted, receipt) = receive_event(&listener, Instant::now() + Duration::from_secs(1));
    assert_eq!(receipt, "RETAINED 123 456");
    drop(accepted);
    drop(peer);
}
