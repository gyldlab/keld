//! Renderer beacon observation, deadline activation and explicit worker completion.

use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::process::Child;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use crate::support::process::exited_child_output;
use crate::windows_renderer_http::{
    PendingRendererRequest, RendererRequestRead, accept_renderer_connection,
    read_renderer_request_line,
};
use crate::{DARK_BG, PRODUCT_DEADLINE, PRODUCT_TITLE, RENDERER_ACCEPT_POLL, startup_kill_switch};

pub(crate) struct RendererBeacon {
    observed: mpsc::Receiver<Result<(), String>>,
    worker: thread::JoinHandle<()>,
    activate_deadline: mpsc::Sender<Instant>,
}

/// A nonblocking snapshot taken only when the surrounding startup has failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BeaconFailureObservation {
    Pending,
    Succeeded,
    Failed,
    Disconnected,
}

impl BeaconFailureObservation {
    pub(crate) fn message(self) -> &'static str {
        match self {
            Self::Pending => "renderer beacon worker result not yet published",
            Self::Succeeded => "renderer beacon worker reported success",
            Self::Failed => "renderer beacon worker reported an error (details withheld)",
            Self::Disconnected => "renderer beacon worker ended without a result",
        }
    }
}

impl RendererBeacon {
    /// Inspect only an already-published result; dropping preserves the original
    /// failure cleanup and does not activate a deadline or join the worker.
    pub(crate) fn observe_on_failure(self) -> BeaconFailureObservation {
        match self.observed.try_recv() {
            Ok(Ok(())) => BeaconFailureObservation::Succeeded,
            Ok(Err(_)) => BeaconFailureObservation::Failed,
            Err(mpsc::TryRecvError::Empty) => BeaconFailureObservation::Pending,
            Err(mpsc::TryRecvError::Disconnected) => BeaconFailureObservation::Disconnected,
        }
    }
}

pub(crate) fn catch_beacon_failure<T>(
    beacon: &mut Option<RendererBeacon>,
    run: impl FnOnce(&mut Option<RendererBeacon>) -> T,
) -> (std::thread::Result<T>, Option<BeaconFailureObservation>) {
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(beacon)));
    let observation = if result.is_err() {
        beacon.take().map(RendererBeacon::observe_on_failure)
    } else {
        None
    };
    (result, observation)
}

pub(crate) fn write_beacon_failure(
    sink: &mut impl Write,
    observation: BeaconFailureObservation,
) -> std::io::Result<()> {
    writeln!(sink, "KELD-BEACON-ON-FAILURE: {}", observation.message())
}

pub(crate) fn finish_beacon_failure<W: Write>(
    failure: Box<dyn std::any::Any + Send>,
    beacon: Option<BeaconFailureObservation>,
    cleanup: impl FnOnce(),
    open_sink: impl FnOnce() -> W,
) -> ! {
    cleanup();
    if let Some(beacon) = beacon
        && let Err(_report_error) = write_beacon_failure(&mut open_sink(), beacon)
    {
        // A broken diagnostic sink cannot deliver its own error. Cleanup is
        // complete and the original panic remains the primary failure.
    }
    std::panic::resume_unwind(failure);
}

pub(crate) fn spawn_renderer_beacon(listener: TcpListener) -> RendererBeacon {
    let (observed_tx, observed) = mpsc::channel();
    let (activate_deadline, deadline_rx) = mpsc::channel();
    let worker = thread::spawn(move || {
        let result = serve_renderer_beacon_loop(&listener, &deadline_rx);
        let _ = observed_tx.send(result);
    });
    RendererBeacon {
        observed,
        worker,
        activate_deadline,
    }
}

/// Awaits the beacon of a renderer whose session is already `Ready`.
pub(crate) fn expect_renderer_beacon(beacon: RendererBeacon, context: &str) {
    try_expect_renderer_beacon(beacon, PRODUCT_DEADLINE, context)
        .unwrap_or_else(|error| panic!("{error}"));
}

/// Awaits the beacon under `kill_switch`: `PRODUCT_DEADLINE` once the session is
/// `Ready`, or `startup_kill_switch` while the beacon still waits on the startup.
pub(crate) fn try_expect_renderer_beacon(
    beacon: RendererBeacon,
    kill_switch: Duration,
    context: &str,
) -> Result<(), String> {
    let RendererBeacon {
        observed,
        worker,
        activate_deadline,
    } = beacon;
    let deadline = Instant::now() + kill_switch;
    let _ = activate_deadline.send(deadline);
    let remaining = deadline
        .checked_duration_since(Instant::now())
        .unwrap_or_default();
    let initial_result = observed.recv_timeout(remaining);
    finish_renderer_beacon(&observed, worker, initial_result, context)
}

