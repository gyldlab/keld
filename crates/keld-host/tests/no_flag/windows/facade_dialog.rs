//! GH-1189 T-1/T-2/T-3: the test-gated Windows Open, Save and Message routes
//! through the real Electron facade, Core custody, the Common Item Dialog and
//! the task dialog, with independent Win32 witnesses.
//! Operator receipt only: run on the designated device with `--ignored
//! --test-threads=1` and the facade Host features.

use super::fixture::{FacadeFixture, FacadeRun, number};
use crate::support::process::{
    assert_process_signaled, open_process_for_wait, terminate_test_process,
};
use crate::support::window::app_top_level_windows;
use crate::{PRODUCT_DEADLINE, PRODUCT_TITLE, ui_end_kill_switch};
use serde_json::Value;
use std::fs;
use std::path::Path;
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{HWND, LPARAM};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    BM_CLICK, EnumChildWindows, FindWindowExW, GUITHREADINFO, GW_OWNER, GetClassNameW, GetDlgItem,
    GetGUIThreadInfo, GetParent, GetWindow, GetWindowThreadProcessId, IDCANCEL, IDOK, IsWindow,
    IsWindowVisible, PostMessageW, SC_CLOSE, SMTO_ABORTIFHUNG, SendMessageTimeoutW,
    SetForegroundWindow, WM_GETTEXT, WM_KEYDOWN, WM_SETTEXT, WM_SYSCOMMAND,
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

/// The original call failed with a typed KELD code (for example the
/// KELD-IPC-022 link close), never an untyped rejection.
fn assert_typed(value: &Value) {
    assert!(
        value["code"]
            .as_str()
            .is_some_and(|code| code.starts_with("KELD-")),
        "untyped failure: {value}"
    );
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
            let elapsed = since.elapsed();
            assert!(
                elapsed <= CLEANUP_BOUND,
                "dialog {hwnd} disappeared after {elapsed:?}, beyond {CLEANUP_BOUND:?}"
            );
            return elapsed;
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
    send_message(hwnd, message, 0, lparam);
}

fn send_wparam(hwnd: HWND, message: u32, wparam: usize) {
    send_message(hwnd, message, wparam, 0);
}

