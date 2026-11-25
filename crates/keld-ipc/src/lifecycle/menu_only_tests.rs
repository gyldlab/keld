use super::*;
use crate::codec::{decode, encode};
use crate::window::{WindowGeneration, WindowId};

#[test]
fn legacy_postcard_bytes_unchanged() {
    assert_eq!(encode(&LifecycleEvent::Ready).unwrap(), [0]);
    assert_eq!(encode(&LifecycleEvent::LastWindowClosed).unwrap(), [1]);
    assert_eq!(encode(&LifecycleEvent::QuitRequested).unwrap(), [2]);
    assert_eq!(encode(&LifecycleRequest::Quit).unwrap(), [0]);
    assert_eq!(
        encode(&LifecycleRequest::Subscribe { channel: 5 }).unwrap(),
        [1, 5]
    );
    assert_eq!(
        encode(&LifecycleRequest::Init {
            runtime_process_facts: RuntimeProcessFacts {
                versions: BTreeMap::from([("bun".into(), "1".into())])
            }
        })
        .unwrap(),
        [2, 1, 3, 98, 117, 110, 1, 49]
    );
    assert_eq!(encode(&LifecycleResponse::Quit).unwrap(), [0]);
    assert_eq!(encode(&LifecycleResponse::Subscribed).unwrap(), [1]);
    assert_eq!(
        encode(&LifecycleResponse::SubscribeRefused {
            reason: SubscribeRefusal::RoleNotAdmitted
        })
        .unwrap(),
        [2, 3]
    );
    assert_eq!(encode(&LifecycleResponse::Initialized).unwrap(), [3]);
    for input in [&[0][..], &[1, 5], &[2, 1, 3, 98, 117, 110, 1, 49]] {
        assert!(decode::<LifecycleRequest>(input).is_ok());
        assert!(decode_menu_only_request(input).is_err());
    }
}

#[test]
fn event_literal_and_bounds() {
    assert_eq!(
        encode(&LifecycleEvent::MenuQuitIntent { native_intent: 1 }).unwrap(),
        [3, 1]
    );
    assert_eq!(decode_menu_only_intent(&[3, 1]).unwrap(), 1);
    let maximum = [3, 255, 255, 255, 255, 255, 255, 255, 255, 255, 1];
    assert_eq!(
        encode(&LifecycleEvent::MenuQuitIntent {
            native_intent: u64::MAX
        })
        .unwrap(),
        maximum
    );
    assert_eq!(decode_menu_only_intent(&maximum).unwrap(), u64::MAX);
    for input in [
        &[3, 0][..],
        &[3],
        &[3, 1, 0],
        &[3, 129, 0],
        &[2],
        &[3, 255, 255, 255, 255, 255, 255, 255, 255, 255, 2],
    ] {
        assert!(decode_menu_only_intent(input).is_err());
    }
}

#[test]
fn requests_literal_all_variants_and_truncation() {
    use MenuQuitOperation as O;
    let w = WindowRef {
        id: WindowId(7),
        incarnation: WindowGeneration(9),
    };
    let vectors: &[(MenuQuitOperation, &[u8])] = &[
        (
            O::Begin {
                sequence: 1,
                native_intent: None,
            },
            &[3, 0, 1, 0],
        ),
        (
            O::Begin {
                sequence: 1,
                native_intent: Some(128),
            },
            &[3, 0, 1, 1, 128, 1],
        ),
        (
            O::BindNative {
                sequence: 1,
                native_intent: 2,
            },
            &[3, 1, 1, 2],
        ),
        (
            O::SweepClose {
                sequence: 1,
                window: w,
            },
            &[3, 2, 1, 7, 9],
        ),
        (O::Prepare { sequence: 1 }, &[3, 3, 1]),
        (
            O::Cancel {
                sequence: 1,
                prepared: None,
            },
            &[3, 4, 1, 0],
        ),
        (
            O::Cancel {
                sequence: 1,
                prepared: Some(7),
            },
            &[3, 4, 1, 1, 7],
        ),
        (
            O::Commit {
                sequence: 1,
                prepared: 7,
            },
            &[3, 5, 1, 7],
        ),
        (
            O::Query {
                sequence: 1,
                receipt_kind: MenuQuitReceiptKind::Prepare,
            },
            &[3, 6, 1, 3],
        ),
        (
            O::Settle {
                sequence: 1,
                outcome: MenuQuitSettledOutcome::Canceled,
            },
            &[3, 7, 1, 0],
        ),
        (
            O::Settle {
                sequence: 1,
                outcome: MenuQuitSettledOutcome::Retained,
            },
            &[3, 7, 1, 1],
        ),
        (O::RetireUnadmitted { sequence: 1 }, &[3, 8, 1]),
    ];
    for (op, wire) in vectors {
        assert_eq!(
            encode(&LifecycleRequest::MenuOnly { operation: *op }).unwrap(),
            *wire
        );
        assert_eq!(decode_menu_only_request(wire).unwrap(), *op);
        for end in 0..wire.len() {
            assert!(decode_menu_only_request(&wire[..end]).is_err());
        }
        let mut padded = wire.to_vec();
        padded.push(0);
        assert!(decode_menu_only_request(&padded).is_err());
    }
}

