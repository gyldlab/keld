//! Pure sequences through the production observation gate; no native calls.
use super::{
    ActivationObserver, CommandGate, ModalBinding, ModalEntry, ModalParent, NativeModalOwner,
    WindowsLoopEvent,
};
use crate::engine::AppWindowCommand;
use crate::{WebviewId, WvError};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Instant;
use tao::event::{Event, StartCause};
use windows::Win32::Foundation::HWND;

fn hwnd(value: usize) -> HWND {
    // A comparison token only. These handles never reach a Windows API.
    HWND(std::ptr::without_provenance_mut(value))
}

fn observe_current(
    observer: &ActivationObserver,
    active: HWND,
    live: &[(u32, HWND)],
    facts: &mut Vec<(u32, bool)>,
) {
    observer
        .observe_sample(active, |active| {
            facts.extend(live.iter().map(|(id, hwnd)| (*id, *hwnd == active)));
            Ok::<(), ()>(())
        })
        .expect("synthetic current-map observer");
}

#[test]
fn newer_direct_fact_invalidates_an_equal_outer_activation_sample() {
    let observer = ActivationObserver::default();
    let a = hwnd(1);
    let b = hwnd(2);
    let live = [(10, a), (20, b)];
    let mut facts = Vec::new();
    observe_current(&observer, a, &live, &mut facts);
    assert_eq!(facts, [(10, true), (20, false)]);
    facts.clear();

    // The direct callback observes a newer native transition before the next
    // outer message. Its invalidation must survive a return to the old HWND.
    observer.invalidate();
    facts.push((10, false));
    facts.push((20, true));
    observe_current(&observer, a, &live, &mut facts);
    assert_eq!(
        facts,
        [(10, false), (20, true), (10, true), (20, false)],
        "A -> direct B fact -> A must reconcile the current live map",
    );
}

#[test]
fn new_membership_at_a_reused_hwnd_is_observed_from_the_current_map() {
    let observer = ActivationObserver::default();
    let a = hwnd(1);
    let mut facts = Vec::new();
    observe_current(&observer, a, &[(10, a)], &mut facts);
    facts.clear();

    // A different live view owns the same raw handle. Its Created snapshot
    // sampled a transient inactive state; the hook must not keep the old gate.
    observer.invalidate();
    facts.push((30, false));
    observe_current(&observer, a, &[(30, a)], &mut facts);
    assert_eq!(
        facts,
        [(30, false), (30, true)],
        "a current view must be resampled without remembering the old ID",
    );
}

#[test]
fn unchanged_raw_sample_skips_work_until_an_edge_or_invalidation() {
    let observer = ActivationObserver::default();
    let a = hwnd(1);
    let mut facts = Vec::new();
    observe_current(&observer, a, &[(10, a)], &mut facts);
    observer
        .observe_sample(a, |_| -> Result<(), ()> {
            panic!("unchanged native sample must not rescan");
        })
        .expect("unchanged sample");
    observe_current(&observer, HWND::default(), &[(10, a)], &mut facts);
    observe_current(&observer, a, &[(10, a)], &mut facts);
    assert_eq!(facts, [(10, true), (10, false), (10, true)]);
}

#[test]
fn current_map_error_propagates_to_the_observer() {
    let observer = ActivationObserver::default();
    assert_eq!(
        observer.observe_sample(hwnd(1), |_| Err("current owner unavailable")),
        Err("current owner unavailable"),
    );
}

#[test]
fn app_commands_wait_for_the_native_modal_and_replay_in_core_order() {
    let parent = WebviewId(7);
    let destroy = AppWindowCommand::DestroyWindow { view: parent };
    let create = AppWindowCommand::CreateWindow {
        build: 3,
        width: 640,
        height: 480,
        x: None,
        y: None,
    };
    let wake = AppWindowCommand::MacDialogWake;
    let mut gate = CommandGate::default();
    assert_eq!(gate.route(destroy), (Some(destroy), false));

    // Show holds the UI stack: nothing but the wake may reach the handler.
    gate.presenting = true;
    assert_eq!(gate.route(destroy), (None, false));
    assert_eq!(gate.route(AppWindowCommand::Quit), (None, false));
    assert_eq!(gate.route(wake), (None, false));
    assert!(gate.holds_destroy(parent) && gate.holds_terminal());
    assert!(!gate.holds_destroy(WebviewId(8)));

    // After Show returns, held commands run first and in arrival order; a
    // later command waits behind them, and each partial drain owes a wake.
    gate.presenting = false;
    assert_eq!(gate.route(wake), (Some(destroy), true));
    assert_eq!(gate.route(create), (Some(AppWindowCommand::Quit), true));
    assert_eq!(gate.route(wake), (Some(create), false));
    assert_eq!(gate.route(wake), (Some(wake), false));
    assert!(!gate.holds_terminal());
}

const PARENT: WebviewId = WebviewId(7);