fn send_message(hwnd: HWND, message: u32, wparam: usize, lparam: isize) {
    let mut result = 0_usize;
    assert_ne!(
        // SAFETY: a message to a live control of the test-owned Host's dialog.
        // `lparam` is null or a NUL-terminated buffer that outlives this
        // synchronous call; the timeout bounds a hung UI thread.
        unsafe {
            SendMessageTimeoutW(
                hwnd,
                message,
                wparam,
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
        // The path goes through the environment: a quote in it cannot end a literal.
        .arg("(Get-FileHash -Algorithm SHA256 -LiteralPath $env:KELD_POLICY_PATH).Hash.ToLower()")
        .env("KELD_POLICY_PATH", &policy)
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
    // The clock starts before the stimulus: the Host may retire the link
    // while this test still waits for Bun to exit.
    let sent = Instant::now();
    run.send("CRASH");
    run.read("CRASHING");
    assert_process_signaled(&old_bun, "crashed Bun generation");
    let elapsed = wait_gone(&run, dialog, sent);
    println!(
        "KELD_GH1189_T1_LATENCY visible_to_gone_ms={}",
        visible.elapsed().as_millis()
    );
    assert!(live(parent), "role loss must not destroy the parent");
    println!(
        "KELD_GH1189_T1_ROLE_LOSS gone_ms_after_crash={}",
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
    // The fixture reports the original's own outcome before it ends control,
    // so this reads on past QUIT_ACCEPTED until both are seen. Any typed error
    // passes, including the KELD-IPC-022 link close.
    let mut original = None;
    let mut accepted = false;
    while original.is_none() || !accepted {
        let (kind, value) = run.next();
        match kind.as_str() {
            "OPEN_RESULT" | "OPEN_ERROR" => original = Some((kind, value)),
            "QUIT_ACCEPTED" => accepted = true,
            _ => panic!("unexpected record {kind} {value}"),
        }
    }
    let (kind, value) = original.expect("original settled");
    println!(
        "KELD_GH1189_T1_QUIT gone_ms={} original={kind} {value}",
        elapsed.as_millis()
    );
    assert_eq!(kind, "OPEN_ERROR", "Quit cleanup became a reply: {value}");
    assert_typed(&value);
    run.finish_quit();
    dialogs.close();
}

/// The session's own `WebView2` browser process exits while the dialog is
/// modal: the dialog closes and the Host ends through its
/// typed fatal outcome. A receipt polled under `Show` is held by `defer_stop`
/// and runs after `Show` returns.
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

/// T-1 AC-8 timeout: the role-local deadline of an admitted Open expires
/// while its dialog is visible. The link abandons the original (KELD-IPC-006)
/// and sends a fresh Cancel; the Host closes the dialog with the parent alive
/// and writes the original's terminal, which drains the abandoned slot. The
/// same link and parent then select an Open path.
#[test]
#[ignore = "GH-1189 T-1 operator receipt: real dialogs on the designated device"]
fn windows_t1_open_deadline_while_modal_closes_the_dialog() {
    const ROLE_DEADLINE_MS: u64 = 2000;
    let dialogs = Dialogs::new();
    let mut run = dialogs.spawn();
    let (id, parent) = create(&mut run);
    run.retain_descendants();
    run.send(&format!("CYCLE {id} deadline {ROLE_DEADLINE_MS} open"));
    assert_eq!(run.read("CYCLE_SENT")["token"], "deadline");
    let dialog = wait_dialog(&mut run, parent);
    let elapsed = wait_gone(&run, dialog, Instant::now());
    assert!(live(parent), "a timeout must not destroy the parent");
    let polls = cycle_drained(&mut run, "deadline");
    assert_eq!(self::dialogs(run.pid()), [], "a late dialog appeared");
    println!(
        "KELD_GH1189_T1_DEADLINE visible_to_gone_ms={} drain_polls={polls}",
        elapsed.as_millis()
    );
    select(
        &mut run,
        id,
        parent,
        &dialogs.file("known.txt"),
        "after-deadline",
    );
    super::destroy(&mut run, id);
    quit(run);
    dialogs.close();
}

/// T-1 AC-7: caller cancellation wins before the Open presentation barrier
/// opens. The parent's keyboard move loop (`SC_MOVE`) holds Tao's outer hook,
/// the only modal entry, so the admitted Open waits queued while its role
/// deadline sends Cancel. After the loop ends no dialog appears, Core drains
/// the original, and the same link and parent select an Open path.
#[test]
#[ignore = "GH-1189 T-1 operator receipt: real dialogs on the designated device"]
fn windows_t1_cancel_before_presentation_shows_no_late_open() {
    const SC_MOVE: usize = 0xF010;
    const ROLE_DEADLINE_MS: u64 = 750;
    let dialogs = Dialogs::new();
    let mut run = dialogs.spawn();
    let (id, parent) = create(&mut run);
    run.retain_descendants();
    // SAFETY: a posted system command with no pointers to the live parent.
    let posted = unsafe { PostMessageW(parent as HWND, WM_SYSCOMMAND, SC_MOVE, 0) };
    assert_ne!(posted, 0, "post SC_MOVE");
    wait_move_size(parent, true);

    run.send(&format!("CYCLE {id} early {ROLE_DEADLINE_MS} manual open"));
    assert_eq!(run.read("CYCLE_SENT")["token"], "early");
    let (kind, value) = run.next();
    assert_eq!(kind, "CYCLE_ERROR", "{value}");
    assert_eq!(value["code"], "KELD-IPC-006", "{value}");
    assert!(
        in_move_size(parent),
        "the barrier hold ended before the cancellation"
    );
    assert_eq!(self::dialogs(run.pid()), [], "a dialog appeared while held");

    // SAFETY: a posted key-down with no pointers; the move loop reads it.
    let posted = unsafe { PostMessageW(parent as HWND, WM_KEYDOWN, VK_ESCAPE, 0) };
    assert_ne!(posted, 0, "post Escape");
    wait_move_size(parent, false);
    run.send("DRAIN early");
    let (kind, value) = run.next();
    assert_eq!(kind, "CYCLE_DRAINED", "custody never drained: {value}");
    assert_eq!(self::dialogs(run.pid()), [], "a late dialog appeared");
    println!("KELD_GH1189_T1_EARLY_CANCEL {value}");

    select(
        &mut run,
        id,
        parent,
        &dialogs.file("known.txt"),
        "after-early-cancel",
    );
    super::destroy(&mut run, id);
    quit(run);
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

/// T-2 AC-8: Host Quit while Save's overwrite confirmation is open. The
/// confirmation is a second dialog owned by the Save dialog; cleanup must end
/// both, and `Show` must return without user input.
#[test]
#[ignore = "GH-1189 T-2 operator receipt: real dialogs on the designated device"]
fn windows_t2_quit_while_the_overwrite_confirmation_is_open_closes_both() {
    let fixture = Dialogs::new();
    let existing = fixture.file("existing.xml");
    fs::write(&existing, b"keep").expect("existing file");
    let mut run = fixture.spawn();
    let (id, parent) = create(&mut run);
    let dialog = save(&mut run, id, parent, "overwrite", false);
    let text = existing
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
    // SAFETY: read-only lookup of a child of the live dialog just observed.
    let button = unsafe { GetDlgItem(dialog as HWND, IDOK) };
    assert!(!button.is_null(), "Save button missing");
    // Posted, not sent: the click runs the confirmation's own modal loop.
    // SAFETY: a message to the live Save button of the test-owned Host.
    assert_ne!(unsafe { PostMessageW(button, BM_CLICK, 0, 0) }, 0);
    let deadline = Instant::now() + PRODUCT_DEADLINE;
    let confirmation = loop {
        if let Some(found) = dialogs(run.pid())
            .into_iter()
            .find(|found| found.owner == dialog && found.visible)
        {
            break found.hwnd;
        }
        assert!(
            Instant::now() < deadline,
            "no overwrite confirmation: {:?}",
            dialogs(run.pid())
        );
        thread::park_timeout(Duration::from_millis(5));
    };
    println!("KELD_GH1189_T2_OVERWRITE_VISIBLE dialog={dialog} confirmation={confirmation}");
    run.retain_descendants();
    let sent = Instant::now();
    run.send("QUIT_RAW");
    let elapsed = wait_gone(&run, dialog, sent);
    assert!(!live(confirmation), "the confirmation outlived cleanup");
    // The fixture reports QUIT_ACCEPTED, then the Save outcome before it ends
    // control, so this reads on past QUIT_ACCEPTED until both are seen.
    let mut original = None;
    let mut accepted = false;
    while original.is_none() || !accepted {
        let (kind, value) = run.next();
        match kind.as_str() {
            "SAVE_RESULT" | "SAVE_ERROR" => original = Some((kind, value)),
            "QUIT_ACCEPTED" => accepted = true,
            _ => panic!("unexpected record {kind} {value}"),
        }
    }
    println!(
        "KELD_GH1189_T2_OVERWRITE_QUIT gone_ms={} original={original:?}",
        elapsed.as_millis()
    );
    let (kind, value) = original.expect("Save outcome");
    assert_eq!(kind, "SAVE_ERROR", "Quit cleanup became a reply: {value}");
    assert_typed(&value);
    assert_eq!(fs::read(&existing).expect("existing file"), b"keep");
    run.finish_quit();
    fixture.close();
}

/// T-2: with the XML group selected, a typed Text name is saved as typed, as
/// pinned Electron returns whatever the dialog returns (AC-4); a name without
/// a suffix gets `.xml`.
#[test]
#[ignore = "GH-1189 T-2 operator receipt: real dialogs on the designated device"]
fn windows_t2_save_returns_a_typed_other_type_name() {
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
    assert_eq!(kind, "SAVE_RESULT", "{value}");
    assert_eq!(value["filePath"], text.to_str().expect("UTF-8 sentinel"));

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
/// opens in that folder with that name, and a typed selection outside the
/// selected group is returned as typed, as in pinned Electron (AC-4).
#[test]
#[ignore = "GH-1189 T-2 operator receipt: real dialogs on the designated device"]
fn windows_t2_open_uses_the_default_path_and_returns_a_typed_other_type_file() {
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
    assert_eq!(kind, "OPEN_RESULT", "{value}");
    assert_eq!(
        value["filePaths"],
        serde_json::json!([text.to_str().expect("UTF-8 sentinel")])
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

/// `VK_ESCAPE` and `TDM_CLICK_VERIFICATION` (`WM_USER + 113`); their
/// features are not on this test line.
const VK_ESCAPE: usize = 0x1B;
const TDM_CLICK_VERIFICATION: u32 = 0x0400 + 113;

unsafe extern "system" fn visit_button(hwnd: HWND, state: LPARAM) -> i32 {
    // SAFETY: `labelled_button` passes one exclusive slot, valid through this
    // synchronous enumeration; the callback is not retained.
    let found = unsafe { &mut *(state as *mut Vec<(isize, String)>) };
    if class_of(hwnd) == "Button" {
        found.push((hwnd as isize, window_text(hwnd)));
    }
    1
}

/// The task dialog's own `Button` window labelled `label`, found among its
/// descendants (`DirectUIHWND` > `CtrlNotifySink` > `Button`).
fn labelled_button(dialog: isize, label: &str) -> HWND {
    let mut found = Vec::<(isize, String)>::new();
    // SAFETY: the callback borrows only this stack slot for this call; the
    // parent is the live, non-null dialog just observed.
    unsafe { EnumChildWindows(dialog as HWND, Some(visit_button), &raw mut found as LPARAM) };
    let matches: Vec<isize> = found
        .iter()
        .filter(|(_, text)| text == label)
        .map(|(hwnd, _)| *hwnd)
        .collect();
    let [button] = matches.as_slice() else {
        panic!("expected one button {label:?}, found {found:?}");
    };
    *button as HWND
}

/// A real click on the task dialog's button or checkbox, by its label.
fn click(dialog: isize, label: &str) {
    let button = labelled_button(dialog, label);
    // SAFETY: activation of the test-owned Host's dialog; BM_CLICK needs it.
    unsafe { SetForegroundWindow(dialog as HWND) };
    send(button, BM_CLICK, 0);
}

/// Set the verification checkbox with `TDM_CLICK_VERIFICATION`. The task
/// dialog draws that checkbox itself (`DirectUIHWND`, no `Button` window), so
/// it has no window to click; this is its documented click message.
fn click_verification(dialog: isize, checked: bool) {
    send_wparam(dialog as HWND, TDM_CLICK_VERIFICATION, usize::from(checked));
}

/// Escape as the dialog's thread reads it: a key-down posted to its focused
/// control, which the dialog's own loop turns into `IDCANCEL`.
fn escape(dialog: isize) {
    // SAFETY: activation of the test-owned Host's dialog.
    unsafe { SetForegroundWindow(dialog as HWND) };
    let mut info = GUITHREADINFO {
        cbSize: u32::try_from(size_of::<GUITHREADINFO>()).expect("struct size"),
        ..Default::default()
    };
    // SAFETY: reads the dialog thread's id into nothing else, then its GUI
    // state into this local, sized structure.
    let focus = unsafe {
        let thread = GetWindowThreadProcessId(dialog as HWND, std::ptr::null_mut());
        assert_ne!(
            GetGUIThreadInfo(thread, &raw mut info),
            0,
            "GUI thread info"
        );
        info.hwndFocus
    };
    let target = if focus.is_null() {
        dialog as HWND
    } else {
        focus
    };
    // SAFETY: a posted key-down with no pointers, to a live window of the
    // test-owned dialog's thread.
    let posted = unsafe { PostMessageW(target, WM_KEYDOWN, VK_ESCAPE, 0) };
    assert_ne!(posted, 0, "post Escape");
}

/// The title-bar close button, as the system menu sends it.
fn close_button(dialog: isize) {
    // SAFETY: a posted system command with no pointers to the live dialog.
    let posted = unsafe { PostMessageW(dialog as HWND, WM_SYSCOMMAND, SC_CLOSE as usize, 0) };
    assert_ne!(posted, 0, "post SC_CLOSE");
}

/// The pinned draw.io dirty-close Message through `showMessageBoxSync`.
fn message_sync(run: &mut FacadeRun, id: u64, parent: isize, token: &str) -> isize {
    run.send(&format!("MESSAGE {id} {token} drawio"));
    let dialog = wait_dialog(run, parent);
    println!("KELD_GH1189_T3_VISIBLE token={token} dialog={dialog} owner={parent}");
    dialog
}

fn message_async(run: &mut FacadeRun, id: u64, parent: isize, token: &str, mode: &str) -> isize {
    run.send(&format!("MESSAGE_ASYNC {id} {token} {mode}"));
    assert_eq!(run.read("MESSAGE_SENT")["token"], token);
    let dialog = wait_dialog(run, parent);
    println!("KELD_GH1189_T3_VISIBLE token={token} dialog={dialog} owner={parent}");
    dialog
}

fn message_settled(run: &mut FacadeRun, token: &str) -> (String, Value) {
    let (kind, value) = run.next();
    assert!(
        kind == "MESSAGE_RESULT" || kind == "MESSAGE_ERROR",
        "unexpected record {kind} {value}"
    );
    assert_eq!(value["token"], token);
    (kind, value)
}

/// A user stimulus on the shown draw.io Message, then its settled record.
fn answer(
    run: &mut FacadeRun,
    dialog: isize,
    parent: isize,
    token: &str,
    stimulus: impl FnOnce(isize),
) -> Value {
    stimulus(dialog);
    let elapsed = wait_gone(run, dialog, Instant::now());
    assert!(live(parent));
    let (kind, value) = message_settled(run, token);
    println!(
        "KELD_GH1189_T3_ANSWER token={token} gone_ms={} {kind} {value}",
        elapsed.as_millis()
    );
    assert_eq!(kind, "MESSAGE_RESULT", "{value}");
    value
}

/// T-3 AC-5: each draw.io button returns its Windows index (Save 0, Discard
/// Changes 1, Cancel 2) as a primitive before the caller's next statement;
/// Escape and the close button return `cancelId` 2.
#[test]
#[ignore = "GH-1189 T-3 operator receipt: real dialogs on the designated device"]
fn windows_t3_sync_message_returns_each_windows_index_and_cancel_id() {
    let dialogs = Dialogs::new();
    let mut run = dialogs.spawn();
    let (id, parent) = create(&mut run);
    run.retain_descendants();
    for (token, label, expected) in [
        ("save", Some("&Save"), 0),
        ("discard", Some("&Discard Changes"), 1),
        ("cancel", Some("Cancel"), 2),
        ("escape", None, 2),
        ("close-button", None, 2),
    ] {
        let dialog = message_sync(&mut run, id, parent, token);
        let value = answer(&mut run, dialog, parent, token, |dialog| match label {
            Some(label) => click(dialog, label),
            None if token == "escape" => escape(dialog),
            None => close_button(dialog),
        });
        assert_eq!(value["response"], expected, "{token}");
        assert_eq!(value["primitive"], true, "{token}");
    }
    super::destroy(&mut run, id);
    quit(run);
    dialogs.close();
}

/// T-3 AC-5 (B): the reply holds the checkbox's final native state, in both
/// transition directions and when left alone.
#[test]
#[ignore = "GH-1189 T-3 operator receipt: real dialogs on the designated device"]
fn windows_t3_message_checkbox_returns_its_final_state_both_ways() {
    let dialogs = Dialogs::new();
    let mut run = dialogs.spawn();
    let (id, parent) = create(&mut run);
    run.retain_descendants();
    for (token, mode, set_to, button, response, final_state) in [
        (
            "off-to-on",
            "checkbox-off",
            Some(true),
            "&Discard Changes",
            1,
            true,
        ),
        ("on-to-off", "checkbox-on", Some(false), "&Save", 0, false),
        ("on-kept", "checkbox-on", None, "Cancel", 2, true),
        ("off-kept", "checkbox-off", None, "&Save", 0, false),
    ] {
        let dialog = message_async(&mut run, id, parent, token, mode);
        let value = answer(&mut run, dialog, parent, token, |dialog| {
            if let Some(state) = set_to {
                click_verification(dialog, state);
            }
            click(dialog, button);
        });
        assert_eq!(value["response"], response, "{token}");
        assert_eq!(value["checkboxChecked"], final_state, "{token}");
    }
    super::destroy(&mut run, id);
    quit(run);
    dialogs.close();
}

/// T-3 AC-8: the app destroys the parent while the Message is modal. The task
/// dialog is gone within the cleanup bound, the original fails typed, the
/// parent is destroyed, and a Message on a new parent of the same Host
/// returns the clicked index. The close order is not observed.
#[test]
#[ignore = "GH-1189 T-3 operator receipt: real dialogs on the designated device"]
fn windows_t3_parent_destroy_while_message_modal_closes_it() {
    let dialogs = Dialogs::new();
    let mut run = dialogs.spawn();
    let (id, parent) = create(&mut run);
    run.retain_descendants();
    let dialog = message_async(&mut run, id, parent, "destroy", "drawio");
    let sent = Instant::now();
    run.send(&format!("DESTROY {id}"));
    let elapsed = wait_gone(&run, dialog, sent);
    let mut original = None;
    let mut finished = None;
    while original.is_none() || finished.is_none() {
        let (kind, value) = run.next();
        match kind.as_str() {
            "MESSAGE_RESULT" | "MESSAGE_ERROR" => original = Some((kind, value)),
            "DESTROY_FINISHED" => finished = Some(value),
            "CLOSED" | "DESTROY_RETURN" => {}
            _ => panic!("unexpected record {kind} {value}"),
        }
    }
    let (kind, value) = original.expect("original settled");
    println!(
        "KELD_GH1189_T3_PARENT_DESTROY gone_ms={} original={kind} {value}",
        elapsed.as_millis()
    );
    assert_eq!(kind, "MESSAGE_ERROR", "cleanup became a click: {value}");
    let code = value["code"].as_str().expect("typed code");
    assert!(
        ["KELD-NATIVE-012", "KELD-NATIVE-016"].contains(&code),
        "{value}"
    );
    assert_eq!(finished.expect("destroy finished")["closed"], 1);
    assert!(!live(parent), "the parent must still be destroyed");

    let (replacement, replacement_hwnd) = create(&mut run);
    let dialog = message_sync(&mut run, replacement, replacement_hwnd, "replacement");
    let value = answer(
        &mut run,
        dialog,
        replacement_hwnd,
        "replacement",
        |dialog| {
            click(dialog, "&Discard Changes");
        },
    );
    assert_eq!(value["response"], 1);
    super::destroy(&mut run, replacement);
    quit(run);
    dialogs.close();
}

/// T-3 AC-8/AC-10: Host Quit while the Message is modal. The task dialog is
/// gone within the cleanup bound, the original fails typed (never a click),
/// and the Host exits cleanly.
#[test]
#[ignore = "GH-1189 T-3 operator receipt: real dialogs on the designated device"]
fn windows_t3_quit_while_message_modal_closes_it_and_exits() {
    let dialogs = Dialogs::new();
    let mut run = dialogs.spawn();
    let (id, parent) = create(&mut run);
    let dialog = message_async(&mut run, id, parent, "quit", "drawio");
    run.retain_descendants();
    let sent = Instant::now();
    run.send("QUIT_RAW");
    let elapsed = wait_gone(&run, dialog, sent);
    // The fixture reports the original's own outcome before it ends control,
    // so this reads on past QUIT_ACCEPTED until both are seen.
    let mut original = None;
    let mut accepted = false;
    while original.is_none() || !accepted {
        let (kind, value) = run.next();
        match kind.as_str() {
            "MESSAGE_RESULT" | "MESSAGE_ERROR" => original = Some((kind, value)),
            "QUIT_ACCEPTED" => accepted = true,
            _ => panic!("unexpected record {kind} {value}"),
        }
    }
    let (kind, value) = original.expect("original settled");
    println!(
        "KELD_GH1189_T3_QUIT gone_ms={} original={kind} {value}",
        elapsed.as_millis()
    );
    assert_eq!(
        kind, "MESSAGE_ERROR",
        "Quit cleanup became a click: {value}"
    );
    assert_typed(&value);
    run.finish_quit();
    dialogs.close();
}

/// AC-6: parent moves while the sync Message parks the Bun thread. The 16-byte
/// kipc header alone puts this many Bounds facts past 8 KiB.
const STREAM_MOVES: usize = 1000;
const STREAM_MIN_FACTS: u64 = 8 * 1024 / 16;

/// T-3 AC-6: while `showMessageBoxSync` parks the Bun main thread, the test
/// moves the parent. At the statement after the call the mirror already holds
/// the last Bounds and no fact listener or user `move` listener has run; they
/// all run afterwards, in order.
#[test]
#[ignore = "GH-1189 T-3 operator receipt: real dialogs on the designated device"]
fn windows_t3_sync_message_parks_the_event_stream_until_return() {
    use crate::support::window::native_control::{PhysicalCoordinates, move_by};
    let dialogs = Dialogs::new();
    let mut run = dialogs.spawn();
    let (id, parent) = create(&mut run);
    run.retain_descendants();
    run.send(&format!("STREAM {id} stream"));
    let dialog = wait_dialog(&mut run, parent);
    let hwnd = usize::try_from(parent).expect("HWND");
    {
        let _physical = PhysicalCoordinates::enter();
        for _ in 0..STREAM_MOVES {
            move_by(hwnd, run.pid(), 1, 0);
        }
    }
    // The independent witness: the parent's final native frame, read after
    // the last move and before the Message returns.
    let native = super::initial::capture_native(hwnd, run.pid());
    let _ = answer_stream(&mut run, dialog, parent, &native);
    super::destroy(&mut run, id);
    quit(run);
    dialogs.close();
}

fn answer_stream(
    run: &mut FacadeRun,
    dialog: isize,
    parent: isize,
    native: &crate::support::window::native_control::NativeState,
) -> Value {
    click(dialog, "&Save");
    let elapsed = wait_gone(run, dialog, Instant::now());
    assert!(live(parent));
    let value = run.read("STREAM_RESULT");
    println!(
        "KELD_GH1189_T3_STREAM gone_ms={} {value}",
        elapsed.as_millis()
    );
    assert_eq!(value["response"], 0);
    assert_eq!(value["atReturn"]["delivered"], 0, "a fact ran in the park");
    assert_eq!(value["atReturn"]["moves"], 0, "a listener ran in the park");
    // Bounds are logical; the native outer frame is physical (1 px slack, as
    // the initial-geometry receipt allows).
    let mirror_x = value["atReturn"]["mirrorX"].as_f64().expect("mirror X");
    assert!(
        (mirror_x * native.scale - f64::from(native.window.outer_rect[0])).abs() <= 1.0,
        "the mirror lacked the last native position at return: {value} native={native:?}"
    );
    assert_eq!(
        value["atReturn"]["mirrorX"], value["lastX"],
        "the delivered stream did not end at the mirror's Bounds"
    );
    let delivered = value["delivered"].as_u64().expect("delivered count");
    assert!(
        delivered >= STREAM_MIN_FACTS,
        "stream under 8 KiB: {delivered} facts"
    );
    assert_eq!(value["moves"], delivered);
    for witness in ["increasing", "returnFirst", "interleaved"] {
        assert_eq!(value[witness], true, "{witness}: {value}");
    }
    value
}

/// One timed-out CYCLE settles: its original fails KELD-IPC-006 (never a
/// Busy 013), then Core answers the repeated Cancel `AlreadyCompleted`, which
/// it writes only after freeing custody and writing the original terminal.
/// Returns how many Cancel calls that took.
fn cycle_drained(run: &mut FacadeRun, token: &str) -> u64 {
    let (kind, value) = run.next();
    assert_ne!(
        value["code"], "KELD-NATIVE-013",
        "{token}: Core refused the Message as Busy"
    );
    assert_eq!(kind, "CYCLE_ERROR", "{token}: {value}");
    assert_eq!(value["token"], token);
    assert_eq!(value["code"], "KELD-IPC-006", "{token}: {value}");
    let (kind, value) = run.next();
    assert_eq!(
        kind, "CYCLE_DRAINED",
        "{token}: custody never drained: {value}"
    );
    assert_eq!(value["token"], token);
    value["polls"].as_u64().expect("drain polls")
}

/// T-3 AC-9: 257 admitted Messages each hit the role-local deadline. The
/// link abandons the original and sends a fresh Cancel; the Host closes the
/// dialog and still writes the original's terminal, which drains the
/// abandoned slot. Without that terminal the 257th abandon passes the
/// transport's 256 cap and the link closes. Afterwards the same link and
/// parent still show a Message and select an Open path.
#[test]
#[ignore = "GH-1189 T-3 operator receipt: real dialogs on the designated device"]
fn windows_t3_257_cancel_cycles_keep_one_link_healthy() {
    const CYCLES: usize = 257;
    const ROLE_DEADLINE_MS: u64 = 2000;
    let dialogs = Dialogs::new();
    let mut run = dialogs.spawn();
    let (id, parent) = create(&mut run);
    run.retain_descendants();
    let mut slowest = Duration::ZERO;
    for cycle in 0..CYCLES {
        let token = format!("c{cycle}");
        run.send(&format!("CYCLE {id} {token} {ROLE_DEADLINE_MS}"));
        assert_eq!(run.read("CYCLE_SENT")["token"], token.as_str());
        let probe = Instant::now() + Duration::from_secs(5);
        while self::dialogs(run.pid()).is_empty() && Instant::now() < probe {
            thread::park_timeout(Duration::from_millis(5));
        }
        if self::dialogs(run.pid()).is_empty() {
            let (kind, value) = run.next();
            assert_ne!(
                value["code"], "KELD-NATIVE-013",
                "cycle {cycle}: Core refused the Message as Busy; the previous \
                 cycle's custody was not drained before this one"
            );
            panic!("cycle {cycle}: no dialog appeared; next record {kind} {value}");
        }
        let dialog = wait_dialog(&mut run, parent);
        let elapsed = wait_gone(&run, dialog, Instant::now());
        assert!(live(parent));
        slowest = slowest.max(elapsed);
        let polls = cycle_drained(&mut run, &token);
        println!(
            "KELD_GH1189_T3_CYCLE {cycle} visible_to_gone_ms={} drain_polls={polls}",
            elapsed.as_millis()
        );
    }
    println!(
        "KELD_GH1189_T3_CYCLES n={CYCLES} slowest_visible_to_gone_ms={}",
        slowest.as_millis()
    );
    let dialog = message_sync(&mut run, id, parent, "after-cycles");
    let value = answer(&mut run, dialog, parent, "after-cycles", |dialog| {
        click(dialog, "&Discard Changes");
    });
    assert_eq!(value["response"], 1);
    select(
        &mut run,
        id,
        parent,
        &dialogs.file("known.txt"),
        "after-cycles-open",
    );
    super::destroy(&mut run, id);
    quit(run);
    dialogs.close();
}

/// Real key presses through `SendInput` to the foreground task dialog.
fn keys(sequence: &[(u16, bool)]) {
    use crate::support::window::user32_input::{
        INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput,
    };
    let inputs: Vec<INPUT> = sequence
        .iter()
        .map(|&(key, down)| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: key,
                    dwFlags: if down { 0 } else { KEYEVENTF_KEYUP },
                    ..Default::default()
                },
            },
        })
        .collect();
    // SAFETY: a local, initialized INPUT array of the given count and size.
    let sent = unsafe {
        SendInput(
            u32::try_from(inputs.len()).expect("input count"),
            inputs.as_ptr(),
            i32::try_from(size_of::<INPUT>()).expect("INPUT size"),
        )
    };
    assert_eq!(
        sent as usize,
        inputs.len(),
        "SendInput: {}",
        std::io::Error::last_os_error()
    );
}

/// Fail clearly when a shell notification toast holds the foreground: it
/// blocks activation, so keyboard and focus receipts cannot run. The test
/// never dismisses it or changes notification settings.
fn assert_no_notification_foreground() {
    use windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
    // SAFETY: a read of the current foreground window handle.
    let foreground = unsafe { GetForegroundWindow() };
    if foreground.is_null() {
        return;
    }
    assert!(
        !(class_of(foreground) == "Windows.UI.Core.CoreWindow"
            && window_text(foreground) == "New notification"),
        "ShellExperienceHost \"New notification\" holds the foreground; an \
         operator must dismiss it before this receipt can run"
    );
}

/// Meet `SetForegroundWindow`'s documented rule after an unattended stretch,
/// such as the 257-cycle receipt: a zero mouse move makes this process the one
/// that "received the last input event", and it then lets the Host process
/// `host` alone take the foreground as an operator's input would.
/// <https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-setforegroundwindow>
fn claim_foreground_right(host: u32) {
    use crate::support::window::user32_input::{
        INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_MOVE, MOUSEINPUT, SendInput,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow;
    let input = INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dwFlags: MOUSEEVENTF_MOVE,
                ..Default::default()
            },
        },
    };
    // SAFETY: one local, initialized INPUT of the given size; a zero move.
    let sent = unsafe {
        SendInput(
            1,
            &raw const input,
            i32::try_from(size_of::<INPUT>()).expect("INPUT size"),
        )
    };
    assert_eq!(sent, 1, "SendInput: {}", std::io::Error::last_os_error());
    // SAFETY: a process-id-only call with no pointers.
    let allowed = unsafe { AllowSetForegroundWindow(host) };
    assert_ne!(
        allowed,
        0,
        "AllowSetForegroundWindow: {}",
        std::io::Error::last_os_error()
    );
}

/// Make the dialog foreground, so `SendInput` reaches it; refuse otherwise.
fn foreground_dialog(dialog: isize, host: u32) {
    use windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
    claim_foreground_right(host);
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        // SAFETY: activation of, then a read about, the test-owned dialog.
        let foreground = unsafe {
            SetForegroundWindow(dialog as HWND);
            GetForegroundWindow()
        };
        if foreground as isize == dialog {
            return;
        }
        assert_no_notification_foreground();
        assert!(
            Instant::now() < deadline,
            "the dialog never became foreground: {foreground:?}"
        );
        thread::park_timeout(Duration::from_millis(10));
    }
}

/// T-3 AC-5 (B) by keyboard: typed input only, in one `SendInput` batch so
/// the dialog reads it in order. The checkbox's access key (Alt+R) toggles it,
/// as a Win32 check box access key does (a following Space toggles it back),
/// and Alt+D (`&Discard Changes`) answers. Both directions.
#[test]
#[ignore = "GH-1189 T-3 operator receipt: real dialogs on the designated device"]
fn windows_t3_message_checkbox_toggles_from_the_keyboard() {
    use crate::support::window::user32_input::VK_MENU;
    const KEY_R: u16 = 0x52;
    const KEY_D: u16 = 0x44;
    let alt = |key: u16| [(VK_MENU, true), (key, true), (key, false), (VK_MENU, false)];
    let sequence: Vec<(u16, bool)> = alt(KEY_R).into_iter().chain(alt(KEY_D)).collect();
    let dialogs = Dialogs::new();
    let mut run = dialogs.spawn();
    let (id, parent) = create(&mut run);
    run.retain_descendants();
    let host = run.pid();
    for (token, mode, final_state) in [
        ("key-off-to-on", "checkbox-key-off", true),
        ("key-on-to-off", "checkbox-key-on", false),
    ] {
        let dialog = message_async(&mut run, id, parent, token, mode);
        let value = answer(&mut run, dialog, parent, token, |dialog| {
            foreground_dialog(dialog, host);
            keys(&sequence);
        });
        assert_eq!(value["response"], 1, "{token}");
        assert_eq!(value["checkboxChecked"], final_state, "{token}");
    }
    super::destroy(&mut run, id);
    quit(run);
    dialogs.close();
}

/// Whether the task dialog's button `label` is a command link: its
/// `BS_TYPEMASK` bits are `BS_COMMANDLINK` or, for the default button,
/// `BS_DEFCOMMANDLINK` (`CommCtrl.h`).
fn is_command_link(dialog: isize, label: &str) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GWL_STYLE, GetWindowLongW};
    const BS_TYPEMASK: i32 = 0xF;
    const BS_COMMANDLINK: i32 = 0xE;
    const BS_DEFCOMMANDLINK: i32 = 0xF;
    // SAFETY: reads the style of a live button of the test-owned dialog.
    let style = unsafe { GetWindowLongW(labelled_button(dialog, label), GWL_STYLE) };
    matches!(style & BS_TYPEMASK, BS_COMMANDLINK | BS_DEFCOMMANDLINK)
}

