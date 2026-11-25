use super::menu_only_pair::{MenuOnlyApproval, MenuOnlyPairPins, selected_approval};
use super::*;
use serde_json::{Value, json};
const LEGACY: &str =
    include_str!("../../../../../packages/@keld/kipc/test/fixtures/installed-launch-facts-v7.json");
fn fixture_pins() -> MenuOnlyPairPins {
    MenuOnlyPairPins {
        host: [1; 32],
        guardian: [2; 32],
        cli: [3; 32],
        bun: [4; 32],
        bootstrap: [5; 32],
        boot_descriptor: [6; 32],
        graph: [7; 32],
        package_manifest: [8; 32],
        npm_lock: [9; 32],
        electron_tree: [10; 32],
        api_tree: [11; 32],
        kipc_tree: [12; 32],
        permissions: [13; 32],
        resource_policy: [14; 32],
    }
}
fn digest_text(bytes: [u8; 32]) -> String {
    let mut text = String::from("sha256:");
    for b in bytes {
        use std::fmt::Write;
        write!(&mut text, "{b:02x}").unwrap();
    }
    text
}
fn fixture() -> Value {
    let mut f: Value = serde_json::from_str(LEGACY).unwrap();
    let p = fixture_pins();
    f["schema"] = json!(9);
    f["menuQuitCapability"] = json!({
        "contract":"gh451-menu-only/v1","pairSha256":digest_text(p.digest()),
        "permissionsSha256":digest_text(p.permissions)
    });
    f["originalResourcePolicy"]["graphSha256"] = json!(digest_text(p.graph));
    f["originalResourcePolicy"]["policySha256"] = json!(digest_text(p.resource_policy));
    f
}
fn parse(f: &Value) -> Result<LaunchFacts, HostAppError> {
    LaunchFacts::from_private_argument(&f.to_string(), Path::new(f["root"].as_str().unwrap()))
}
#[test]
fn schema9_shape_and_pair_predicate_are_independent() {
    let f = fixture();
    let p = fixture_pins();
    let approval = MenuOnlyApproval::test_only(&p, p.cli);
    let mut parsed = parse(&f).unwrap();
    assert_eq!(parsed.schema, 9);
    assert!(!parsed.menu_only_selected());
    assert!(parsed.private_argument().is_err());
    assert!(parsed.bun_define_argument().is_err());
    assert!(parsed.bind_authenticated_menu_only(None).is_err());
    parsed
        .bind_authenticated_menu_only(approval.qualify(&p))
        .unwrap();
    assert!(parsed.menu_only_selected());
    assert!(parsed.private_argument().is_ok());
    let wire = parsed.private_argument().unwrap();
    let mut guardian =
        LaunchFacts::from_private_argument(&wire, Path::new(f["root"].as_str().unwrap())).unwrap();
    assert!(!guardian.menu_only_selected());
    assert!(guardian.private_argument().is_err());
    guardian
        .bind_authenticated_menu_only(approval.qualify(&p))
        .unwrap();
    assert!(guardian.menu_only_selected());
    guardian
        .revalidate_menu_only_pair(approval.qualify(&p).as_ref())
        .unwrap();
    assert!(guardian.revalidate_menu_only_pair(None).is_err());
    let mut wrong = p;
    wrong.permissions[0] ^= 1;
    assert!(approval.qualify(&wrong).is_none());
    assert!(
        MenuOnlyApproval::test_only(&p, wrong.permissions)
            .qualify(&p)
            .is_none()
    );

    // A self-consistent-looking descriptor is not a proof; each differing
    // stated component must be refused even after a real independent match.
    for (outer, field) in [
        ("menuQuitCapability", "pairSha256"),
        ("menuQuitCapability", "permissionsSha256"),
        ("originalResourcePolicy", "graphSha256"),
        ("originalResourcePolicy", "policySha256"),
    ] {
        let mut changed = f.clone();
        changed[outer][field] = json!(digest_text([0; 32]));
        let mut forged = parse(&changed).unwrap();
        assert!(
            forged
                .bind_authenticated_menu_only(approval.qualify(&p))
                .is_err()
        );
        assert!(!forged.menu_only_selected());
        assert!(forged.private_argument().is_err());
    }
}