/// Records what keld-wv hands Core's modal owner; no native dialog exists.
#[derive(Default)]
struct RecordingOwner {
    presented: RefCell<Vec<Option<HWND>>>,
    present_stopping: RefCell<Vec<bool>>,
    serviced: RefCell<Vec<(bool, bool)>>,
    fail_present: Cell<bool>,
    fail_service: Cell<bool>,
    pending: Cell<bool>,
    order: RefCell<Vec<&'static str>>,
}

fn fixture_error() -> WvError {
    WvError::EventLoop(String::from("fixture"))
}

impl NativeModalOwner for RecordingOwner {
    fn present(
        &self,
        parent: &mut ModalParent<'_>,
        stopping: bool,
        arm: &dyn Fn(),
    ) -> Result<(), WvError> {
        self.order.borrow_mut().push("present");
        self.present_stopping.borrow_mut().push(stopping);
        self.presented.borrow_mut().push(parent(PARENT));
        arm();
        if self.fail_present.get() {
            return Err(fixture_error());
        }
        Ok(())
    }

    fn pending(&self) -> bool {
        self.pending.get()
    }

    fn service(
        &self,
        live: &mut dyn FnMut(WebviewId) -> bool,
        stopping: bool,
    ) -> Result<Option<Instant>, WvError> {
        self.serviced.borrow_mut().push((live(PARENT), stopping));
        if self.fail_service.get() {
            return Err(fixture_error());
        }
        Ok(None)
    }
}

struct Bound {
    entry: ModalEntry,
    owner: Rc<RecordingOwner>,
    parent: Rc<Cell<Option<HWND>>>,
    wakes: Rc<Cell<u32>>,
    stopping: Rc<Cell<bool>>,
}

fn bound() -> Bound {
    let entry = ModalEntry::default();
    let owner = Rc::new(RecordingOwner::default());
    let parent = Rc::new(Cell::new(Some(hwnd(1))));
    let wakes = Rc::new(Cell::new(0));
    let stopping = Rc::new(Cell::new(false));
    let (resolve, woken, stop) = (Rc::clone(&parent), Rc::clone(&wakes), Rc::clone(&stopping));
    let dyn_owner: Rc<dyn NativeModalOwner> = Rc::<RecordingOwner>::clone(&owner);
    entry
        .bind(ModalBinding {
            owner: dyn_owner,
            parent: Box::new(move |view| {
                assert_eq!(view, PARENT);
                resolve.get()
            }),
            wake: Box::new(move || woken.set(woken.get() + 1)),
            stopping: Box::new(move || stop.get()),
        })
        .expect("one binding");
    Bound {
        entry,
        owner,
        parent,
        wakes,
        stopping,
    }
}

fn app(command: AppWindowCommand) -> Event<'static, WindowsLoopEvent> {
    Event::UserEvent(WindowsLoopEvent::App(command))
}

#[test]
fn modal_entry_waits_for_held_commands_and_resolves_the_parent_each_time() {
    let Bound {
        entry,
        owner,
        parent,
        wakes,
        ..
    } = bound();
    let destroy = AppWindowCommand::DestroyWindow { view: PARENT };
    entry.gate.borrow_mut().held.push_back(destroy);

    // A held Destroy of the parent replays before any new dialog opens.
    entry.enter();
    assert_eq!(*owner.presented.borrow(), []);
    assert!(matches!(
        entry.admit(app(AppWindowCommand::MacDialogWake), &|_| true, false),
        Some(Event::UserEvent(WindowsLoopEvent::App(command))) if command == destroy
    ));

    // Each presentation reads the parent when it starts; nothing is cached.
    entry.enter();
    parent.set(Some(hwnd(2)));
    entry.enter();
    assert_eq!(*owner.presented.borrow(), [Some(hwnd(1)), Some(hwnd(2))]);
    assert_eq!(wakes.get(), 2, "one arm wake per presentation");
    assert!(!entry.gate.borrow().presenting);

    // A failed presentation ends the loop as Fatal once Show is off the stack.
    owner.fail_present.set(true);
    entry.enter();
    assert_eq!(
        entry.gate.borrow().held.iter().copied().collect::<Vec<_>>(),
        [AppWindowCommand::Fatal]
    );
    assert_eq!(wakes.get(), 4, "arm plus the replay wake");
}