/// T-3 AC-5 by keyboard and layout: Enter selects `defaultId`, an access key
/// selects its button, `noLink: false` makes custom buttons command links
/// (Cancel stays a common button) and `noLink: true` keeps push buttons, and
/// an untitled Message takes the app name as Electron does.
#[test]
#[ignore = "GH-1189 T-3 operator receipt: real dialogs on the designated device"]
fn windows_t3_message_enter_access_key_links_and_title() {
    use crate::support::window::user32_input::VK_MENU;
    const VK_RETURN: u16 = 0x0D;
    const KEY_S: u16 = 0x53;
    let dialogs = Dialogs::new();
    let mut run = dialogs.spawn();
    let (id, parent) = create(&mut run);
    run.retain_descendants();
    let host = run.pid();

    let dialog = message_async(&mut run, id, parent, "enter", "default-1");
    let value = answer(&mut run, dialog, parent, "enter", |dialog| {
        foreground_dialog(dialog, host);
        keys(&[(VK_RETURN, true), (VK_RETURN, false)]);
    });
    assert_eq!(value["response"], 1, "Enter selects defaultId 1");

    let dialog = message_async(&mut run, id, parent, "access-key", "drawio");
    assert_eq!(window_text(dialog as HWND), "Confirm");
    assert!(!is_command_link(dialog, "&Save"));
    assert!(!is_command_link(dialog, "&Discard Changes"));
    let value = answer(&mut run, dialog, parent, "access-key", |dialog| {
        foreground_dialog(dialog, host);
        keys(&[
            (VK_MENU, true),
            (KEY_S, true),
            (KEY_S, false),
            (VK_MENU, false),
        ]);
    });
    assert_eq!(value["response"], 0, "Alt+S selects &Save");

    let dialog = message_async(&mut run, id, parent, "links", "links");
    assert!(is_command_link(dialog, "&Save"));
    assert!(is_command_link(dialog, "&Discard Changes"));
    assert!(!is_command_link(dialog, "Cancel"));
    let value = answer(&mut run, dialog, parent, "links", |dialog| {
        click(dialog, "&Discard Changes");
    });
    assert_eq!(value["response"], 1, "a command link keeps its index");

    let dialog = message_async(&mut run, id, parent, "untitled", "untitled");
    assert_eq!(window_text(dialog as HWND), PRODUCT_TITLE, "the app name");
    let value = answer(&mut run, dialog, parent, "untitled", |dialog| {
        click(dialog, "Cancel");
    });
    assert_eq!(value["response"], 2);

    super::destroy(&mut run, id);
    quit(run);
    dialogs.close();
}

