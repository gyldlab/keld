//! Debug-only GH-1722 observation: a real page loses its old garbage after a `blur`.
use std::sync::mpsc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tao::event_loop::ControlFlow;
use tao::platform::macos::{ActivationPolicy, EventLoopExtMacOS as _};
use tao::platform::run_return::EventLoopExtRunReturn;

use super::WkWebViewEngine;
use crate::{NavTarget, WebEngine, WebviewSpec, WvError};

/// Releases 1,000 objects that outlived one collection, so only a full collection
/// frees them. The test turns the timer of `WebKit` for that off. The page counts reports:
/// `WeakRef.deref` in a poll would keep the objects alive in a collection of that moment.
const PAGE: &str = "<!doctype html><title>Collection</title><script>
let keep, round;
const released = new FinalizationRegistry((of) => { of.left -= 1; });
const freed = new FinalizationRegistry(() => { keep = undefined; });
const allocate = () => {
  if (!keep) return;
  Array.from({ length: 100000 }, () => ({}));
  setTimeout(allocate, 1);
};
const renew = () => {
  keep = Array.from({ length: 1000 }, () => ({}));
  round = { left: keep.length };
  keep.forEach((item) => released.register(item, round));
  freed.register({});
  allocate();
};
renew();
const left = () => (keep ? null : round.left);
</script>";
/// Runs the script of the Host with a focus, tasks and object reports that this test
/// controls. Without a `blur` it starts nothing. The first attempt ends because the focus is back. A late report for it does
/// not end the second one, a new `blur` does. The report of the third one ends it.
/// The last one gets no report. Its first step is short, so the 4 GB limit falls inside a
/// later step, and it stops at exactly 1,024 buffers.
const ATTEMPTS: &str = concat!(
    "(() => {
let focus = false, blur, now = 0, buffers = 0;
const performance = { now: () => now };
class ArrayBuffer { constructor() { buffers += 1; } get resizable() { return true; } }
const reports = [], tasks = [];
const top = { document: { hasFocus: () => focus } };
const addEventListener = (_, listener) => { blur = listener; };
class FinalizationRegistry { constructor(report) { reports.push(report); } register() {} }
const setTimeout = (task) => tasks.push(task);
",
    include_str!("page_collection.js"),
    "
const idle = tasks.length;
const started = () => { blur(); return tasks.length === 1; };
const goesOn = () => { tasks.shift()(); return tasks.length === 1; };
const first = started();
focus = true;
const afterReturn = goesOn();
focus = false;
const second = started();
reports[0]('old');
const afterLateReport = goesOn();
blur();
const replaced = goesOn();
reports[2]('old');
const reported = goesOn();
blur();
for (now += 4; tasks.length === 1 && now < 100000; now += 64) goesOn();
return [idle, first, afterReturn, second, afterLateReport, replaced, reported, buffers, tasks.length].join();
})()"
);
const ATTEMPTS_RESULT: &str = "\"0,true,false,true,true,true,false,1024,0\"";
const OBJECTS: u64 = 1000;
const TURN: Duration = Duration::from_millis(100);

fn failure(detail: impl Into<String>) -> WvError {
    WvError::EventLoop(format!("GH-1722 collection fixture: {}", detail.into()))
}

/// Opens two windows whose pages hold old garbage, takes the focus from the first
/// page, and reports what each has left when the first one is clean. `WebKit` also collects
/// by itself, for example when memory is low. If the second page loses its garbage, or the
/// first one before its `blur`, the round shows nothing, and both pages start a new one.
/// Run in a fresh child on the `AppKit` main thread.
///
/// # Errors
/// Refuses a native build failure, a script that works without a `blur` or past its
/// limits, and a first page that kept its garbage.
pub fn run_page_collection_fixture_child() -> Result<Value, WvError> {
    let mut engine = WkWebViewEngine::new_dev_ephemeral()?;
    for _ in 0..2 {
        engine.create(&WebviewSpec {
            initial: NavTarget::Html(String::from(PAGE)),
            ..WebviewSpec::default()
        })?;
    }
    let mut event_loop = engine
        .event_loop
        .take()
        .ok_or_else(|| failure("missing event loop"))?;
    // Never the active application, so the system itself takes no focus away here.
    event_loop.set_activation_policy(ActivationPolicy::Prohibited);
    // Enough for many rounds: one takes about a second.
    let deadline = Instant::now() + Duration::from_secs(60);
    let mut next = Instant::now();
    let mut left = [None; 2];
    let mut blurred = false;
    let mut clean_turns = 0;
    let (send_attempts, attempts) = mpsc::channel();
    let (send, counts) = mpsc::channel::<(usize, Option<u64>)>();
    event_loop.run_return(|_, _, control| {
        *control = ControlFlow::WaitUntil(next);
        if Instant::now() < next {
            return;
        }
        next = Instant::now() + TURN;
        *control = ControlFlow::WaitUntil(next);
        for (page, count) in counts.try_iter() {
            left[page] = count;
        }
        let mut webviews = engine.views.values().map(|view| &view.webview);
        if !blurred && left == [Some(OBJECTS); 2] {
            blurred = true;
            if let Some(first) = webviews.next() {
                // The event of a real focus change needs an active application.
                let _ = first.evaluate_script("dispatchEvent(new Event('blur'))");
                let send = send_attempts.clone();
                let _ = first.evaluate_script_with_callback(ATTEMPTS, move |result| {
                    let _ = send.send(result);
                });
            }
        }
        // The engine reads the stack conservatively, so a few objects can stay.
        let lost = |page: usize| left[page].is_some_and(|left| left < OBJECTS);
        let void = lost(1) || (!blurred && lost(0));
        let clean = blurred && !void && left[0].is_some_and(|left| left < OBJECTS / 10);
        // The count of the second page can arrive one turn late.
        clean_turns = if clean { clean_turns + 1 } else { 0 };
        if clean_turns == 2 || Instant::now() >= deadline {
            *control = ControlFlow::Exit;
            return;
        }
        if void {
            blurred = false;
            left = [None; 2];
            for view in engine.views.values() {
                let _ = view.webview.evaluate_script("renew()");
            }
        }
        for (page, webview) in engine.views.values().map(|view| &view.webview).enumerate() {
            let send = send.clone();
            let _ = webview.evaluate_script_with_callback("left()", move |count| {
                let _ = send.send((page, count.parse().ok()));
            });
        }
    });
    engine.views.clear();
    engine.profile.clean_shutdown()?;
    let attempts = attempts.try_iter().next();
    if attempts.as_deref() != Some(ATTEMPTS_RESULT) {
        return Err(failure(format!(
            "attempts {ATTEMPTS_RESULT} expected, got {attempts:?}"
        )));
    }
    match left {
        [Some(first), Some(OBJECTS)] if blurred && first < OBJECTS / 10 => Ok(json!({
            "schema": "gh1722-page-collection.v1",
            "left": left,
        })),
        _ => Err(failure(format!(
            "after the blur of the first page, {left:?} objects are left"
        ))),
    }
}
