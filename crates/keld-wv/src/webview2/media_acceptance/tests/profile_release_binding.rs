//! Acceptance for fail-closed profile state when a live engine is dropped.
use super::{failure, profile_fixture_engine, profile_fixture_root, run_with_watchdog};
use crate::WvError;
use crate::profile::{
    ProfileIdentity, ProfileLifecyclePhase, ProfileLifecycleRecord, WebProfileSelection,
};
use crate::webview2::{PROFILE_LIFECYCLE, windows_profile_plan};

#[test]
#[ignore = "real Windows WebView2 environment drop must persist Stopping without release proof"]
fn windows_dropping_live_engine_persists_stopping_until_recovery() -> Result<(), WvError> {
    run_with_watchdog(super::super::FIXTURE_DEADLINE, || {
        let root = profile_fixture_root("engine-drop-stopping");
        std::fs::create_dir_all(root.parent().expect("fixture root parent")).map_err(failure)?;
        let identity =
            ProfileIdentity::from_host_verified_parts([89; 32], "dev.keld.engine-drop-stopping")?;
        let selection = WebProfileSelection::Persistent(identity);
        let plan = windows_profile_plan(&root, selection.clone())?;
        let lifecycle = plan.control_dir.join(PROFILE_LIFECYCLE);
        let engine = profile_fixture_engine(&root, selection)?;
        let before = ProfileLifecycleRecord::from_windows_record_bytes(
            &std::fs::read(&lifecycle).map_err(failure)?,
        )?;
        if before.phase() != ProfileLifecyclePhase::Running {
            return Err(failure("engine constructor did not persist Running"));
        }

        // No controller was created. The approved A21 constructor path launches
        // no browser; dropping the live engine must nevertheless persist Stopping
        // rather than silently leaving a reusable Running record.
        drop(engine);
        let after = ProfileLifecycleRecord::from_windows_record_bytes(
            &std::fs::read(&lifecycle).map_err(failure)?,
        )?;
        if after.phase() != ProfileLifecyclePhase::Stopping {
            eprintln!("KELD_PROFILE_RETAINED {}", root.display());
            return Err(failure("dropping a live engine did not persist Stopping"));
        }
        println!("KELD_PROFILE_DROP_STOPPING {}", root.display());
        // A21 proves this constructor-only fixture never created a browser
        // process, and drop released its profile lease, so the test root is safe
        // to remove after the durable Stopping assertion.
        std::fs::remove_dir_all(&root).map_err(failure)?;
        Ok(())
    })
}