/// T-3 AC-8 role loss: the Bun generation exits while the Message is modal.
/// Core retires the role and the dialog closes with the parent alive; the
/// same Host's replacement link gets the clicked index of a new Message.
#[test]
#[ignore = "GH-1189 T-3 operator receipt: real dialogs on the designated device"]
fn windows_t3_role_loss_while_message_modal_closes_it() {
    let dialogs = Dialogs::new();
    let mut run = dialogs.spawn();
    let (id, parent) = create(&mut run);
    let dialog = message_async(&mut run, id, parent, "role-loss", "drawio");
    let old_bun = open_process_for_wait(run.bun_pid, false);
    // The clock starts before the stimulus: the Host may retire the link
    // while this test still waits for Bun to exit.
    let sent = Instant::now();
    run.send("CRASH");
    run.read("CRASHING");
    assert_process_signaled(&old_bun, "crashed Bun generation");
    let elapsed = wait_gone(&run, dialog, sent);
    assert!(live(parent), "role loss must not destroy the parent");
    println!(
        "KELD_GH1189_T3_ROLE_LOSS gone_ms_after_crash={}",
        elapsed.as_millis()
    );

    let ready = dialogs.fixture.reconnect(&mut run);
    let replay = ready["windows"].as_array().expect("Ready replay");
    assert_eq!(replay.len(), 1, "{ready}");
    assert_eq!(replay[0]["id"], id);
    assert_eq!(parents(run.pid()), [parent]);
    run.retain_descendants();
    let dialog = message_async(&mut run, id, parent, "replacement-link", "drawio");
    let value = answer(&mut run, dialog, parent, "replacement-link", |dialog| {
        click(dialog, "&Discard Changes");
    });
    assert_eq!(value["response"], 1);
    super::destroy(&mut run, id);
    quit(run);
    dialogs.close();
}

