//! Real profile API regression: a spent construction budget cannot authorize continuation.
use super::{
    FIXTURE_DEADLINE, blank_spec, failure, profile_fixture_engine, profile_fixture_root,
    run_renderer_until_quit, run_with_watchdog,
};
use crate::profile::{EphemeralProfile, ProfileErrorKind, WebProfileSelection};
use crate::webview2::saved_media_permissions::{self as saved, SavedPermission};
use crate::webview2::{self as backend, WebView2Engine};
use crate::{WebEngine as _, WebviewId, WvError};
use saved::test_control::{Fault, Site};
use std::sync::mpsc;
use std::time::{Duration, Instant};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_PERMISSION_KIND_CAMERA, COREWEBVIEW2_PERMISSION_KIND_MICROPHONE,
    COREWEBVIEW2_PERMISSION_STATE_ALLOW, COREWEBVIEW2_PERMISSION_STATE_DENY,
};
fn fresh_deadline() -> Instant {
    Instant::now() + backend::PROFILE_LAUNCH_DEADLINE
}
fn with_live_profile(
    work: impl FnOnce(&mut WebView2Engine, WebviewId) -> Result<(), WvError>,
) -> Result<(), WvError> {
    with_engine(|engine| {
        let id = engine.create(&blank_spec())?;
        work(engine, id)
    })
}

fn cleanup_profile_fixture_root(
    root: &std::path::Path,
    release_finalized: bool,
) -> Result<(), WvError> {
    if !release_finalized {
        eprintln!("KELD_PERMISSION_DEADLINE_RETAINED {}", root.display());
        return Ok(());
    }
    let cleanup = std::fs::remove_dir_all(root).map_err(failure);
    match &cleanup {
        Ok(()) => println!("KELD_PERMISSION_DEADLINE_CLEANED {}", root.display()),
        Err(error) => eprintln!("KELD_PERMISSION_CLEANUP_ERROR {}: {error}", root.display()),
    }
    cleanup
}

fn finish_fixture_result(
    root: &std::path::Path,
    observed: Result<(), WvError>,
    release: Result<(), WvError>,
    release_finalized: bool,
) -> Result<(), WvError> {
    let cleanup = cleanup_profile_fixture_root(root, release_finalized);
    let release = if release.is_ok() && !release_finalized {
        Err(failure(
            "renderer returned success without profile-release finalization",
        ))
    } else {
        release
    };
    observed.and(release).and(cleanup)
}

fn with_engine(
    work: impl FnOnce(&mut WebView2Engine) -> Result<(), WvError>,
) -> Result<(), WvError> {
    let root = profile_fixture_root("permission-deadline");
    with_engine_at(&root, work)
}

fn with_engine_at(
    root: &std::path::Path,
    work: impl FnOnce(&mut WebView2Engine) -> Result<(), WvError>,
) -> Result<(), WvError> {
    std::fs::create_dir_all(root.parent().expect("fixture has a parent")).map_err(failure)?;
    std::fs::create_dir(root).map_err(failure)?;
    println!("KELD_PERMISSION_DEADLINE_ROOT {}", root.display());
    (|| {
        let profile = EphemeralProfile::from_host_random([88; 32])?;
        let mut engine = profile_fixture_engine(root, WebProfileSelection::ephemeral_dev(profile))?;
        let observed = work(&mut engine);
        let (commands, receiver) = mpsc::channel();
        commands
            .send(crate::AppWindowCommand::Quit)
            .map_err(failure)?;
        backend::media_acceptance::reset_profile_release_finalized();
        let release = run_renderer_until_quit(engine, receiver, mpsc::channel().0);
        if let Err(error) = &release {
            eprintln!("KELD_PERMISSION_RELEASE_ERROR {error}");
        }
        let release_finalized = backend::media_acceptance::profile_release_finalized();
        if release.is_ok() && !release_finalized {
            eprintln!("KELD_PERMISSION_RELEASE_FINALIZATION_MISSING");
        }
        // Cleanup follows the engine's actual finalization witness, not the
        // composite run result: an app error after a proven release is safe to
        // clean, while a zero-view shortcut or any unproven release retains it.
        finish_fixture_result(root, observed, release, release_finalized)
    })()
}

