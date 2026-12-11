//! The existing lifecycle writer owns selected compatibility subscription.
use super::*;
use crate::app_session::{
    AppWindowCommand, BootstrapStream, DirectPrimaryOwnerCommand, PrimaryCallerContext,
    compat_router::CompatSession,
    primary_writer::{PrimaryWriterWorker, WriterLink},
    tests::initial_ready_router_with_window_loop,
    window_router::WindowSession,
};
use keld_ipc::{FrameKind, LIFECYCLE_CHANNEL, SubscribeRefusal, codec, link};
use std::sync::{Mutex, mpsc::Receiver};

type TestError = Box<dyn std::error::Error>;

struct Fixture {
    router: PrimaryRouterHandle,
    caller: PrimaryCallerContext,
    peer: BootstrapStream,
    worker: PrimaryWriterWorker,
    _commands: Receiver<AppWindowCommand>,
    _owner: Receiver<DirectPrimaryOwnerCommand>,
}

impl Fixture {
    fn new(selected: bool) -> Result<Self, TestError> {
        let (mut router, peer, owner, commands) = initial_ready_router_with_window_loop();
        let mut session = WindowSession::new(true);
        assert!(session.registry.mark_ready());
        router.windows = Some(Arc::new(Mutex::new(session)));
        let (writer, worker) = PrimaryWriterWorker::start(router.clone())?;
        router.primary_writer = Some(writer.clone());
        if selected {
            // This models only the already-selected owner. Authentication and
            // original-source qualification have their own Runtime tests.
            router
                .windows
                .as_ref()
                .expect("Window owner")
                .lock()
                .expect("Registry")
                .compat = Some(Arc::new(CompatSession::new(writer)));
        }
        let caller = {
            let _transition = router.shutdown.transition_guard();
            let mut current = router.current.lock().expect("current fixture");
            let active = current.as_mut().expect("original fixture generation");
            let caller = PrimaryCallerContext {
                identity: active.identity,
                attempt: active.attempt,
                reader_stop: Arc::clone(&active.reader_stop),
            };
            let stream = active.take_legacy_test_writer().expect("real Windows pipe");
            active.writer_link = Some(WriterLink::new(stream, caller.clone())?);
            caller
        };
        Ok(Self {
            router,
            caller,
            peer,
            worker,
            _commands: commands,
            _owner: owner,
        })
    }

    fn subscribe(
        &mut self,
        channel: u16,
        correlation: u32,
    ) -> Result<LifecycleResponse, TestError> {
        self.router
            .subscribe_window_ordered(&self.caller, CorrelationId(correlation), channel)?;
        let (header, bytes) = link::read_frame(&mut self.peer)?;
        assert_eq!(
            (header.kind, header.channel, header.corr),
            (
                FrameKind::Reply,
                LIFECYCLE_CHANNEL,
                CorrelationId(correlation)
            ),
        );
        Ok(codec::decode(&bytes)?)
    }
}

#[test]
fn selected_compat_subscribe_follows_the_actual_window_replay_reply() -> Result<(), TestError> {
    let mut fixture = Fixture::new(true)?;
    let compat = keld_ipc::channel_table::COMPAT_CONTROL.wire_id();
    assert_eq!(
        fixture.subscribe(compat, 40)?,
        LifecycleResponse::SubscribeRefused {
            reason: SubscribeRefusal::NotSubscribable
        },
        "selected compatibility cannot overtake Window replay",
    );
    assert_eq!(
        fixture.subscribe(keld_ipc::channel_table::WINDOW.wire_id(), 41)?,
        LifecycleResponse::Subscribed,
    );
    assert_eq!(
        fixture.subscribe(compat, 42)?,
        LifecycleResponse::Subscribed,
        "the selected link must enroll its genuine compatibility consumer",
    );
    assert_eq!(
        fixture.subscribe(compat, 43)?,
        LifecycleResponse::Subscribed
    );
    fixture.worker.stop_and_join()?;
    Ok(())
}

