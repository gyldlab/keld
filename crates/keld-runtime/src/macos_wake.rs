//! One blocking wait for the macOS process owners: a kernel event or a call to `notify`.

use std::io;
use std::os::fd::{AsFd, AsRawFd};
use std::sync::Arc;
use std::sync::mpsc::{SendError, Sender};
use std::time::Duration;

use nix::errno::Errno;
use nix::sys::event::{EvFlags, EventFilter, FilterFlag, KEvent, Kqueue};
use nix::sys::time::TimeSpec;

/// A kernel queue. Darwin does not give it to a child process.
#[derive(Debug)]
pub(crate) struct Wake(Kqueue);

impl Wake {
    pub(crate) fn new() -> io::Result<Arc<Self>> {
        let wake = Self(Kqueue::new()?);
        wake.change(
            0,
            EventFilter::EVFILT_USER,
            EvFlags::EV_CLEAR,
            FilterFlag::empty(),
        )?;
        Ok(Arc::new(wake))
    }

    /// Ends the current [`Self::wait`], or the next one if no thread waits now.
    pub(crate) fn notify(&self) {
        // The queue is open and has this event since `new`, so the call cannot fail.
        let _ = self.change(
            0,
            EventFilter::EVFILT_USER,
            EvFlags::EV_CLEAR,
            FilterFlag::NOTE_TRIGGER,
        );
    }

    /// Reports the exit of `pid` once. `false`: the process already started to exit.
    /// The caller keeps the process unreaped, so the kernel cannot use `pid` again.
    pub(crate) fn watch_exit(&self, pid: u32) -> io::Result<bool> {
        match self.change(
            pid as usize,
            EventFilter::EVFILT_PROC,
            EvFlags::EV_ONESHOT,
            FilterFlag::NOTE_EXIT,
        ) {
            Err(Errno::ESRCH) => Ok(false),
            result => Ok(result.map(|()| true)?),
        }
    }

    /// Ends each wait while `reader` has data or its end of file.
    pub(crate) fn watch_readable(&self, reader: &impl AsFd) -> io::Result<()> {
        let fd = usize::try_from(reader.as_fd().as_raw_fd()).map_err(io::Error::other)?;
        Ok(self.change(
            fd,
            EventFilter::EVFILT_READ,
            EvFlags::empty(),
            FilterFlag::empty(),
        )?)
    }

    /// Waits for one event. Returns the process whose exit it reports. The kernel can
    /// report an exit a moment before the parent can collect the status.
    pub(crate) fn wait(&self, timeout: Option<Duration>) -> io::Result<Option<u32>> {
        let empty = KEvent::new(
            0,
            EventFilter::EVFILT_USER,
            EvFlags::empty(),
            FilterFlag::empty(),
            0,
            0,
        );
        let mut events = [empty; 1];
        let timeout = timeout.map(|timeout| *TimeSpec::from_duration(timeout).as_ref());
        match self.0.kevent(&[], &mut events, timeout) {
            Ok(1) if events[0].filter()? == EventFilter::EVFILT_PROC => {
                Ok(u32::try_from(events[0].ident()).ok())
            }
            Ok(_) | Err(Errno::EINTR) => Ok(None),
            Err(error) => Err(error.into()),
        }
    }

    fn change(
        &self,
        ident: usize,
        filter: EventFilter,
        flags: EvFlags,
        note: FilterFlag,
    ) -> nix::Result<()> {
        let change = KEvent::new(ident, filter, flags | EvFlags::EV_ADD, note, 0, 0);
        self.0.kevent(&[change], &mut [], None).map(drop)
    }
}

/// A channel sender whose receiver waits on a [`Wake`].
pub(crate) struct WakingSender<T> {
    pub(crate) sender: Sender<T>,
    pub(crate) wake: Arc<Wake>,
}

impl<T> WakingSender<T> {
    pub(crate) fn send(&self, value: T) -> Result<(), SendError<T>> {
        let sent = self.sender.send(value);
        self.wake.notify();
        sent
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Command, Stdio};
    use std::time::Instant;

    const NOW: Option<Duration> = Some(Duration::ZERO);
    const DEADLINE: Option<Duration> = Some(Duration::from_secs(10));

    #[test]
    fn one_notify_ends_one_wait() {
        let wake = Wake::new().expect("kernel queue");
        wake.notify();
        let began = Instant::now();
        assert_eq!(wake.wait(DEADLINE).expect("wait"), None);
        assert!(
            began.elapsed() < Duration::from_secs(5),
            "the notify was lost"
        );
        let began = Instant::now();
        let short = Duration::from_millis(50);
        assert_eq!(wake.wait(Some(short)).expect("wait"), None);
        assert!(began.elapsed() >= short, "one notify ended two waits");
    }

    #[test]
    fn an_exit_is_reported_once_and_an_exited_process_is_not_watched() {
        let wake = Wake::new().expect("kernel queue");
        let mut child = Command::new("/bin/cat")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .expect("child");
        assert!(wake.watch_exit(child.id()).expect("watch"));
        assert_eq!(wake.wait(NOW).expect("wait"), None);
        drop(child.stdin.take());
        assert_eq!(wake.wait(DEADLINE).expect("wait"), Some(child.id()));
        assert_eq!(wake.wait(NOW).expect("wait"), None);
        while wake.watch_exit(child.id()).expect("watch") {
            assert_eq!(wake.wait(DEADLINE).expect("wait"), Some(child.id()));
        }
        child.wait().expect("reap");
    }

    #[test]
    fn a_closed_writer_ends_each_wait() {
        let wake = Wake::new().expect("kernel queue");
        let (reader, writer) = std::io::pipe().expect("pipe");
        wake.watch_readable(&reader).expect("watch");
        drop(writer);
        for _ in 0..2 {
            let began = Instant::now();
            assert_eq!(wake.wait(DEADLINE).expect("wait"), None);
            assert!(
                began.elapsed() < Duration::from_secs(5),
                "end of file was lost"
            );
        }
    }
}
