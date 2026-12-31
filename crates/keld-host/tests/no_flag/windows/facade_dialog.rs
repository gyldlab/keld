//! GH-1189 T-1/T-2: the test-gated Windows Open and Save routes through the
//! real Electron facade, Core custody and the Common Item Dialog, with
//! independent Win32 witnesses.
//! Operator receipt only: run on the designated device with `--ignored
//! --test-threads=1` and the facade Host features.

use super::fixture::{FacadeFixture, FacadeRun, number};
use crate::support::process::{
    assert_process_signaled, open_process_for_wait, terminate_test_process,
};
use crate::support::window::app_top_level_windows;
use crate::{PRODUCT_DEADLINE, ui_end_kill_switch};
use serde_json::Value;
use std::fs;
use std::path::Path;
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{HWND, LPARAM};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    BM_CLICK, EnumChildWindows, FindWindowExW, GW_OWNER, GetClassNameW, GetDlgItem, GetParent,
    GetWindow, IDCANCEL, IDOK, IsWindow, IsWindowVisible, SMTO_ABORTIFHUNG, SendMessageTimeoutW,
    SetForegroundWindow, WM_GETTEXT, WM_SETTEXT,
};

/// Tao's class for a Keld window.
const PARENT_CLASS: &str = "Window Class";
/// The Common Item Dialog's top-level class.
const DIALOG_CLASS: &str = "#32770";
/// The file name combo box (`cmb13`) of the Common Item Open dialog.
const FILE_NAME_COMBO: i32 = 0x47C;
/// The folder picker's "Folder:" edit, a direct child of the dialog.
const FOLDER_NAME_EDIT: i32 = 0x480;
/// Spec D-5: Host-observed role/link and parent-only retirement cleanup.
const CLEANUP_BOUND: Duration = Duration::from_secs(5);
/// A missed message to the live dialog is a failure, never a retry.
const SEND_TIMEOUT_MS: u32 = 5_000;
const TEST_GATE: (&str, &str) = ("KELD_TEST_WINDOWS_NATIVE_DIALOG", "1");
const DIALOG_POLICY: &[u8] = b"{\"app\":{\"system\":[\"dialog\"]}}\n";

/// One visible or hidden dialog of the Host and the window that owns it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Dialog {
    hwnd: isize,
    owner: isize,
    visible: bool,
}

fn dialogs(pid: u32) -> Vec<Dialog> {
    app_top_level_windows(pid)
        .into_iter()
        .filter(|window| window.class == DIALOG_CLASS)
        .map(|window| Dialog {
            hwnd: window.hwnd,
            // SAFETY: a read-only query of a numeric HWND just enumerated for the
            // test-owned Host; a vanished window reads as no owner.
            owner: unsafe { GetWindow(window.hwnd as HWND, GW_OWNER) } as isize,
            visible: window.visible,
        })
        .collect()
}

fn live(hwnd: isize) -> bool {
    // SAFETY: an observation of a numeric HWND, never authority to act on it.
    unsafe { IsWindow(hwnd as HWND) != 0 }
}

/// Operator knob: how long a cleanup case leaves the visible dialog to settle
/// before its stimulus. Dismissal once depended on dialog age (GH-1189 D2).
fn settle() -> Instant {
    let visible = Instant::now();
    let millis = std::env::var("KELD_GH1189_T1_SETTLE_MS").map_or(0, |value| {
        value.parse::<u64>().expect("settle milliseconds")
    });
    if millis > 0 {
        #[allow(
            clippy::disallowed_methods,
            reason = "the dialog's age is the variable under test, not a synchronization"
        )]
        thread::sleep(Duration::from_millis(millis));
    }
    println!("KELD_GH1189_T1_SETTLE ms={millis}");
    visible
}

/// The one visible dialog owned by `parent`, observed by `EnumWindows`.
fn wait_dialog(run: &mut FacadeRun, parent: isize) -> isize {
    let deadline = Instant::now() + PRODUCT_DEADLINE;
    loop {
        let found = dialogs(run.pid());
        if let [dialog] = found.as_slice()
            && dialog.visible
        {
            assert_eq!(
                dialog.owner, parent,
                "the dialog must be owned by the admitted parent"
            );
            return dialog.hwnd;
        }
        assert!(found.len() <= 1, "more than one dialog: {found:?}");
        assert!(
            run.host
                .child_mut()
                .try_wait()
                .expect("observe Host")
                .is_none(),
            "Host exited before its dialog appeared:\n{}",
            run.trace()
        );
        assert!(
            Instant::now() < deadline,
            "no visible dialog owned by {parent}: {found:?}\n{}",
            run.trace()
        );
        thread::park_timeout(Duration::from_millis(5));
    }
}