/// T-3: the shipped `keld-host` embeds the Common Controls 6 dependency that
/// `TaskDialogIndirect` needs (`build.rs`). The linker writes the manifest
/// into the image's resources as plain XML, so its bytes hold the identity.
#[test]
fn windows_host_exe_embeds_the_common_controls_6_dependency() {
    let image = fs::read(env!("CARGO_BIN_EXE_keld-host")).expect("keld-host image");
    let text = String::from_utf8_lossy(&image);
    let dependency = text
        .find("name=\"Microsoft.Windows.Common-Controls\"")
        .or_else(|| text.find("name='Microsoft.Windows.Common-Controls'"))
        .map(|at| &text[at..text.len().min(at + 200)]);
    let dependency = dependency.expect("keld-host manifest names Common Controls");
    assert!(
        dependency.contains("6.0.0.0") && dependency.contains("6595b64144ccf1df"),
        "{dependency}"
    );
}

/// Whether `window`'s UI thread is in a move or size loop (`GUI_INMOVESIZE`).
fn in_move_size(window: isize) -> bool {
    const GUI_INMOVESIZE: u32 = 0x2;
    let mut info = GUITHREADINFO {
        cbSize: u32::try_from(size_of::<GUITHREADINFO>()).expect("struct size"),
        ..Default::default()
    };
    // SAFETY: reads the window's thread id, then that thread's GUI state into
    // this local, sized structure.
    let read = unsafe {
        let thread = GetWindowThreadProcessId(window as HWND, std::ptr::null_mut());
        GetGUIThreadInfo(thread, &raw mut info)
    };
    assert_ne!(read, 0, "GUI thread info");
    info.flags & GUI_INMOVESIZE != 0
}

