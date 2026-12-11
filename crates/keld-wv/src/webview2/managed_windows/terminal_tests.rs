//! Terminal stop uses the original retirement owner and its original evidence.
//! Integer keys and supplied observations exercise no HWND or native API.

use super::{ManagedCustody, RELEASING_DESTROYED_BOUND, Releasing, StageResult};
use crate::engine::{AppWindowEvent, BuildStage};
use crate::{WebviewId, WvError};
use std::time::{Duration, Instant};

#[test]
fn terminal_parking_preserves_staged_release_and_publishes_each_view_once() -> Result<(), WvError> {
    let started = Instant::now();
    let mut custody = ManagedCustody::<u32>::default();
    custody.park(7, 77, Releasing::Destroy(WebviewId(9)), started)?;
    assert_eq!(
        custody.stage_destroyed(7, || true),
        StageResult::Staged { wake_posted: true }
    );
    let views = [(7, 77, WebviewId(9)), (8, 88, WebviewId(10))];
    custody.park_terminal_views(views, started + Duration::from_secs(1))?;
    custody.park_terminal_views(views, started + Duration::from_secs(2))?;
    assert_eq!(custody.len(), 2);
    let mut released = Vec::new();
    assert_eq!(
        custody.publish_staged_with(
            |_| false,
            |_| false,
            |hwnd, owed, event| {
                let AppWindowEvent::WindowReleased { view } = event else {
                    panic!("terminal view must retain its WindowReleased answer");
                };
                released.push((hwnd, owed, view));
                Ok::<(), WvError>(())
            },
        )?,
        1
    );
    assert_eq!(
        released,
        [(77, Releasing::Destroy(WebviewId(9)), WebviewId(9))]
    );
    assert_eq!(
        custody.entry(8),
        Some((88, Releasing::Destroy(WebviewId(10))))
    );
    assert!(!custody.exit_ready(true, true));
    assert_eq!(
        custody.stage_destroyed(8, || true),
        StageResult::Staged { wake_posted: true }
    );
    assert_eq!(
        custody.publish_staged_with(
            |_| false,
            |_| false,
            |hwnd, owed, event| {
                assert_eq!(hwnd, 88);
                assert_eq!(owed, Releasing::Destroy(WebviewId(10)));
                assert!(matches!(
                    event,
                    AppWindowEvent::WindowReleased {
                        view: WebviewId(10)
                    }
                ));
                Ok::<(), WvError>(())
            }
        )?,
        1
    );
    assert_eq!(
        custody.stage_destroyed(7, || panic!("no duplicate wake")),
        StageResult::Unknown
    );
    assert_eq!(
        custody.stage_destroyed(8, || panic!("no duplicate wake")),
        StageResult::Unknown
    );
    assert!(custody.exit_ready(true, true));
    Ok(())
}

#[test]
fn terminal_repeats_keep_original_deadlines_and_do_not_resurrect_expired_debt()
-> Result<(), WvError> {
    let started = Instant::now();
    let terminal_at = started + Duration::from_secs(1);
    let mut custody = ManagedCustody::<u32>::default();
    custody.park(7, 77, Releasing::Destroy(WebviewId(9)), started)?;
    let views = [(7, 77, WebviewId(9)), (8, 88, WebviewId(10))];
    custody.park_terminal_views(views, terminal_at)?;
    custody.park_terminal_views(views, terminal_at + Duration::from_secs(1))?;
    assert_eq!(
        custody.next_deadline(terminal_at),
        Some(started + RELEASING_DESTROYED_BOUND)
    );
    let mut expired = Vec::new();
    assert_eq!(
        custody.expire(started + RELEASING_DESTROYED_BOUND, |key, hwnd| expired
            .push((key, hwnd))),
        1
    );
    assert_eq!(expired, [(7, 77)]);
    let second_deadline = terminal_at + RELEASING_DESTROYED_BOUND;
    custody.park_terminal_views(views, second_deadline)?;
    assert!(!custody.contains(7));
    assert_eq!(
        custody.next_deadline(second_deadline),
        Some(second_deadline)
    );
    assert_eq!(
        custody.expire(second_deadline, |key, hwnd| expired.push((key, hwnd))),
        1
    );
    assert_eq!(expired, [(7, 77), (8, 88)]);
    custody.park_terminal_views(views, second_deadline + Duration::from_secs(1))?;
    assert_eq!(
        custody.len(),
        0,
        "terminal retry cannot renew either expired native obligation"
    );
    assert_eq!(custody.next_deadline(second_deadline), None);
    Ok(())
}

