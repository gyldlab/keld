//! Staged facade project and isolated profile resources. The existing run owner
//! retains all Host/Bun/process/pipe lifetimes separately.

use super::{BUILD_FAILURE, FacadeRun, NATIVE_HOLD, ephemeral_profile_dir};
use crate::facade_ready::stage_boot;
use crate::support::product::{ProductFixture, bundle_public_role};
use crate::support::profile_run::{
    ProfileTestRoot, actual_webview_process, assert_profile_test_root_feature,
};
use crate::{PRODUCT_DEADLINE, dev_stage_command};
use serde_json::Value;
use std::fs::{self, OpenOptions};
use std::net::TcpListener;
use std::os::windows::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Instant;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum LastWindowAction {
    Hold,
    DefaultQuit,
    DrawIoQuit,
}

impl LastWindowAction {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Hold => "hold",
            Self::DefaultQuit => "default",
            Self::DrawIoQuit => "drawio",
        }
    }
}

pub(crate) struct FacadeFixture {
    // Stage pins must retire before the project's TempDir, including on unwind.
    pub(crate) stage: keld_cli::boot::DevBootStage,
    pub(crate) project: ProductFixture,
    profiles: ProfileTestRoot,
    control: TcpListener,
}

fn qualify_dialog_stage(
    project: &ProductFixture,
    repo: &Path,
    stage: &keld_cli::boot::DevBootStage,
    descriptor: &Value,
    dialog_policy: &[u8],
) {
    use std::io::Write as _;

    let owned_temp = PathBuf::from(
        std::env::var_os("KELD_TEST_OWNED_TMP_ROOT")
            .expect("owned test root required for dialog fixture"),
    )
    .canonicalize()
    .expect("canonical owned test root");
    let project_root = project
        .root
        .path()
        .canonicalize()
        .expect("owned project root");
    let stage_root = stage.root().canonicalize().expect("owned stage root");
    assert!(project_root.starts_with(&owned_temp));
    assert!(stage_root.starts_with(&project_root));
    let policy = fs::read(stage.root().join("keld.permissions.jsonc"))
        .expect("read actual staged dialog policy");
    assert_eq!(policy, dialog_policy);
    assert_eq!(
        descriptor["permissions"]["content_sha256"],
        "sha256:d895a06d1b12dacdac27e25f611dc10f8be8164f4f534b333dad14b4f4b22407"
    );
    assert_eq!(
        fs::read(stage.host()).expect("staged Host image"),
        fs::read(env!("CARGO_BIN_EXE_keld-host")).expect("selected built Host image")
    );
    assert_eq!(
        fs::read(stage.root().join("src/kipc-transport.ts")).expect("actual staged transport"),
        fs::read(repo.join("packages/@keld/kipc/src/transport.ts"))
            .expect("selected canonical transport")
    );
    assert_eq!(
        fs::read(stage.root().join("src/main.ts")).expect("actual staged role"),
        fs::read(project.project.join("src/main.ts")).expect("bundled source role")
    );
    let evidence = owned_temp.join("host-dialog-stage-evidence");
    fs::create_dir(&evidence).expect("fresh owned stage evidence directory");
    for (source, name) in [
        ("keld.permissions.jsonc", "policy.jsonc"),
        ("keld.boot.json", "boot.json"),
        ("src/main.ts", "role.js"),
        ("src/kipc-transport.ts", "transport.ts"),
    ] {
        let bytes = fs::read(stage.root().join(source)).expect("read exact staged bytes");
        let mut output = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(evidence.join(name))
            .expect("new owned stage evidence file");
        output.write_all(&bytes).expect("retain exact staged bytes");
    }
    println!("KELD_OWNED_HOST_DIALOG_STAGE_VERIFIED");
}

impl FacadeFixture {
    pub(crate) fn new() -> Self {
        Self::with_last_window_action(LastWindowAction::Hold)
    }

    pub(crate) fn with_last_window_action(action: LastWindowAction) -> Self {
        Self::with_dialog_capability(action, false)
    }

    pub(crate) fn dialog() -> Self {
        Self::with_dialog_capability(LastWindowAction::Hold, true)
    }

    fn with_dialog_capability(action: LastWindowAction, dialog: bool) -> Self {
        let project = ProductFixture::schema_two();
        let dialog_policy = b"{\"profile\":\"legacy\",\"app\":{\"system\":[\"dialog\"]}}\n";
        if dialog {
            fs::write(
                project.project.join("keld.permissions.jsonc"),
                dialog_policy,
            )
            .expect("declare the fixture's normal dialog capability");
        }
        let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(Path::parent)
            .expect("workspace root");
        let import = |relative: &str| {
            serde_json::to_string(&repo.join(relative).to_string_lossy())
                .expect("absolute canonical package import")
        };
        let source = format!(
            "import {{ app, BrowserWindow, dialog }} from {};\n\
             import {{ app as hostApp, getWindowSnapshots, getDispatchedPendingWindowCloses, invokeWindow, invokeWindowBlocking, onWindowFactApplied }} from {};\nconst lastWindowAction: string = {};\nconst closeHoldRoot: string = {};\nconst closeHoldDeadlineMs = {};\n{}",
            import("packages/@keld/electron/src/index.ts"),
            import("packages/@keld/api/src/app.ts"),
            serde_json::to_string(action.as_str()).expect("fixed fixture last-window action"),
            serde_json::to_string(&project.project.join("close-hold"))
                .expect("owned fixture close hold"),
            PRODUCT_DEADLINE.as_millis(),
            include_str!("../fixtures/facade-window.ts"),
        );
        bundle_public_role(
            repo,
            &project.project,
            &source,
            &project.project.join("src/main.ts"),
        );
        fs::copy(
            repo.join("packages/@keld/kipc/src/transport.ts"),
            project.project.join("src/kipc-transport.ts"),
        )
        .expect("stage the one canonical transport sidecar");
        let stage = stage_boot(&project.project);
        let descriptor: Value = serde_json::from_slice(
            &fs::read(stage.root().join("keld.boot.json")).expect("staged descriptor"),
        )
        .expect("schema-two descriptor");
        assert_eq!(descriptor["schema"], if dialog { 4 } else { 2 });
        assert!(descriptor.get("renderer").is_none());
        if dialog {
            qualify_dialog_stage(&project, repo, &stage, &descriptor, dialog_policy);
        }
        let profiles = ProfileTestRoot::new();
        // An absent debug profile-root feature fails this prerequisite, never
        // silently redirects the cleanup checks into the user's profile store.
        assert_profile_test_root_feature(stage.host(), profiles.path());
        let control = TcpListener::bind(("127.0.0.1", 0)).expect("facade control listener");
        Self {
            stage,
            project,
            profiles,
            control,
        }
    }