#[test]
fn permission_fixture_cleanup_uses_release_finalization_and_preserves_error_precedence() {
    let retained = profile_fixture_root("permission-deadline-cleanup-unproven");
    std::fs::create_dir_all(retained.parent().expect("fixture parent")).expect("parent");
    std::fs::create_dir(&retained).expect("fixture root");
    let marker = retained.join("retained-evidence");
    std::fs::write(&marker, b"unproven release evidence").expect("fixture marker");
    let release_error = finish_fixture_result(
        &retained,
        Ok(()),
        Err(failure("release witness unavailable")),
        false,
    )
    .expect_err("unproven release must remain an error");
    assert!(
        release_error
            .to_string()
            .contains("release witness unavailable")
    );
    assert!(
        marker.is_file(),
        "unproven release deleted the profile evidence"
    );
    std::fs::remove_dir_all(&retained).expect("remove synthetic retained evidence");

    let app_error_root = profile_fixture_root("permission-deadline-cleanup-app-error");
    std::fs::create_dir_all(app_error_root.parent().expect("fixture parent")).expect("parent");
    std::fs::create_dir(&app_error_root).expect("fixture root");
    let app_error = finish_fixture_result(
        &app_error_root,
        Err(failure("original application assertion")),
        Ok(()),
        true,
    )
    .expect_err("the original app error remains visible after proven release");
    assert!(
        app_error
            .to_string()
            .contains("original application assertion")
    );
    assert!(
        !app_error_root.exists(),
        "a finalized profile must be cleaned even when the app result failed"
    );

    let missing_witness = profile_fixture_root("permission-deadline-cleanup-missing-witness");
    std::fs::create_dir_all(missing_witness.parent().expect("fixture parent")).expect("parent");
    std::fs::create_dir(&missing_witness).expect("fixture root");
    let missing_error = finish_fixture_result(&missing_witness, Ok(()), Ok(()), false)
        .expect_err("success without finalization must be refused");
    assert!(
        missing_error
            .to_string()
            .contains("without profile-release finalization")
    );
    assert!(
        missing_witness.exists(),
        "missing finalization must retain evidence"
    );
    std::fs::remove_dir_all(&missing_witness).expect("remove synthetic missing-witness evidence");
}

fn require_deadline_error<T>(result: Result<T, WvError>) -> Result<(), WvError> {
    match result {
        Err(WvError::ProfileSelection(error))
            if error.kind() == ProfileErrorKind::LifecycleUnproven
                && error.to_string().contains(backend::LAUNCH_DEADLINE_EXPIRED) =>
        {
            Ok(())
        }
        Err(error) => Err(failure(format!(
            "expected original typed deadline error, got {error}"
        ))),
        Ok(_) => Err(failure("expired permission budget returned success")),
    }
}
#[test]
#[ignore = "real Windows profile permission API and ordered release"]
fn windows_saved_permission_reconciliation_refuses_a_spent_budget() -> Result<(), WvError> {
    run_with_watchdog(FIXTURE_DEADLINE, || {
        with_live_profile(|engine, id| {
            let webview = &engine.view(id)?.webview;
            let profile = saved::webview_profile(webview)?;
            let origin = "https://keld-permission-deadline.invalid/";
            for kind in [
                COREWEBVIEW2_PERMISSION_KIND_CAMERA,
                COREWEBVIEW2_PERMISSION_KIND_MICROPHONE,
            ] {
                let permission = SavedPermission {
                    kind,
                    state: COREWEBVIEW2_PERMISSION_STATE_ALLOW,
                    origin: origin.to_owned(),
                };
                saved::set_profile_permission_state(
                    &profile,
                    &permission,
                    COREWEBVIEW2_PERMISSION_STATE_ALLOW,
                    fresh_deadline(),
                )?;
            }
            let before = saved::profile_permission_settings(&profile, fresh_deadline())?;
            for setting in &before {
                println!(
                    "KELD_PERMISSION_SEED kind={} state={} origin={}",
                    setting.kind.0, setting.state.0, setting.origin
                );
            }
            let allows = before
                .iter()
                .filter(|p| p.origin == origin && p.state == COREWEBVIEW2_PERMISSION_STATE_ALLOW)
                .count();
            if allows != 2 {
                return Err(failure("native saved-Allow seed was not observed"));
            }
            let result = saved::reconcile_saved_media_permissions(webview, Instant::now());
            println!("KELD_PERMISSION_EXPIRED seeded={allows} result={result:?}");
            require_deadline_error(result)?;
            let unchanged = saved::profile_permission_settings(&profile, fresh_deadline())?;
            if unchanged
                .iter()
                .filter(|p| p.origin == origin && p.state == COREWEBVIEW2_PERMISSION_STATE_ALLOW)
                .count()
                != 2
            {
                return Err(failure(
                    "expired admission issued a native permission write",
                ));
            }
            saved::reconcile_saved_media_permissions(webview, fresh_deadline())?;
            let after = saved::profile_permission_settings(&profile, fresh_deadline())?;
            if after
                .iter()
                .filter(|p| p.origin == origin && p.state == COREWEBVIEW2_PERMISSION_STATE_DENY)
                .count()
                != 2
            {
                return Err(failure(
                    "fresh reconciliation did not deny both native saved grants",
                ));
            }
            println!("KELD_PERMISSION_FRESH camera=deny microphone=deny");
            Ok(())
        })
    })
}