#[test]
fn terminal_parking_rejects_foreign_hwnd_view_or_answer_without_replacing_evidence()
-> Result<(), WvError> {
    let started = Instant::now();
    for original in [
        (78, Releasing::Destroy(WebviewId(9))),
        (77, Releasing::Destroy(WebviewId(10))),
        (
            77,
            Releasing::FailedBuild {
                build: 41,
                stage: BuildStage::Webview,
            },
        ),
    ] {
        let mut custody = ManagedCustody::<u32>::default();
        custody.park(7, original.0, original.1, started)?;
        assert_eq!(
            custody.stage_destroyed(7, || true),
            StageResult::Staged { wake_posted: true }
        );
        assert!(
            custody
                .park_terminal_views([(7, 77, WebviewId(9))], started + Duration::from_secs(1),)
                .is_err()
        );
        assert_eq!(custody.entry(7), Some(original));
        assert_eq!(custody.len(), 1);
        assert_eq!(
            custody.stage_destroyed(7, || panic!("staged evidence was reset")),
            StageResult::AlreadyStaged
        );
        let mut expired = Vec::new();
        assert_eq!(
            custody.expire(started + RELEASING_DESTROYED_BOUND, |key, hwnd| expired
                .push((key, hwnd))),
            1
        );
        assert_eq!(
            expired,
            [(7, original.0)],
            "collision cannot renew the old physical cutoff"
        );
    }
    Ok(())
}

#[test]
fn terminal_collision_preserves_earlier_parked_views_and_the_conflicting_owner()
-> Result<(), WvError> {
    let started = Instant::now();
    let mut custody = ManagedCustody::<u32>::default();
    let conflicting = Releasing::FailedBuild {
        build: 41,
        stage: BuildStage::Webview,
    };
    custody.park(8, 88, conflicting, started)?;
    let terminal_at = started + Duration::from_secs(1);
    assert!(
        custody
            .park_terminal_views([(7, 77, WebviewId(9)), (8, 88, WebviewId(10))], terminal_at,)
            .is_err()
    );
    assert_eq!(
        custody.entry(7),
        Some((77, Releasing::Destroy(WebviewId(9))))
    );
    assert_eq!(custody.entry(8), Some((88, conflicting)));
    assert_eq!(custody.len(), 2);
    let mut expired = Vec::new();
    assert_eq!(
        custody.expire(started + RELEASING_DESTROYED_BOUND, |key, hwnd| expired
            .push((key, hwnd))),
        1
    );
    assert_eq!(expired, [(8, 88)]);
    assert_eq!(
        custody.next_deadline(terminal_at),
        Some(terminal_at + RELEASING_DESTROYED_BOUND)
    );
    assert!(!custody.exit_ready(true, true));
    let retry_at = terminal_at + RELEASING_DESTROYED_BOUND;
    assert!(
        custody
            .park_terminal_views([(7, 77, WebviewId(9)), (8, 88, WebviewId(10))], retry_at,)
            .is_err(),
        "expiration cannot erase the first terminal parking refusal"
    );
    assert!(
        !custody.contains(8),
        "failed terminal custody cannot be reinterpreted after expiry"
    );
    assert_eq!(custody.next_deadline(retry_at), Some(retry_at));
    Ok(())
}
