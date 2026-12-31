//! Independent EOF witness with its retained descriptor lifetime.
use super::{
    EVENT_DEADLINE, Instant, NEXT_PATH_ID, Ordering, Path, PathBuf, Read, UnixListener, UnixStream,
    Write, fs, thread,
};

const EOF_WITNESS_RECORD: &[u8] = b"EOF_OBSERVED\n";

pub(super) struct EofWitness {
    listener: UnixListener,
    path: PathBuf,
    stream: Option<UnixStream>,
}

impl EofWitness {
    pub(super) fn bind(control: &Path) -> Self {
        let id = NEXT_PATH_ID.fetch_add(1, Ordering::Relaxed);
        let path = control.with_extension(format!("eof-{id}.sock"));
        let listener = UnixListener::bind(&path).expect("bind EOF witness socket");
        listener
            .set_nonblocking(true)
            .expect("make EOF witness socket nonblocking");
        Self {
            listener,
            path,
            stream: None,
        }
    }

    pub(super) fn path(&self) -> &Path {
        &self.path
    }

    pub(super) fn accept_before(&mut self, deadline: Instant) {
        self.accept_before_with_hook(deadline, Instant::now, |_| {});
    }

    // Normal callers use real time. The test advances its clock only after a
    // genuine successful accept to exercise the post-accept check.
    fn accept_before_with_hook(
        &mut self,
        deadline: Instant,
        now: impl Fn() -> Instant,
        mut after_native_accept: impl FnMut(&UnixStream),
    ) {
        loop {
            assert!(now() < deadline, "EOF witness accept deadline expired");
            match self.listener.accept() {
                Ok((stream, _)) => {
                    after_native_accept(&stream);
                    // Accept can succeed after the original budget expires;
                    // no accepted stream becomes proof of timely readiness.
                    assert!(now() < deadline, "EOF witness accept deadline expired");
                    self.stream = Some(stream);
                    return;
                }
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::yield_now();
                }
                Err(error) => panic!("accept EOF witness: {error}"),
            }
        }
    }

    pub(super) fn assert_no_eof_observed(&mut self) {
        let stream = self.stream.as_mut().expect("connected EOF witness");
        stream
            .set_nonblocking(true)
            .expect("make EOF witness read nonblocking");
        let mut byte = [0_u8; 1];
        match stream.read(&mut byte) {
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {}
            Ok(0) => panic!("EOF witness peer exited before observing app-link EOF"),
            Ok(_) => panic!("leaked app-link descriptor did not suppress the EOF witness"),
            Err(error) => panic!("read EOF witness negative control: {error}"),
        }
        stream
            .set_nonblocking(false)
            .expect("restore blocking EOF witness read");
    }

    pub(super) fn await_eof_observed(&mut self) {
        let stream = self.stream.as_mut().expect("connected EOF witness");
        read_eof_record_before(stream, Instant::now() + EVENT_DEADLINE)
            .expect("read independently witnessed EOF");
    }

    pub(super) fn release_link_eof_report(&mut self) {
        self.stream
            .as_mut()
            .expect("connected EOF witness")
            .write_all(b"R")
            .expect("release peer LINK_EOF report");
    }
}

// One original deadline covers every byte, including the final newline.
// This uses the same persistent connection as the peer's later release byte;
// reading beyond the frame would consume unrelated protocol data.
fn read_eof_record_before(stream: &mut UnixStream, deadline: Instant) -> std::io::Result<()> {
    read_eof_record_before_with_would_block(stream, deadline, || {})
}

fn read_eof_record_before_with_would_block(
    stream: &mut UnixStream,
    deadline: Instant,
    mut on_would_block: impl FnMut(),
) -> std::io::Result<()> {
    use std::io::{Error, ErrorKind};
    stream.set_nonblocking(true)?;
    let result = (|| {
        let mut line = Vec::with_capacity(EOF_WITNESS_RECORD.len());
        loop {
            if Instant::now() >= deadline {
                return Err(Error::new(
                    ErrorKind::TimedOut,
                    "EOF witness exceeded phase deadline",
                ));
            }
            let mut byte = [0_u8; 1];
            match stream.read(&mut byte) {
                Ok(1) => {
                    if Instant::now() >= deadline {
                        return Err(Error::new(ErrorKind::TimedOut, "late EOF witness byte"));
                    }
                    if line.len() == EOF_WITNESS_RECORD.len() {
                        return Err(Error::new(
                            ErrorKind::InvalidData,
                            "EOF witness line too long",
                        ));
                    }
                    line.push(byte[0]);
                    if byte[0] == b'\n' {
                        let text = std::str::from_utf8(&line)
                            .map_err(|error| Error::new(ErrorKind::InvalidData, error))?;
                        return if text.as_bytes() == EOF_WITNESS_RECORD {
                            Ok(())
                        } else {
                            Err(Error::new(
                                ErrorKind::InvalidData,
                                "unexpected EOF witness record",
                            ))
                        };
                    }
                }
                Ok(0) => {
                    return Err(Error::new(
                        ErrorKind::UnexpectedEof,
                        "EOF witness closed before newline",
                    ));
                }
                Err(error)
                    if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted) =>
                {
                    if error.kind() == ErrorKind::WouldBlock {
                        on_would_block();
                        let remaining = deadline.saturating_duration_since(Instant::now());
                        #[allow(
                            clippy::disallowed_methods,
                            reason = "bounded poll: every pass checks an explicit deadline"
                        )]
                        thread::sleep(std::time::Duration::from_millis(1).min(remaining));
                    } else {
                        thread::yield_now();
                    }
                }
                Err(error) => return Err(error),
                Ok(_) => unreachable!("one-byte EOF witness read"),
            }
        }
    })();
    // Restore the expected blocking mode even when framing/timeout fails.
    stream.set_nonblocking(false)?;
    result
}