#[test]
fn host_selection_and_guardian_downgrade_are_fenced() {
    assert!(
        selected_approval().is_none(),
        "no approved provenance source in this build"
    );
    let p = fixture_pins();
    let approval = MenuOnlyApproval::test_only(&p, p.cli);
    let mut old = fixture();
    old["schema"] = json!(7);
    old.as_object_mut().unwrap().remove("menuQuitCapability");
    let mut host = parse(&old).unwrap();
    host.install_selected_menu_only(None).unwrap();
    assert_eq!(host.schema, 7);
    assert!(!host.menu_only_selected());
    assert!(host.private_argument().is_ok());
    // With an independently selected test proof, a schema7 handoff must not
    // silently downgrade the expected schema9 capability.
    let mut downgrade = parse(&old).unwrap();
    assert!(
        downgrade
            .bind_authenticated_menu_only(approval.qualify(&p))
            .is_err()
    );
    let mut host = parse(&old).unwrap();
    host.install_selected_menu_only(approval.qualify(&p))
        .unwrap();
    assert!(host.menu_only_selected());
    assert_eq!(
        serde_json::from_str::<Value>(&host.private_argument().unwrap()).unwrap(),
        fixture()
    );
    assert!(
        host.install_selected_menu_only(approval.qualify(&p))
            .is_err()
    );
}

#[test]
fn schema9_refuses_unknown_mixed_missing_and_duplicate_fields() {
    let f = fixture();
    for schema in [1, 6, 7, 8] {
        let mut x = f.clone();
        x["schema"] = json!(schema);
        assert!(parse(&x).is_err());
    }
    for key in ["menuQuitCapability", "originalResourcePolicy", "paths"] {
        let mut x = f.clone();
        x.as_object_mut().unwrap().remove(key);
        assert!(parse(&x).is_err());
    }
    for bad in [
        json!(null),
        json!([]),
        json!({}),
        json!({"contract":"gh451-menu-only/v2","pairSha256":digest_text([1;32]),"permissionsSha256":digest_text([2;32])}),
    ] {
        let mut x = f.clone();
        x["menuQuitCapability"] = bad;
        assert!(parse(&x).is_err());
    }
    let mut x = f.clone();
    x["menuQuitCapability"]["pairSha256"] = json!("sha256:INVALID");
    assert!(parse(&x).is_err());
    let mut x = f.clone();
    x["menuQuitCapability"]["enableLater"] = json!(true);
    assert!(parse(&x).is_err());
    let mut x = f.clone();
    x["menu_only_qualification"] = json!(null);
    assert!(parse(&x).is_err());
    let text = f
        .to_string()
        .replace("\"schema\":9", "\"schema\":9,\"schema\":9");
    assert!(
        LaunchFacts::from_private_argument(&text, Path::new(f["root"].as_str().unwrap())).is_err()
    );
    let text = f.to_string().replace(
        "\"contract\":\"gh451-menu-only/v1\"",
        "\"contract\":\"gh451-menu-only/v1\",\"contract\":\"gh451-menu-only/v1\"",
    );
    assert!(
        LaunchFacts::from_private_argument(&text, Path::new(f["root"].as_str().unwrap())).is_err()
    );
}

// A disposable runtime component, not installed origin or native qualification.
// The only synthetic authority is the existing cfg(test) opaque qualification;
// the production selector remains None. Desktop and Guardian ACKs are controlled
// at the existing boundaries, while the real Runtime and router own the link.
mod runtime_component {
    use super::*;
    use crate::app_session::{
        GuardSnapshot, GuardianOwnerCommand, GuardianOwnerHandle, MacBoundStart,
        PrimaryLinkIdentity, PrimaryRouter, PrimaryRouterHandle, RecoveryArm, SessionShutdownState,
        menu_quit::{Phase, Query, Settled},
    };
    use keld_runtime::SupervisorOutcome;
    use keld_runtime::primary::{PrimaryRoleConfig, PrimaryRoleSupervisor, RoleOwner};
    use keld_wv::{
        AppDesktopDisplay, AppDesktopFacts, AppDesktopRect, AppWindowCommand, AppWindowEvent,
    };
    use sha2::{Digest, Sha256};
    use std::{
        fs::{self, File},
        io::{BufRead as _, BufReader, Write as _},
        net::{TcpListener, TcpStream},
        sync::mpsc,
        thread,
        time::{Duration, Instant},
    };

    const BOUND: Duration = Duration::from_secs(15);

    struct BoundRouter {
        router: PrimaryRouter,
        identity: PrimaryLinkIdentity,
        owner_rx: mpsc::Receiver<GuardianOwnerCommand>,
        window_rx: mpsc::Receiver<AppWindowCommand>,
    }

    #[test]
    fn menu_only_core_bun_authenticated_zero_window_veto_and_commit() {
        run_menu_only_core_bun_component(true);
    }