fn pending_completion(site: Site) -> Result<(), WvError> {
    run_with_watchdog(FIXTURE_DEADLINE, || {
        with_live_profile(|engine, id| {
            let profile = saved::webview_profile(&engine.view(id)?.webview)?;
            let permission = SavedPermission {
                kind: COREWEBVIEW2_PERMISSION_KIND_CAMERA,
                state: COREWEBVIEW2_PERMISSION_STATE_ALLOW,
                origin: "https://keld-permission-callback.invalid/".to_owned(),
            };
            saved::set_profile_permission_state(
                &profile,
                &permission,
                COREWEBVIEW2_PERMISSION_STATE_ALLOW,
                fresh_deadline(),
            )?;
            let control = saved::profile_permission_settings(&profile, fresh_deadline())?;
            if !control.iter().any(|p| {
                p.kind == permission.kind
                    && p.origin == permission.origin
                    && p.state == COREWEBVIEW2_PERMISSION_STATE_ALLOW
            }) {
                return Err(failure(
                    "at-risk saved grant missing before callback suppression",
                ));
            }
            let fault = Fault::arm(Some(site));
            let started = Instant::now();
            let deadline = started + Duration::from_secs(1);
            let result = match site {
                Site::Read => saved::profile_permission_settings(&profile, deadline).map(|_| ()),
                Site::Write => saved::set_profile_permission_state(
                    &profile,
                    &permission,
                    COREWEBVIEW2_PERMISSION_STATE_DENY,
                    deadline,
                ),
            };
            let trace = fault.finish();
            println!(
                "KELD_PERMISSION_CALLBACK site={site:?} elapsed_ms={} native_callbacks={:?} result={result:?}",
                started.elapsed().as_millis(),
                trace.completed
            );
            require_deadline_error(result)?;
            if trace.calls != vec![(site, deadline)] || trace.completed != vec![(site, true)] {
                return Err(failure(
                    "suppression must intercept one actual successful native completion",
                ));
            }
            if started.elapsed() > Duration::from_secs(3) {
                return Err(failure(
                    "callback refusal escaped its supplied one-second wait budget",
                ));
            }
            // Timeout is not native cancellation: the suppressed write may already be
            // committed. Query the actual profile, then prove fresh healthy operations.
            let actual = saved::profile_permission_settings(&profile, fresh_deadline())?;
            let actual = actual
                .iter()
                .find(|p| p.kind == permission.kind && p.origin == permission.origin)
                .ok_or_else(|| failure("the live native profile lost its seeded permission"))?;
            let expected = if site == Site::Write {
                COREWEBVIEW2_PERMISSION_STATE_DENY
            } else {
                COREWEBVIEW2_PERMISSION_STATE_ALLOW
            };
            if actual.state != expected {
                return Err(failure(
                    "native write/callback result was incorrectly treated as cancelled",
                ));
            }
            saved::set_profile_permission_state(
                &profile,
                &permission,
                COREWEBVIEW2_PERMISSION_STATE_DENY,
                fresh_deadline(),
            )?;
            saved::reconcile_saved_media_permissions(&engine.view(id)?.webview, fresh_deadline())?;
            println!("KELD_PERMISSION_CALLBACK_RECOVERY site={site:?} healthy=true");
            Ok(())
        })
    })
}