impl Drop for EofWitness {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

#[cfg(test)]
mod tests {
    use super::super::support::Fixture;
    use super::*;
    use std::panic::{AssertUnwindSafe, catch_unwind};
    use std::time::Duration;

    #[test]
    fn already_queued_eof_peer_cannot_bypass_expired_accept_deadline() {
        let fixture = Fixture::new();
        let mut witness = EofWitness::bind(&fixture.control);
        let _peer = UnixStream::connect(witness.path()).expect("queue real private EOF peer");
        // A successful native accept after this fixed original deadline must
        // NOT turn expired custody proof into a false readiness success.
        let expired = Instant::now()
            .checked_sub(Duration::from_millis(1))
            .expect("monotonic clock permits short negative test offset");
        let outcome = catch_unwind(AssertUnwindSafe(|| witness.accept_before(expired)));
        let panic = outcome.expect_err("expired queued witness must be refused");
        let detail = panic
            .downcast_ref::<String>()
            .map(String::as_str)
            .or_else(|| panic.downcast_ref::<&str>().copied())
            .unwrap_or("non-string panic");
        assert!(
            detail.contains("EOF witness accept deadline expired"),
            "expired native connection was not rejected by original deadline: {detail}"
        );
        assert!(
            witness.stream.is_none(),
            "expired connection must not become an accepted EOF witness"
        );
    }

    #[test]
    fn timely_native_accept_cannot_cross_original_deadline_before_storage() {
        let fixture = Fixture::new();
        let mut witness = EofWitness::bind(&fixture.control);
        let mut peer = UnixStream::connect(witness.path()).expect("queue real native EOF peer");
        peer.write_all(b"W").expect("write accepted peer witness");
        let before = Instant::now();
        let deadline = before + Duration::from_secs(1);
        let now = std::cell::Cell::new(before);
        let mut accepted = 0;
        let outcome = catch_unwind(AssertUnwindSafe(|| {
            witness.accept_before_with_hook(
                deadline,
                || now.get(),
                |stream| {
                    accepted += 1;
                    // The callback runs only after the actual UnixListener::accept
                    // succeeded. Read a real byte from that accepted socket so a
                    // mock receipt cannot make this oracle pass.
                    let mut accepted_stream =
                        stream.try_clone().expect("clone owned accepted stream");
                    let mut receipt = [0_u8; 1];
                    accepted_stream
                        .read_exact(&mut receipt)
                        .expect("read peer's actual native receipt");
                    assert_eq!(receipt, *b"W");
                    now.set(deadline);
                },
            );
        }));
        assert_eq!(
            accepted, 1,
            "must exercise one actual successful native accept"
        );
        let panic = outcome.expect_err("late post-accept fence must reject accepted peer");
        let detail = panic
            .downcast_ref::<String>()
            .map(String::as_str)
            .or_else(|| panic.downcast_ref::<&str>().copied())
            .unwrap_or("non-string panic");
        assert!(
            detail.contains("EOF witness accept deadline expired"),
            "expected post-accept deadline refusal after native success: {detail}"
        );
        assert!(
            witness.stream.is_none(),
            "expired native accept cannot be promoted into EOF witness custody"
        );
    }