/// Physical disappearance: the dialog HWND is destroyed and the Host owns no
/// other dialog. Returns the time from `since`.
///
/// No dialog-versus-parent order is observed: `DestroyWindow` on an owner
/// "first destroys child or owned windows, and then it destroys the parent or
/// owner window", so every order witness of these two HWNDs passes, and a poll
/// cannot order two destructions that land between its reads.
fn wait_gone(run: &FacadeRun, hwnd: isize, since: Instant) -> Duration {
    let pid = run.pid();
    loop {
        if !live(hwnd) && dialogs(pid).is_empty() {
            return since.elapsed();
        }
        assert!(
            since.elapsed() < CLEANUP_BOUND,
            "dialog {hwnd} still present after {CLEANUP_BOUND:?}: {:?}\n{}",
            dialogs(pid),
            run.trace()
        );
        thread::park_timeout(Duration::from_millis(1));
    }
}

fn send(hwnd: HWND, message: u32, lparam: isize) {
    let mut result = 0_usize;
    assert_ne!(
        // SAFETY: a message to a live control of the test-owned Host's dialog.
        // `lparam` is null or a NUL-terminated buffer that outlives this
        // synchronous call; the timeout bounds a hung UI thread.
        unsafe {
            SendMessageTimeoutW(
                hwnd,
                message,
                0,
                lparam,
                SMTO_ABORTIFHUNG,
                SEND_TIMEOUT_MS,
                &raw mut result,
            )
        },
        0,
        "message {message:#x} to {hwnd:?}: {}",
        std::io::Error::last_os_error()
    );
}

/// A real click on the dialog's own button, through its button window.
fn press(dialog: isize, id: i32) {
    // SAFETY: read-only lookup of a child of the live dialog just observed.
    let button = unsafe { GetDlgItem(dialog as HWND, id) };
    assert!(!button.is_null(), "dialog button {id} missing");
    // SAFETY: activation of the test-owned Host's dialog; BM_CLICK needs it.
    unsafe { SetForegroundWindow(dialog as HWND) };
    send(button, BM_CLICK, 0);
}

/// The Open dialog's file name box: the `Edit` in its file name combo box.
fn open_file_name_edit(dialog: isize) -> HWND {
    let wide = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (combo_class, edit_class) = (wide("ComboBox"), wide("Edit"));
    // SAFETY: read-only lookups under the live dialog; each class buffer is
    // NUL-terminated and outlives its call.
    let edit = unsafe {
        let combo_ex = GetDlgItem(dialog as HWND, FILE_NAME_COMBO);
        assert!(!combo_ex.is_null(), "file name combo missing");
        let combo = FindWindowExW(
            combo_ex,
            std::ptr::null_mut(),
            combo_class.as_ptr(),
            std::ptr::null(),
        );
        assert!(!combo.is_null(), "file name combo box missing");
        FindWindowExW(
            combo,
            std::ptr::null_mut(),
            edit_class.as_ptr(),
            std::ptr::null(),
        )
    };
    assert!(!edit.is_null(), "file name edit missing");
    edit
}

/// Enter `path` in the Open dialog's file name box.
fn enter_file_name(dialog: isize, path: &Path) {
    let text = path
        .to_str()
        .expect("UTF-8 sentinel path")
        .encode_utf16()
        .chain([0])
        .collect::<Vec<u16>>();
    send(
        open_file_name_edit(dialog),
        WM_SETTEXT,
        text.as_ptr() as isize,
    );
}

/// A control's text, read with a bounded `WM_GETTEXT`.
fn window_text(hwnd: HWND) -> String {
    let mut text = [0_u16; 1024];
    let mut copied = 0_usize;
    assert_ne!(
        // SAFETY: WM_GETTEXT into this local buffer, whose length in UTF-16
        // units is `wparam`; the system marshals it and the timeout bounds a
        // hung UI thread.
        unsafe {
            SendMessageTimeoutW(
                hwnd,
                WM_GETTEXT,
                text.len(),
                text.as_mut_ptr() as isize,
                SMTO_ABORTIFHUNG,
                SEND_TIMEOUT_MS,
                &raw mut copied,
            )
        },
        0,
        "WM_GETTEXT {hwnd:?}: {}",
        std::io::Error::last_os_error()
    );
    String::from_utf16_lossy(&text[..copied.min(text.len())])
}

