//! Real primary writer plus a Registry-owned native document. Freeze the
//! completion dispatcher after recording physical receipts but before it
//! acquires the caller fence for the terminal write. The receipts are modeled.
use super::{SendFixture, TestResult};
use crate::app_session::compat_router::Direction;
use keld_ipc::compat_control::{
    CompatControlRequest, CompatControlResponse, ConsumerDisposition, DispatchCertainty,
    TerminalDisposition, decode_response, encode_request,
};
use keld_ipc::link::read_frame;
use keld_ipc::{CallError, CorrelationId, FrameKind};
use keld_wv::wkwebview::{RendererBridgeOperation, RendererBridgeOutcome, RendererRoleWitness};
use keld_wv::wv_link::WvDispatchCertainty;
use std::sync::Arc;

fn deliver(fixture: &SendFixture, message: u32, topic: &str) -> TestResult {
    let request = CompatControlRequest::DeliverToOriginalDocument {
        webview: fixture.key.webview,
        navigation: fixture.key.navigation,
        topic: topic.to_owned(),
        payload: vec![1],
    };
    fixture.handle.dispatch_compat(
        &fixture.caller,
        CorrelationId(message),
        encode_request(&request)?,
    )?;
    Ok(())
}

fn held_delivery(consumer: bool, native: bool) -> TestResult<SendFixture> {
    let fixture = SendFixture::new()?;
    deliver(&fixture, fixture.key.message, "rendererReq")?;
    assert!(matches!(
        fixture.outcomes.try_recv()?,
        RendererBridgeOutcome::Event { request: 41, .. }
    ));
    {
        let mut state = fixture.state.lock().expect("ledger");
        let charge = state.ledger.data[Direction::MainToRenderer.index()]
            .as_mut()
            .expect("first native delivery");
        charge.consumer_done = consumer;
        charge.native_done = native;
        charge.terminal = consumer.then_some(TerminalDisposition::Consumed);
    }
    Ok(fixture)
}

#[test]
fn completed_delivery_settles_before_next_admission() -> TestResult {
    let mut fixture = held_delivery(true, true)?;
    deliver(&fixture, 42, "rendererReq")?;
    let (header, payload) = read_frame(&mut fixture.peer)?;
    assert_eq!(
        (header.kind, header.corr),
        (FrameKind::Reply, CorrelationId(41))
    );
    assert_eq!(
        decode_response(&payload)?,
        CompatControlResponse::Deliver {
            disposition: TerminalDisposition::Consumed
        }
    );
    assert!(matches!(
        fixture.outcomes.try_recv()?,
        RendererBridgeOutcome::EventReleased { request: 41, .. }
    ));
    assert!(matches!(
        fixture.outcomes.try_recv()?,
        RendererBridgeOutcome::Event { request: 42, .. }
    ));
    // The original writer resumes after this admission. It cannot complete #42.
    fixture
        .handle
        .finish_completed_native_event(&fixture.state, &fixture.caller, fixture.key)?;
    assert!(fixture.outcomes.try_recv().is_err());
    let state = fixture.state.lock().expect("ledger");
    let next = state.ledger.data[Direction::MainToRenderer.index()]
        .as_ref()
        .expect("second delivery");
    assert_eq!(next.pending_reply, Some(CorrelationId(42)));
    assert_eq!(state.ledger.controls_in_flight(), 0);
    Ok(())
}