    #[test]
    fn nonblocking_eof_witness_waits_for_observed_eof_and_preserves_release() {
        let fixture = super::super::support::Fixture::new();
        let mut witness = EofWitness::bind(&fixture.control);
        let mut peer = UnixStream::connect(witness.path()).expect("connect real witness peer");
        let (app_link_owner, mut app_link_peer) =
            UnixStream::pair().expect("independent EOF source");
        peer.set_read_timeout(Some(EVENT_DEADLINE))
            .expect("bound release wait");
        app_link_peer
            .set_read_timeout(Some(EVENT_DEADLINE))
            .expect("bound independent EOF wait");
        witness.accept_before(Instant::now() + EVENT_DEADLINE);
        let stream = witness.stream.as_mut().expect("accepted witness stream");
        stream
            .set_nonblocking(true)
            .expect("force initial nonblocking mode");
        let peer_thread = thread::spawn(move || -> std::io::Result<[u8; 1]> {
            let mut byte = [0_u8; 1];
            assert_eq!(app_link_peer.read(&mut byte)?, 0, "genuine independent EOF");
            peer.write_all(b"EOF_OBSERVED\n")?;
            peer.read_exact(&mut byte)?;
            Ok(byte)
        });
        let mut app_link_owner = Some(app_link_owner);
        let mut observed_would_block = false;
        let deadline = Instant::now() + EVENT_DEADLINE;
        let result = read_eof_record_before_with_would_block(stream, deadline, || {
            // The peer cannot observe EOF or send its record before this actual
            // empty read. No scheduling delay or prebuffered record proves retry.
            observed_would_block = true;
            drop(app_link_owner.take());
        });
        let completed_before_deadline = Instant::now() < deadline;
        drop(app_link_owner);
        if result.is_ok() {
            witness.release_link_eof_report();
        } else {
            // Bound and join the peer even when a negative control rejects early.
            witness.stream.take();
        }
        let peer_result = peer_thread.join().expect("join owned witness peer");
        result.expect("nonblocking witness must wait for the genuine record");
        assert!(
            observed_would_block,
            "reader must encounter the empty stream"
        );
        assert!(
            completed_before_deadline,
            "record must use the original deadline"
        );
        assert_eq!(peer_result.expect("peer receives release"), *b"R");
    }

    #[test]
    fn oversized_unterminated_eof_witness_is_rejected_before_peer_closes() {
        let (mut reader, mut writer) = UnixStream::pair().expect("owned native witness pair");
        writer
            .write_all(&vec![b'X'; EOF_WITNESS_RECORD.len() + 1])
            .expect("write maximum plus one without newline");
        let result =
            read_eof_record_before(&mut reader, Instant::now() + Duration::from_millis(100));
        // Keep the peer alive through the read so EOF and final-string mismatch
        // cannot substitute for the length guard's InvalidData rejection.
        assert_eq!(
            result.expect_err("oversized unterminated record").kind(),
            std::io::ErrorKind::InvalidData,
        );
        writer
            .write_all(b"Q")
            .expect("peer remains open through verdict");
    }

    #[test]
    fn fragmented_eof_witness_cannot_renew_original_deadline() {
        let (mut reader, mut writer) = UnixStream::pair().expect("real native witness pair");
        // The peer drips genuine record bytes well within each individual
        // read timeout but finishes after the single original phase budget.
        let deadline = Instant::now() + Duration::from_millis(75);
        let peer = thread::spawn(move || {
            for byte in b"EOF_OBSERVED\n" {
                writer.write_all(&[*byte]).expect("drip witness byte");
                #[allow(
                    clippy::disallowed_methods,
                    reason = "drips input more slowly than the deadline under test"
                )]
                thread::sleep(Duration::from_millis(20));
            }
        });
        let result = read_eof_record_before(&mut reader, deadline);
        peer.join().expect("test-owned slow witness peer joined");
        assert_eq!(
            result
                .expect_err("drip cannot renew the phase deadline")
                .kind(),
            std::io::ErrorKind::TimedOut,
        );
    }

    #[test]
    fn native_eof_witness_requires_exact_utf8_newline_and_bounded_length() {
        use std::io::ErrorKind;
        for payload in [
            b"EOF_OBSERVED".as_slice(),
            b"EOF_OBSERVEDX\n".as_slice(),
            b"EOF_\xff\n".as_slice(),
        ] {
            let (mut reader, mut writer) = UnixStream::pair().expect("owned native witness pair");
            writer
                .write_all(payload)
                .expect("write controlled invalid witness");
            drop(writer);
            let error =
                read_eof_record_before(&mut reader, Instant::now() + Duration::from_secs(1))
                    .expect_err("invalid or truncated EOF witness must be refused");
            assert!(
                matches!(
                    error.kind(),
                    ErrorKind::InvalidData | ErrorKind::UnexpectedEof
                ),
                "unexpected invalid-frame reason: {error}"
            );
        }

        let (mut reader, mut writer) = UnixStream::pair().expect("owned valid witness pair");
        writer.write_all(b"EOF_").expect("write first fragment");
        writer
            .write_all(b"OBSERVED\n")
            .expect("write final newline");
        read_eof_record_before(&mut reader, Instant::now() + Duration::from_secs(1))
            .expect("exact fragmented UTF-8 record must succeed");
        reader
            .write_all(b"R")
            .expect("preserve persistent release channel");
        let mut release = [0_u8; 1];
        writer
            .read_exact(&mut release)
            .expect("peer receives release byte");
        assert_eq!(release, *b"R");
    }
}
