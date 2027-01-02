use std::time::Duration;

use super::{TEST_WINDOWS_HANG_GUARD_SECS_ENV, parse_hang_guard};

#[test]
fn hang_guard_hook_admits_only_a_shorter_positive_bound() {
    assert_eq!(parse_hang_guard("3").unwrap(), Duration::from_secs(3));
    assert_eq!(parse_hang_guard("239").unwrap(), Duration::from_secs(239));
    for value in ["", "0", "240", "-1", "+3", "3s", "1.5"] {
        let error = parse_hang_guard(value).expect_err(value).to_string();
        assert!(error.contains(TEST_WINDOWS_HANG_GUARD_SECS_ENV), "{error}");
    }
}