    #[test]
    fn menu_only_core_bun_authenticated_unqualified_extension_refused() {
        run_menu_only_core_bun_component(false);
    }

    fn test_inputs(root_path: &Path) -> (GuardSnapshot, LaunchFacts) {
        let root = root_path.canonicalize().expect("canonical fixture root");
        let resources = root.join("Contents/Resources");
        let app_root = resources.join("app");
        fs::create_dir_all(&app_root).expect("private fixture app root");
        let policy = include_bytes!("menu_only_runtime_policy.jsonc");
        let digest: [u8; 32] = Sha256::digest(policy).into();
        assert_eq!(
            digest_text(digest),
            "sha256:b4e4cdd0489c2a1eece7ece98954f929c7840527eb2759d00cf9d197ac89c339"
        );
        let policy_path = root.join("keld.permissions.jsonc");
        fs::write(&policy_path, policy).expect("exact fixture policy");
        let verified = keld_guard::verified_manifest::load_verified_manifest(
            File::open(&policy_path).expect("retained exact fixture policy"),
            policy_path,
            digest,
        )
        .expect("existing Guard verification");
        let guard = GuardSnapshot::prepare(verified).expect("existing Guard broker");
        assert!(
            selected_approval().is_none(),
            "shipping selection remains disabled"
        );
        let mut pins = fixture_pins();
        pins.permissions = digest;
        pins.resource_policy = digest;
        let mut record = fixture();
        record["root"] = json!(app_root);
        record["resourcesRoot"] = json!(resources);
        record
            .as_object_mut()
            .expect("fixture object")
            .remove("singleInstance");
        record["originalResourcePolicy"]["windowKey"] = json!("main");
        record["originalResourcePolicy"]["policySha256"] = json!(digest_text(digest));
        record["menuQuitCapability"]["permissionsSha256"] = json!(digest_text(digest));
        record["menuQuitCapability"]["pairSha256"] = json!(digest_text(pins.digest()));
        let mut facts = parse(&record).expect("closed test-only launch facts");
        assert!(!facts.menu_only_selected());
        let approval = MenuOnlyApproval::test_only(&pins, pins.cli);
        facts
            .bind_authenticated_menu_only(approval.qualify(&pins))
            .expect("existing opaque fixture qualification");
        assert!(facts.menu_only_selected());
        (guard, facts)
    }

    fn spawn_role(facts: &LaunchFacts, listener: &TcpListener) -> PrimaryRoleSupervisor {
        let define = facts
            .bun_define_argument()
            .expect("existing launch-facts codec");

        let script = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../packages/@keld/api/src/menu-only-core.test-role.ts");
        PrimaryRoleSupervisor::start_with_bound_generations(
            PrimaryRoleConfig::primary("bun")
                .arg("--define=process.env.KELD_NATIVE_WINDOW_FACADE:\"1\"")
                .arg("--define=__KELD_RUNTIME_PROCESS_FACTS__:true")
                .arg(define)
                .arg(script)
                .arg(
                    listener
                        .local_addr()
                        .expect("control address")
                        .port()
                        .to_string(),
                )
                .env_remove("BUN_OPTIONS")
                .env_remove("KELD_KIPC_TEST_HOOKS")
                .require_runtime_process_facts(),
        )
        .expect("actual role supervisor")
    }

    fn bind_router(
        role: &PrimaryRoleSupervisor,
        facts: LaunchFacts,
        guard: &GuardSnapshot,
        qualified_router: bool,
    ) -> BoundRouter {
        let bound = role
            .recv_bound_generation(BOUND)
            .unwrap_or_else(|| panic!("actual HELLO/Init absent: {:?}", role.output()));
        assert_eq!(bound.attempt(), 1);
        assert_eq!(bound.principal().owner(), RoleOwner::Primary);
        assert_eq!(
            bound
                .runtime_versions()
                .expect("actual Init facts")
                .get("bun")
                .map(String::as_str),
            Some("1.4.4")
        );
        let identity = PrimaryLinkIdentity::Role(bound.principal());
        let (owner_tx, owner_rx) = mpsc::channel();
        let (windows, window_rx) = mpsc::channel();
        let (renderer_outcomes, _renderer_rx) = mpsc::channel();
        let router = PrimaryRouter::start_bound(
            bound,
            windows,
            GuardianOwnerHandle {
                command_tx: owner_tx,
            },
            SessionShutdownState::new(),
            Some(guard),
            MacBoundStart {
                auth_configuration: crate::app_session::AuthConfiguration::new(),
                presentation: None,
                facade_windows: true,
                original_selection: None,
                menu_only_launch_facts: qualified_router.then_some(facts),
                renderer_outcomes: Some(renderer_outcomes),
            },
        )
        .expect("actual authenticated Core router");
        let handle = router.handle();
        {
            let current = handle.current.lock().expect("current");
            let active = current.as_ref().expect("authenticated primary");
            assert!(active.identity == identity);
            assert_eq!(active.menu_quit.is_some(), qualified_router);
        }
        BoundRouter {
            router,
            identity,
            owner_rx,
            window_rx,
        }
    }