#[test]
fn replies_literal_and_truncation() {
    use MenuQuitPhase as P;
    use MenuQuitReceipt as R;
    use MenuQuitSettledOutcome as S;
    let w = WindowRef {
        id: WindowId(7),
        incarnation: WindowGeneration(9),
    };
    let vectors: &[(MenuQuitPhase, Option<u64>, MenuQuitReceipt, &[u8])] = &[
        (
            P::Begun,
            Some(2),
            R::Begun {
                native_intent: Some(2),
            },
            &[4, 1, 1, 1, 2, 1, 1, 2],
        ),
        (
            P::Begun,
            Some(2),
            R::Begun {
                native_intent: None,
            },
            &[4, 1, 1, 1, 2, 1, 0],
        ),
        (
            P::Prepared { prepared: 7 },
            None,
            R::Prepared { prepared: 7 },
            &[4, 1, 3, 7, 0, 5, 7],
        ),
        (
            P::Invalidated { prepared: 7 },
            None,
            R::Prepared { prepared: 7 },
            &[4, 1, 4, 7, 0, 5, 7],
        ),
        (
            P::Retained,
            None,
            R::Retained { prepared: Some(7) },
            &[4, 1, 7, 0, 7, 1, 7],
        ),
        (
            P::Accepted,
            None,
            R::Accepted { prepared: 7 },
            &[4, 1, 9, 0, 8, 7],
        ),
        (
            P::Canceled,
            None,
            R::Canceled { prepared: None },
            &[4, 1, 6, 0, 6, 0],
        ),
        (
            P::Settled {
                outcome: S::RetiredUnadmitted,
            },
            None,
            R::RetiredUnadmitted,
            &[4, 1, 11, 2, 0, 10],
        ),
        (P::NotAdmitted, None, R::NoReceipt, &[4, 1, 0, 0, 0]),
        (
            P::Sweeping,
            None,
            R::CloseRequested {
                window: w,
                close_seq: 4,
            },
            &[4, 1, 2, 0, 3, 7, 9, 4],
        ),
        (
            P::Sweeping,
            Some(2),
            R::CloseMerged {
                window: w,
                close_seq: 4,
            },
            &[4, 1, 2, 1, 2, 4, 7, 9, 4],
        ),
        (
            P::Begun,
            Some(2),
            R::NativeBound { native_intent: 2 },
            &[4, 1, 1, 1, 2, 2, 2],
        ),
        (
            P::Stale,
            None,
            R::Refused {
                reason: MenuQuitRefusal::Sequence,
            },
            &[4, 1, 12, 0, 11, 0],
        ),
    ];
    check_reply_vectors(vectors);
}

fn check_reply_vectors(vectors: &[(MenuQuitPhase, Option<u64>, MenuQuitReceipt, &[u8])]) {
    for (phase, native_intent, receipt, wire) in vectors {
        let expected = LifecycleResponse::MenuOnly {
            sequence: 1,
            phase: *phase,
            native_intent: *native_intent,
            receipt: *receipt,
        };
        assert_eq!(encode(&expected).unwrap(), *wire);
        assert_eq!(decode_menu_only_reply(wire).unwrap(), expected);
        for end in 0..wire.len() {
            assert!(decode_menu_only_reply(&wire[..end]).is_err());
        }
        let mut padded = wire.to_vec();
        padded.push(0);
        assert!(decode_menu_only_reply(&padded).is_err());
    }
}

#[test]
fn malformed_request_and_reply_domains_refuse() {
    let request: &[&[u8]] = &[
        &[3, 9, 1],
        &[3, 0, 0, 0],
        &[3, 0, 1, 2],
        &[3, 0, 1, 1, 0],
        &[3, 1, 1, 0],
        &[3, 2, 1, 0, 9],
        &[3, 2, 1, 7, 0],
        &[3, 4, 1, 1, 0],
        &[3, 5, 1, 0],
        &[3, 6, 1, 8],
        &[3, 7, 1, 2],
        &[3, 7, 1, 3],
        &[3, 3, 129, 0],
        &[131, 0, 3, 1],
        &[3, 3, 255, 255, 255, 255, 255, 255, 255, 255, 255, 2],
        &[0; 65],
    ];
    let reply: &[&[u8]] = &[
        &[4, 1, 3, 7, 0, 5, 8],
        &[4, 1, 0, 1, 2, 0],
        &[4, 1, 1, 1, 2, 2, 3],
        &[4, 1, 11, 0, 0, 9, 1],
        &[4, 1, 1, 0, 8, 7],
        &[4, 1, 9, 0, 8, 0],
        &[4, 0, 0, 0, 0],
        &[4, 1, 13, 0, 0],
        &[4, 1, 0, 0, 12],
        &[4, 1, 2, 0, 3, 7, 9, 0],
        &[4, 1, 3, 0, 0, 0],
        &[4, 1, 12, 0, 11, 9],
        &[4, 1, 11, 1, 0, 10],
    ];
    for wire in request {
        assert!(decode_menu_only_request(wire).is_err(), "{wire:?}");
    }
    for wire in reply {
        assert!(decode_menu_only_reply(wire).is_err(), "{wire:?}");
    }
}