#[test]
fn ordinary_window_subscription_does_not_enroll_compatibility() -> Result<(), TestError> {
    let mut fixture = Fixture::new(false)?;
    assert_eq!(
        fixture.subscribe(keld_ipc::channel_table::WINDOW.wire_id(), 51)?,
        LifecycleResponse::Subscribed,
    );
    assert_eq!(
        fixture.subscribe(keld_ipc::channel_table::COMPAT_CONTROL.wire_id(), 52)?,
        LifecycleResponse::SubscribeRefused {
            reason: SubscribeRefusal::NotSubscribable
        },
    );
    fixture.worker.stop_and_join()?;
    Ok(())
}

#[test]
fn compat_subscription_commits_after_write_and_clears_on_role_retirement() -> Result<(), TestError>
{
    use crate::app_session::window_registry::WindowOwner;
    use std::time::Duration;
    let mut fixture = Fixture::new(true)?;
    assert_eq!(
        fixture.subscribe(keld_ipc::channel_table::WINDOW.wire_id(), 61)?,
        LifecycleResponse::Subscribed,
    );
    let (held, resume) = fixture
        .router
        .primary_writer
        .as_ref()
        .expect("physical writer")
        .hold_next_dequeue_for_test();
    let router = fixture.router.clone();
    let caller = fixture.caller.clone();
    let publish = std::thread::spawn(move || {
        router.subscribe_window_ordered(
            &caller,
            CorrelationId(62),
            keld_ipc::channel_table::COMPAT_CONTROL.wire_id(),
        )
    });
    held.recv_timeout(Duration::from_secs(3))?;
    assert!(
        fixture
            .router
            .windows
            .as_ref()
            .expect("Window owner")
            .lock()
            .expect("Registry")
            .compat_subscribed
            .is_none(),
        "queued ACK is not a completed subscription"
    );
    resume.send(())?;
    publish.join().expect("subscription owner joined")?;
    let (header, bytes) = link::read_frame(&mut fixture.peer)?;
    assert_eq!(header.corr, CorrelationId(62));
    assert_eq!(
        codec::decode::<LifecycleResponse>(&bytes)?,
        LifecycleResponse::Subscribed
    );
    let owner = WindowOwner::new(fixture.caller.identity, fixture.caller.attempt);
    assert_eq!(
        fixture
            .router
            .windows
            .as_ref()
            .expect("Window owner")
            .lock()
            .expect("Registry")
            .compat_subscribed,
        Some(owner)
    );
    fixture.router.retire_generation(fixture.caller.attempt)?;
    assert!(
        fixture
            .router
            .windows
            .as_ref()
            .expect("Window owner")
            .lock()
            .expect("Registry")
            .compat_subscribed
            .is_none(),
        "a replacement must subscribe on its own link"
    );
    fixture.worker.stop_and_join()?;
    Ok(())
}

#[test]
fn foreign_reader_allocation_cannot_subscribe_on_the_same_numeric_attempt() -> Result<(), TestError>
{
    use keld_ipc::AppLinkDeadlines as _;
    use std::io::{self, Read as _};
    use std::sync::atomic::AtomicBool;
    use std::time::Duration;
    let mut fixture = Fixture::new(true)?;
    assert_eq!(
        fixture.subscribe(keld_ipc::channel_table::WINDOW.wire_id(), 71)?,
        LifecycleResponse::Subscribed,
    );
    let foreign = PrimaryCallerContext {
        reader_stop: Arc::new(AtomicBool::new(false)),
        ..fixture.caller.clone()
    };
    fixture.router.subscribe_window_ordered(
        &foreign,
        CorrelationId(72),
        keld_ipc::channel_table::COMPAT_CONTROL.wire_id(),
    )?;
    assert!(
        fixture
            .router
            .windows
            .as_ref()
            .expect("Window owner")
            .lock()
            .expect("Registry")
            .compat_subscribed
            .is_none()
    );
    fixture
        .peer
        .set_app_link_read_deadline(Some(Duration::from_millis(60)))?;
    let error = fixture
        .peer
        .read(&mut [0])
        .expect_err("foreign caller must publish zero bytes");
    assert!(matches!(
        error.kind(),
        io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
    ));
    fixture
        .peer
        .set_app_link_read_deadline(Some(Duration::from_secs(3)))?;
    assert_eq!(
        fixture.subscribe(keld_ipc::channel_table::COMPAT_CONTROL.wire_id(), 73)?,
        LifecycleResponse::Subscribed,
        "the actual caller remains healthy",
    );
    fixture.worker.stop_and_join()?;
    Ok(())
}