fn wait_move_size(window: isize, inside: bool) {
    let deadline = Instant::now() + PRODUCT_DEADLINE;
    while in_move_size(window) != inside {
        assert!(Instant::now() < deadline, "move loop never became {inside}");
        thread::park_timeout(Duration::from_millis(5));
    }
}

/// T-3 AC-7: caller cancellation wins before the presentation barrier opens.
/// The parent's keyboard move loop (`SC_MOVE`) is a nested pump, so Tao's
/// outer hook, the only modal entry, cannot run: the admitted Message waits
/// queued while its role deadline sends Cancel. After the loop ends no panel
/// appears, Core drains the original, and the same link and parent show the
/// next Message and return its index.
#[test]
#[ignore = "GH-1189 T-3 operator receipt: real dialogs on the designated device"]
fn windows_t3_cancel_before_presentation_shows_no_late_message() {
    const SC_MOVE: usize = 0xF010;
    const ROLE_DEADLINE_MS: u64 = 750;
    let dialogs = Dialogs::new();
    let mut run = dialogs.spawn();
    let (id, parent) = create(&mut run);
    run.retain_descendants();
    // The move loop reads posted messages from its own thread's queue, so it
    // needs no foreground activation. SAFETY: a posted system command with no
    // pointers to the live parent.
    let posted = unsafe { PostMessageW(parent as HWND, WM_SYSCOMMAND, SC_MOVE, 0) };
    assert_ne!(posted, 0, "post SC_MOVE");
    wait_move_size(parent, true);

    run.send(&format!("CYCLE {id} early {ROLE_DEADLINE_MS} manual"));
    assert_eq!(run.read("CYCLE_SENT")["token"], "early");
    let (kind, value) = run.next();
    assert_eq!(kind, "CYCLE_ERROR", "{value}");
    assert_eq!(value["code"], "KELD-IPC-006", "{value}");
    assert!(
        in_move_size(parent),
        "the barrier hold ended before the cancellation"
    );
    assert_eq!(self::dialogs(run.pid()), [], "a panel appeared while held");

    // SAFETY: a posted key-down with no pointers; the move loop reads it.
    let posted = unsafe { PostMessageW(parent as HWND, WM_KEYDOWN, VK_ESCAPE, 0) };
    assert_ne!(posted, 0, "post Escape");
    wait_move_size(parent, false);
    run.send("DRAIN early");
    let (kind, value) = run.next();
    assert_eq!(kind, "CYCLE_DRAINED", "custody never drained: {value}");
    assert_eq!(self::dialogs(run.pid()), [], "a late panel appeared");
    println!("KELD_GH1189_T3_EARLY_CANCEL {value}");

    let dialog = message_async(&mut run, id, parent, "after-early-cancel", "drawio");
    let value = answer(&mut run, dialog, parent, "after-early-cancel", |dialog| {
        click(dialog, "&Discard Changes");
    });
    assert_eq!(value["response"], 1);
    super::destroy(&mut run, id);
    quit(run);
    dialogs.close();
}

