//! Bounded observation relays around the unchanged native and Core owners.
use super::*;
use keld_ipc::window::{WindowGeneration, WindowId, WindowRef};
use serde_json::{Value, json};

#[derive(Default)]
struct RoundtripObservation {
    preflight: Option<u32>,
    accepted: bool,
    send: Option<u32>,
    send_result: bool,
}

#[derive(Default)]
struct RequestObservation {
    preflights: Vec<u32>,
    accepted: usize,
    sends: Vec<u32>,
    send_results: usize,
}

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
    early_listener: bool,
    roundtrip: Option<RoundtripObservation>,
    request_roundtrip: Option<RequestObservation>,
    packed_request: bool,
    public_sdk: bool,
    numeric: Option<NumericCase>,
    numeric_input_count: usize,
    numeric_terminal_count: usize,
    replay_b_requested: bool,
    window: Option<WindowRef>,
    committed: Option<CheckedNativeDocumentLease>,
    registered: Option<CheckedNativeDocumentLease>,
    held: Option<Receiver<()>>,
    resume: Option<SyncSender<()>>,
    writer_held: bool,
    finished: bool,
    allow_ready: bool,
    ready_count: usize,
    event_count: usize,
    consumed_count: usize,
    quiesced_count: usize,
    event_release_count: usize,
    allow_event_release: bool,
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
        early_listener: bool,
        roundtrip: bool,
        request_roundtrip: bool,
        packed_request: bool,
        public_sdk: bool,
        numeric: Option<NumericCase>,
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
            early_listener,
            roundtrip: roundtrip.then(RoundtripObservation::default),
            request_roundtrip: request_roundtrip.then(RequestObservation::default),
            packed_request,
            public_sdk,
            numeric,
            numeric_input_count: 0,
            numeric_terminal_count: 0,
            replay_b_requested: false,
            window: None,
            committed: None,
            registered: None,
            held: None,
            resume: None,
            writer_held: false,
            finished: false,
            allow_ready: false,
            ready_count: 0,
            event_count: 0,
            consumed_count: 0,
            quiesced_count: 0,
            event_release_count: 0,
            allow_event_release: roundtrip || request_roundtrip,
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

    /// A separate Windows process posts the real WM_CLOSE to the exact
    /// process-owned top-level Tao window. Its HWND is retained for OS proof
    /// after the authenticated Host Veto. This changes no native dispatch.
    fn probe_native_close(&self, action: &str, hwnd: Option<i64>) -> i64 {
        let script = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("src/app_session/tests/fixtures/core_original_request_wm_close.ps1");
        let mut command = std::process::Command::new("powershell.exe");
        command
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
                "-File",
            ])
            .arg(script)
            .arg("-Action")
            .arg(action)
            .arg("-OwnerPid")
            .arg(std::process::id().to_string());
        if let Some(hwnd) = hwnd {
            command.arg("-Hwnd").arg(hwnd.to_string());
        }
        let result = command.output().expect("real Win32 WM_CLOSE helper launch");
        assert!(
            result.status.success(),
            "real Win32 close helper failed: status={:?} stdout={} stderr={}",
            result.status,
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        );
        let output = String::from_utf8(result.stdout).expect("Win32 helper output is UTF-8");
        let prefix = match action {
            "Post" => "KELD_WM_CLOSE_POSTED",
            "Verify" => "KELD_WM_CLOSE_RETAINED",
            _ => panic!("unknown physical WM_CLOSE fixture operation"),
        };
        let raw = output
            .split_whitespace()
            .find_map(|part| part.strip_prefix("hwnd="))
            .expect("Win32 helper reported exact HWND");
        assert!(
            output.contains(prefix),
            "Win32 helper returned wrong operation: {output}"
        );
        let observed: i64 = raw.parse().expect("Win32 helper returned numeric HWND");
        assert!(observed > 0, "Win32 reported a missing native HWND");
        if let Some(expected) = hwnd {
            assert_eq!(observed, expected, "dirty Cancel changed physical HWND");
        }
        println!("{prefix} hwnd={observed} owner={}", std::process::id());
        observed
    }

    fn subscribe(&mut self, name: &str) {
        self.command(name);
        assert_eq!(self.read_control(), format!("{name}-OK"));
    }

    fn window_reply(&mut self) -> Value {
        let line = self.read_control();
        let prefix = if self.public_sdk {
            "ROUTE_PUBLIC_WINDOW "
        } else {
            "ROUTE_WINDOW "
        };
        serde_json::from_str(
            line.strip_prefix(prefix)
                .expect("actual correlated Window reply"),
        )
        .expect("canonical decoded Window response")
    }

    fn window_command(&mut self, value: &Value) {
        let prefix = if self.public_sdk {
            "ROUTE_PUBLIC_WINDOW"
        } else {
            "ROUTE_WINDOW"
        };
        self.command(&format!("{prefix} {value}"));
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
            if self.replay_b_requested {
                let old = self.committed.as_ref().expect("A was genuinely committed");
                assert!(!old.is_current(), "B's native commit revoked original A");
                assert!(
                    document.stamp().observed_generation() > old.stamp().observed_generation(),
                    "B is a distinct actual native committed document",
                );
                println!(
                    "KELD_CORE_NUMERIC_REPLAY_RECOMMITTED A_revoked=true A_gen={} B_gen={}",
                    old.stamp().observed_generation(),
                    document.stamp().observed_generation(),
                );
                self.registered = None;
                self.finished = false;
                self.writer_held = false;
            } else {
                assert!(self.committed.is_none(), "one actual fixture navigation");
            }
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
        match &fact {
            OriginalNavigationFact::FinishedUnitPinchV1 { proof } => {
                let document = self.committed.as_ref().expect("actual selected commit");
                assert!(document.is_current());
                assert_eq!(proof.stamp(), document.stamp());
                assert!(
                    !self.finished,
                    "one native qualified finish per selected document"
                );
                self.finished = true;
            }
            OriginalNavigationFact::Finished { .. } => {
                panic!("selected original fixture received an unqualified native finish")
            }
            _ => {}
        }
        self.handle
            .capture_original_navigation_fact(context, fact)
            .expect("same observed native fact enters its production owner");
    }

    fn inspect_outcome(&mut self, outcome: &RendererBridgeOutcome) {
        match outcome {
            RendererBridgeOutcome::ControlCapacity => {}
            RendererBridgeOutcome::Reply {
                webview,
                navigation,
                request,
                payload,
                numeric_result,
            } => {
                assert!(matches!(
                    self.numeric,
                    Some(
                        NumericCase::Allow
                            | NumericCase::HeldReply
                            | NumericCase::Replay
                            | NumericCase::Iframe
                    )
                ));
                let document = self
                    .committed
                    .as_ref()
                    .expect("actual native Echo document");
                assert_eq!(*webview, document.stamp().view());
                assert_eq!(
                    *navigation,
                    u64::from(document.stamp().observed_generation())
                );
                assert!(numeric_result.as_ref().is_some_and(|token| {
                    token.matches_request(*webview, *navigation, *request, document)
                }));
                assert_eq!(
                    payload,
                    &[
                        14, 110, 97, 116, 105, 118, 101, 45, 101, 99, 104, 111, 45, 111, 107, 18
                    ],
                    "only authenticated Bun Echo response bytes may be published"
                );
                self.numeric_terminal_count += 1;
                assert_eq!(self.numeric_terminal_count, 1);
                println!(
                    "KELD_CORE_NUMERIC_NATIVE_REPLY exact_view=true prepaid=true raw_response=true"
                );
            }
            RendererBridgeOutcome::Error {
                webview,
                navigation,
                request,
                code,
                numeric_result,
                ..
            } => {
                assert!(matches!(
                    self.numeric,
                    Some(NumericCase::Deny | NumericCase::ApplicationError)
                ));
                let document = self
                    .committed
                    .as_ref()
                    .expect("actual native Echo document");
                assert_eq!(*webview, document.stamp().view());
                assert_eq!(
                    *navigation,
                    u64::from(document.stamp().observed_generation())
                );
                assert!(numeric_result.as_ref().is_some_and(|token| {
                    token.matches_request(*webview, *navigation, *request, document)
                }));
                assert_eq!(
                    code,
                    if self.numeric == Some(NumericCase::Deny) {
                        "KELD-GUARD003"
                    } else {
                        "KELD-API-001"
                    }
                );
                self.numeric_terminal_count += 1;
                assert_eq!(self.numeric_terminal_count, 1);
                println!(
                    "KELD_CORE_NUMERIC_NATIVE_ERROR case={:?} code={code} exact_view=true prepaid=true",
                    self.numeric
                );
            }
            RendererBridgeOutcome::RouteState {
                webview,
                navigation,
                ready,
                role,
                retirement,
                control,
            } => {
                if self.numeric == Some(NumericCase::Replay) && !*ready {
                    assert!(
                        self.replay_b_requested,
                        "retirement must follow the actual successor navigation",
                    );
                    println!("KELD_CORE_NUMERIC_REPLAY_ROUTE_RETIRED old_ready=false");
                    return;
                }
                assert!(
                    self.allow_ready,
                    "ready route preceded the positive WINDOW commit receipt"
                );
                assert!(*ready, "native route must be ready");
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
                    self.ready_count,
                    if self.numeric == Some(NumericCase::Replay) && self.replay_b_requested {
                        2
                    } else {
                        1
                    },
                    "only one positive route may enter each actual document"
                );
            }
            RendererBridgeOutcome::Event {
                webview,
                navigation,
                request,
                document,
                role,
                storage,
                channel,
                ..
            } => {
                assert_eq!(
                    self.ready_count,
                    if self.replay_b_requested { 2 } else { 1 }
                );
                assert_ne!(*request, 0);
                assert!(
                    storage.is_some(),
                    "actual event retains its same paid DATA storage"
                );
                // Renderer-to-main messages use Preflight/Send. This native
                // Event is the main-to-original-document reply.
                let expected_topic = if self.request_roundtrip.is_some() {
                    "mainResp"
                } else {
                    "nativeProbe"
                };
                assert_eq!(channel, expected_topic);
                assert!(document.same_binding(self.committed.as_ref().unwrap()));
                assert_eq!(*webview, document.stamp().view());
                assert_eq!(
                    *navigation,
                    u64::from(document.stamp().observed_generation())
                );
                assert!(role.matches(&self.caller.reader_stop));
                self.event_count += 1;
                assert_eq!(self.event_count, 1, "one physical addressed original reply");
            }
            RendererBridgeOutcome::EventReleased { .. } => {
                assert!(
                    self.allow_event_release,
                    "native DATA release preceded its actual positive terminal writer receipt"
                );
                assert_eq!(self.event_count, 1);
                assert_eq!(self.consumed_count, 1);
                assert_eq!(self.quiesced_count, 1);
                self.event_release_count += 1;
                assert_eq!(self.event_release_count, 1);
            }
            RendererBridgeOutcome::Preflight {
                webview,
                navigation,
                request,
                accepted,
                control,
            } => {
                if let Some(observed) = self.request_roundtrip.as_mut() {
                    assert_eq!(observed.preflights.get(observed.accepted), Some(request));
                    assert!(*accepted, "request topic allowed by original Guard");
                    assert!(observed.accepted < 1);
                    observed.accepted += 1;
                } else {
                    let observed = self.roundtrip.as_mut().expect("only roundtrip preflight");
                    assert_eq!(observed.preflight, Some(*request));
                    assert!(!observed.accepted, "one exact preflight result");
                    assert!(*accepted, "actual Guard/role/route preflight accepted");
                    observed.accepted = true;
                }
                assert!(control.is_some(), "same paid preflight CONTROL owner");
                let document = self.committed.as_ref().expect("actual committed document");
                assert_eq!(*webview, document.stamp().view());
                assert_eq!(
                    *navigation,
                    u64::from(document.stamp().observed_generation())
                );
            }
            RendererBridgeOutcome::SendResult {
                webview,
                navigation,
                request,
                disposition,
                control,
            } => {
                if let Some(observed) = self.request_roundtrip.as_mut() {
                    assert_eq!(observed.sends.get(observed.send_results), Some(request));
                    assert!(observed.send_results < 1);
                    observed.send_results += 1;
                } else {
                    let observed = self.roundtrip.as_mut().expect("only roundtrip SendResult");
                    assert_eq!(observed.send, Some(*request));
                    assert!(!observed.send_result, "one exact SendResult");
                    observed.send_result = true;
                }
                assert_eq!(
                    *disposition,
                    keld_wv::wv_link::WvTerminalDisposition::Consumed,
                    "physical renderer Send did not reach the Bun consumer: request={request} sent={:?} results={:?}",
                    self.request_roundtrip.as_ref().map(|seen| &seen.sends),
                    self.request_roundtrip
                        .as_ref()
                        .map(|seen| seen.send_results)
                );
                assert!(control.is_some(), "same paid SendResult CONTROL owner");
                let document = self.committed.as_ref().expect("actual committed document");
                assert_eq!(*webview, document.stamp().view());
                assert_eq!(
                    *navigation,
                    u64::from(document.stamp().observed_generation())
                );
            }
            _ => panic!("route/event fixture received an unrelated application outcome"),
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
                    match request.operation() {
                        RendererBridgeOperation::Registered => {
                            let document =
                                request.document_lease().expect("actual registration lease");
                            assert!(
                                self.registered.is_none(),
                                "one Registered per actual native document"
                            );
                            self.registered = Some(document.clone());
                            println!(
                                "KELD_CORE_NATIVE_REGISTERED view={:?} generation={} current={}",
                                document.stamp().view(),
                                document.stamp().observed_generation(),
                                document.is_current(),
                            );
                        }
                        RendererBridgeOperation::Consumed { disposition } => {
                            let expected = if self.early_listener
                                || self.request_roundtrip.is_some()
                                || self.numeric.is_some()
                            {
                                keld_wv::wv_link::WvConsumerDisposition::Consumed
                            } else {
                                keld_wv::wv_link::WvConsumerDisposition::NoListener
                            };
                            assert_eq!(*disposition, expected);
                            self.consumed_count += 1;
                            assert_eq!(self.consumed_count, 1);
                        }
                        RendererBridgeOperation::EventQuiesced { completed } => {
                            assert!(*completed, "actual native API returned success");
                            self.quiesced_count += 1;
                            assert_eq!(self.quiesced_count, 1);
                        }
                        RendererBridgeOperation::Preflight { .. }
                        | RendererBridgeOperation::Send { .. } => {
                            self.observe_roundtrip_input(&request);
                        }
                        RendererBridgeOperation::Invoke => {
                            self.observe_numeric_input(&request);
                        }
                        RendererBridgeOperation::Retired => {
                            assert!(!request.document_lease().unwrap().is_current());
                        }
                        _ => panic!("route/event fixture received an unrelated native request"),
                    }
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

    fn observe_numeric_input(&mut self, request: &RendererBridgeRequest) {
        assert!(
            self.numeric.is_some(),
            "only numeric fixture can enter Invoke"
        );
        assert_eq!(
            self.ready_count,
            if self.replay_b_requested { 2 } else { 1 },
            "numeric call needs the current registered native route",
        );
        let document = self
            .committed
            .as_ref()
            .expect("actual native numeric document");
        if self.numeric == Some(NumericCase::Replay) {
            // B is held by the real paid-route Ready publication. The
            // scheduler must have rejected saved A COM args in that SAME
            // creating-STA turn, before B can enter any Core/Bun effect.
            let (saved_a_generation, refused_on_b_generation) =
                keld_wv::webview2::original_numeric_replay_observation_for_test();
            assert!(
                saved_a_generation != 0,
                "real A native COM callback was not held"
            );
            assert_eq!(
                refused_on_b_generation,
                document.stamp().observed_generation(),
                "B cannot enter before the scheduled saved-A callback was refused after its paid route",
            );
            assert_eq!(
                self.numeric_input_count, 0,
                "scheduled A must create no numeric Core effect",
            );
            println!(
                "KELD_CORE_NUMERIC_REPLAY_B_INPUT_ORDER saved_A_refused_first=true B_paid_route=true one_B_effect=true"
            );
        }
        assert!(
            request
                .document_lease()
                .is_some_and(|lease| lease.same_binding(document))
        );
        assert!(
            request
                .role_witness()
                .is_some_and(|role| role.matches(&self.caller.reader_stop))
        );
        assert_eq!(request.url(), Some(self.uri.as_str()));
        assert_eq!(request.origin(), Some("file://"));
        assert_eq!(request.channel(), keld_ipc::channel_table::ECHO.wire_id());
        assert_eq!(
            request.payload(),
            &[11, 110, 97, 116, 105, 118, 101, 45, 101, 99, 104, 111, 17],
            "numeric page input was copied without altering Echo bytes"
        );
        self.numeric_input_count += 1;
        assert_eq!(self.numeric_input_count, 1);
        println!(
            "KELD_CORE_NUMERIC_NATIVE_INPUT exact_source=true role=true epoch=true bytes=true"
        );
    }

    fn observe_roundtrip_input(&mut self, request: &RendererBridgeRequest) {
        assert_eq!(
            self.ready_count,
            if self.replay_b_requested { 2 } else { 1 },
            "no preflight or Send before current paid route"
        );
        let document = self.committed.as_ref().expect("actual committed document");
        assert!(request.document_lease().unwrap().same_binding(document));
        assert!(
            request
                .role_witness()
                .unwrap()
                .matches(&self.caller.reader_stop)
        );
        assert_eq!(request.url(), Some(self.uri.as_str()));
        assert_eq!(request.origin(), Some("file://"));
        assert!(request.native_origin_tuple().is_none());
        assert_ne!(request.request(), 0);
        if let Some(observed) = self.request_roundtrip.as_mut() {
            match request.operation() {
                RendererBridgeOperation::Preflight { channel } => {
                    let index = observed.preflights.len();
                    let topic = ["rendererReq"]
                        .get(index)
                        .expect("exactly one real original call");
                    assert_eq!(channel, topic);
                    observed.preflights.push(request.request());
                }
                RendererBridgeOperation::Send {
                    channel,
                    original_call,
                } => {
                    let index = observed.sends.len();
                    let topic = ["rendererReq"]
                        .get(index)
                        .expect("exactly one real original send");
                    assert_eq!(channel, topic);
                    assert!(
                        observed.accepted > index,
                        "positive Guard before actual Send"
                    );
                    assert_eq!(observed.preflights.get(index), Some(original_call));
                    observed.sends.push(request.request());
                    assert!(!request.payload().is_empty());
                }
                _ => panic!("unexpected native request for application acceptance"),
            }
            return;
        }
        let observed = self.roundtrip.as_mut().expect("only one-way roundtrip");
        match request.operation() {
            RendererBridgeOperation::Preflight { channel } => {
                assert_eq!(channel, "nativeProbe");
                assert!(observed.preflight.replace(request.request()).is_none());
            }
            RendererBridgeOperation::Send {
                channel,
                original_call,
            } => {
                assert_eq!(channel, "nativeProbe");
                assert!(observed.accepted, "Send follows actual positive preflight");
                assert_eq!(observed.preflight, Some(*original_call));
                assert!(observed.send.replace(request.request()).is_none());
                assert!(!request.payload().is_empty());
            }
            _ => panic!("roundtrip observer received a different operation"),
        }
    }

    /// Observe a real admitted Echo CALL while the authenticated Bun handler
    /// holds its reply. The other Runtime identities must not acquire the
    /// current numeric receive predicate while that CALL remains live.
    fn release_held_numeric_echo(&mut self) {
        assert_eq!(self.numeric, Some(NumericCase::HeldReply));
        self.wait_until(
            "actual held Bun Echo call with accepted Core correlation",
            |this| {
                this.numeric_input_count == 1
                    && this
                        .handle
                        .pending_numeric_reply_corr_for(&this.caller)
                        .is_some()
            },
        );
        let accepted = self
            .handle
            .pending_numeric_reply_corr_for(&self.caller)
            .expect("one real admitted current Runtime correlation");
        let foreign_role = PrimaryCallerContext {
            identity: self.caller.identity,
            attempt: self.caller.attempt,
            reader_stop: Arc::new(std::sync::atomic::AtomicBool::new(false)),
        };
        let foreign_attempt = PrimaryCallerContext {
            identity: self.caller.identity,
            attempt: self.caller.attempt.checked_add(1).expect("fixture attempt"),
            reader_stop: Arc::clone(&self.caller.reader_stop),
        };
        assert_eq!(
            self.handle.pending_numeric_reply_corr_for(&foreign_role),
            None,
            "wrong Runtime reader allocation cannot receive the original Echo",
        );
        assert_eq!(
            self.handle.pending_numeric_reply_corr_for(&foreign_attempt),
            None,
            "wrong generation attempt cannot receive the original Echo",
        );
        assert_eq!(
            self.numeric_terminal_count, 0,
            "no Core native outcome while the actual Bun Echo is withheld",
        );
        // Ask for the held witness only after the original Window Load
        // response has been read; unsolicited lines could overtake that reply.
        self.command("ROUTE_NUMERIC_WAIT_HELD");
        assert_eq!(
            self.read_control(),
            "ROUTE_NUMERIC_HELD",
            "Bun must independently report the original blocked Echo handler",
        );
        assert_eq!(
            self.handle.pending_numeric_reply_corr_for(&self.caller),
            Some(accepted),
            "pending Echo correlation cannot change while the peer is held",
        );
        println!(
            "KELD_CORE_NUMERIC_HELD_OBSERVED pending_corr_nonzero={} wrong_role_refused=true wrong_attempt_refused=true native_outcomes=0",
            accepted.0 != 0
        );
        self.command("ROUTE_NUMERIC_RELEASE");
        assert_eq!(
            self.read_control(),
            "ROUTE_NUMERIC_RELEASED",
            "release the one original authenticated Bun response",
        );
    }

    /// The same actual managed WebView2 receives a second Host LoadUrl, which
    /// revokes A and commits B. No fixture constructs or edits a document
    /// witness; all generations come from actual ContentLoading callbacks.
    fn recommit_numeric_document_b(&mut self, window: &Value) {
        assert_eq!(self.numeric, Some(NumericCase::Replay));
        let old = self.committed.as_ref().expect("actual A committed").clone();
        assert!(
            old.is_current(),
            "A was genuinely valid before the second load"
        );
        assert_eq!(self.ready_count, 1, "A had exactly one paid native route");
        // A has already sent a REAL WebMessageReceived callback. The opt-in
        // WV fixture retained its native COM args before they could enter Core.
        let a_generation = old.stamp().observed_generation();
        self.wait_until(
            "actual A native COM callback held before navigation",
            |_| {
                keld_wv::webview2::original_numeric_replay_observation_for_test()
                    == (a_generation, 0)
            },
        );
        assert_eq!(
            self.numeric_input_count, 0,
            "held actual A caused no Core Echo"
        );
        self.replay_b_requested = true;
        self.allow_ready = false;
        self.finished = false;
        self.writer_held = false;
        // Same frozen graph entry, distinct test-only query. This is a
        // genuine Host LoadUrl; the page selects B without relying on the
        // browser preserving window.name across file-scheme navigation.
        self.uri.push_str("?__keld_w1_replay_b=1");
        let load = json!({
            "variant": "LoadUrl",
            "window": window,
            "uri": self.uri,
        });
        self.command(&format!("ROUTE_WINDOW {load}"));
        self.wait_until(
            "second real native commit held before Window write",
            |this| {
                this.writer_held
                    && this.committed.as_ref().is_some_and(|b| {
                        b.stamp().observed_generation() > old.stamp().observed_generation()
                    })
                    && this.native_observation() == Some((true, false))
            },
        );
        assert!(!old.is_current(), "A remained revoked across B");
        assert!(
            self.committed
                .as_ref()
                .expect("B actual lease")
                .same_binding(self.registered.as_ref().expect("B actual Registered lease"))
        );
        self.handle
            .service_renderer_native_capacity()
            .expect("second real native route held before its Window receipt");
        while self.pump() {}
        assert_eq!(
            self.ready_count, 1,
            "B cannot publish a route before its own native Window receipt",
        );
        self.allow_ready = true;
        self.resume
            .take()
            .expect("actual B writer held")
            .send(())
            .expect("release B receipt on original writer");
        self.wait_until("second actual native Finished", |this| this.finished);
        assert_eq!(self.window_reply()["variant"], "Loaded");
        self.wait_until("second actual native paid route", |this| {
            this.ready_count == 2
        });
        assert!(!old.is_current());
        let b_generation = self
            .committed
            .as_ref()
            .expect("real B document")
            .stamp()
            .observed_generation();
        self.wait_until(
            "saved actual A COM arguments refused after B paid route",
            |_| {
                keld_wv::webview2::original_numeric_replay_observation_for_test()
                    == (a_generation, b_generation)
            },
        );
        println!(
            "KELD_CORE_NUMERIC_REPLAY_B_READY A_retired=true B_current=true B_registered=true B_paid_route_live=true paid_routes=2 scheduled_saved_A_refused_exactly=true new_generation=true"
        );
    }

    fn finish_roundtrip(&mut self) {
        let compat = self
            .handle
            .renderer_compat_session()
            .expect("same compatibility owner")
            .expect("attached compatibility ledger");
        let window = self.window.expect("actual Window pair");
        self.wait_until(
            "actual renderer Send and addressed original reply disposed",
            |this| {
                this.roundtrip
                    .as_ref()
                    .is_some_and(|observed| observed.send_result)
                    && (this.numeric.is_none()
                        || (this.numeric_input_count == 1 && this.numeric_terminal_count == 1))
                    && this.event_count == 1
                    && this.consumed_count == 1
                    && this.quiesced_count == 1
                    && this.event_release_count == 1
                    && compat.native_storage_is_quiescent(window)
            },
        );
        self.command("ROUTE_ROUNDTRIP_REPORT");
        let line = self.read_control();
        let report: Value = serde_json::from_str(
            line.strip_prefix("ROUTE_ROUNDTRIP ")
                .expect("actual production-source consumer report"),
        )
        .expect("roundtrip report JSON");
        let document = self.committed.as_ref().expect("same actual document");
        let observed = self.roundtrip.as_ref().expect("roundtrip observation");
        assert_eq!(report["webview"], document.stamp().view().0);
        assert_eq!(report["navigation"], document.stamp().observed_generation());
        assert_eq!(
            report["message"],
            observed.send.expect("actual Send correlation")
        );
        assert_eq!(report["url"], self.uri);
        assert_eq!(report["origin"], "file://");
        assert_eq!(report["window_id"], window.id.0);
        assert_eq!(
            report["window_incarnation"],
            window.incarnation.0.to_string()
        );
        assert_eq!(report["consumer_count"], 1);
        assert_eq!(report["release_count"], 1);
        assert_eq!(report["reply_disposition"], "Consumed");
        assert_eq!(report["pending_releases"], false);
        println!(
            "KELD_CORE_ROUNDTRIP_OBSERVED exact_native_input=true actual_main_consumer=true actual_addressed_reply=true actual_release_receipt=true"
        );
    }

    fn finish_request_roundtrip(&mut self) {
        let compat = self
            .handle
            .renderer_compat_session()
            .expect("same compatibility owner")
            .expect("attached compatibility ledger");
        let window = self.window.expect("Host-owned original Window pair");
        self.wait_until(
            "one renderer send, original page DOM callback and native release",
            |this| {
                this.request_roundtrip.as_ref().is_some_and(|observed| {
                    observed.preflights.len() == 1
                        && observed.accepted == 1
                        && observed.sends.len() == 1
                        && observed.send_results == 1
                }) && this.event_count == 1
                    && this.consumed_count == 1
                    && this.quiesced_count == 1
                    && this.event_release_count == 1
                    && compat.native_storage_is_quiescent(window)
            },
        );
        self.command("ROUTE_REQUEST_NEGATIVES");
        let negatives = self.read_control();
        let negative: Value = serde_json::from_str(
            negatives
                .strip_prefix("ROUTE_REQUEST_NEGATIVES ")
                .expect("real wrong-document replies"),
        )
        .expect("native refusal report");
        for key in ["stale", "wrongView"] {
            assert_eq!(
                negative[key], "HOST_RECEIPT_SETTLED",
                "Host settled the no-effect foreign-binding call for {key}"
            );
        }
        let code = negative["denied"]
            .as_str()
            .expect("Host denied ungranted reply");
        assert!(
            code.starts_with("KELD-"),
            "a live document with an ungranted topic must produce a typed Host refusal"
        );
        while self.pump() {}
        assert_eq!(
            self.event_count, 1,
            "stale or denied reply cannot replay mainResp"
        );
        assert_eq!(self.event_release_count, 1, "stale reply cannot mint DATA");
        assert!(
            compat.native_storage_is_quiescent(window),
            "stale and wrong-view replies retain no native DATA"
        );
        self.command("ROUTE_ARM_NATIVE_WM_CLOSE");
        assert_eq!(
            self.read_control(),
            "ROUTE_ARM_NATIVE_WM_CLOSE OK",
            "real Electron close listener armed before the OS event"
        );
        let hwnd = self.probe_native_close("Post", None);
        self.command("ROUTE_VERIFY_NATIVE_WM_CLOSE");
        let canceled = self.read_control();
        let close: Value = serde_json::from_str(
            canceled
                .strip_prefix("ROUTE_VERIFY_NATIVE_WM_CLOSE ")
                .expect("actual Tao WM_CLOSE to public Electron facade receipt"),
        )
        .expect("actual Host close-veto report");
        self.probe_native_close("Verify", Some(hwnd));
        assert_eq!(close["close_callbacks"], 1);
        assert_eq!(close["host_destroyed"], false);
        assert_eq!(close["pending_close"], false);
        assert_eq!(close["facade_destroyed"], false);
        assert_eq!(close["current_document"], true);
        self.wait_until("dirty Cancel retains native document", |this| {
            this.native_observation() == Some((true, true))
                && compat.native_storage_is_quiescent(window)
        });
        println!(
            "KELD_CORE_REQUEST_CANCEL_VETO_OBSERVED physical_wm_close=true tao_close_requested=true public_facade=true native_window_retained=true actual_host_veto_settled=true"
        );
        self.command("ROUTE_REQUEST_REPORT");
        let line = self.read_control();
        let report: Value = serde_json::from_str(
            line.strip_prefix("ROUTE_REQUEST_REPORT ")
                .expect("real Bun ipcMain and original callback report"),
        )
        .expect("actual real app report");
        assert_eq!(report["main_requests"], 1);
        assert_eq!(report["local_reply_refusals"], 1);
        assert_eq!(report["req_id"], 1);
        assert_eq!(report["url"], self.uri);
        assert_eq!(report["origin"], "file://");
        assert_eq!(report["window_id"], window.id.0);
        assert_eq!(
            report["window_incarnation"],
            window.incarnation.0.to_string()
        );
        if self.packed_request {
            super::packed_observation::assert_packed_imports(&self.preload, &report);
        }
        if self.public_sdk {
            for field in [
                "b2_public_created",
                "b2_public_loaded",
                "b2_public_local_refusal",
                "b2_public_host_refusal",
                "b2_public_event_not_authority",
            ] {
                assert_eq!(
                    report[field], true,
                    "actual new public BrowserWindow contract absent: {field}"
                );
            }
            println!(
                "KELD_CORE_B2_PUBLIC_SDK_REPORT real_constructor=true correlated_loaded=true local_wrong_url_no_effect=true host_wrong_url_no_effect=true spoofed_event_no_effect=true"
            );
        }
        println!(
            "KELD_CORE_REQUEST_ROUNDTRIP_OBSERVED exact_renderer_request=1 actual_bun_ipc_main=1 original_main_resp_callback=1 native_verified_dom_callback=1 stale_no_replay=2 actual_event_releases=1 native_quiescent=true"
        );
    }

    pub(super) fn run(mut self) {
        // The selected Electron adapter owns its own canonical Window/Compat
        // subscriptions during Runtime Init; the manual fixture subscribes here.
        if self.request_roundtrip.is_none() {
            self.subscribe("SUBSCRIBE_WINDOW");
        }
        self.ready
            .recv_timeout(BOUND)
            .expect("actual selected desktop Ready");
        let create = json!({
            "variant": "CreateWithPreload", "width": 640, "height": 480,
            "x": null, "y": null,
            "preload_absolute": self.preload.to_str().expect("source-qualified preload"),
            "additional_arguments": []
        });
        self.window_command(&create);
        let created = self.window_reply();
        assert_eq!(created["variant"], "Created");
        if self.public_sdk {
            assert_eq!(created["public_api"], "BrowserWindow.constructor");
            assert_eq!(created["missing_preload_refused_before_host"], true);
            println!(
                "KELD_CORE_B2_PUBLIC_CREATE observed_real_window=true missing_preload_refusal_zero_effect=true"
            );
        }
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
        if self.request_roundtrip.is_some() {
            // A structural scope alone has no native authority. The actual
            // role witness must reject a different reader allocation.
            let foreign = PrimaryCallerContext {
                reader_stop: Arc::new(std::sync::atomic::AtomicBool::new(false)),
                ..self.caller.clone()
            };
            let window = self.window.expect("real original Window pair");
            let admitted = self
                .handle
                .renderer_role_scope(&foreign)
                .map(|scope| scope.for_window(window));
            assert!(
                admitted.is_none_or(|witness| !witness.try_admit_native(&mut || {
                    panic!("foreign Runtime reader acquired original native role");
                })),
                "foreign Runtime allocation reached original renderer route"
            );
        }
        if self.request_roundtrip.is_none() {
            self.subscribe("SUBSCRIBE_COMPAT");
        }
        let load = json!({
            "variant": "LoadUrl", "window": created["window"], "uri": self.uri
        });
        self.window_command(&load);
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

        if self.early_listener {
            self.wait_until(
                "actual early local listener retained before paid route",
                |this| {
                    let document = this.committed.as_ref().expect("actual committed document");
                    keld_wv::webview2::original_local_call_observation_for_test()
                        == Some((
                            document.stamp().view().0,
                            document.stamp().observed_generation(),
                            1,
                            false,
                        ))
                },
            );
            assert_eq!(
                self.ready_count, 0,
                "early local input cannot mint a paid route"
            );
            println!(
                "KELD_CORE_EARLY_LISTENER_HELD actual_capture=true positive_receipt=false routes=0 function_finished=false"
            );
        }
        self.allow_ready = true;
        self.resume
            .take()
            .expect("actual held writer")
            .send(())
            .expect("resume same writer");
        self.wait_until("actual native Finished", |this| this.finished);
        let loaded = self.window_reply();
        assert_eq!(loaded["variant"], "Loaded");
        if self.public_sdk {
            assert_eq!(loaded["public_api"], "BrowserWindow.loadURL");
            assert_eq!(loaded["exact_correlated_native_loaded"], true);
            assert_eq!(loaded["no_optimistic_or_event_shortcut"], true);
            println!(
                "KELD_CORE_B2_PUBLIC_LOADED native_finished_before_public_promise=true no_event_shortcut=true"
            );
        }
        let compat = self
            .handle
            .renderer_compat_session()
            .expect("same compatibility owner")
            .expect("attached compatibility ledger");
        let window = self.window.expect("actual Window pair");
        self.wait_until("one exact route and native storage disposal", |this| {
            this.ready_count == 1 && compat.native_storage_is_quiescent(window)
        });
        if self.early_listener {
            self.wait_until(
                "same original listener Function finished after paid route",
                |this| {
                    let document = this.committed.as_ref().expect("same actual document");
                    keld_wv::webview2::original_local_call_observation_for_test()
                        == Some((
                            document.stamp().view().0,
                            document.stamp().observed_generation(),
                            1,
                            true,
                        ))
                },
            );
        }
        if self.request_roundtrip.is_none() {
            self.subscribe("SUBSCRIBE_COMPAT");
        }
        self.handle
            .service_renderer_native_capacity()
            .expect("idempotent subscription source turn");
        while self.pump() {}
        assert_eq!(self.ready_count, 1);
        println!(
            "KELD_CORE_NATIVE_ROUTE_DISPOSED paid_routes=1 native_storage_quiescent=true duplicate_subscribe_no_route=true"
        );

        if self.numeric == Some(NumericCase::Replay) {
            self.recommit_numeric_document_b(&created["window"]);
        }
        if self.request_roundtrip.is_some() {
            self.finish_request_roundtrip();
        } else if self.roundtrip.is_some() {
            if self.numeric == Some(NumericCase::HeldReply) {
                self.release_held_numeric_echo();
            }
            self.finish_roundtrip();
            if let Some(case) = self.numeric {
                if case == NumericCase::HeldReply {
                    assert_eq!(
                        self.handle.pending_numeric_reply_corr_for(&self.caller),
                        None,
                        "the real Bun reply must retire receive admission before Close",
                    );
                }
                self.command("ROUTE_NUMERIC_REPORT");
                let line = self.read_control();
                let observed: Value = serde_json::from_str(
                    line.strip_prefix("ROUTE_NUMERIC ")
                        .expect("authenticated Bun numeric report"),
                )
                .expect("bounded numeric Echo counter JSON");
                assert_eq!(
                    observed["echo_calls"],
                    if case == NumericCase::Deny { 0 } else { 1 },
                    "only a granted numeric channel reaches the Bun Echo handler"
                );
                println!(
                    "KELD_CORE_NUMERIC_RUNTIME_REPORT case={case:?} exact_bun_calls={} renderer_promise_settled=true",
                    observed["echo_calls"]
                );
            }
        } else {
            let (held, resume) = self
                .handle
                .primary_writer_owner()
                .expect("same original primary writer")
                .hold_next_dequeue_for_test();
            self.held = Some(held);
            self.resume = Some(resume);
            self.writer_held = false;
            let document = self.committed.as_ref().expect("same actual native commit");
            let delivery = json!({
                "webview": document.stamp().view().0,
                "navigation": document.stamp().observed_generation(),
            });
            self.command(&format!("ROUTE_DELIVER {delivery}"));
            self.wait_until(
                "actual native event/consumer with terminal write held",
                |this| {
                    this.writer_held
                        && this.event_count == 1
                        && this.quiesced_count == 1
                        && this.consumed_count == 1
                },
            );
            assert_eq!(self.event_release_count, 0);
            assert!(
                !compat.native_storage_is_quiescent(window),
                "consumer/native completion cannot release the original DATA before terminal write"
            );
            println!(
                "KELD_CORE_NATIVE_DATA_HELD event=1 actual_consumer=true actual_native_return=true terminal_written=false released=0"
            );
            self.allow_event_release = true;
            self.resume
                .take()
                .expect("same held terminal writer")
                .send(())
                .expect("resume original terminal write");
            self.wait_until(
                "actual terminal write, EventReleased and DATA disposal",
                |this| this.event_release_count == 1 && compat.native_storage_is_quiescent(window),
            );
            let reply = self.read_control();
            let value: Value = serde_json::from_str(
                reply
                    .strip_prefix("ROUTE_DELIVER ")
                    .expect("actual terminal reply reached original Runtime"),
            )
            .expect("canonical reply");
            assert_eq!(value["variant"], "Deliver");
            // The original route-only case keeps its NoListener oracle. The new
            // mode must execute the actual original Function and page callback.
            let expected = if self.early_listener {
                "Consumed"
            } else {
                "NoListener"
            };
            assert_eq!(value["disposition"]["variant"], expected);
            println!(
                "KELD_CORE_NATIVE_DATA_DISPOSED terminal_receipt=true native_storage_quiescent=true"
            );
        }

        // The actual WV terminal callback must fence Core before native Close.
        // There is no fixture-side pre-Quit fence. This remains a host-owned
        // cleanup command, not a complete application's public Quit proof.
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