unsafe extern "system" fn visit_toolbar(hwnd: HWND, state: LPARAM) -> i32 {
    // SAFETY: `toolbars` passes one exclusive slot, valid through this
    // synchronous enumeration; the callback is not retained.
    let found = unsafe { &mut *(state as *mut Vec<isize>) };
    if class_of(hwnd) == "ToolbarWindow32" {
        found.push(hwnd as isize);
    }
    1
}

/// The texts of the dialog's toolbars; the breadcrumb bar names the current
/// folder ("Address: C:\..." on an English desktop).
fn toolbar_texts(dialog: isize) -> Vec<String> {
    let mut found = Vec::<isize>::new();
    // SAFETY: the callback borrows only this stack slot for this call; the
    // parent is the live, non-null dialog just observed.
    unsafe {
        EnumChildWindows(
            dialog as HWND,
            Some(visit_toolbar),
            &raw mut found as LPARAM,
        )
    };
    found
        .into_iter()
        .map(|hwnd| window_text(hwnd as HWND))
        .collect()
}

fn class_of(hwnd: HWND) -> String {
    let mut class = [0_u16; 256];
    // SAFETY: a read-only query; the local buffer outlives the call.
    let copied = unsafe { GetClassNameW(hwnd, class.as_mut_ptr(), 256) };
    String::from_utf16_lossy(&class[..usize::try_from(copied).unwrap_or(0)])
}

unsafe extern "system" fn visit_save_name(hwnd: HWND, state: LPARAM) -> i32 {
    // SAFETY: `save_file_name_edit` passes one exclusive slot, valid through
    // this synchronous enumeration; the callback is not retained.
    let found = unsafe { &mut *(state as *mut Vec<isize>) };
    // SAFETY: read-only queries of the child passed by EnumChildWindows.
    let (visible, parent) = unsafe { (IsWindowVisible(hwnd) != 0, GetParent(hwnd)) };
    if visible && class_of(hwnd) == "Edit" && class_of(parent) == "ComboBox" {
        found.push(hwnd as isize);
    }
    1
}

/// The Save dialog's file name box: its one visible `Edit` hosted by a
/// `ComboBox` (the type list has no edit; the address edit is hidden).
fn save_file_name_edit(dialog: isize) -> HWND {
    let mut found = Vec::<isize>::new();
    // SAFETY: the callback borrows only this stack slot for this call; the
    // parent is the live, non-null dialog just observed.
    unsafe {
        EnumChildWindows(
            dialog as HWND,
            Some(visit_save_name),
            &raw mut found as LPARAM,
        )
    };
    let [edit] = found.as_slice() else {
        panic!("expected one Save file name edit, found {found:?}");
    };
    *edit as HWND
}

/// Grant `app.system: ["dialog"]` in the staged policy and pin its digest in
/// the staged descriptor. Windows staging writes the all-deny `{}`; the Host
/// still verifies this digest and the real Guard still evaluates the grant.
fn grant_dialog(stage: &Path) {
    let policy = stage.join("keld.permissions.jsonc");
    fs::write(&policy, DIALOG_POLICY).expect("staged dialog policy");
    let output = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command"])
        .arg(format!(
            "(Get-FileHash -Algorithm SHA256 -LiteralPath '{}').Hash.ToLower()",
            policy.display()
        ))
        .output()
        .expect("hash staged policy");
    assert!(output.status.success(), "policy hash: {output:?}");
    let digest = String::from_utf8(output.stdout).expect("hash text");
    let boot = stage.join("keld.boot.json");
    let mut descriptor: Value =
        serde_json::from_slice(&fs::read(&boot).expect("staged descriptor")).expect("JSON");
    descriptor["permissions"]["content_sha256"] = format!("sha256:{}", digest.trim()).into();
    fs::write(
        &boot,
        serde_json::to_vec(&descriptor).expect("descriptor bytes"),
    )
    .expect("staged descriptor");
}

struct Dialogs {
    fixture: FacadeFixture,
    files: tempfile::TempDir,
}

impl Dialogs {
    fn new() -> Self {
        let fixture = FacadeFixture::new();
        grant_dialog(fixture.stage.root());
        // A space in every sentinel path: a hint must reach the dialog whole.
        let files = tempfile::Builder::new()
            .prefix("keld dialog ")
            .tempdir()
            .expect("sentinel directory");
        for name in ["known.txt", "second.txt", "third.txt"] {
            fs::write(files.path().join(name), name).expect("sentinel file");
        }
        Self { fixture, files }
    }

