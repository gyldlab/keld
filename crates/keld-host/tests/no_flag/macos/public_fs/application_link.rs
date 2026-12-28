//! Existing macOS descriptor census binds one connected application socket pair.
use crate::support::unix_descriptors::{UnixDescriptor, unix_descriptors};
use std::collections::BTreeSet;
use std::io::Write as _;

pub(super) fn assert_single_application_link(host: u32, bun: u32, endpoint: &str) {
    assert_single_application_link_with(host, bun, endpoint, unix_descriptors);
}

fn assert_single_application_link_with(
    host: u32,
    bun: u32,
    endpoint: &str,
    read: impl Fn(u32) -> Vec<UnixDescriptor>,
) {
    let host_rows = read(host);
    let bun_rows = read(bun);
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
    use super::{
        UnixDescriptor, assert_single_application_link_with, safe_socket_census_counts,
        safe_socket_pair_count,
    };
    use std::{env, process::Command};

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

    #[test]
    fn socket_census_stderr_reports_counts_only() {
        const CHILD: &str = "KELD_APPLICATION_LINK_CENSUS_STDERR_CHILD";
        const HOST: u32 = 4_100_123_456;
        const BUN: u32 = 4_100_654_321;
        const HOST_SOCKET: &str = "0xA123BCA5";
        const BUN_SOCKET: &str = "0xB987CBA5";
        const PRIVATE_DESCRIPTOR: &str = "fixture-private-descriptor";
        const PRIVATE_ENDPOINT: &str = "/private/fixture-census-endpoint.sock";

        if env::var_os(CHILD).is_some() {
            assert_single_application_link_with(HOST, BUN, PRIVATE_ENDPOINT, |pid| {
                let (socket, identity) = match pid {
                    HOST => (HOST_SOCKET, PRIVATE_ENDPOINT.to_owned()),
                    BUN => (BUN_SOCKET, format!("->{HOST_SOCKET}")),
                    _ => panic!("unexpected census fixture process"),
                };
                vec![UnixDescriptor {
                    descriptor: PRIVATE_DESCRIPTOR.to_owned(),
                    socket: socket.to_owned(),
                    identity,
                }]
            });
            return;
        }

        // Run this exact test once in a child to capture both real stderr writes.
        let (_, module) = module_path!().split_once("::").expect("test module path");
        let name = format!("{module}::socket_census_stderr_reports_counts_only");
        let output = Command::new(env::current_exe().expect("current test executable"))
            .args(["--exact", &name, "--nocapture"])
            .env(CHILD, "1")
            .output()
            .expect("run socket census stderr fixture");
        assert!(
            output.status.success(),
            "socket census stderr fixture failed"
        );
        let stderr = std::str::from_utf8(&output.stderr).expect("census stderr must be UTF-8");
        for (marker, counts) in [
            ("KELD_KEL140_APPLICATION_SOCKET_CENSUS ", 2),
            ("KELD_KEL140_APPLICATION_SOCKET_PAIRS ", 1),
        ] {
            let mut matches = stderr.lines().filter_map(|line| line.strip_prefix(marker));
            let row = matches.next().expect("expected census diagnostic");
            assert!(matches.next().is_none(), "duplicate census diagnostic");
            assert!(
                row.split_ascii_whitespace().count() == counts
                    && row.split_ascii_whitespace().all(|field| {
                        field.split_once('=').is_some_and(|(_, value)| value == "1")
                    }),
                "census diagnostic must contain only expected counts"
            );
        }
        for value in [
            HOST.to_string().as_str(),
            BUN.to_string().as_str(),
            HOST_SOCKET,
            BUN_SOCKET,
            PRIVATE_DESCRIPTOR,
            PRIVATE_ENDPOINT,
        ] {
            assert!(
                !stderr.contains(value),
                "private value reached census stderr"
            );
        }
    }
}
