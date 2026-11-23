//! Bounded observation relays around the unchanged native and Core owners.
use super::*;
use keld_ipc::window::{WindowGeneration, WindowId, WindowRef};
use serde_json::{Value, json};

pub(super) struct Controller {
    handle: PrimaryRouterHandle,
    caller: PrimaryCallerContext,
    control: BufReader<TcpStream>,
    preload: PathBuf,
    uri: String,
    commands: Sender<AppWindowCommand>,
    ready: Receiver<()>,
    requests: Receiver<RendererBridgeRequest>,
    request_tx: Option<SyncSender<RendererBridgeRequest>>,
    request_pending: Option<RendererBridgeRequest>,
    outcomes: Receiver<RendererBridgeOutcome>,
    outcome_tx: Option<SyncSender<RendererBridgeOutcome>>,
    outcome_pending: Option<RendererBridgeOutcome>,
    outcome_eof: bool,
    facts: Receiver<NativeFact>,
    source: Arc<RendererOutcomes>,
    wake: RendererOutcomeWake,
    window: Option<WindowRef>,
    committed: Option<CheckedNativeDocumentLease>,
    registered: Option<CheckedNativeDocumentLease>,
    held: Option<Receiver<()>>,
    resume: Option<SyncSender<()>>,
    writer_held: bool,
    finished: bool,
    allow_ready: bool,
    ready_count: usize,
    completed: bool,
}

impl Controller {
    pub(super) fn new(
        handle: PrimaryRouterHandle,
        caller: PrimaryCallerContext,
        control: BufReader<TcpStream>,
        preload: PathBuf,
        uri: String,
        commands: Sender<AppWindowCommand>,
        ready: Receiver<()>,
        requests: Receiver<RendererBridgeRequest>,
        request_tx: SyncSender<RendererBridgeRequest>,
        outcomes: Receiver<RendererBridgeOutcome>,
        outcome_tx: SyncSender<RendererBridgeOutcome>,
        facts: Receiver<NativeFact>,
        source: Arc<RendererOutcomes>,
        wake: RendererOutcomeWake,
    ) -> Self {
        Self {
            handle,
            caller,
            control,
            preload,
            uri,
            commands,
            ready,
            requests,
            request_tx: Some(request_tx),
            request_pending: None,
            outcomes,
            outcome_tx: Some(outcome_tx),
            outcome_pending: None,
            outcome_eof: false,
            facts,
            source,
            wake,
            window: None,
            committed: None,
            registered: None,
            held: None,
            resume: None,
            writer_held: false,
            finished: false,
            allow_ready: false,
            ready_count: 0,
            completed: false,
        }
    }

    fn read_control(&mut self) -> String {
        let mut line = String::new();
        assert!(
            self.control
                .read_line(&mut line)
                .expect("actual controlled Runtime reply")
                > 0
        );
        line.trim_end().to_owned()
    }

    fn command(&mut self, command: &str) {
        writeln!(self.control.get_mut(), "{command}").expect("actual controlled Runtime request");
    }

    fn subscribe(&mut self, name: &str) {
        self.command(name);
        assert_eq!(self.read_control(), format!("{name}-OK"));
    }

    fn window_reply(&mut self) -> Value {
        let line = self.read_control();
        serde_json::from_str(
            line.strip_prefix("ROUTE_WINDOW ")
                .expect("actual Window reply"),
        )
        .expect("canonical decoded Window response")
    }

    fn native_observation(&self) -> Option<(bool, bool)> {
        let window = self.window?;
        let document = self.committed.as_ref()?;
        self.handle
            .windows
            .as_ref()
            .expect("original Window owner")
            .lock()
            .expect("Registry observation")
            .native_route_observation_for_test(&self.caller, window, document)
    }

    fn observe_fact(&mut self, context: NativeNavigationContext, fact: OriginalNavigationFact) {
        if let OriginalNavigationFact::Committed { document, .. } = &fact {
            assert!(self.committed.is_none(), "one actual fixture navigation");
            let (held, resume) = self
                .handle
                .primary_writer_owner()
                .expect("canonical writer")
                .hold_next_dequeue_for_test();
            self.held = Some(held);
            self.resume = Some(resume);
            self.committed = Some(document.clone());
            println!(
                "KELD_CORE_NATIVE_COMMITTED view={:?} generation={} current={}",
                document.stamp().view(),
                document.stamp().observed_generation(),
                document.is_current(),
            );
        }
        if matches!(fact, OriginalNavigationFact::Finished { .. }) {
            self.finished = true;
        }
        self.handle
            .capture_original_navigation_fact(context, fact)
            .expect("same observed native fact enters its production owner");
    }

