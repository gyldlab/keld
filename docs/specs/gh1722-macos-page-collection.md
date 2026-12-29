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
- **Given:** the packaged fixture of E-5, with the page heap settings of #1724.
  Its page opened and closed 60 MB of JSON, and its footprint is above 200 MB.
- **When:** the system reports that another application became active.
- **Then:** the same page process falls below 60 MB within 5 seconds, and the same document still answers.
  A crash, a reload, a new process or a missing report is not a pass.
- **Negative control:**
  - **Single fault:** remove only the collection call from the same build.
  - **At-risk precondition:** WebKit starts no collection of its own for this page.
  - **Expected RED:** the footprint stays above 60 MB for 5 seconds.

The limit of 60 MB is for this fixture. A page with more live data keeps more (E-2).

### AC-2: A window switch inside the application asks for no collection
- **Given:** two windows of one active application.
- **When:** the user makes the other window the key window.
- **Then:** the Host sends no collection request.
- **Negative control:**
  - **Single fault:** observe the key window instead of the application.
  - **At-risk precondition:** the system reports that the first window is not the key window.
  - **Expected RED:** the Host sends two requests.

### AC-3: Every window gets one request
- **Given:** two windows, and each page dropped a large object graph.
- **When:** another application becomes active.
- **Then:** the Host sends one request to the process pool of each window, and both pages lose their garbage.
- **Negative control:**
  - **Single fault:** collect only for the first view.
  - **At-risk precondition:** each window has its own page process.
  - **Expected RED:** the Host sends one request, not two.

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

Distribution scope:

- In scope: applications that their owner distributes outside the Mac App Store.
- Out of scope: the Mac App Store. FACT: guideline 2.5.1 says "Apps may only use public
  APIs". <https://developer.apple.com/app-store/review/guidelines/#software-requirements>,
  read on 2026-12-29. The selector check does not change that. The Host already has the
  other private call, so this specification does not create the limit.
- Unknown: notarization of an application with this call, and other macOS versions.
- A macOS version without the method: the page keeps its garbage, and nothing else changes.

The approval of this specification accepts this scope (B-1).

### D-2: Trigger
The Host observes `NSApplicationDidResignActiveNotification`. The observer block posts one
event to the event loop, and the loop then calls D-1 for each live view.

The request is best effort. The Host does not wait for it, but the page does. FACT: its
main thread calls "commonVM().heap.collectNow(Sync, CollectionScope::Full);" and waits.
<https://github.com/WebKit/WebKit/blob/WebKit-7624.5.1.11.3/Source/WebCore/bindings/js/GarbageCollectionController.cpp>,
read on 2026-12-29. The longest pause in E-3 was 32 ms.
That is a measurement and not a limit. A user who comes back at once can notice a pause.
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

The call has no reply. The Host adds no timer, queue or retry.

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
- **Blocked by:** B-1, B-2

### T-2: Run AC-1 in a packaged application, with its negative control
- **Blocked by:** T-1

## 7. Test plan & evidence

- AC-2, AC-3: one native test with two real pages. It counts the requests of the Host: none
  after the window switch, two after the application switch. The released objects are a
  second, separate check, because WebKit also collects by itself.
- That test has its own loop, so it does not prove the connection in the Host loop. Only
  E-5 proves that.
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
  of JSON, then a switch to Finder. The page sends a number that it drew at its start, 4
  times each second. The script and the output are in #1722.
- **n:** 3 runs with the call and 3 without, in turn. The source differs only in the call.
- **Environment:** as E-1, memory pressure at "warning". `NSWorkspace` reported each switch.
- **Limits:** with the call 226, 372 and 225 MB fell to 17, 17 and 16 in the first sample
  after a switch, at most 0.4 seconds later. Without the call, the footprint remained at 337
  to 383 MB through the last sample: at least 5 seconds after the switch in two runs, and
  about 4.7 seconds in the third.
  In each run the process and the number stayed the same, and no answer was late. Other
  Keld hosts opened windows in some runs, which gave more switches. In two runs an early switch collected a part
  before the document closed, and about 225 MB stayed until the next switch (D-2).

### E-6: A clip that plays during the call
- **Run:** as E-5, with a page that plays an H.264 clip with an AAC track and drops 1 million records.
- **n:** 1 run with the call, 1 without.
- **Environment:** as E-5.
- **Limits:** the footprint fell from 139 to 19 MB. The clock of the player ran on, with no
  pause or stall event. The longest time between two frames near the switch was 52 ms with
  the call and 67 ms without. Nobody listened for a gap in the sound.

## 8. Review gates triggered

unsafe

## 9. Perf impact

The memory of a page falls by the garbage that it holds. Live data, compiled code and live
native allocations remain. FACT: WebKit also releases unused allocator memory after the
collection, with "WTF::releaseFastMallocFreeMemory();" in the source file of D-2. The
footprint of another page can stay the same or grow. The longest measured pause of a page
is 32 ms for each switch (E-3). No budget of architecture 01 §5 moves.

## 10. Open questions, blockers & unknowns

### B-1: The owner did not approve this specification
- **Status:** open
- **Owner:** @0monish
- **Impact:** the change cannot merge.
- **Check:** the owner approves one exact commit of this file on the pull request. After that commit, only the `Status` line changes.

### B-2: The page heap settings are not on main
- **Status:** open
- **Owner:** @0monish
- **Impact:** AC-1 needs those settings.
- **Check:** #1724 is merged.

### U-1: Other media
E-6 is one local clip. A call, protected content and a live stream are not measured. A page
with one of them decides it.