#[test]
#[ignore = "real Windows saved-permission collection callback withheld after native completion"]
fn windows_saved_permission_read_callback_is_bounded() -> Result<(), WvError> {
    pending_completion(Site::Read)
}

#[test]
#[ignore = "real Windows saved-permission write callback withheld after native completion"]
fn windows_saved_permission_write_callback_is_bounded() -> Result<(), WvError> {
    pending_completion(Site::Write)
}

#[test]
#[ignore = "real Windows construction with withheld list callback and unmodified production deadline"]
fn windows_saved_permission_create_keeps_one_budget_and_retries_after_release()
-> Result<(), WvError> {
    run_with_watchdog(FIXTURE_DEADLINE, || {
        // A failed pre-loop controller owns one browser-process binding. The
        // legacy engine must not silently rebind to a different PID; first
        // prove its release, then retry in a fresh engine/profile lease.
        with_engine(|engine| {
            let original_id = engine.next_id;
            let fault = Fault::arm(Some(Site::Read));
            let started = Instant::now();
            let result = engine.create(&blank_spec());
            let trace = fault.finish();
            println!(
                "KELD_PERMISSION_CREATE elapsed_ms={} native_callbacks={:?} reconciled={} views={} result={result:?}",
                started.elapsed().as_millis(),
                trace.completed,
                engine.saved_permissions_reconciled,
                engine.views.len()
            );
            require_deadline_error(result)?;
            let build = trace
                .build
                .ok_or_else(|| failure("no native construction budget was recorded"))?;
            if trace.calls != vec![(Site::Read, build)]
                || trace.completed != vec![(Site::Read, true)]
            {
                return Err(failure(
                    "saved reconciliation did not retain the original construction deadline",
                ));
            }
            if engine.saved_permissions_reconciled
                || !engine.views.is_empty()
                || engine.next_id != original_id
            {
                return Err(failure(
                    "failed reconciliation published a successful/native-navigable view",
                ));
            }
            if !engine.browser_process_expected
                || engine
                    .expected_browser_pid
                    .load(std::sync::atomic::Ordering::Acquire)
                    == 0
                || engine.browser_process_handle.is_none()
                || engine.browser_process_fault.is_some()
            {
                return Err(failure(
                    "failed create dropped the browser-process release binding before View publication",
                ));
            }
            println!(
                "KELD_PERMISSION_CREATE_FAILED_BOUND pid={} views=0 handle=retained",
                engine
                    .expected_browser_pid
                    .load(std::sync::atomic::Ordering::Acquire)
            );
            Ok(())
        })?;

        // The first engine can be retried only after BrowserProcessExited has
        // finalized its lease. A new engine then performs healthy reconciliation
        // before publishing its first View.
        with_engine(|engine| {
            let id = engine.create(&blank_spec())?;
            if !engine.saved_permissions_reconciled || id.0 != 1 || engine.views.len() != 1 {
                return Err(failure(
                    "fresh-engine retry failed to reconcile before first view publication",
                ));
            }
            println!("KELD_PERMISSION_CREATE_RETRY reconciled=true views=1");
            Ok(())
        })
    })
}

#[test]
#[ignore = "real Windows failed controller build must release through BrowserProcessExited without a published View"]
fn windows_saved_permission_failed_create_still_waits_for_browser_exit() -> Result<(), WvError> {
    run_with_watchdog(FIXTURE_DEADLINE, || {
        with_engine(|engine| {
            let original_id = engine.next_id;
            let fault = Fault::arm(Some(Site::Read));
            let result = engine.create(&blank_spec());
            let trace = fault.finish();
            require_deadline_error(result)?;
            if trace.completed != vec![(Site::Read, true)] || !engine.views.is_empty() {
                return Err(failure(
                    "failed create did not stop after the withheld permission callback",
                ));
            }
            if !engine.browser_process_expected
                || engine
                    .expected_browser_pid
                    .load(std::sync::atomic::Ordering::Acquire)
                    == 0
                || engine.browser_process_handle.is_none()
                || engine.browser_process_fault.is_some()
                || engine.next_id != original_id
            {
                return Err(failure(
                    "unpublished controller lacks its pre-close browser process binding",
                ));
            }
            println!(
                "KELD_PERMISSION_FAILED_CREATE_RELEASE pid={} views=0 handle=retained",
                engine
                    .expected_browser_pid
                    .load(std::sync::atomic::Ordering::Acquire)
            );
            Ok(())
        })
    })
}

