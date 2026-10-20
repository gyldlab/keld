//! Existing macOS descriptor census binds one connected application socket pair.
use crate::support::unix_descriptors::{UnixDescriptor, unix_descriptors};
use std::collections::BTreeSet;
use std::io::Write as _;

pub(super) fn assert_single_application_link(host: u32, bun: u32, endpoint: &str) {
    let host_rows = unix_descriptors(host);
    let bun_rows = unix_descriptors(bun);
    // Keep detailed descriptor identities in memory for the real OS check.
    // A failure log must never echo a private endpoint, PID or socket token.
    let _ = writeln!(
        std::io::stderr().lock(),
        "{}",
        safe_socket_census_counts(host_rows.len(), bun_rows.len())
    );
    // Bound listeners and accepted FD clones can share a pathname. A Bun
    // connected-peer identity selects the actual host socket object instead.
    let pairs = application_socket_pairs(&host_rows, &bun_rows, endpoint);
    let _ = writeln!(
        std::io::stderr().lock(),
        "{}",
        safe_socket_pair_count(pairs.len())
    );
    assert!(pairs.len() == 1, "one connected application socket pair");
    let (server_socket, client_socket) = pairs.first().expect("one actual connected pair");
    let client_peer = format!("->{server_socket}");
    for row in bun_rows.iter().filter(|row| &row.socket == client_socket) {
        assert!(
            row.identity == client_peer,
            "client FD clone changed its connected peer"
        );
    }
    for row in host_rows.iter().filter(|row| &row.socket == server_socket) {
        if let Some(peer) = row.identity.strip_prefix("->") {
            assert!(peer == client_socket, "host connected-peer symmetry");
        } else {
            assert!(
                row.identity == endpoint,
                "accepted host socket lost the declared endpoint"
            );
        }
    }
}

fn application_socket_pairs(
    host_rows: &[UnixDescriptor],
    bun_rows: &[UnixDescriptor],
    endpoint: &str,
) -> BTreeSet<(String, String)> {
    let mut pairs = BTreeSet::new();
    for client in bun_rows {
        if let Some(peer) = client.identity.strip_prefix("->")
            && host_rows
                .iter()
                .any(|server| server.socket == peer && server.identity == endpoint)
        {
            pairs.insert((peer.to_owned(), client.socket.clone()));
        }
    }
    pairs
}

/// Only numeric cardinalities pass into this diagnostic formatter. No source
/// endpoint, PID or descriptor identity is available to accidentally print.
fn safe_socket_census_counts(host_rows: usize, bun_rows: usize) -> String {
    format!("KELD_KEL140_APPLICATION_SOCKET_CENSUS host_count={host_rows} bun_count={bun_rows}")
}

fn safe_socket_pair_count(pairs: usize) -> String {
    format!("KELD_KEL140_APPLICATION_SOCKET_PAIRS matching_count={pairs}")
}

#[cfg(test)]
mod log_privacy_tests {
    use super::{safe_socket_census_counts, safe_socket_pair_count};

    #[test]
    fn socket_census_uses_cardinalities_not_raw_descriptors() {
        assert!(
            safe_socket_census_counts(2, 3)
                == "KELD_KEL140_APPLICATION_SOCKET_CENSUS host_count=2 bun_count=3",
            "socket census formatting must use counts only"
        );
        assert!(
            safe_socket_pair_count(1) == "KELD_KEL140_APPLICATION_SOCKET_PAIRS matching_count=1",
            "socket pair count formatting must remain private"
        );
    }
}