#[test]
fn incomplete_delivery_keeps_capacity_and_handles_release_control() -> TestResult {
    for (consumer, native) in [(false, false), (true, false), (false, true)] {
        let mut fixture = held_delivery(consumer, native)?;
        deliver(&fixture, 42, "rendererReq")?;
        let (header, payload) = read_frame(&mut fixture.peer)?;
        assert_eq!(
            (header.kind, header.corr),
            (FrameKind::Err, CorrelationId(42))
        );
        assert_eq!(
            keld_ipc::codec::decode::<CallError>(&payload)?,
            CallError::admission_capacity()
        );
        fixture.send_operation()()?;
        let (event, body) = read_frame(&mut fixture.peer)?;
        assert_eq!(event.kind, FrameKind::Event);
        assert_eq!(
            keld_ipc::compat_control::decode_event(&body)?,
            fixture.event
        );
        fixture
            .state
            .lock()
            .expect("ledger")
            .ledger
            .native_quiesced(Direction::RendererToMain, fixture.key);
        let control = CompatControlRequest::ReleaseConsumed {
            webview: fixture.key.webview,
            navigation: fixture.key.navigation,
            message: 41,
            disposition: ConsumerDisposition::Consumed,
        };
        assert_eq!(
            fixture
                .handle
                .compat_call_admission(&fixture.caller, CorrelationId(43)),
            keld_ipc::link::GuardedCallAdmission::Admit
        );
        fixture.handle.dispatch_compat(
            &fixture.caller,
            CorrelationId(43),
            encode_request(&control)?,
        )?;
        let (header, payload) = read_frame(&mut fixture.peer)?;
        assert_eq!(header.corr, CorrelationId(43));
        assert_eq!(decode_response(&payload)?, CompatControlResponse::Released);
        assert!(matches!(
            fixture.outcomes.try_recv()?,
            RendererBridgeOutcome::SendResult {
                request: 41,
                disposition: keld_wv::wv_link::WvTerminalDisposition::Consumed,
                ..
            }
        ));
        assert!(fixture.outcomes.try_recv().is_err());
        let state = fixture.state.lock().expect("ledger");
        assert_eq!(state.ledger.controls_in_flight(), 0);
        assert!(!state.ledger.occupied(Direction::RendererToMain));
        assert!(state.ledger.occupied(Direction::MainToRenderer));
    }
    Ok(())
}

#[test]
fn helping_writer_failure_retires_once_and_never_admits_next_delivery() -> TestResult {
    let fixture = held_delivery(true, true)?;
    let payload = encode_request(&CompatControlRequest::DeliverToOriginalDocument {
        webview: fixture.key.webview,
        navigation: fixture.key.navigation,
        topic: "rendererReq".to_owned(),
        payload: vec![1],
    })?;
    let handle = fixture.handle.clone();
    let caller = fixture.caller.clone();
    fixture.close_old_link()?;
    fixture.failed_write_with_owner_receipt(move || {
        handle.dispatch_compat(&caller, CorrelationId(42), payload)
    })?;
    assert!(matches!(
        fixture.outcomes.try_recv()?,
        RendererBridgeOutcome::RouteState { ready: false, .. }
    ));
    assert!(matches!(
        fixture.outcomes.try_recv()?,
        RendererBridgeOutcome::EventReleased { request: 41, .. }
    ));
    assert!(fixture.outcomes.try_recv().is_err());
    assert!(fixture.commands.try_recv().is_err());
    assert!(fixture.guardian.try_recv().is_err());
    let state = fixture.state.lock().expect("ledger");
    assert_eq!(state.ledger.controls_in_flight(), 0);
    assert!(!state.ledger.occupied(Direction::MainToRenderer));
    Ok(())
}

#[test]
fn completed_predecessor_does_not_authorize_the_next_topic() -> TestResult {
    let mut fixture = held_delivery(true, true)?;
    deliver(&fixture, 42, "blocked")?;
    let (prior, _) = read_frame(&mut fixture.peer)?;
    assert_eq!(
        (prior.kind, prior.corr),
        (FrameKind::Reply, CorrelationId(41))
    );
    let (next, payload) = read_frame(&mut fixture.peer)?;
    assert_eq!((next.kind, next.corr), (FrameKind::Err, CorrelationId(42)));
    assert_eq!(
        keld_ipc::codec::decode::<CallError>(&payload)?.code,
        "KELD-GUARD003"
    );
    assert!(matches!(
        fixture.outcomes.try_recv()?,
        RendererBridgeOutcome::EventReleased { request: 41, .. }
    ));
    assert!(fixture.outcomes.try_recv().is_err());
    Ok(())
}