    pub(crate) fn spawn(&self, hooks: &[(&str, String)]) -> (FacadeRun, Value) {
        let mut command = dev_stage_command(self.stage.root(), self.stage.host());
        command
            .env(
                "KELD_T1B_CONTROL",
                self.control
                    .local_addr()
                    .expect("control address")
                    .port()
                    .to_string(),
            )
            .env("KELD_PROFILE_TEST_ROOT", self.profiles.path())
            .env(
                "TEMP",
                self.profiles.path().parent().expect("test temp parent"),
            )
            .env(
                "TMP",
                self.profiles.path().parent().expect("test temp parent"),
            )
            .env("KELD_TEST_WINDOWS_T2_OBSERVE", "1")
            .env_remove(BUILD_FAILURE)
            .env_remove(NATIVE_HOLD)
            .env_remove("KELD_TEST_WINDOWS_PAGE_READBACK")
            .env_remove("KELD_TEST_WINDOWS_HANG_GUARD_SECS")
            .env_remove("KELD_TEST_WINDOWS_BARRIER_GRACE_EXPIRY")
            .env_remove("KELD_TEST_WINDOWS_WITHHOLD_LATER_GENERATION_RECEIPT")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        for (name, value) in hooks {
            command.env(name, value);
        }
        FacadeRun::spawn(command, &self.control)
    }

    pub(crate) fn reconnect(&self, run: &mut FacadeRun) -> Value {
        run.reconnect(&self.control)
    }

    pub(crate) fn profile_dir(&self) -> PathBuf {
        ephemeral_profile_dir(self.profiles.path())
    }

    pub(crate) fn assert_lease_held(&self) {
        let lease = self.profile_dir().join("profile.lock");
        let error = OpenOptions::new()
            .read(true)
            .write(true)
            .share_mode(0)
            .open(lease)
            .expect_err("the live engine must retain its share-none profile lease");
        assert_eq!(
            error.raw_os_error(),
            Some(32),
            "ERROR_SHARING_VIOLATION: {error}"
        );
    }

    pub(crate) fn browser(&self, run: &FacadeRun) -> Value {
        actual_webview_process(
            run.pid(),
            self.stage.host(),
            &self.profile_dir().join("webview2"),
            Instant::now() + PRODUCT_DEADLINE,
        )
    }

    pub(crate) fn close(self) {
        let Self {
            stage,
            project,
            profiles,
            control,
        } = self;
        drop(control);
        drop(stage);
        profiles.remove();
        project
            .root
            .close()
            .expect("remove facade project after stage retirement");
    }
}

#[cfg(all(test, feature = "profile-test-hooks"))]
mod tests {
    use super::FacadeFixture;
    use std::fs;

    fn assert_project_retired(explicit_close: bool) {
        let fixture = FacadeFixture::new();
        let project = fixture.project.root.path().to_path_buf();
        let profiles = fixture
            .profiles
            .path()
            .parent()
            .expect("owned profile temporary directory")
            .to_path_buf();
        if explicit_close {
            fixture.close();
        } else {
            drop(fixture);
        }
        let project_remained = project.try_exists().expect("inspect owned project");
        let profiles_remained = profiles.try_exists().expect("inspect owned profiles");
        // Recover only this test's retained paths after every owner has dropped.
        // An intended RED must not leave a fixture behind or hide a cleanup error.
        if project_remained {
            fs::remove_dir_all(&project).expect("recover released test project");
        }
        if profiles_remained {
            fs::remove_dir_all(&profiles).expect("recover released test profiles");
        }
        assert!(
            !project.exists() && !profiles.exists(),
            "recovery must finish"
        );
        println!(
            "KELD_FACADE_FIXTURE_RETIRED explicit_close={explicit_close} project_remained={project_remained} profiles_remained={profiles_remained} recovered=true project={} profiles={}",
            project.display(),
            profiles.display()
        );
        assert!(
            !profiles_remained,
            "fixture must retire its profile directory"
        );
        assert!(
            !project_remained,
            "fixture must retire its project after releasing stage handles"
        );
    }

    #[test]
    fn closed_facade_fixture_releases_stage_before_project() {
        assert_project_retired(true);
    }

    #[test]
    fn dropped_facade_fixture_releases_stage_before_project() {
        assert_project_retired(false);
    }
}