    fn spawn(&self) -> FacadeRun {
        let (run, ready) = self.fixture.spawn(&[(TEST_GATE.0, TEST_GATE.1.to_owned())]);
        assert_eq!(ready["windows"], serde_json::json!([]));
        run
    }

    fn file(&self, name: &str) -> std::path::PathBuf {
        self.files.path().join(name)
    }

    fn close(self) {
        self.fixture.close();
        self.files.close().expect("remove sentinel files");
    }
}

/// The one live parent: its registry id and its native HWND.
/// Keld's own top-level windows. A closed dialog can leave the shell's hidden
/// `WorkerW` behind, so a parent is found by class, not by a window count.
fn parents(pid: u32) -> Vec<isize> {
    app_top_level_windows(pid)
        .into_iter()
        .filter(|window| window.class == PARENT_CLASS)
        .map(|window| window.hwnd)
        .collect()
}

/// The one live parent: its registry id and its native HWND.
fn create(run: &mut FacadeRun) -> (u64, isize) {
    assert!(parents(run.pid()).is_empty(), "one parent at a time");
    run.send("CREATE");
    let id = number(&run.read("PUBLIC_CREATED"), "id");
    let deadline = Instant::now() + PRODUCT_DEADLINE;
    loop {
        if let [parent] = parents(run.pid()).as_slice() {
            return (id, *parent);
        }
        assert!(Instant::now() < deadline, "no native parent for {id}");
        thread::park_timeout(Duration::from_millis(5));
    }
}

fn open(run: &mut FacadeRun, id: u64, parent: isize, token: &str) -> isize {
    run.send(&format!("OPEN {id} {token}"));
    assert_eq!(run.read("OPEN_SENT")["token"], token);
    let dialog = wait_dialog(run, parent);
    println!("KELD_GH1189_T1_VISIBLE token={token} dialog={dialog} owner={parent}");
    dialog
}

fn settled(run: &mut FacadeRun, token: &str) -> (String, Value) {
    let (kind, value) = run.next();
    assert!(
        kind == "OPEN_RESULT" || kind == "OPEN_ERROR",
        "unexpected record {kind} {value}"
    );
    assert_eq!(value["token"], token);
    (kind, value)
}

/// The AC-3/AC-7/AC-8 open-and-select check on a live link and parent.
fn select(run: &mut FacadeRun, id: u64, parent: isize, path: &Path, token: &str) {
    let dialog = open(run, id, parent, token);
    enter_file_name(dialog, path);
    press(dialog, IDOK);
    let elapsed = wait_gone(run, dialog, Instant::now());
    let (kind, value) = settled(run, token);
    assert_eq!(kind, "OPEN_RESULT", "{value}");
    assert_eq!(value["canceled"], false);
    assert_eq!(
        value["filePaths"],
        serde_json::json!([path.to_str().expect("UTF-8 sentinel")])
    );
    println!(
        "KELD_GH1189_T1_SELECTED token={token} gone_ms={} {value}",
        elapsed.as_millis()
    );
}

/// Spec T-2: Save without and with filter groups.
fn save(run: &mut FacadeRun, id: u64, parent: isize, token: &str, filtered: bool) -> isize {
    let mode = if filtered { "filtered" } else { "plain" };
    run.send(&format!("SAVE {id} {token} {mode}"));
    assert_eq!(run.read("SAVE_SENT")["token"], token);
    let dialog = wait_dialog(run, parent);
    println!("KELD_GH1189_T2_VISIBLE token={token} dialog={dialog} owner={parent}");
    dialog
}

fn save_settled(run: &mut FacadeRun, token: &str) -> (String, Value) {
    let (kind, value) = run.next();
    assert!(
        kind == "SAVE_RESULT" || kind == "SAVE_ERROR",
        "unexpected record {kind} {value}"
    );
    assert_eq!(value["token"], token);
    (kind, value)
}

/// Type `path` into a Save dialog and accept it. Returns the settled record.
fn save_as(
    run: &mut FacadeRun,
    id: u64,
    parent: isize,
    path: &Path,
    token: &str,
    filtered: bool,
) -> (String, Value) {
    let dialog = save(run, id, parent, token, filtered);
    let text = path
        .to_str()
        .expect("UTF-8 sentinel path")
        .encode_utf16()
        .chain([0])
        .collect::<Vec<u16>>();
    send(
        save_file_name_edit(dialog),
        WM_SETTEXT,
        text.as_ptr() as isize,
    );
    press(dialog, IDOK);
    let elapsed = wait_gone(run, dialog, Instant::now());
    let settled = save_settled(run, token);
    println!(
        "KELD_GH1189_T2_SAVED token={token} gone_ms={} {}",
        elapsed.as_millis(),
        settled.1
    );
    settled
}

