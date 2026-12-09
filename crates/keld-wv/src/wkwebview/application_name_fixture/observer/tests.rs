use super::{Duration, Instant, UaObservation, json, mpsc};
use std::io::{Read as _, Write as _};
use std::net::TcpStream;

const TEST_LIMIT: Duration = Duration::from_secs(5);

fn fixture(deadline: Instant) -> (UaObservation, mpsc::Receiver<()>) {
    let (sender, wakes) = mpsc::channel();
    let probe = UaObservation::start(deadline, move || {
        let _ = sender.send(());
    })
    .expect("start loopback observer");
    (probe, wakes)
}

fn connect(probe: &UaObservation) -> (TcpStream, &str) {
    let (address, prefix) = probe
        .root
        .strip_prefix("http://")
        .unwrap()
        .split_once('/')
        .unwrap();
    let peer = TcpStream::connect_timeout(&address.parse().unwrap(), TEST_LIMIT).unwrap();
    peer.set_read_timeout(Some(TEST_LIMIT)).unwrap();
    peer.set_write_timeout(Some(TEST_LIMIT)).unwrap();
    (peer, prefix)
}

#[test]
fn pending_loopback_observation_retires_at_fixture_deadline() {
    let (mut probe, wakes) = fixture(Instant::now() + Duration::from_millis(250));
    // The connected fixture client waits for a result; it sends no further bytes.
    let (_pending_client, _) = connect(&probe);
    // Less than the independent two-second idle timeout, with a full second
    // of scheduling margin beyond the fixture's own budget.
    wakes
        .recv_timeout(Duration::from_millis(1250))
        .expect("worker reported its terminal result");
    let error = probe.observe().expect_err("no observation was submitted");
    assert!(
        error.to_string().contains("observer deadline expired"),
        "{error}"
    );
    probe.server.finish().expect("join owned observer worker");
}

#[test]
fn early_finish_cancels_and_joins_a_pending_observer() {
    let (mut probe, _wakes) = fixture(Instant::now() + TEST_LIMIT);
    let (_pending_client, _) = connect(&probe);
    probe.server.finish().expect("join owned observer worker");
    let error = probe
        .observe()
        .expect_err("a cancelled observation cannot succeed");
    assert!(error.to_string().contains("observer cancelled"), "{error}");
}

#[test]
fn both_loopback_observations_are_returned_after_worker_cleanup() {
    let (mut probe, wakes) = fixture(Instant::now() + TEST_LIMIT);
    for path in ["ordinary", "managed"] {
        let (mut peer, prefix) = connect(&probe);
        write!(
            peer,
            "GET /{prefix}/{path}?ua=41 HTTP/1.1\r\nUser-Agent: A\r\n\r\n"
        )
        .unwrap();
        let mut reply = String::new();
        peer.read_to_string(&mut reply).unwrap();
        assert!(reply.starts_with("HTTP/1.1 204 "));
        wakes.recv_timeout(TEST_LIMIT).expect("observation ready");
        probe.observe().unwrap();
    }
    let rows = probe.finish().expect("both rows and a joined worker");
    assert_eq!(
        rows,
        ["managed", "ordinary"].map(|path| json!({
            "path": path, "navigator_user_agent": "A", "http_user_agent": "A",
        }))
    );
}