fn swallowed_permission_release_retains_fixture_child() -> Result<(), WvError> {
    let root = profile_fixture_root("permission-deadline-unproven-release");
    let profile = EphemeralProfile::from_host_random([88; 32])?;
    let selection = WebProfileSelection::ephemeral_dev(profile);
    let plan = backend::windows_profile_plan(&root, selection)?;
    let result = with_engine_at(&root, |engine| {
        engine.create(&blank_spec())?;
        Ok(())
    });
    let Err(error) = result else {
        return Err(failure(
            "swallowed BrowserProcessExited incorrectly finalized fixture cleanup",
        ));
    };
    if !error
        .to_string()
        .contains("host browser process exited without raising")
        || !root.exists()
        || !plan.control_dir.exists()
        || !plan.user_data_dir.exists()
    {
        return Err(failure(format!(
            "unproven release did not retain the exact profile evidence: {error}"
        )));
    }
    println!(
        "KELD_PERMISSION_RELEASE_RETAINED root={} control={} udf={}",
        root.display(),
        plan.control_dir.display(),
        plan.user_data_dir.display()
    );
    Ok(())
}

#[test]
#[ignore = "real Windows saved-permission fixture must retain its profile when BrowserProcessExited is unproven"]
fn windows_saved_permission_unproven_release_retains_fixture_root_subprocess() -> Result<(), WvError>
{
    if std::env::var_os(super::super::SWALLOW_BROWSER_EXIT_ENV).is_some() {
        return run_with_watchdog(
            super::super::SWALLOWED_EXIT_FIXTURE_DEADLINE,
            swallowed_permission_release_retains_fixture_child,
        );
    }
    let output = super::spawn_browser_exit_fault_child(
        "saved_permission_deadline::windows_saved_permission_unproven_release_retains_fixture_root_subprocess",
        "host",
    )?;
    super::require_child_markers(
        &output,
        "permission-deadline-unproven-release",
        &[
            "KELD_PROFILE_FAULT swallowed-browser-exit site=host",
            "KELD_PERMISSION_DEADLINE_RETAINED",
            "KELD_PERMISSION_RELEASE_RETAINED",
        ],
    )
}

#[test]
#[ignore = "real Windows app-result error after proven BrowserProcessExited must still clean its fixture profile"]
fn windows_saved_permission_app_error_after_proven_release_cleans_fixture_root()
-> Result<(), WvError> {
    run_with_watchdog(FIXTURE_DEADLINE, || {
        let root = profile_fixture_root("permission-deadline-app-error-after-release");
        let result = with_engine_at(&root, |engine| {
            engine.create(&blank_spec())?;
            Err(failure("injected app-result error after profile release"))
        });
        let Err(error) = result else {
            return Err(failure("the injected app-result error was lost"));
        };
        if !error
            .to_string()
            .contains("injected app-result error after profile release")
            || root.exists()
        {
            return Err(failure(format!(
                "app error did not retain precedence after safe fixture cleanup: {error}"
            )));
        }
        println!(
            "KELD_PERMISSION_APP_ERROR_RELEASE_CLEANED root={}",
            root.display()
        );
        Ok(())
    })
}

#[test]
#[ignore = "real Windows empty permission collection with expired admission budget"]
fn windows_empty_saved_permission_collection_still_checks_budget() -> Result<(), WvError> {
    run_with_watchdog(FIXTURE_DEADLINE, || {
        with_live_profile(|engine, id| {
            let webview = &engine.view(id)?.webview;
            let profile = saved::webview_profile(webview)?;
            if !saved::profile_permission_settings(&profile, fresh_deadline())?.is_empty() {
                return Err(failure(
                    "fresh profile was not an independent empty-collection control",
                ));
            }
            require_deadline_error(saved::reconcile_saved_media_permissions(
                webview,
                Instant::now(),
            ))?;
            saved::reconcile_saved_media_permissions(webview, fresh_deadline())?;
            println!("KELD_PERMISSION_EMPTY expired=refused fresh=accepted");
            Ok(())
        })
    })
}