/// Quit with the descendants retained at the start of the run. A second
/// census would race the processes the destroyed window already retired.
fn quit(mut run: FacadeRun) {
    run.send("QUIT");
    run.read("QUIT_ACCEPTED");
    run.finish_quit();
}

/// Cleanup is never a user Cancel: the original CALL fails with the typed
/// custody or native disposition.
fn assert_cleanup(kind: &str, value: &Value, codes: &[&str]) {
    assert_eq!(kind, "OPEN_ERROR", "cleanup became a reply: {value}");
    let code = value["code"].as_str().expect("typed code");
    assert!(codes.contains(&code), "unexpected disposition {value}");
}

#[test]
#[ignore = "GH-1189 T-1 operator receipt: real dialogs on the designated device"]
fn windows_t1_user_cancel_then_same_link_selection() {
    let dialogs = Dialogs::new();
    let mut run = dialogs.spawn();
    let (id, parent) = create(&mut run);
    run.retain_descendants();

    let dialog = open(&mut run, id, parent, "cancel");
    press(dialog, IDCANCEL);
    let elapsed = wait_gone(&run, dialog, Instant::now());
    assert!(live(parent), "user Cancel must not destroy the parent");
    let (kind, value) = settled(&mut run, "cancel");
    assert_eq!(kind, "OPEN_RESULT", "{value}");
    assert_eq!(value["canceled"], true);
    assert_eq!(value["filePaths"], serde_json::json!([]));
    println!(
        "KELD_GH1189_T1_CANCEL gone_ms={} {value}",
        elapsed.as_millis()
    );

    select(
        &mut run,
        id,
        parent,
        &dialogs.file("known.txt"),
        "after-cancel",
    );
    super::destroy(&mut run, id);
    quit(run);
    dialogs.close();
}

#[test]
#[ignore = "GH-1189 T-1 operator receipt: real dialogs on the designated device"]
fn windows_t1_user_selection_then_same_link_selection() {
    let dialogs = Dialogs::new();
    let mut run = dialogs.spawn();
    let (id, parent) = create(&mut run);
    run.retain_descendants();
    select(&mut run, id, parent, &dialogs.file("known.txt"), "first");
    select(&mut run, id, parent, &dialogs.file("second.txt"), "second");
    super::destroy(&mut run, id);
    quit(run);
    dialogs.close();
}

/// Role loss (AC-8): the Bun generation exits while the dialog is modal. Core
/// retires the role; the dialog closes; the same Host admits a replacement link.
#[test]
#[ignore = "GH-1189 T-1 operator receipt: real dialogs on the designated device"]
fn windows_t1_role_loss_while_modal_closes_the_dialog() {
    let dialogs = Dialogs::new();
    let mut run = dialogs.spawn();
    let (id, parent) = create(&mut run);
    let dialog = open(&mut run, id, parent, "role-loss");
    let visible = settle();
    let old_bun = open_process_for_wait(run.bun_pid, false);
    run.send("CRASH");
    run.read("CRASHING");
    assert_process_signaled(&old_bun, "crashed Bun generation");
    let elapsed = wait_gone(&run, dialog, Instant::now());
    println!(
        "KELD_GH1189_T1_LATENCY visible_to_gone_ms={}",
        visible.elapsed().as_millis()
    );
    assert!(live(parent), "role loss must not destroy the parent");
    println!(
        "KELD_GH1189_T1_ROLE_LOSS gone_ms_after_bun_exit={}",
        elapsed.as_millis()
    );

    let ready = dialogs.fixture.reconnect(&mut run);
    let replay = ready["windows"].as_array().expect("Ready replay");
    assert_eq!(replay.len(), 1, "{ready}");
    assert_eq!(replay[0]["id"], id);
    assert_eq!(parents(run.pid()), [parent]);
    println!(
        "KELD_GH1189_T1_ROLE_LOSS_WINDOWS {:?}",
        app_top_level_windows(run.pid())
    );
    run.retain_descendants();
    select(
        &mut run,
        id,
        parent,
        &dialogs.file("known.txt"),
        "replacement-link",
    );
    super::destroy(&mut run, id);
    quit(run);
    dialogs.close();
}