pub(crate) fn finish_renderer_beacon(
    observed: &mpsc::Receiver<Result<(), String>>,
    worker: thread::JoinHandle<()>,
    initial_result: Result<Result<(), String>, mpsc::RecvTimeoutError>,
    context: &str,
) -> Result<(), String> {
    worker
        .join()
        .map_err(|_| format!("{context}: beacon worker panicked"))?;
    let result = match initial_result {
        Ok(result) => result,
        Err(receive_error) => match observed.try_recv() {
            Ok(Err(error)) => Err(error),
            Ok(Ok(())) | Err(mpsc::TryRecvError::Empty | mpsc::TryRecvError::Disconnected) => {
                return Err(format!(
                    "{context}: beacon worker did not report: {receive_error}"
                ));
            }
        },
    };
    result.map_err(|error| format!("{context}: {error}"))
}

pub(crate) fn serve_renderer_beacon_until(
    listener: &TcpListener,
    deadline: Instant,
) -> Result<(), String> {
    let (deadline_tx, deadline_rx) = mpsc::channel();
    deadline_tx
        .send(deadline)
        .expect("activate fixed renderer beacon deadline");
    serve_renderer_beacon_loop(listener, &deadline_rx)
}

fn serve_renderer_beacon_loop(
    listener: &TcpListener,
    deadline_rx: &mpsc::Receiver<Instant>,
) -> Result<(), String> {
    serve_renderer_beacon_loop_with_clock(listener, deadline_rx, Instant::now)
}

pub(crate) fn serve_renderer_beacon_loop_with_clock(
    listener: &TcpListener,
    deadline_rx: &mpsc::Receiver<Instant>,
    mut now: impl FnMut() -> Instant,
) -> Result<(), String> {
    listener
        .set_nonblocking(true)
        .map_err(|error| format!("set renderer beacon listener nonblocking: {error}"))?;
    let mut pending = Vec::<PendingRendererRequest>::new();
    let mut deadline = None;

    loop {
        if deadline.is_none() {
            match deadline_rx.try_recv() {
                Ok(activated) => deadline = Some(activated),
                Err(mpsc::TryRecvError::Empty) => {}
                Err(mpsc::TryRecvError::Disconnected) => {
                    return Err("renderer beacon deadline owner ended before awaiting".to_owned());
                }
            }
        }
        let remaining = deadline
            .map(|deadline| renderer_beacon_remaining(deadline, now(), BeaconPhase::IntakeWait))
            .transpose()?;

        let mut index = 0;
        while index < pending.len() {
            let request = {
                let PendingRendererRequest { stream, request } = &mut pending[index];
                read_renderer_request_line(request, |buffer| stream.read(buffer))
            }?;
            match request {
                RendererRequestRead::Pending => index += 1,
                RendererRequestRead::Empty => {
                    pending.swap_remove(index);
                }
                RendererRequestRead::Complete(request) => {
                    let mut matched = pending.swap_remove(index);
                    if !request.starts_with(b"GET /ready.png ") {
                        return Err(format!(
                            "renderer requested an unexpected beacon: {}",
                            String::from_utf8_lossy(&request)
                        ));
                    }
                    matched.stream.set_nonblocking(false).map_err(|error| {
                        format!("set renderer beacon reply stream blocking: {error}")
                    })?;
                    let write_timeout = deadline
                        .map(|deadline| {
                            renderer_beacon_remaining(deadline, now(), BeaconPhase::ReplyWrite)
                        })
                        .transpose()?
                        .unwrap_or(PRODUCT_DEADLINE);
                    matched
                        .stream
                        .set_write_timeout(Some(write_timeout))
                        .map_err(|error| format!("set renderer beacon write deadline: {error}"))?;
                    matched
                        .stream
                        .write_all(
                            b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                        )
                        .map_err(|error| format!("reply renderer beacon: {error}"))?;
                    return Ok(());
                }
            }
        }

        if accept_renderer_connection(listener, &mut pending, "renderer beacon")? {
            continue;
        }

        // This only backs off the nonblocking kernel poll; socket readiness
        // and the parent-activated absolute deadline remain the observables.
        thread::park_timeout(remaining.map_or(RENDERER_ACCEPT_POLL, |remaining| {
            remaining.min(RENDERER_ACCEPT_POLL)
        }));
    }
}

/// Which wait an absolute beacon deadline elapsed in; it owns the error wording.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BeaconPhase {
    /// Accepting and reading connections until the exact request arrives.
    IntakeWait,
    /// The exact request matched; writing its reply.
    ReplyWrite,
}

pub(crate) fn renderer_beacon_remaining(
    deadline: Instant,
    now: Instant,
    phase: BeaconPhase,
) -> Result<Duration, String> {
    deadline
        .checked_duration_since(now)
        .filter(|remaining| !remaining.is_zero())
        .ok_or_else(|| {
            match phase {
                BeaconPhase::IntakeWait => {
                    "renderer beacon deadline elapsed before the exact request; phase=intake_wait"
                }
                BeaconPhase::ReplyWrite => {
                    "renderer beacon deadline elapsed before replying to the exact request; phase=reply_write"
                }
            }
            .to_owned()
        })
}

