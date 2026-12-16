//! Actual Core socket/subscription regressions and pure policy/receipt contracts.
//! Fixture callers do not qualify Runtime authentication or native registration.

use super::{
    CallError, CompatSession, ConsumerDisposition, CorrelationId, FrameKind, PrimaryCallerContext,
    PrimaryRouterHandle, Principal, RendererBridgeOutcome, RendererChannelQuery,
    WvConsumerDisposition, consumer, dispatch_privileged_query, encode, preflight_privileged_query,
    write_frame,
};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

#[cfg(debug_assertions)]
mod original_recovery;

// These state/socket cases prove Core subscription and pure-policy atoms.
// Fixture identities do not prove Runtime admission or native registration.
fn availability_session() -> (
    CompatSession,
    std::sync::mpsc::Receiver<RendererBridgeOutcome>,
) {
    use sha2::{Digest as _, Sha256};
    let temp = tempfile::tempdir().expect("availability manifest root");
    let path = temp.path().join("keld.permissions.jsonc");
    let text = r#"{"windows":{"editor":{"channels":["el:rendererReq"]}}}"#;
    std::fs::write(&path, text).expect("write actual manifest");
    let verified = super::super::load_verified_manifest(
        std::fs::File::open(&path).expect("open actual manifest"),
        path,
        Sha256::digest(text.as_bytes()).into(),
    )
    .expect("verify same immutable manifest");
    let (outcomes, received) = std::sync::mpsc::channel();
    (CompatSession::new(verified, outcomes), received)
}

fn active_caller(handle: &PrimaryRouterHandle) -> PrimaryCallerContext {
    let current = handle.current.lock().expect("component current");
    let active = current.as_ref().expect("component active link");
    PrimaryCallerContext {
        attempt: active.attempt,
        identity: active.identity,
        reader_stop: Arc::clone(&active.reader_stop),
    }
}

#[test]
fn availability_subscription_requires_live_exact_reader() {
    let (mut session, _outcomes) = availability_session();
    let (handle, _peer, _guardian, _window) =
        super::super::tests::initial_ready_router_with_window_loop();
    let owner = active_caller(&handle);
    assert!(
        !session.subscribed_to(&owner),
        "missing subscription is not readiness"
    );
    session.subscribed = Some(owner.clone());
    assert!(session.subscribed_to(&owner));
    let mut foreign = owner.clone();
    foreign.reader_stop = Arc::new(AtomicBool::new(false));
    assert!(
        !session.subscribed_to(&foreign),
        "same numeric attempt is another link"
    );
    owner.reader_stop.store(true, Ordering::Release);
    assert!(
        !session.subscribed_to(&owner),
        "retired reader cannot qualify readiness"
    );
}

#[test]
fn failed_actual_subscribed_reply_never_installs_availability() {
    use keld_ipc::link::AppLinkDeadlines as _;
    use std::io::Read as _;
    let (mut handle, mut peer, _guardian, _window) =
        super::super::tests::initial_ready_router_with_window_loop();
    let (session, outcomes) = availability_session();
    handle.compat = Some(Arc::new(Mutex::new(session)));
    let caller = active_caller(&handle);
    let mut reader = handle
        .current
        .lock()
        .expect("component current")
        .as_ref()
        .expect("component active")
        .writer
        .try_clone()
        .expect("actual reader clone");
    reader
        .set_app_link_deadlines(Some(std::time::Duration::from_secs(3)))
        .expect("reader deadline");
    peer.set_app_link_deadlines(Some(std::time::Duration::from_secs(3)))
        .expect("peer deadline");
    // Close the real owned writer half BEFORE admitting the CALL; the reader
    // half remains live. This cannot race a successful reply with peer teardown.
    handle
        .current
        .lock()
        .expect("component current")
        .as_ref()
        .expect("component active")
        .writer
        .shutdown(std::net::Shutdown::Write)
        .expect("actual writer half-close");
    assert_eq!(
        peer.read(&mut [0_u8; 1])
            .expect("observe actual writer EOF"),
        0
    );
    let payload = encode(&keld_ipc::LifecycleRequest::Subscribe {
        channel: keld_ipc::channel_table::COMPAT_CONTROL.wire_id(),
    })
    .expect("canonical Subscribe payload");
    write_frame(
        &mut peer,
        FrameKind::Call,
        0,
        keld_ipc::LIFECYCLE_CHANNEL,
        CorrelationId(81),
        &payload,
    )
    .expect("actual Subscribe CALL");
    let reader_handle = handle.clone();
    let worker = std::thread::spawn(move || {
        super::super::read_primary_frames(&mut reader, &reader_handle, &caller)
    });
    let result = worker.join().expect("actual primary reader join");
    let error = result.expect_err("closed owned writer must make genuine Subscribed write fail");
    assert!(
        error.to_string().contains("compat Subscribe writer"),
        "{error}"
    );
    let state = handle
        .compat
        .as_ref()
        .expect("compat")
        .lock()
        .expect("compat state");
    assert!(
        state.subscribed.is_none(),
        "failed reply must leave no qualifying subscription"
    );
    assert!(
        outcomes.try_recv().is_err(),
        "failed subscription cannot emit ready=true"
    );
}

