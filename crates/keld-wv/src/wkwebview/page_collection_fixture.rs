//! Debug-only GH-1722 observation: which of two real pages keeps its old garbage.
use std::sync::mpsc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tao::event_loop::ControlFlow;
use tao::platform::macos::{ActivationPolicy, EventLoopExtMacOS as _};
use tao::platform::run_return::EventLoopExtRunReturn;

use super::WkWebViewEngine;
use crate::{NavTarget, WebEngine, WebviewSpec, WvError};

/// Releases 1,000 objects that outlived one collection, so only a full collection
/// frees them. The test turns the timer of `WebKit` for that off.
const PAGE: &str = "<!doctype html><title>Collection</title><script>
let keep = Array.from({ length: 1000 }, () => ({}));
const released = keep.map((item) => new WeakRef(item));
const freed = new FinalizationRegistry(() => { keep = undefined; });
freed.register({});
const allocate = () => {
  if (!keep) return;
  Array.from({ length: 100000 }, () => ({}));
  setTimeout(allocate, 1);
};
allocate();
const left = () => (keep ? null : released.filter((item) => item.deref()).length);
</script>";
/// Runs the script of the Host with a focus, tasks and object reports that this test
/// controls. The first attempt ends because the focus is back. A late report for it does
/// not end the second one, a new `blur` does. The report of the third one ends it.
const ATTEMPTS: &str = concat!(
    "(() => {
let focus = false, blur;
const reports = [], tasks = [];
const top = { document: { hasFocus: () => focus } };
const addEventListener = (_, listener) => { blur = listener; };
class FinalizationRegistry { constructor(report) { reports.push(report); } register() {} }
const setTimeout = (task) => tasks.push(task);
",
    include_str!("page_collection.js"),
    "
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
return [first, afterReturn, second, afterLateReport, replaced, goesOn()].join();
})()"
);
const ATTEMPTS_RESULT: &str = "\"true,false,true,true,true,false\"";
const OBJECTS: u64 = 1000;
const TURN: Duration = Duration::from_millis(100);

fn failure(detail: impl Into<String>) -> WvError {
    WvError::EventLoop(format!("GH-1722 collection fixture: {}", detail.into()))
}

/// Opens two windows whose pages hold old garbage, takes the focus from the first
/// page, and reports what each has left when the first one is clean.
/// Run in a fresh child on the `AppKit` main thread.
///
/// # Errors
/// Refuses a native build failure, a page that kept its garbage, and a page that lost
/// it without losing the focus.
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
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut next = Instant::now();
    let mut left = [None; 2];
    let mut blurred = false;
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
        let clean = blurred && left[0].is_some_and(|left| left < OBJECTS / 10);
        if clean || Instant::now() >= deadline {
            *control = ControlFlow::Exit;
            return;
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
