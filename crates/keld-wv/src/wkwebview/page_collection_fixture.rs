//! Debug-only GH-1722 observation: how many pools the Host asked to collect, and
//! what two inert pages have left.
use std::sync::mpsc;
use std::time::{Duration, Instant};

use objc2_foundation::{MainThreadMarker, NSNotificationCenter, NSString};
use serde_json::{Value, json};
use tao::event::Event;
use tao::event_loop::ControlFlow;
use tao::platform::macos::{ActivationPolicy, EventLoopExtMacOS as _};
use tao::platform::run_return::EventLoopExtRunReturn;

use super::page_collection::{ApplicationLeftObserver, collect_garbage};
use super::{WkUserEvent, WkWebViewEngine};
use crate::{NavTarget, WebEngine, WebviewSpec, WvError};

const RELEASED: usize = 1000;
/// A requested collection takes milliseconds. `WebKit`'s own timer takes about a
/// second after an allocation, so a round of six turns ends before it.
const TURN: Duration = Duration::from_millis(125);

enum Stage {
    Release,
    Released,
    Switched,
    Left,
}

fn failure(detail: impl Into<String>) -> WvError {
    WvError::EventLoop(format!("GH-1722 collection fixture: {}", detail.into()))
}

/// Post what `AppKit` posts, because a test runner cannot switch applications.
#[allow(unsafe_code, reason = "fixture-only post of two public notifications")]
fn post(name: &str) {
    // SAFETY: no object and no user data, on the main thread that AppKit uses.
    unsafe {
        NSNotificationCenter::defaultCenter()
            .postNotificationName_object(&NSString::from_str(name), None);
    }
}

/// Opens two windows whose pages release 1,000 objects each, then reports the
/// requests of the Host and what is left, after a focus change inside the
/// application and after one that left it.
/// Run in a fresh child on the `AppKit` main thread.
///
/// # Errors
/// Refuses a native build failure, a page that did not settle and a wrong count.
pub fn run_page_collection_fixture_child() -> Result<Value, WvError> {
    let mut engine = WkWebViewEngine::new_dev_ephemeral()?;
    for _ in 0..2 {
        engine.create(&WebviewSpec {
            initial: NavTarget::Html(String::from("<!doctype html><title>Collection</title>")),
            ..WebviewSpec::default()
        })?;
    }
    let mut event_loop = engine
        .event_loop
        .take()
        .ok_or_else(|| failure("missing event loop"))?;
    // Never the active application, so the system itself sends no notification here.
    event_loop.set_activation_policy(ActivationPolicy::Prohibited);
    let main_thread =
        MainThreadMarker::new().ok_or_else(|| failure("run this on the main thread"))?;
    let _observer = ApplicationLeftObserver::new(main_thread, event_loop.create_proxy());
    let release = format!(
        "globalThis.released = Array.from({{ length: {RELEASED} }}, () => new WeakRef({{}})); 0"
    );
    let count = "globalThis.released?.filter((item) => item.deref()).length";
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut outcome = Err(failure("the pages gave no steady count"));
    let mut stage = Stage::Release;
    let mut next = Instant::now();
    let mut ask = false;
    let mut round = 0_u32;
    // Requests since the window switch. `WebKit` also collects by itself,
    // so only this number shows what the Host did.
    let mut requests = 0;
    let (send, counts) = mpsc::channel::<(u32, usize)>();
    event_loop.run_return(|event, _, control| {
        *control = ControlFlow::WaitUntil(next);
        if matches!(event, Event::UserEvent(WkUserEvent::ApplicationLeft)) {
            requests += collect_garbage(engine.views.values().map(|view| &view.webview));
        }
        if Instant::now() < next {
            return;
        }
        next = Instant::now() + TURN;
        *control = ControlFlow::WaitUntil(next);
        let webviews = || engine.views.values().map(|view| &view.webview);
        // Count one turn after the last step, when the loop has delivered its event.
        ask = !ask;
        if ask {
            round += 1;
            for webview in webviews() {
                let send = send.clone();
                // Wry drops this reply for a script that it queues before the load.
                let _ = webview.evaluate_script_with_callback(count, move |count| {
                    // No number means no page to count, which must not look collected.
                    let _ = send.send((round, count.parse().unwrap_or(usize::MAX)));
                });
            }
            return;
        }
        let left: Vec<usize> = counts
            .try_iter()
            .filter_map(|(asked, count)| (asked == round).then_some(count))
            .collect();
        let kept = left == [RELEASED, RELEASED];
        stage = match stage {
            _ if Instant::now() >= deadline => {
                *control = ControlFlow::Exit;
                return;
            }
            Stage::Switched if requests != 0 => {
                outcome = Err(failure(format!("a window switch asked {requests} pools")));
                *control = ControlFlow::Exit;
                return;
            }
            Stage::Left if requests != 2 => {
                outcome = Err(failure(format!("leaving asked {requests} pools, not 2")));
                *control = ControlFlow::Exit;
                return;
            }
            // A loaded machine answers late. Only two replies to this round are a result.
            Stage::Switched | Stage::Left if left.len() != 2 => Stage::Release,
            Stage::Released if kept => {
                requests = 0;
                post("NSWindowDidResignKeyNotification");
                Stage::Switched
            }
            Stage::Switched if kept => {
                post("NSApplicationDidResignActiveNotification");
                Stage::Left
            }
            Stage::Left => {
                // The collector reads the stack conservatively, so a few can stay.
                outcome = if left.iter().all(|left| *left < RELEASED / 10) {
                    Ok(json!({
                        "schema": "gh1722-page-collection.v1",
                        "requests": {"windowSwitch": 0, "applicationLeft": requests},
                        "left": left,
                    }))
                } else {
                    Err(failure(format!("a page kept its garbage: {left:?} left")))
                };
                *control = ControlFlow::Exit;
                return;
            }
            // A collection by `WebKit` itself, which opening a page brings: once more.
            Stage::Switched => Stage::Release,
            Stage::Release | Stage::Released => {
                for webview in webviews() {
                    let _ = webview.evaluate_script(&release);
                }
                Stage::Released
            }
        };
    });
    engine.views.clear();
    engine.profile.clean_shutdown()?;
    outcome
}
