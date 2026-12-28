# Spec: collect a page's garbage when the user switches away (macOS)

- Status: draft
- Tracker: GH-1722
- Owner: @0monish
- Updated: 2026-12-29
- Pin: a92b30befe24f4ba77db2c98ca2e2e09ed09eefe

## 1. Goal & non-goals

A page that opens a large document and closes it keeps the memory (E-1). The Host asks
WebKit for one collection when the user switches to another application. Every Keld
application on macOS gets this without a change.

Non-goals:

- A collection while the application stays in front.
- The larger WebKit cleanup that also drops compiled code (D-4).
- A lower peak while a document opens.
- Garbage that a page releases while another application is already active (D-2).
- Garbage of a Web Worker. FACT: a worker has its own heap, and the call reaches only the
  heap of the page. <https://github.com/WebKit/WebKit/blob/WebKit-7624.5.1.11.3/Source/WebCore/workers/WorkerGlobalScope.cpp>,
  read on 2026-12-29: "JSC::VM::create(JSC::HeapType::Medium)".
- A claim about draw.io or about Electron. This change does little for a page without
  garbage (E-2).
- Windows and Linux.

## 2. Spec refs

- docs/architecture/05-webview-and-native.md §1: the webview layer owns this call.
- docs/engineering/macos-page-memory.md: measurements, caveats and rejected options.

No deviation.

## 3. Acceptance criteria

### AC-1: A page loses its garbage when the application becomes inactive
- **Given:** a packaged application, a window with a page that dropped a large object graph, and an active application.
- **When:** another application becomes active.
- **Then:** the page process footprint falls below 60 MB within 5 seconds.
- **Negative control:**
  - **Single fault:** remove the collection call.
  - **At-risk precondition:** WebKit starts no collection of its own for this page.
  - **Expected RED:** the footprint does not fall below 60 MB within 5 seconds.

### AC-2: A window switch inside the application collects nothing
- **Given:** two windows of one active application.
- **When:** the user makes the other window the key window.
- **Then:** both pages keep their released objects.
- **Negative control:**
  - **Single fault:** observe the key window instead of the application.
  - **At-risk precondition:** the system reports that the first window is not the key window.
  - **Expected RED:** the released objects disappear.

### AC-3: Every window gets its collection
- **Given:** two windows, and each page dropped a large object graph.
- **When:** another application becomes active.
- **Then:** both page processes lose their garbage.
- **Negative control:**
  - **Single fault:** collect only for the first view.
  - **At-risk precondition:** each window has its own page process.
  - **Expected RED:** the other page keeps its garbage.

### AC-4: A missing WebKit call changes nothing
- **Given:** a process pool that does not answer the selector.
- **When:** the Host asks for a collection.
- **Then:** the Host sends no message to the pool, prints nothing and continues.
- **Negative control:**
  - **Single fault:** remove the selector check.
  - **At-risk precondition:** the object does not implement the method.
  - **Expected RED:** the call raises an Objective-C exception.

## 4. Design

No boundary change. The Host already owns the view and its process pool. No handle, crash
or principal gets a new owner.

### D-1: Call
The Host sends `_garbageCollectJavaScriptObjectsForTesting` to the process pool of each
view. FACT: WebKit then runs one full collection of the page heap in every page process of
that pool. Source at the tag of macOS 26.7.3, read on 2026-12-29:
<https://github.com/WebKit/WebKit/blob/WebKit-7624.5.1.11.3/Source/WebKit/WebProcess/WebProcess.cpp>
"GarbageCollectionController::singleton().garbageCollectNow();".

The method is private. FACT: the header marks it "WK_API_AVAILABLE(macos(11.0), ios(14.0))".
<https://github.com/WebKit/WebKit/blob/WebKit-7624.5.1.11.3/Source/WebKit/UIProcess/API/Cocoa/WKProcessPoolPrivate.h>, read on 2026-12-29.
Apple does not promise it. The Host checks the selector before each call, as
`crates/keld-wv/src/wkwebview/macos_bridge.rs:4663` does for another private call.

### D-2: Trigger
The Host observes `NSApplicationDidResignActiveNotification`. The observer block posts one
event to the event loop, and the loop then calls D-1 for each live view.

The user looks at another application at that moment, so a short pause does not show.
INFERRED from E-3: a rate limit is not necessary.

FACT: tao reports only the focus of a window, at
`crates/keld-wv/src/wkwebview/mod.rs:1132`. In one of three switches,
`NSApplication.isActive` was still true when the loop handled that report (E-4). The
focus report therefore cannot decide it.