/// A renderer subresource connection, accepted and never answered. While it is
/// held the document's `onload` cannot run, and `WebView2` raises
/// `NavigationCompleted` (which drives `Ready`) only after `onload`, so the
/// initial window cannot become `Ready`. The listener lives until release, so a
/// request on a later connection waits unanswered too.
pub(crate) struct HeldRendererRequest {
    pub(crate) port: u16,
    connected: mpsc::Receiver<bool>,
    release: mpsc::Sender<()>,
    worker: Option<thread::JoinHandle<()>>,
}

impl HeldRendererRequest {
    pub(crate) fn bind() -> Self {
        let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind held renderer");
        listener
            .set_nonblocking(true)
            .expect("nonblocking held renderer");
        let port = listener.local_addr().expect("held renderer address").port();
        let (connected_tx, connected) = mpsc::channel();
        let (release, release_rx) = mpsc::channel::<()>();
        let worker = thread::spawn(move || {
            // Tuple fields drop in order, even when the worker exits before accepting.
            let resources = (listener, connected_tx);
            let accepted = loop {
                match resources.0.accept() {
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        // The release channel wakes an idle accept immediately; the poll
                        // only bounds observation of a newly queued connection.
                        match release_rx.recv_timeout(RENDERER_ACCEPT_POLL) {
                            Err(mpsc::RecvTimeoutError::Timeout) => {}
                            Ok(()) | Err(mpsc::RecvTimeoutError::Disconnected) => return,
                        }
                    }
                    result => break result,
                }
            };
            let _ = resources.1.send(accepted.is_ok());
            let _ = release_rx.recv();
            drop((accepted, resources));
        });
        Self {
            port,
            connected,
            release,
            worker: Some(worker),
        }
    }

    /// Writes `project`'s renderer: the product page with one image on this
    /// held listener.
    pub(crate) fn write_index(&self, project: &Path) {
        fs::write(
            project.join("index.html"),
            format!(
                "<!doctype html>{DARK_BG}<title>{PRODUCT_TITLE}</title><img src=\"http://127.0.0.1:{}/held.png\">\n",
                self.port
            ),
        )
        .expect("write held renderer");
    }

    /// Waits for the renderer's first connection under `startup_kill_switch`,
    /// which bounds the `WebView2` startup that makes it, and reports the host's
    /// output at once if the host exits first. The connection proves the window
    /// exists and its first navigation is in flight.
    pub(crate) fn await_connection(&self, child: &mut Child) {
        let deadline = Instant::now() + startup_kill_switch();
        loop {
            match self.connected.recv_timeout(RENDERER_ACCEPT_POLL) {
                Ok(accepted) => {
                    assert!(accepted, "held renderer accept failed");
                    return;
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => panic!("held renderer worker ended"),
            }
            if let Some(status) = child
                .try_wait()
                .expect("observe host before held connection")
            {
                panic!(
                    "host exited before its renderer connected to the held resource: {status}\n{}",
                    exited_child_output(child)
                );
            }
            assert!(
                Instant::now() < deadline,
                "renderer did not connect to the held resource"
            );
        }
    }

    /// Answers nothing: closes the held connection and joins the worker.
    pub(crate) fn release(mut self) {
        self.stop().expect("held renderer worker joins");
    }

    fn stop(&mut self) -> thread::Result<()> {
        let Some(worker) = self.worker.take() else {
            return Ok(());
        };
        let _ = self.release.send(());
        worker.join()
    }
}

impl Drop for HeldRendererRequest {
    fn drop(&mut self) {
        // Also cancel a pre-connect worker during unwind. Never double-panic.
        let _ = self.stop();
    }
}

#[cfg(test)]
mod held_renderer_tests {
    use super::HeldRendererRequest;
    use std::{io::Read, net::TcpStream, sync::mpsc, time::Duration};

    #[test]
    fn dropping_before_connection_releases_listener() {
        let mut held = HeldRendererRequest::bind();
        let connected = std::mem::replace(&mut held.connected, mpsc::channel().1);
        drop(held);
        assert_eq!(
            connected.try_recv(),
            Err(mpsc::TryRecvError::Disconnected),
            "held renderer worker still owns its listener witness after drop"
        );
    }

    #[test]
    fn connected_request_stays_held_until_release() {
        let held = HeldRendererRequest::bind();
        let mut peer = TcpStream::connect(("127.0.0.1", held.port)).expect("connect held peer");
        assert_eq!(
            held.connected.recv_timeout(Duration::from_secs(2)),
            Ok(true)
        );
        peer.set_nonblocking(true).expect("nonblocking peer");
        let mut byte = [0];
        assert_eq!(
            peer.read(&mut byte).expect_err("peer is still held").kind(),
            std::io::ErrorKind::WouldBlock
        );
        held.release();
        peer.set_nonblocking(false).expect("blocking peer");
        peer.set_read_timeout(Some(Duration::from_secs(2)))
            .expect("EOF deadline");
        assert_eq!(peer.read(&mut byte).expect("released peer EOF"), 0);
    }
}

#[cfg(test)]
#[path = "renderer/failure_observation_tests.rs"]
mod failure_observation_tests;