/// R4: the app destroys the dialog's parent while it is modal.
#[test]
#[ignore = "GH-1189 T-1 operator receipt: real dialogs on the designated device"]
fn windows_t1_parent_destroy_while_modal_closes_the_dialog() {
    let dialogs = Dialogs::new();
    let mut run = dialogs.spawn();
    let (id, parent) = create(&mut run);
    run.retain_descendants();
    let dialog = open(&mut run, id, parent, "destroy");
    let visible = settle();
    let sent = Instant::now();
    run.send(&format!("DESTROY {id}"));
    let elapsed = wait_gone(&run, dialog, sent);
    println!(
        "KELD_GH1189_T1_LATENCY visible_to_gone_ms={}",
        visible.elapsed().as_millis()
    );
    let mut open_record = None;
    let mut finished = None;
    while open_record.is_none() || finished.is_none() {
        let (kind, value) = run.next();
        match kind.as_str() {
            "OPEN_RESULT" | "OPEN_ERROR" => open_record = Some((kind, value)),
            "DESTROY_FINISHED" => finished = Some(value),
            "CLOSED" | "DESTROY_RETURN" => {}
            _ => panic!("unexpected record {kind} {value}"),
        }
    }
    let (kind, value) = open_record.expect("original settled");
    println!(
        "KELD_GH1189_T1_PARENT_DESTROY gone_ms={} original={kind} {value}",
        elapsed.as_millis()
    );
    assert_cleanup(&kind, &value, &["KELD-NATIVE-012", "KELD-NATIVE-016"]);
    assert_eq!(finished.expect("destroy finished")["closed"], 1);
    assert!(!live(parent), "the parent must still be destroyed");

    let (replacement, replacement_hwnd) = create(&mut run);
    select(
        &mut run,
        replacement,
        replacement_hwnd,
        &dialogs.file("known.txt"),
        "replacement-parent",
    );
    super::destroy(&mut run, replacement);
    quit(run);
    dialogs.close();
}

/// Host Quit while modal: the dialog closes and the Host exits cleanly. The
/// Electron `app.quit()` refuses while a window is live, so this is the Host Quit.
#[test]
#[ignore = "GH-1189 T-1 operator receipt: real dialogs on the designated device"]
fn windows_t1_quit_while_modal_closes_the_dialog_and_exits() {
    let dialogs = Dialogs::new();
    let mut run = dialogs.spawn();
    let (id, parent) = create(&mut run);
    let dialog = open(&mut run, id, parent, "quit");
    let visible = settle();
    run.retain_descendants();
    let sent = Instant::now();
    run.send("QUIT_RAW");
    let elapsed = wait_gone(&run, dialog, sent);
    println!(
        "KELD_GH1189_T1_LATENCY visible_to_gone_ms={}",
        visible.elapsed().as_millis()
    );
    let mut original = None;
    loop {
        let (kind, value) = run.next();
        match kind.as_str() {
            "OPEN_RESULT" | "OPEN_ERROR" => original = Some((kind, value)),
            "QUIT_ACCEPTED" => break,
            _ => panic!("unexpected record {kind} {value}"),
        }
    }
    println!(
        "KELD_GH1189_T1_QUIT gone_ms={} original={original:?}",
        elapsed.as_millis()
    );
    if let Some((kind, value)) = &original {
        assert_ne!(kind, "OPEN_RESULT", "Quit cleanup became a reply: {value}");
    }
    run.finish_quit();
    dialogs.close();
}

/// The session's own `WebView2` browser process exits while the dialog is
/// modal: the dialog closes and the Host ends through its
/// typed fatal outcome. On 9b755a9 the stop runs only after `Show` returns, so
/// this case does not exercise `defer_stop`.
#[test]
#[ignore = "GH-1189 T-1 operator receipt: real dialogs on the designated device"]
fn windows_t1_browser_exit_while_modal_closes_the_dialog() {
    let dialogs = Dialogs::new();
    let mut run = dialogs.spawn();
    let (id, parent) = create(&mut run);
    let browser = u32::try_from(number(&dialogs.fixture.browser(&run), "browser_pid"))
        .expect("Win32 browser PID");
    run.retain_descendants();
    let dialog = open(&mut run, id, parent, "browser-exit");
    let visible = settle();
    let sent = Instant::now();
    terminate_test_process(&open_process_for_wait(browser, true));
    let elapsed = wait_gone(&run, dialog, sent);
    println!(
        "KELD_GH1189_T1_LATENCY visible_to_gone_ms={}",
        visible.elapsed().as_millis()
    );
    println!(
        "KELD_GH1189_T1_BROWSER_EXIT gone_ms={}",
        elapsed.as_millis()
    );
    let (status, trace) = run.finish(Instant::now() + ui_end_kill_switch());
    println!("KELD_GH1189_T1_BROWSER_EXIT status={status}");
    // The browser's abnormal exit stays the Host's typed fatal outcome; the
    // retained descendants were asserted signaled by `finish`.
    assert!(!status.success(), "an abnormal browser exit is fatal");
    assert!(trace.contains("KELD-WV-009"), "{trace}");
    dialogs.close();
}