    fn publish_ready(
        handle: &PrimaryRouterHandle,
        owner_rx: &mpsc::Receiver<GuardianOwnerCommand>,
    ) {
        handle
            .window_native_event(AppWindowEvent::DesktopObserved {
                facts: Some(AppDesktopFacts {
                    primary_id: 17,
                    displays: vec![AppDesktopDisplay {
                        id: 17,
                        bounds: AppDesktopRect {
                            x: 0,
                            y: 0,
                            width: 1440,
                            height: 900,
                        },
                        work_area: AppDesktopRect {
                            x: 0,
                            y: 24,
                            width: 1440,
                            height: 876,
                        },
                        scale_factor: 2.0,
                    }],
                    should_use_dark_colors: false,
                }),
            })
            .expect("controlled desktop sample through actual router");
        let ready_handle = handle.clone();
        let ready = thread::spawn(move || ready_handle.signal_ready());
        let GuardianOwnerCommand::ArmRecovery(RecoveryArm::Initial(1), arm) = owner_rx
            .recv_timeout(BOUND)
            .expect("real Ready requested owner arm")
        else {
            panic!("unexpected pre-Ready owner command")
        };
        arm.send(Ok(())).expect("controlled owner response");
        ready
            .join()
            .expect("Ready thread")
            .expect("Ready publication");
    }

    fn line(control: &mut BufReader<TcpStream>) -> String {
        let mut text = String::new();
        assert!(control.read_line(&mut text).expect("fixture receipt") > 0);
        text.trim_end().to_owned()
    }

    fn accept_control(
        listener: &TcpListener,
        role: &PrimaryRoleSupervisor,
    ) -> BufReader<TcpStream> {
        let deadline = Instant::now() + BOUND;
        let stream = loop {
            assert!(
                Instant::now() < deadline,
                "fixture Ready control absent: {:?}",
                role.output()
            );
            match listener.accept() {
                Ok((stream, _)) => break stream,
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => thread::yield_now(),
                Err(error) => panic!("fixture control: {error}"),
            }
        };
        stream.set_nonblocking(false).expect("control blocking");
        stream
            .set_read_timeout(Some(BOUND))
            .expect("bounded control reads");
        stream
            .set_write_timeout(Some(BOUND))
            .expect("bounded control writes");
        let mut control = BufReader::new(stream);
        assert_eq!(line(&mut control), "READY");
        control
    }

    fn assert_natural_exit(role: &PrimaryRoleSupervisor) {
        let deadline = Instant::now() + Duration::from_secs(4);
        let outcome = loop {
            if let Some(outcome) = role.try_wait_for_outcome() {
                break outcome;
            }
            assert!(
                Instant::now() < deadline,
                "fixture did not exit naturally: {:?}",
                role.output()
            );
            thread::yield_now();
        };
        assert!(matches!(outcome, SupervisorOutcome::Stopped));
        let ledger = role.crash_ledger();
        assert_eq!(ledger.count, 0);
        assert_eq!(ledger.self_termination_count, 1);
        assert_eq!(
            ledger
                .last_self_termination
                .expect("kernel exit receipt")
                .exit_code,
            Some(0)
        );
        assert!(
            role.output()
                .stdout
                .contains("MENU-ONLY-FIXTURE-NATURAL-RETURN")
        );
    }

    fn assert_denied(
        bound: BoundRouter,
        mut control: BufReader<TcpStream>,
        role: &PrimaryRoleSupervisor,
    ) {
        let BoundRouter {
            router,
            owner_rx,
            window_rx,
            ..
        } = bound;
        let handle = router.handle();
        // The same authenticated SDK has the test-only descriptor, but this
        // router has no retained qualification. Core must refuse its extension.
        writeln!(control.get_mut(), "DENY").expect("unqualified attempt");
        assert!(matches!(
            window_rx
                .recv_timeout(BOUND)
                .expect("actual reader refusal"),
            AppWindowCommand::Fatal
        ));
        assert!(handle.shutdown.is_running());
        assert!(
            owner_rx.try_recv().is_err(),
            "refusal must not begin terminal owner"
        );
        let error = router
            .shutdown()
            .expect_err("actual reader protocol refusal");
        assert!(
            error
                .to_string()
                .contains("lifecycle operation differs from authenticated exact-pair mode"),
            "{error}"
        );
        assert_eq!(line(&mut control), "DENIED");
        drop(control);
        assert_natural_exit(role);
        println!(
            "MENU_ONLY_COMPONENT unqualified_extension=refused no_terminal_reserve=true child_exit=0"
        );
    }

