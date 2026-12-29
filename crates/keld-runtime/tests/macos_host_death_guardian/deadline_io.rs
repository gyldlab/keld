//! Deadline-bound I/O for the integration test controller.
use std::io::{self, BufRead, BufReader};
use std::os::unix::net::UnixStream;
use std::process::{Child, ExitStatus};
use std::thread;
use std::time::{Duration, Instant};

fn timed_out() -> io::Error {
    io::Error::new(io::ErrorKind::TimedOut, "test controller deadline elapsed")
}

pub(super) fn remaining(deadline: Instant) -> io::Result<Duration> {
    deadline
        .checked_duration_since(Instant::now())
        .filter(|duration| !duration.is_zero())
        .ok_or_else(timed_out)
}

// Poll the owned nonblocking connection against one absolute deadline. The
// short backoff only paces an observed WouldBlock; it is not synchronization.
pub(super) fn read_event_before(stream: UnixStream, deadline: Instant) -> io::Result<String> {
    stream.set_nonblocking(true)?;
    let mut reader = BufReader::new(stream);
    let mut line = Vec::new();
    loop {
        remaining(deadline)?;
        let bytes = match reader.fill_buf() {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                thread::park_timeout(Duration::from_millis(1).min(remaining(deadline)?));
                continue;
            }
            Err(error) => return Err(error),
        };
        remaining(deadline)?;
        if bytes.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "incomplete controller event",
            ));
        }
        if let Some(end) = bytes.iter().position(|byte| *byte == b'\n') {
            line.extend_from_slice(&bytes[..=end]);
            break;
        }
        line.extend_from_slice(bytes);
        let count = bytes.len();
        reader.consume(count);
    }
    let event = String::from_utf8(line)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    Ok(event.trim_end().to_owned())
}

// Do not take the child out of its cleanup owner while a wait can still fail.
pub(super) fn wait_child_before(child: &mut Child, deadline: Instant) -> io::Result<ExitStatus> {
    loop {
        remaining(deadline)?;
        if let Some(status) = child.try_wait()? {
            remaining(deadline)?;
            return Ok(status);
        }
        thread::park_timeout(Duration::from_millis(1).min(remaining(deadline)?));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::process::{Command, Stdio};
    use std::sync::mpsc;

    #[test]
    fn complete_controller_event_succeeds() {
        let (reader, mut writer) = UnixStream::pair().expect("fixture socket pair");
        writer
            .write_all(b"ordinary event\n")
            .expect("write fixture event");
        assert_eq!(
            read_event_before(reader, Instant::now() + Duration::from_secs(5))
                .expect("read complete fixture event"),
            "ordinary event"
        );
    }

    #[test]
    fn incomplete_controller_event_reports_eof() {
        let (reader, mut writer) = UnixStream::pair().expect("fixture socket pair");
        writer
            .write_all(b"ordinary event")
            .expect("write fixture fragment");
        drop(writer);
        let error = read_event_before(reader, Instant::now() + Duration::from_secs(5))
            .expect_err("incomplete event is not a completed read");
        assert_eq!(error.kind(), io::ErrorKind::UnexpectedEof);
    }

    #[test]
    fn idle_controller_read_has_a_deadline() {
        let (reader, writer) = UnixStream::pair().expect("fixture socket pair");
        let (send, receive) = mpsc::channel();
        let worker = thread::spawn(move || {
            let result = read_event_before(reader, Instant::now() + Duration::from_millis(100));
            let _ = send.send(result);
        });
        // Closing the peer makes even a failed timeout implementation leave
        // its blocking read before this fixture joins the worker.
        let result = receive.recv_timeout(Duration::from_secs(5));
        drop(writer);
        worker.join().expect("join fixture reader");
        let error = result
            .expect("reader returned within fixture bound")
            .expect_err("idle read must time out");
        assert_eq!(error.kind(), io::ErrorKind::TimedOut);
    }

    #[test]
    fn owned_child_wait_times_out_then_observes_normal_exit() {
        let mut child = Command::new("/bin/cat")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn ordinary fixture child");
        let input = child.stdin.take().expect("fixture input");
        let (send, receive) = mpsc::channel();
        let worker = thread::spawn(move || {
            let result = wait_child_before(&mut child, Instant::now() + Duration::from_millis(100));
            let _ = send.send(result);
            // The parent closes stdin after recording the first observation.
            let exit = wait_child_before(&mut child, Instant::now() + Duration::from_secs(10));
            if exit.is_err() {
                let _ = child.kill();
                let _ = child.wait();
            }
            exit
        });
        let first = receive.recv_timeout(Duration::from_secs(5));
        drop(input);
        let exit = worker.join().expect("join fixture child owner");
        let error = first
            .expect("child wait returned within fixture bound")
            .expect_err("child waiting for input must time out");
        assert_eq!(error.kind(), io::ErrorKind::TimedOut);
        assert!(exit.expect("observe normal fixture exit").success());
    }
}