    fn inspect_outcome(&mut self, outcome: &RendererBridgeOutcome) {
        match outcome {
            RendererBridgeOutcome::ControlCapacity => {}
            RendererBridgeOutcome::RouteState {
                webview,
                navigation,
                ready,
                role,
                retirement,
                control,
            } => {
                assert!(
                    self.allow_ready,
                    "ready route preceded the positive WINDOW commit receipt"
                );
                assert!(*ready, "first native route must be ready");
                assert!(retirement.is_none());
                assert!(
                    control.is_some(),
                    "the SAME DTO retains its paid CONTROL reservation"
                );
                let document = self.committed.as_ref().expect("actual native commit");
                assert_eq!(*webview, document.stamp().view());
                assert_eq!(
                    *navigation,
                    u64::from(document.stamp().observed_generation())
                );
                assert!(role.matches(&self.caller.reader_stop));
                assert!(role.is_live());
                assert_eq!(self.native_observation(), Some((true, true)));
                self.ready_count += 1;
                assert_eq!(
                    self.ready_count, 1,
                    "duplicate readiness for the same document"
                );
            }
            _ => panic!("identity-only route fixture received an application outcome"),
        }
    }

    /// Return capacity only after retaining the actual dequeued object. Every
    /// retry puts that same value back; no reconstructed lease or reservation.
    fn pump(&mut self) -> bool {
        let mut progressed = false;
        while let Ok((context, fact)) = self.facts.try_recv() {
            self.observe_fact(context, fact);
            progressed = true;
        }
        if self.request_pending.is_none() && self.request_tx.is_some() {
            match self.requests.try_recv() {
                Ok(request) => {
                    assert!(matches!(
                        request.operation(),
                        RendererBridgeOperation::Registered
                    ));
                    let document = request.document_lease().expect("actual registration lease");
                    assert!(self.registered.is_none(), "one actual Registered notice");
                    self.registered = Some(document.clone());
                    println!(
                        "KELD_CORE_NATIVE_REGISTERED view={:?} generation={} current={}",
                        document.stamp().view(),
                        document.stamp().observed_generation(),
                        document.is_current(),
                    );
                    self.request_pending = Some(request);
                    progressed = true;
                }
                Err(TryRecvError::Disconnected) => {
                    self.request_tx.take(); // actual EOF, never a logical timeout
                    progressed = true;
                }
                Err(TryRecvError::Empty) => {}
            }
        }
        if let Some(request) = self.request_pending.take() {
            match self
                .request_tx
                .as_ref()
                .expect("live request relay")
                .try_send(request)
            {
                Ok(()) => progressed = true,
                Err(TrySendError::Full(request)) => self.request_pending = Some(request),
                Err(TrySendError::Disconnected(_)) => {
                    panic!("Core dispatcher ended before native EOF")
                }
            }
        }
        if self
            .held
            .as_ref()
            .is_some_and(|held| held.try_recv().is_ok())
        {
            self.writer_held = true;
            self.held = None;
            progressed = true;
        }
        self.source
            .flush()
            .expect("actual retained Core source progress");
        if self.outcome_pending.is_none() && !self.outcome_eof {
            match self.outcomes.try_recv() {
                Ok(outcome) => {
                    self.outcome_pending = Some(outcome);
                    self.source
                        .outcome_dequeued()
                        .expect("actual relay dequeue progress");
                    let outcome = self.outcome_pending.take().expect("same retained outcome");
                    self.inspect_outcome(&outcome);
                    self.outcome_pending = Some(outcome);
                    progressed = true;
                }
                Err(TryRecvError::Disconnected) => {
                    self.outcome_eof = true;
                    self.outcome_tx.take();
                    self.wake.notify().expect("actual native outcome EOF wake");
                    progressed = true;
                }
                Err(TryRecvError::Empty) => {}
            }
        }
        if let Some(outcome) = self.outcome_pending.take() {
            match self
                .outcome_tx
                .as_ref()
                .expect("live native outcome relay")
                .try_send(outcome)
            {
                Ok(()) => {
                    self.wake
                        .notify()
                        .expect("native wake follows original DTO transfer");
                    progressed = true;
                }
                Err(TrySendError::Full(outcome)) => self.outcome_pending = Some(outcome),
                Err(TrySendError::Disconnected(_)) => {
                    panic!("native receiver ended before disposal")
                }
            }
        }
        progressed
    }