#[test]
fn actual_subscribed_reply_uses_existing_writer_before_availability() {
    use keld_ipc::link::{AppLinkDeadlines as _, read_frame};
    let (mut handle, mut peer, _guardian, _window) =
        super::super::tests::initial_ready_router_with_window_loop();
    peer.set_app_link_deadlines(Some(std::time::Duration::from_secs(3)))
        .expect("socket deadline");
    let (session, outcomes) = availability_session();
    handle.compat = Some(Arc::new(Mutex::new(session)));
    let caller = active_caller(&handle);
    assert!(
        handle
            .subscribe_compat(
                &caller,
                CorrelationId(82),
                keld_ipc::channel_table::COMPAT_CONTROL.wire_id()
            )
            .expect("actual Subscribe")
    );
    let (header, bytes) = read_frame(&mut peer).expect("actual correlated reply");
    assert_eq!(
        (header.kind, header.channel, header.corr),
        (
            FrameKind::Reply,
            keld_ipc::LIFECYCLE_CHANNEL,
            CorrelationId(82)
        )
    );
    assert_eq!(
        bytes,
        [1],
        "existing literal Subscribed postcard discriminant"
    );
    assert!(
        handle
            .compat
            .as_ref()
            .expect("compat")
            .lock()
            .expect("compat state")
            .subscribed_to(&caller)
    );
    assert!(
        outcomes.try_recv().is_err(),
        "a subscription without a native registered document is not readiness"
    );
}

#[test]
fn availability_and_preflight_never_cache_final_channel_permission() {
    use std::cell::Cell;
    let (mut session, _outcomes) = availability_session();
    let (handle, _peer, _guardian, _window) =
        super::super::tests::initial_ready_router_with_window_loop();
    let owner = active_caller(&handle);
    session.subscribed = Some(owner.clone());
    assert!(session.subscribed_to(&owner));
    let manifest = session.verified.manifest();
    // Numeric shape is sufficient only for this pure Guard policy atom.
    let principal = Principal::Webview {
        id: 9,
        generation: 3,
    };
    preflight_privileged_query(
        manifest,
        principal,
        RendererChannelQuery {
            channel: "rendererReq",
            current_window: manifest.window_channel_grants("editor"),
        },
    )
    .expect("permitted preflight");
    let effects = Cell::new(0);
    let denied = dispatch_privileged_query(
        manifest,
        principal,
        RendererChannelQuery {
            channel: "blocked",
            current_window: manifest.window_channel_grants("editor"),
        },
        |_| effects.set(effects.get() + 1),
    );
    assert!(denied.is_err());
    assert_eq!(
        effects.get(),
        0,
        "available route and earlier preflight grant no effect"
    );
    dispatch_privileged_query(
        manifest,
        principal,
        RendererChannelQuery {
            channel: "rendererReq",
            current_window: manifest.window_channel_grants("editor"),
        },
        |_| effects.set(effects.get() + 1),
    )
    .expect("fresh final exact grant");
    assert_eq!(effects.get(), 1);
}
#[test]
fn retirement_clears_exact_subscription_even_if_reader_already_stopped() {
    let (mut handle, _peer, _guardian, _window) =
        super::super::tests::initial_ready_router_with_window_loop();
    let (mut session, _outcomes) = availability_session();
    let caller = active_caller(&handle);
    session.subscribed = Some(caller.clone());
    handle.compat = Some(Arc::new(Mutex::new(session)));
    caller.reader_stop.store(true, Ordering::Release);
    let mut current = handle.current.lock().expect("component current");
    handle
        .retire_compat_locked(current.as_mut().expect("component active"))
        .expect("retire exact stopped owner");
    assert!(
        handle
            .compat
            .as_ref()
            .expect("compat")
            .lock()
            .expect("compat state")
            .subscribed
            .is_none()
    );
}
#[test]
fn native_refusal_never_becomes_a_consumed_receipt() {
    let observed = consumer(&WvConsumerDisposition::Refused {
        code: String::from("KELD-WV-011"),
        message: String::from("route unavailable"),
    });
    assert_eq!(
        observed,
        ConsumerDisposition::Refused {
            error: CallError {
                code: String::from("KELD-WV-011"),
                message: String::from("route unavailable"),
            }
        }
    );
    assert_ne!(observed, ConsumerDisposition::Consumed);
}