#[test]
fn duplicate_live_correlation_stops_the_reader_before_control_payload() -> TestResult {
    use std::io::{Read as _, Write as _};
    let mut fixture = held_delivery(true, true)?;
    let mut reader = fixture
        .handle
        .current
        .lock()
        .expect("current")
        .as_ref()
        .expect("active")
        .writer
        .try_clone()?;
    let payload = encode_request(&CompatControlRequest::ReleaseConsumed {
        webview: fixture.key.webview,
        navigation: fixture.key.navigation,
        message: 41,
        disposition: ConsumerDisposition::Consumed,
    })?;
    keld_ipc::link::write_frame(
        &mut fixture.peer,
        FrameKind::Call,
        0,
        keld_ipc::channel_table::COMPAT_CONTROL.id(),
        CorrelationId(41),
        &payload,
    )?;
    // A malformed following header bounds a broken reader that accepts the duplicate.
    fixture.peer.write_all(&[0xff; 64])?;
    let error =
        crate::app_session::read_primary_frames(&mut reader, &fixture.handle, &fixture.caller)
            .expect_err("a pending delivery owns this correlation");
    let mut unread = vec![0; payload.len()];
    reader.read_exact(&mut unread)?;
    assert_eq!(unread, payload, "duplicate rejected at header admission");
    assert!(error.to_string().contains("KELD-IPC-005"), "{error}");
    assert!(fixture.outcomes.try_recv().is_err());
    // Resuming the original completion before retirement writes its only reply.
    fixture
        .handle
        .finish_completed_native_event(&fixture.state, &fixture.caller, fixture.key)?;
    let (header, bytes) = read_frame(&mut fixture.peer)?;
    assert_eq!(
        (header.kind, header.corr),
        (FrameKind::Reply, CorrelationId(41))
    );
    assert_eq!(
        decode_response(&bytes)?,
        CompatControlResponse::Deliver {
            disposition: TerminalDisposition::Consumed
        }
    );
    assert!(matches!(
        fixture.outcomes.try_recv()?,
        RendererBridgeOutcome::EventReleased { request: 41, .. }
    ));
    fixture.handle.retire_generation(1)?;
    assert!(
        read_frame(&mut fixture.peer).is_err(),
        "no duplicate terminal"
    );
    Ok(())
}

fn expect_retired_then_released(
    fixture: &mut SendFixture,
    correlation: u32,
    certainty: DispatchCertainty,
) -> TestResult {
    let (header, payload) = read_frame(&mut fixture.peer)?;
    assert_eq!(
        (header.kind, header.corr),
        (FrameKind::Reply, CorrelationId(correlation))
    );
    assert_eq!(
        decode_response(&payload)?,
        CompatControlResponse::Deliver {
            disposition: TerminalDisposition::RouteRetired { certainty }
        }
    );
    assert!(matches!(
        fixture.outcomes.try_recv()?,
        RendererBridgeOutcome::EventReleased { request, .. } if request == correlation
    ));
    assert!(fixture.outcomes.try_recv().is_err());
    assert!(
        !fixture
            .state
            .lock()
            .expect("ledger")
            .ledger
            .occupied(Direction::MainToRenderer),
        "a lost document must not hold every window's lane"
    );
    Ok(())
}