/// T-3 AC-10: a Message requested from inside a `focus` listener, whose fact
/// a `WebView2` controller `GotFocus` callback produced, becomes visible only
/// after that callback returned. A first Message takes focus from the parent;
/// clicking it away gives focus back and fires the listener. Every native
/// modal entry records `WebView2` callback depth 0.
#[test]
#[ignore = "GH-1189 T-3 operator receipt: real dialogs on the designated device"]
fn windows_t3_message_from_a_webview2_focus_event_enters_after_the_callback() {
    let dialogs = Dialogs::new();
    let mut run = dialogs.spawn();
    let (id, parent) = create(&mut run);
    run.retain_descendants();
    assert_no_notification_foreground();
    run.send(&format!("FOCUS_MESSAGE {id} ac10"));
    assert_eq!(run.read("FOCUS_ARMED")["token"], "ac10");

    let trigger = message_async(&mut run, id, parent, "focus-trigger", "drawio");
    // The Host reactivates the parent when the trigger closes.
    claim_foreground_right(run.pid());
    click(trigger, "Cancel");
    // The focus listener's dialog may appear as soon as the trigger settles,
    // so wait for the trigger HWND alone, not for an empty dialog set.
    let since = Instant::now();
    while live(trigger) {
        assert!(
            since.elapsed() < CLEANUP_BOUND,
            "trigger {trigger} still live"
        );
        thread::park_timeout(Duration::from_millis(5));
    }
    let elapsed = since.elapsed();
    assert!(live(parent));
    let (mut trigger_done, mut sent) = (false, false);
    while !(trigger_done && sent) {
        let (kind, value) = run.next();
        match kind.as_str() {
            "MESSAGE_RESULT" if value["token"] == "focus-trigger" => {
                assert_eq!(value["response"], 2, "{value}");
                trigger_done = true;
            }
            "FOCUS_MESSAGE_SENT" => sent = true,
            _ => panic!("unexpected record {kind} {value}"),
        }
    }
    let dialog = wait_dialog(&mut run, parent);
    println!(
        "KELD_GH1189_T3_FOCUS_ORIGIN trigger_gone_ms={} dialog={dialog}",
        elapsed.as_millis()
    );
    click(dialog, "&Discard Changes");
    wait_gone(&run, dialog, Instant::now());
    assert!(live(parent));
    let (kind, value) = run.next();
    assert_eq!(kind, "FOCUS_MESSAGE_RESULT", "{value}");
    assert_eq!(value["response"], 1);

    let trace = run.trace();
    let entries: Vec<&str> = trace
        .lines()
        .filter(|line| line.starts_with("KELD_GH1189_MODAL_ENTRY "))
        .collect();
    assert_eq!(
        entries, ["KELD_GH1189_MODAL_ENTRY callback_depth=0"; 2],
        "every modal entry is outside WebView2 callbacks"
    );
    let second_entry = trace
        .match_indices("KELD_GH1189_MODAL_ENTRY")
        .nth(1)
        .map(|(at, _)| at)
        .expect("second entry");
    let first_entry = trace.find("KELD_GH1189_MODAL_ENTRY").expect("first entry");
    assert!(
        trace[first_entry..second_entry]
            .lines()
            .any(|line| line.starts_with("FOCUS_SAMPLED ") && line.ends_with("active=true")),
        "the focus fact came from the WebView2 controller callback"
    );
    super::destroy(&mut run, id);
    quit(run);
    dialogs.close();
}

