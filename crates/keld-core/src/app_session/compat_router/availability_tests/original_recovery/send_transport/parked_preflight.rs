//! One DATA lane serves every window. A permitted preflight that meets it busy
//! must wait and then run once; only a real refusal may answer "denied".
use super::{SendFixture, TestResult};
use keld_ipc::CorrelationId;
use keld_ipc::compat_control::{CompatControlRequest, ConsumerDisposition, encode_request};
use keld_ipc::link::read_frame;
use keld_wv::wkwebview::{
    RendererBridgeOperation, RendererBridgeOutcome, RendererBridgeRequest, RendererRoleWitness,
};
use std::sync::{Arc, mpsc};

fn dispatch(fixture: &SendFixture, request: u32, operation: RendererBridgeOperation) -> TestResult {
    let role = RendererRoleWitness::new(Arc::clone(&fixture.caller.reader_stop));
    let request = fixture.native.request(request, operation, role)?;
    assert!(fixture.handle.dispatch_renderer_request(request)?.is_none());
    Ok(())
}
fn preflight(fixture: &SendFixture, request: u32, channel: &str) -> TestResult {
    let channel = channel.to_owned();
    dispatch(
        fixture,
        request,
        RendererBridgeOperation::Preflight { channel },
    )
}
fn parked(fixture: &SendFixture) -> Vec<u32> {
    let state = fixture.state.lock().expect("compat state");
    state
        .parked
        .iter()
        .map(RendererBridgeRequest::request)
        .collect()
}
fn admitted(fixture: &SendFixture) -> Option<u32> {
    let state = fixture.state.lock().expect("compat state");
    state.ledger.preflight.as_ref().map(|held| held.call)
}

#[test]
fn busy_lane_parks_a_permitted_preflight_until_the_real_release() -> TestResult {
    for queue_full in [false, true] {
        let mut fixture = SendFixture::new()?;
        let (wake, dequeue) = mpsc::sync_channel(1);
        fixture.handle.install_lane_wake(wake.clone())?;
        // Call 41 already holds the lane.
        preflight(&fixture, 42, "rendererReq")?;
        assert!(
            fixture.outcomes.try_recv().is_err(),
            "a busy lane is not a refusal"
        );
        assert_eq!(parked(&fixture), [42]);

        fixture.send_operation()()?;
        read_frame(&mut fixture.peer)?;
        fixture
            .state
            .lock()
            .expect("compat state")
            .ledger
            .native_quiesced(super::Direction::RendererToMain, fixture.key);
        // An early wake neither admits nor refuses while 41 is still consumed.
        fixture
            .handle
            .dispatch_renderer_request(RendererBridgeRequest::lane_released())?;
        assert!(fixture.outcomes.try_recv().is_err());
        assert_eq!(parked(&fixture), [42]);

        if queue_full {
            wake.try_send(RendererBridgeRequest::lane_released())?;
        }
        let release = CompatControlRequest::ReleaseConsumed {
            webview: fixture.key.webview,
            navigation: fixture.key.navigation,
            message: fixture.key.message,
            disposition: ConsumerDisposition::Consumed,
        };
        fixture.handle.dispatch_compat(
            &fixture.caller,
            CorrelationId(50),
            encode_request(&release)?,
        )?;
        assert!(matches!(
            fixture.outcomes.try_recv()?,
            RendererBridgeOutcome::SendResult { request: 41, .. }
        ));
        // Either the release's wake or the occupant itself is dequeued next.
        fixture
            .handle
            .dispatch_renderer_request(dequeue.try_recv()?)?;
        assert!(dequeue.try_recv().is_err(), "one release, one wake");
        assert!(matches!(
            fixture.outcomes.try_recv()?,
            RendererBridgeOutcome::Preflight {
                request: 42,
                accepted: true,
                ..
            }
        ));
        assert!(fixture.outcomes.try_recv().is_err(), "admitted once");
        assert_eq!(admitted(&fixture), Some(42));
        assert!(parked(&fixture).is_empty());
    }
    Ok(())
}

#[test]
fn abandoned_parked_preflight_never_takes_the_lane() -> TestResult {
    for operation in [
        RendererBridgeOperation::PreflightAborted,
        RendererBridgeOperation::Retired,
    ] {
        let fixture = SendFixture::new()?;
        preflight(&fixture, 42, "rendererReq")?;
        assert_eq!(parked(&fixture), [42]);
        dispatch(&fixture, 42, operation)?;
        assert!(parked(&fixture).is_empty());
        // The holder's own abort then leaves a free lane, not a ghost admission.
        dispatch(&fixture, 41, RendererBridgeOperation::PreflightAborted)?;
        assert_eq!(admitted(&fixture), None);
        assert!(fixture.outcomes.try_recv().is_err());
    }
    Ok(())
}

#[test]
fn busy_lane_still_refuses_an_ungranted_channel_at_once() -> TestResult {
    let fixture = SendFixture::new()?;
    preflight(&fixture, 42, "not-granted")?;
    assert!(matches!(
        fixture.outcomes.try_recv()?,
        RendererBridgeOutcome::Preflight {
            request: 42,
            accepted: false,
            ..
        }
    ));
    assert!(parked(&fixture).is_empty());
    assert_eq!(admitted(&fixture), Some(41));
    Ok(())
}