    fn wait_until(&mut self, phase: &str, done: impl Fn(&Self) -> bool) {
        let deadline = Instant::now() + BOUND;
        loop {
            self.pump();
            if done(self) {
                return;
            }
            if Instant::now() >= deadline {
                eprintln!(
                    "KELD_CORE_NATIVE_WAIT_TIMEOUT phase={phase} committed={} registered={} writer_held={} observation={:?} routes={}",
                    self.committed.is_some(),
                    self.registered.is_some(),
                    self.writer_held,
                    self.native_observation(),
                    self.ready_count,
                );
                panic!("bounded native acceptance expired: {phase}");
            }
            thread::yield_now();
        }
    }

    pub(super) fn run(mut self) {
        self.subscribe("SUBSCRIBE_WINDOW");
        self.ready
            .recv_timeout(BOUND)
            .expect("actual selected desktop Ready");
        let create = json!({
            "variant": "CreateWithPreload", "width": 640, "height": 480,
            "x": null, "y": null,
            "preload_absolute": self.preload.to_str().expect("source-qualified preload"),
            "additional_arguments": []
        });
        self.command(&format!("ROUTE_WINDOW {create}"));
        let created = self.window_reply();
        assert_eq!(created["variant"], "Created");
        self.window = Some(WindowRef {
            id: WindowId(
                u32::try_from(created["window"]["id"].as_u64().expect("actual Window id"))
                    .expect("u32 Window id"),
            ),
            incarnation: WindowGeneration(
                created["window"]["incarnation"]
                    .as_str()
                    .expect("exact serialized incarnation")
                    .parse()
                    .expect("u64 incarnation"),
            ),
        });
        self.subscribe("SUBSCRIBE_COMPAT");
        let load = json!({
            "variant": "LoadUrl", "window": created["window"], "uri": self.uri
        });
        self.command(&format!("ROUTE_WINDOW {load}"));
        self.wait_until(
            "physical commit and registration with held Window write",
            |this| this.writer_held && this.native_observation() == Some((true, false)),
        );
        assert!(
            self.committed
                .as_ref()
                .expect("actual committed lease")
                .same_binding(self.registered.as_ref().expect("actual Registered lease"))
        );
        self.handle
            .service_renderer_native_capacity()
            .expect("real route source under held receipt");
        while self.pump() {}
        assert_eq!(
            self.ready_count, 0,
            "no route can escape before positive receipt"
        );
        println!(
            "KELD_CORE_NATIVE_ROUTE_HELD actual_commit=true actual_registration=true positive_receipt=false routes=0"
        );

        self.allow_ready = true;
        self.resume
            .take()
            .expect("actual held writer")
            .send(())
            .expect("resume same writer");
        self.wait_until("actual native Finished", |this| this.finished);
        assert_eq!(self.window_reply()["variant"], "Loaded");
        let compat = self
            .handle
            .renderer_compat_session()
            .expect("same compatibility owner")
            .expect("attached compatibility ledger");
        let window = self.window.expect("actual Window pair");
        self.wait_until("one exact route and native storage disposal", |this| {
            this.ready_count == 1 && compat.native_storage_is_quiescent(window)
        });
        self.subscribe("SUBSCRIBE_COMPAT");
        self.handle
            .service_renderer_native_capacity()
            .expect("idempotent subscription source turn");
        while self.pump() {}
        assert_eq!(self.ready_count, 1);
        println!(
            "KELD_CORE_NATIVE_ROUTE_DISPOSED paid_routes=1 native_storage_quiescent=true duplicate_subscribe_no_route=true"
        );

        // End Core's managed session while its UI command owner is still live.
        // This fixture makes no public application Quit acceptance claim.
        self.handle
            .window_main_owner_stopping(true)
            .expect("Core session ends before the UI command owner");
        self.commands
            .send(AppWindowCommand::Quit)
            .expect("host-owned fixture cleanup");
        self.wait_until("actual request and outcome EOF", |this| {
            this.request_tx.is_none() && this.outcome_eof && this.outcome_pending.is_none()
        });
        self.completed = true;
    }
}

impl Drop for Controller {
    fn drop(&mut self) {
        if let Some(resume) = self.resume.take() {
            let _ = resume.send(());
        }
        if !self.completed {
            let _ = self.commands.send(AppWindowCommand::Fatal);
        }
    }
}