#[test]
fn closed_native_endpoint_does_not_skip_independent_deliver_retirement() {
    use super::{Direction, NativeRouteKey};
    use keld_ipc::link::{AppLinkDeadlines as _, read_frame};

    let (mut handle, mut peer, _guardian, _window) =
        super::super::tests::initial_ready_router_with_window_loop();
    peer.set_app_link_deadlines(Some(std::time::Duration::from_secs(3)))
        .expect("socket deadline");
    let caller = active_caller(&handle);
    let (mut session, outcomes) = availability_session();
    let key = NativeRouteKey {
        webview: 1,
        navigation: 1,
        message: 1,
    };
    for direction in [Direction::RendererToMain, Direction::MainToRenderer] {
        session
            .ledger
            .reserve(direction, key, &caller, 0)
            .expect("independent lane");
    }
    let slot = Direction::MainToRenderer.index();
    session.ledger.data[slot]
        .as_mut()
        .expect("Deliver lane")
        .pending_reply = Some(CorrelationId(83));
    drop(outcomes);
    let state = Arc::new(Mutex::new(session));
    handle.compat = Some(Arc::clone(&state));
    let mut current = handle.current.lock().expect("current role");
    assert!(
        handle
            .retire_compat_locked(current.as_mut().expect("active"))
            .is_err()
    );
    let (header, _bytes) = read_frame(&mut peer).expect("Deliver terminal still written");
    assert_eq!(
        (header.kind, header.channel, header.corr),
        (
            FrameKind::Reply,
            keld_ipc::channel_table::COMPAT_CONTROL.id(),
            CorrelationId(83)
        )
    );
    let state = state
        .lock()
        .expect("ledger retained pending physical drain");
    assert_eq!(
        state.ledger.data[slot]
            .as_ref()
            .expect("charge retained")
            .pending_reply,
        None
    );
}

// Retirement owns the terminal write after the completion witnesses are
// recorded but before their ordinary writer-fenced reply is sent.
#[test]
fn retirement_releases_only_outbound_custody_with_both_receipts() {
    use super::{CompatControlResponse, Direction, NativeRouteKey, TerminalDisposition, WebviewId};
    use keld_ipc::link::{AppLinkDeadlines as _, read_frame};

    let direction = Direction::MainToRenderer;
    let key = NativeRouteKey {
        webview: 7,
        navigation: 3,
        message: 4,
    };
    let correlation = CorrelationId(89);
    for (consumer_done, native_done) in [(true, true), (true, false), (false, true)] {
        let (mut handle, mut peer, _guardian, _window) =
            super::super::tests::initial_ready_router_with_window_loop();
        peer.set_app_link_deadlines(Some(std::time::Duration::from_secs(3)))
            .expect("bounded peer read");
        let (mut compat, outcomes) = availability_session();
        let caller = active_caller(&handle);
        compat
            .ledger
            .reserve(direction, key, &caller, 32)
            .expect("owned outbound charge");
        let charge = compat.ledger.data[direction.index()]
            .as_mut()
            .expect("the same reserved charge");
        charge.consumer_done = consumer_done;
        charge.native_done = native_done;
        charge.pending_reply = Some(correlation);
        charge.terminal = consumer_done.then_some(ConsumerDisposition::Consumed);
        handle.compat = Some(Arc::new(Mutex::new(compat)));

        let _transition = handle.shutdown.transition_guard();
        let mut current = handle.current.lock().expect("current writer fence");
        handle
            .retire_compat_locked(current.as_mut().expect("same active writer"))
            .expect("retire the owned route without replay");
        let (header, body) = read_frame(&mut peer).expect("one retirement reply");
        assert_eq!(header.kind, FrameKind::Reply);
        assert_eq!(header.corr, correlation);
        assert_eq!(header.channel, keld_ipc::channel_table::COMPAT_CONTROL.id());
        assert!(matches!(
            keld_ipc::compat_control::decode_response(&body).expect("canonical retirement reply"),
            CompatControlResponse::Deliver {
                disposition: TerminalDisposition::RouteRetired { .. }
            }
        ));

        let state = handle.compat.as_ref().unwrap().lock().unwrap();
        if consumer_done && native_done {
            assert!(!state.ledger.occupied(direction));
            assert!(matches!(
                outcomes.try_recv().expect("one physical release marker"),
                RendererBridgeOutcome::EventReleased {
                    webview: WebviewId(7),
                    navigation: 3,
                    request: 4,
                }
            ));
        } else {
            let charge = state.ledger.data[direction.index()]
                .as_ref()
                .expect("unproved completion retains the exact charge");
            assert!(charge.retired);
            assert!(charge.pending_reply.is_none());
        }
        assert!(outcomes.try_recv().is_err());
    }
}