#[test]
fn an_event_whose_document_is_gone_frees_the_lane_for_the_next_delivery() -> TestResult {
    let mut fixture = SendFixture::new()?;
    // Never dispatched: the UI thread answers from the outcome Core sent it.
    deliver(&fixture, 41, "rendererReq")?;
    let undelivered = fixture.outcomes.try_recv()?;
    let receipt = undelivered
        .receipt_when_undelivered()
        .ok_or("an event is owed a receipt")?;
    fixture.handle.dispatch_renderer_request(receipt)?;
    expect_retired_then_released(&mut fixture, 41, DispatchCertainty::NotDispatched)?;

    // Evaluated, then replaced before its consumer answered. Each receipt may
    // follow an already recorded evaluation end, and settles exactly once.
    for (correlation, evaluation_ended_first) in [(42, false), (43, true)] {
        deliver(&fixture, correlation, "rendererReq")?;
        assert!(matches!(
            fixture.outcomes.try_recv()?,
            RendererBridgeOutcome::Event { request, .. } if request == correlation
        ));
        let native = |request, operation| -> TestResult {
            let role = RendererRoleWitness::new(Arc::clone(&fixture.caller.reader_stop));
            let receipt = fixture.native.request(request, operation, role)?;
            fixture.handle.dispatch_renderer_request(receipt)?;
            Ok(())
        };
        let retired = || RendererBridgeOperation::EventRetired {
            certainty: WvDispatchCertainty::OutcomeUnknown,
        };
        native(correlation - 1, retired())?;
        if evaluation_ended_first {
            native(
                correlation,
                RendererBridgeOperation::EventQuiesced { completed: true },
            )?;
        }
        assert!(
            fixture.outcomes.try_recv().is_err(),
            "another delivery's receipt frees nothing"
        );
        native(correlation, retired())?;
        expect_retired_then_released(&mut fixture, correlation, DispatchCertainty::OutcomeUnknown)?;
    }
    Ok(())
}

#[test]
fn a_recorded_consumer_result_survives_later_retirement() -> TestResult {
    let mut fixture = held_delivery(true, false)?;
    let role = RendererRoleWitness::new(Arc::clone(&fixture.caller.reader_stop));
    let receipt = fixture.native.request(
        41,
        RendererBridgeOperation::EventRetired {
            certainty: WvDispatchCertainty::OutcomeUnknown,
        },
        role,
    )?;
    fixture.handle.dispatch_renderer_request(receipt)?;
    let (_, payload) = read_frame(&mut fixture.peer)?;
    assert_eq!(
        decode_response(&payload)?,
        CompatControlResponse::Deliver {
            disposition: TerminalDisposition::Consumed
        }
    );
    Ok(())
}

#[test]
fn a_page_refusal_that_the_link_cannot_carry_still_settles_its_event() -> TestResult {
    let mut fixture = SendFixture::new()?;
    let valid = ("KELD-COMPAT-103", "listener threw");
    let replaced = (
        "KELD-COMPAT-103",
        "the page refused this event without a valid reason",
    );
    let long = "x".repeat(513);
    for (correlation, (code, message), expected) in [
        (41, valid, valid),
        (42, ("KELD-COMPAT-103", long.as_str()), replaced),
        (43, ("not a code", "listener threw"), replaced),
    ] {
        deliver(&fixture, correlation, "rendererReq")?;
        assert!(matches!(
            fixture.outcomes.try_recv()?,
            RendererBridgeOutcome::Event { request, .. } if request == correlation
        ));
        for operation in [
            RendererBridgeOperation::Consumed {
                disposition: keld_wv::wv_link::WvConsumerDisposition::Refused {
                    code: code.to_owned(),
                    message: message.to_owned(),
                },
            },
            RendererBridgeOperation::EventQuiesced { completed: true },
        ] {
            let role = RendererRoleWitness::new(Arc::clone(&fixture.caller.reader_stop));
            let receipt = fixture.native.request(correlation, operation, role)?;
            fixture.handle.dispatch_renderer_request(receipt)?;
        }
        let (_, payload) = read_frame(&mut fixture.peer)?;
        assert_eq!(
            decode_response(&payload)?,
            CompatControlResponse::Deliver {
                disposition: TerminalDisposition::Refused {
                    error: keld_ipc::CallError {
                        code: expected.0.to_owned(),
                        message: expected.1.to_owned(),
                    }
                }
            }
        );
        assert!(matches!(
            fixture.outcomes.try_recv()?,
            RendererBridgeOutcome::EventReleased { request, .. } if request == correlation
        ));
    }
    Ok(())
}