| State | Another window of the application | Another application | Back to this application |
|---|---|---|---|
| Page loaded | nothing | one collection | nothing |
| Page loads | nothing | one collection | nothing |
| Page process ended | nothing | no process gets the message | nothing |
| Window closes | nothing | collection for the views that remain | nothing |
| Event loop ended | nothing | the event is dropped | nothing |

The call returns at once and has no reply. The Host adds no timer, queue or retry.

A page can release its data while another application is already active. The next switch
away then collects it. An application that never becomes active gets no collection.

### D-3: No option
There is no setting for the application. The call needs no data and changes no page
behavior except the time of a collection, which JavaScript cannot rely on.

### D-4: The larger cleanup stays out
`_processWillSuspendForTesting:` also drops compiled code. FACT, from the source file of
D-1: it hides the content, pauses media buffering and tells accessibility that the page is
suspended. VoiceOver, input methods, drag and drop and open dialogs are not tested.

### Options evaluated

| Option | Result |
|---|---|
| Public script that fills the heap | 200 to 580 ms for each page, a new script in each page |
| Timer after the last input | a new wake-up while idle, against #1710 |
| Read the footprint first | one more private call, to save a collection of about 10 ms |
| Focus report of tao with `NSApplication.isActive` | missed one switch of three (E-4) |

Compatibility fallback: not required.

## 5. Boundaries

- Implement in: crates/keld-wv (src/wkwebview, Cargo.toml, AGENTS.md),
  crates/keld-core/tests/macos_original_custody.rs, docs/engineering/macos-page-memory.md.
- Must not touch: keld-ipc, keld-guard, packages, the Windows and Linux backends.

## 6. Tasks

### T-1: Collect on switch away, with native tests for AC-2, AC-3 and AC-4
- **Blocked by:** none

### T-2: Run AC-1 in a packaged application, with its negative control
- **Blocked by:** T-1

## 7. Test plan & evidence

- AC-2, AC-3: one native test with two real pages. It has its own observer and loop, so it
  does not prove the connection in the Host loop. Only E-5 proves that. A collection by
  WebKit itself starts a new round, so a rare collection at a window switch can pass.
- AC-4: a unit test with an object that does not implement the method.
- AC-1: E-5, with the real Host on a real Mac.
- CI cannot switch applications. The native test posts the two system notifications.

### E-1: Garbage that a page keeps
- **Run:** test host with the heap settings of #1721. The page opens 60 MB of JSON and closes it.
- **n:** 2 runs with the call, 2 without.
- **Environment:** macOS 26.7.3, M4, 16 GB.
- **Limits:** not a packaged Keld application. 332 and 227 MB without, 18 and 29 MB with.

### E-2: Pages without much garbage
- **Run:** same host, one collection 10 seconds after start.
- **n:** 3 runs for each page.
- **Environment:** as E-1.
- **Limits:** draw.io went from 246 to 248 down to 210 to 212 MB. A sample React page went
  from 198 to 226 down to 195 to 197 MB. draw.io reaches 211 to 219 MB without the call.

### E-3: Pause in the page
- **Run:** same host, time until the page answers after the call, 5 calls for each page.
- **n:** 4 pages, 5 calls each.
- **Environment:** as E-1.
- **Limits:** at most 32 ms. 7 to 11 ms with 300,000 live records. One run for each page.

### E-4: Application state in a focus report
- **Run:** `keld dev` with a print of `isActive` in the focus handler, and switches to Finder.
- **n:** 3 focus losses.
- **Environment:** as E-1.
- **Limits:** one was still active. The print is not in the code.

### E-5: AC-1 in a packaged application
- **Run:** `keld build` of the `keld create` sample with a page that opens and closes 60 MB
  of JSON. The application was in front, then Finder. `footprint` ran each second.
- **n:** 2 runs with the call, 2 without.
- **Environment:** as E-1, memory pressure at "normal" or "warning".
- **Limits:** with the call 384 to 18 MB in the first second after the switch to Finder. In
  the other run an unidentified application came to the front first, and 385 MB fell to 16
  at that moment. Without it 384 to 386 MB in both runs, for 5 seconds. In two more runs without
  the call the application was never in front, so they do not count. In early runs with
  `keld dev` the application left before the document closed, and 225 MB stayed, as D-2 says.

## 8. Review gates triggered

unsafe

## 9. Perf impact

Idle memory of a page can only fall. A collection costs up to about 32 ms of page time
for each switch (E-3). No budget of architecture 01 §5 moves.

## 10. Open questions, blockers & unknowns

### U-1: Playing audio and video
Nobody measured a playing page during the call. A page that plays media while the user switches away decides it.