/// T-3 AC-7, parent retirement: the parent is destroyed while its admitted
/// Message waits behind the presentation barrier (held by the parent's
/// keyboard move loop). A second request's Busy refusal proves the first is
/// reserved before the destroy. No panel ever appears, the original fails
/// typed, and a Message on a replacement parent of the same Host returns
/// its index.
#[test]
#[ignore = "GH-1189 T-3 operator receipt: real dialogs on the designated device"]
fn windows_t3_parent_retired_before_presentation_shows_no_late_message() {
    const SC_MOVE: usize = 0xF010;
    let dialogs = Dialogs::new();
    let mut run = dialogs.spawn();
    let (id, parent) = create(&mut run);
    run.retain_descendants();
    // SAFETY: a posted system command with no pointers to the live parent.
    let posted = unsafe { PostMessageW(parent as HWND, WM_SYSCOMMAND, SC_MOVE, 0) };
    assert_ne!(posted, 0, "post SC_MOVE");
    wait_move_size(parent, true);

    run.send(&format!("MESSAGE_ASYNC {id} queued drawio"));
    assert_eq!(run.read("MESSAGE_SENT")["token"], "queued");
    run.send(&format!("MESSAGE_ASYNC {id} busy-probe drawio"));
    assert_eq!(run.read("MESSAGE_SENT")["token"], "busy-probe");
    let (kind, value) = run.next();
    assert_eq!(kind, "MESSAGE_ERROR", "{value}");
    assert_eq!(value["token"], "busy-probe");
    assert_eq!(
        value["code"], "KELD-NATIVE-013",
        "the first is not reserved: {value}"
    );
    assert!(in_move_size(parent), "the barrier hold ended early");
    assert_eq!(self::dialogs(run.pid()), [], "a panel appeared while held");

    run.send(&format!("DESTROY {id}"));
    let mut original = None;
    let mut finished = None;
    while original.is_none() || finished.is_none() {
        let (kind, value) = run.next();
        match kind.as_str() {
            "MESSAGE_RESULT" | "MESSAGE_ERROR" => original = Some((kind, value)),
            "DESTROY_FINISHED" => finished = Some(value),
            "CLOSED" | "DESTROY_RETURN" => {}
            _ => panic!("unexpected record {kind} {value}"),
        }
        assert_eq!(self::dialogs(run.pid()), [], "a late panel appeared");
    }
    let (kind, value) = original.expect("original settled");
    println!("KELD_GH1189_T3_RETIRED_BEFORE_PRESENTATION {kind} {value}");
    assert_eq!(
        kind, "MESSAGE_ERROR",
        "a retired request became a click: {value}"
    );
    assert_typed(&value);
    assert_eq!(finished.expect("destroy finished")["closed"], 1);
    assert!(!live(parent), "the parent must be destroyed");
    assert_eq!(self::dialogs(run.pid()), [], "a late panel appeared");

    let (replacement, replacement_hwnd) = create(&mut run);
    let dialog = message_async(
        &mut run,
        replacement,
        replacement_hwnd,
        "replacement",
        "drawio",
    );
    let value = answer(
        &mut run,
        dialog,
        replacement_hwnd,
        "replacement",
        |dialog| {
            click(dialog, "&Discard Changes");
        },
    );
    assert_eq!(value["response"], 1);
    super::destroy(&mut run, replacement);
    quit(run);
    dialogs.close();
}

/// Host process CPU (kernel + user) in milliseconds.
fn host_cpu_ms(process: &std::os::windows::io::OwnedHandle) -> u64 {
    use std::os::windows::io::AsRawHandle as _;
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::Threading::GetProcessTimes;
    let zero = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let (mut created, mut exited, mut kernel, mut user) = (zero, zero, zero, zero);
    // SAFETY: a query-rights handle to the test-owned Host and four writable
    // locals; the call retains none of them.
    let read = unsafe {
        GetProcessTimes(
            process.as_raw_handle().cast(),
            &raw mut created,
            &raw mut exited,
            &raw mut kernel,
            &raw mut user,
        )
    };
    assert_ne!(
        read,
        0,
        "GetProcessTimes: {}",
        std::io::Error::last_os_error()
    );
    let ticks =
        |time: FILETIME| u64::from(time.dwHighDateTime) << 32 | u64::from(time.dwLowDateTime);
    (ticks(kernel) + ticks(user)) / 10_000
}

/// Host CPU over `window` while the visible `dialog` stays open.
fn cpu_while_open(run: &FacadeRun, dialog: isize, window: Duration) -> u64 {
    let process = open_process_for_wait(run.pid(), false);
    let before = host_cpu_ms(&process);
    let started = Instant::now();
    while started.elapsed() < window {
        assert!(live(dialog), "the dialog closed while being measured");
        thread::park_timeout(Duration::from_millis(50));
    }
    host_cpu_ms(&process) - before
}

/// GH-1189: an open native dialog sends `WM_ENTERIDLE` to its Tao owner each
/// time its queue empties; without the owner guard, Tao's answer wakes the
/// loop again and the UI thread spins a full core. Held open for 2 s, a
/// Message and an Open dialog each stay under 15% of one core. Designated PC,
/// whole Host process: fixed 0-125 ms (n=5), unfixed 1781-2078 ms (n=4), so
/// 300 ms sits above every fixed run and far below every unfixed one.
#[test]
#[ignore = "GH-1189 operator receipt: real dialogs on the designated device"]
fn windows_open_dialogs_leave_the_ui_thread_idle() {
    const WINDOW: Duration = Duration::from_secs(2);
    const BOUND_MS: u64 = 300;
    let dialogs = Dialogs::new();
    let mut run = dialogs.spawn();
    let (id, parent) = create(&mut run);
    run.retain_descendants();

    let message = message_async(&mut run, id, parent, "idle-message", "drawio");
    // The first paint and layout are not idle time.
    thread::park_timeout(Duration::from_millis(500));
    let message_ms = cpu_while_open(&run, message, WINDOW);
    click(message, "Cancel");
    wait_gone(&run, message, Instant::now());
    assert!(live(parent));
    let (kind, value) = message_settled(&mut run, "idle-message");
    assert_eq!(kind, "MESSAGE_RESULT", "{value}");

    let open = open(&mut run, id, parent, "idle-open");
    thread::park_timeout(Duration::from_millis(500));
    let open_ms = cpu_while_open(&run, open, WINDOW);
    press(open, IDCANCEL);
    wait_gone(&run, open, Instant::now());
    assert!(live(parent));
    let (kind, value) = settled(&mut run, "idle-open");
    assert_eq!(kind, "OPEN_RESULT", "{value}");

    println!(
        "KELD_GH1189_IDLE_CPU window_ms={} message_ms={message_ms} open_ms={open_ms}",
        WINDOW.as_millis()
    );
    assert!(
        message_ms < BOUND_MS && open_ms < BOUND_MS,
        "an open dialog kept the Host busy: message {message_ms} ms, open {open_ms} ms in {WINDOW:?}"
    );
    super::destroy(&mut run, id);
    quit(run);
    dialogs.close();
}