/// T-2: a typed Save location is returned and never created; then a Cancel.
#[test]
#[ignore = "GH-1189 T-2 operator receipt: real dialogs on the designated device"]
fn windows_t2_save_returns_a_location_without_creating_it_then_cancel() {
    let dialogs = Dialogs::new();
    let mut run = dialogs.spawn();
    let (id, parent) = create(&mut run);
    run.retain_descendants();
    let target = dialogs.file("new-output.xml");
    let (kind, value) = save_as(&mut run, id, parent, &target, "save", false);
    assert_eq!(kind, "SAVE_RESULT", "{value}");
    assert_eq!(value["canceled"], false);
    assert_eq!(value["filePath"], target.to_str().expect("UTF-8 sentinel"));
    assert!(!target.exists(), "Save must not create the file");

    let dialog = save(&mut run, id, parent, "save-cancel", false);
    press(dialog, IDCANCEL);
    wait_gone(&run, dialog, Instant::now());
    assert!(live(parent));
    let (kind, value) = save_settled(&mut run, "save-cancel");
    assert_eq!(kind, "SAVE_RESULT", "{value}");
    assert_eq!(value["canceled"], true);
    assert_eq!(value["filePath"], "");
    super::destroy(&mut run, id);
    quit(run);
    dialogs.close();
}

/// T-2: the selected group (the first, XML) alone admits a location, never a
/// union of every group; a Text location under it fails typed, not as a reply;
/// a name without a suffix gets `.xml`.
#[test]
#[ignore = "GH-1189 T-2 operator receipt: real dialogs on the designated device"]
fn windows_t2_save_admits_only_the_selected_filter_group() {
    let dialogs = Dialogs::new();
    let mut run = dialogs.spawn();
    let (id, parent) = create(&mut run);
    run.retain_descendants();
    let xml = dialogs.file("grouped.xml");
    let (kind, value) = save_as(&mut run, id, parent, &xml, "group-xml", true);
    assert_eq!(kind, "SAVE_RESULT", "{value}");
    assert_eq!(value["filePath"], xml.to_str().expect("UTF-8 sentinel"));

    let text = dialogs.file("grouped.txt");
    let (kind, value) = save_as(&mut run, id, parent, &text, "group-txt", true);
    assert_eq!(
        kind, "SAVE_ERROR",
        "a path outside the group was replied: {value}"
    );

    // A name typed without a suffix gets the selected group's default
    // extension, as pinned Electron's SetDefaultExtension gives it.
    let bare = dialogs.file("grouped-bare");
    let (kind, value) = save_as(&mut run, id, parent, &bare, "group-bare", true);
    assert_eq!(kind, "SAVE_RESULT", "{value}");
    let suffixed = dialogs.file("grouped-bare.xml");
    assert_eq!(
        value["filePath"],
        suffixed.to_str().expect("UTF-8 sentinel")
    );
    assert!(
        !xml.exists() && !text.exists() && !suffixed.exists(),
        "Save must not create files"
    );
    super::destroy(&mut run, id);
    quit(run);
    dialogs.close();
}