#[test]
fn modal_entry_services_holds_and_defers_stops_while_presenting() {
    let Bound {
        entry,
        owner,
        wakes,
        ..
    } = bound();
    assert!(!entry.defer_stop(true), "no modal: the stop runs now");

    entry.gate.borrow_mut().presenting = true;
    let tick = Event::NewEvents(StartCause::Poll);
    assert!(
        entry.admit(tick, &|_| true, false).is_some(),
        "non-App events pass"
    );
    assert!(
        entry
            .admit(
                app(AppWindowCommand::DestroyWindow { view: PARENT }),
                &|_| true,
                false
            )
            .is_none()
    );
    assert!(
        entry
            .admit(app(AppWindowCommand::MacDialogWake), &|_| true, false)
            .is_none()
    );
    // A loop fault under Show holds its terminal command instead of stopping.
    assert!(entry.defer_stop(true));
    assert!(
        entry
            .admit(app(AppWindowCommand::MacDialogWake), &|_| false, false)
            .is_none()
    );
    assert_eq!(
        *owner.serviced.borrow(),
        [(true, false), (false, false), (false, false), (false, true)],
        "a held Destroy reads as a lost parent and a held Fatal as stopping"
    );
    assert_eq!(wakes.get(), 1, "the deferred stop wakes service");

    owner.fail_service.set(true);
    assert!(
        entry
            .admit(app(AppWindowCommand::MacDialogWake), &|_| true, false)
            .is_none()
    );
    entry.gate.borrow_mut().presenting = false;
    let replay = |entry: &ModalEntry| match entry.admit(
        app(AppWindowCommand::MacDialogWake),
        &|_| true,
        false,
    ) {
        Some(Event::UserEvent(WindowsLoopEvent::App(command))) => command,
        _ => AppWindowCommand::MacDialogWake,
    };
    assert_eq!(
        [replay(&entry), replay(&entry), replay(&entry)],
        [
            AppWindowCommand::DestroyWindow { view: PARENT },
            AppWindowCommand::Fatal,
            AppWindowCommand::Fatal,
        ],
        "held commands replay in order after Show returns"
    );
}

#[test]
fn a_fault_polled_again_under_show_holds_one_command_and_wakes_once() {
    let Bound { entry, wakes, .. } = bound();
    entry.gate.borrow_mut().presenting = true;
    for _ in 0..5 {
        assert!(entry.defer_stop(false));
    }
    assert_eq!(
        entry.gate.borrow().held,
        [AppWindowCommand::Quit],
        "repeated polls add nothing"
    );
    assert_eq!(wakes.get(), 1, "a repeated poll posts no wake");
    // A held Quit still admits a later Fatal, once.
    for _ in 0..5 {
        assert!(entry.defer_stop(true));
    }
    assert_eq!(
        entry.gate.borrow().held,
        [AppWindowCommand::Quit, AppWindowCommand::Fatal]
    );
    assert_eq!(wakes.get(), 2);
}

#[test]
fn the_hook_dispatches_the_message_in_hand_before_entering_a_pending_modal() {
    let Bound { entry, owner, .. } = bound();
    let dispatch = || owner.order.borrow_mut().push("dispatch");

    // Nothing queued: Tao dispatches the message itself.
    assert!(!entry.enter_from_hook(dispatch));
    assert_eq!(*owner.order.borrow(), [] as [&str; 0]);

    // Held commands replay first, through Tao's own dispatch.
    owner.pending.set(true);
    entry
        .gate
        .borrow_mut()
        .held
        .push_back(AppWindowCommand::DestroyWindow { view: PARENT });
    assert!(!entry.enter_from_hook(dispatch));
    entry.gate.borrow_mut().held.clear();
    assert_eq!(*owner.order.borrow(), [] as [&str; 0]);

    // Work pending: the in-hand message (Tao's wake, say) runs first, then
    // the modal, and Tao is told the message was handled.
    assert!(entry.enter_from_hook(dispatch));
    assert_eq!(*owner.order.borrow(), ["dispatch", "present"]);
}

#[test]
fn a_stop_recorded_by_the_dispatched_message_reaches_the_modal_entry() {
    let Bound {
        entry,
        owner,
        stopping,
        ..
    } = bound();
    owner.pending.set(true);
    // A browser failure handled in this dispatch records a release fault but
    // leaves the parent alive until the dispatch returns.
    assert!(entry.enter_from_hook(|| stopping.set(true)));
    assert_eq!(
        *owner.present_stopping.borrow(),
        [true],
        "the owner dismisses the queued Open instead of showing it"
    );
}

/// GH-1189 AC-10: the hook enters the modal at `WebView2` callback depth 0.
/// The mutant that enters it inside a callback body records depth 1, so the
/// depth-0 check is red for it.
#[cfg(all(feature = "profile-test-hooks", debug_assertions))]
#[test]
fn the_modal_is_entered_outside_every_webview2_callback() {
    use super::super::callback_depth::{Callback, last_modal_entry};
    let Bound { entry, owner, .. } = bound();
    owner.pending.set(true);
    assert!(entry.enter_from_hook(|| ()));
    assert_eq!(last_modal_entry(), Some(0), "product: outer hook only");

    // Mutant: the modal entered from inside a WebView2 event handler.
    {
        let _callback = Callback::enter();
        assert!(entry.enter_from_hook(|| ()));
    }
    assert_eq!(last_modal_entry(), Some(1), "the witness sees the callback");
}