    fn assert_veto(bound: &BoundRouter, control: &mut BufReader<TcpStream>) {
        let BoundRouter {
            router,
            identity,
            owner_rx,
            window_rx,
        } = bound;
        let handle = router.handle();
        writeln!(control.get_mut(), "VETO").expect("first attempt");
        assert_eq!(line(control), "VETO-SETTLED");
        {
            let current = handle.current.lock().expect("current");
            let active = current.as_ref().expect("veto preserved generation");
            assert!(active.identity == *identity);
            assert!(matches!(
                active.menu_quit.as_ref().expect("opaque ledger").status(1),
                Ok(Query::Settled(Settled::Canceled))
            ));
            assert!(handle.shutdown.is_running());
        }
        assert!(
            owner_rx.try_recv().is_err(),
            "veto must not start terminal owner"
        );
        assert!(
            window_rx.try_recv().is_err(),
            "veto must not command native release"
        );
    }

    fn assert_commit(
        bound: BoundRouter,
        mut control: BufReader<TcpStream>,
        role: &PrimaryRoleSupervisor,
    ) {
        let BoundRouter {
            router,
            owner_rx,
            window_rx,
            ..
        } = bound;
        let handle = router.handle();
        writeln!(control.get_mut(), "COMMIT").expect("fresh attempt");
        let GuardianOwnerCommand::PrepareAcceptedShutdown(prepare) = owner_rx
            .recv_timeout(BOUND)
            .expect("real Commit reached owner")
        else {
            panic!("unexpected terminal preparation command")
        };
        {
            let current = handle.current.lock().expect("current");
            let ledger = current
                .as_ref()
                .expect("reserve retains owner")
                .menu_quit
                .as_ref()
                .expect("ledger");
            assert!(
                matches!(ledger.status(2), Ok(Query::Active(s)) if s.phase == Phase::Committed && s.commit_input.is_some())
            );
            assert!(!handle.shutdown.is_running());
        }
        assert!(
            window_rx.try_recv().is_err(),
            "UI termination cannot precede ACK"
        );
        prepare.send(Ok(())).expect("controlled owner preparation");
        assert_eq!(line(&mut control), "ACCEPTED");
        // The fixture control socket is not part of the app link. Release its
        // peer after the final receipt so it cannot keep the child event loop live.
        drop(control);
        let GuardianOwnerCommand::Shutdown(shutdown) = owner_rx
            .recv_timeout(BOUND)
            .expect("real link retirement reached owner")
        else {
            panic!("unexpected terminal owner command")
        };
        assert!(handle.current.lock().expect("current").is_none());
        assert_natural_exit(role);
        shutdown
            .send(Ok(()))
            .expect("controlled owner confirms natural child exit");
        loop {
            match window_rx.recv_timeout(BOUND).expect("terminal UI command") {
                AppWindowCommand::Quit => break,
                AppWindowCommand::MacAuthWake => (),
                other => panic!("unexpected controlled native command: {other:?}"),
            }
        }
        router
            .shutdown()
            .expect("actual router/FS/auth worker join");
        println!(
            "MENU_ONLY_COMPONENT init=actual subscribe=actual veto=settled fresh_commit=accepted child_exit=0"
        );
    }

    fn run_menu_only_core_bun_component(qualified_router: bool) {
        let fixture_dir = tempfile::tempdir().expect("private policy and metadata fixture");
        let (guard, facts) = test_inputs(fixture_dir.path());
        let listener = TcpListener::bind(("127.0.0.1", 0)).expect("owned fixture control");
        listener
            .set_nonblocking(true)
            .expect("bounded control accept");
        let role = spawn_role(&facts, &listener);
        let bound = bind_router(&role, facts, &guard, qualified_router);
        publish_ready(&bound.router.handle(), &bound.owner_rx);
        let mut control = accept_control(&listener, &role);
        if qualified_router {
            assert_veto(&bound, &mut control);
            assert_commit(bound, control, &role);
        } else {
            assert_denied(bound, control, &role);
        }
    }
}