/// T-2: Open with a filter group and a drive-rooted default path. The dialog
/// opens in that folder with that name, and a selection outside the selected
/// group fails typed.
#[test]
#[ignore = "GH-1189 T-2 operator receipt: real dialogs on the designated device"]
fn windows_t2_open_uses_the_default_path_and_the_selected_filter_group() {
    let dialogs = Dialogs::new();
    for name in ["hinted.xml", "hinted.txt"] {
        fs::write(dialogs.file(name), name).expect("sentinel file");
    }
    let hint = dialogs.file("hinted.xml");
    let hint_text = hint.to_str().expect("UTF-8 sentinel");
    let folder = dialogs.files.path().to_str().expect("UTF-8 folder");
    let mut run = dialogs.spawn();
    let (id, parent) = create(&mut run);
    run.retain_descendants();

    run.send(&format!("OPEN {id} hinted {hint_text}"));
    assert_eq!(run.read("OPEN_SENT")["token"], "hinted");
    let dialog = wait_dialog(&mut run, parent);
    let name = window_text(open_file_name_edit(dialog));
    let toolbars = toolbar_texts(dialog);
    println!("KELD_GH1189_T2_HINT name={name:?} toolbars={toolbars:?}");
    assert_eq!(name, "hinted.xml", "the default file name");
    assert!(
        toolbars.iter().any(|text| text.ends_with(folder)),
        "the default folder {folder} is not current: {toolbars:?}"
    );
    // Accept the proposed name as is: it resolves in the current folder.
    press(dialog, IDOK);
    let elapsed = wait_gone(&run, dialog, Instant::now());
    let (kind, value) = settled(&mut run, "hinted");
    println!(
        "KELD_GH1189_T2_HINTED gone_ms={} {kind} {value}",
        elapsed.as_millis()
    );
    assert_eq!(kind, "OPEN_RESULT", "{value}");
    assert_eq!(value["filePaths"], serde_json::json!([hint_text]));

    let text = dialogs.file("hinted.txt");
    run.send(&format!("OPEN {id} outside {hint_text}"));
    assert_eq!(run.read("OPEN_SENT")["token"], "outside");
    let dialog = wait_dialog(&mut run, parent);
    enter_file_name(dialog, &text);
    press(dialog, IDOK);
    let elapsed = wait_gone(&run, dialog, Instant::now());
    let (kind, value) = settled(&mut run, "outside");
    println!(
        "KELD_GH1189_T2_OUTSIDE gone_ms={} {kind} {value}",
        elapsed.as_millis()
    );
    assert_eq!(
        kind, "OPEN_ERROR",
        "a path outside the group was replied: {value}"
    );
    super::destroy(&mut run, id);
    quit(run);
    dialogs.close();
}

#[test]
#[ignore = "GH-1189 T-2 operator receipt: real dialogs on the designated device"]
fn windows_t2_open_directory_with_filters_picks_a_folder_then_cancel() {
    let dialogs = Dialogs::new();
    let folder = dialogs.files.path().to_str().expect("UTF-8 folder");
    let mut run = dialogs.spawn();
    let (id, parent) = create(&mut run);
    run.retain_descendants();

    run.send(&format!("OPEN {id} folder folder"));
    assert_eq!(run.read("OPEN_SENT")["token"], "folder");
    let dialog = wait_dialog(&mut run, parent);
    // SAFETY: read-only lookup of a child of the live dialog just observed.
    let accept = window_text(unsafe { GetDlgItem(dialog as HWND, IDOK) });
    println!("KELD_GH1189_T2_FOLDER_PICKER accept={accept:?}");
    // The folder picker has no file name combo: its "Folder:" box is a plain
    // Edit child of the dialog.
    // SAFETY: read-only lookup of a child of the live dialog just observed.
    let edit = unsafe { GetDlgItem(dialog as HWND, FOLDER_NAME_EDIT) };
    assert!(!edit.is_null(), "folder name edit missing");
    let path = folder.encode_utf16().chain([0]).collect::<Vec<u16>>();
    send(edit, WM_SETTEXT, path.as_ptr() as isize);
    press(dialog, IDOK);
    let elapsed = wait_gone(&run, dialog, Instant::now());
    assert!(live(parent));
    let (kind, value) = settled(&mut run, "folder");
    println!(
        "KELD_GH1189_T2_FOLDER gone_ms={} {kind} {value}",
        elapsed.as_millis()
    );
    assert_eq!(kind, "OPEN_RESULT", "{value}");
    assert_eq!(value["canceled"], false);
    assert_eq!(value["filePaths"], serde_json::json!([folder]));

    run.send(&format!("OPEN {id} folder-cancel folder"));
    assert_eq!(run.read("OPEN_SENT")["token"], "folder-cancel");
    let dialog = wait_dialog(&mut run, parent);
    press(dialog, IDCANCEL);
    let elapsed = wait_gone(&run, dialog, Instant::now());
    assert!(live(parent));
    let (kind, value) = settled(&mut run, "folder-cancel");
    println!(
        "KELD_GH1189_T2_FOLDER_CANCEL gone_ms={} {kind} {value}",
        elapsed.as_millis()
    );
    assert_eq!(kind, "OPEN_RESULT", "{value}");
    assert_eq!(value["canceled"], true);
    assert_eq!(value["filePaths"], serde_json::json!([]));
    super::destroy(&mut run, id);
    quit(run);
    dialogs.close();
}
