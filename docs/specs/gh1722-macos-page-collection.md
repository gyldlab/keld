# Spec: collect a page's garbage when the page loses the focus (macOS)

- Status: implementing
- Tracker: GH-1722
- Owner: @0monish
- Updated: 2026-12-30
- Pin: a92b30befe24f4ba77db2c98ca2e2e09ed09eefe

## 1. Goal & non-goals

A page that opens a large document and closes it keeps the memory (E-1). A script of the
Host makes the page collect its garbage when the page loses the focus. Every Keld
application on macOS gets this without a change. The Host uses only public WebKit API.

Non-goals:

- A collection while the page keeps the focus.
- The larger WebKit cleanup that also drops compiled code. It needs private API.
- A lower peak while a document opens.
- Garbage that a page releases while it does not have the focus (D-2).
- Garbage of a Web Worker. FACT: a worker has its own heap.
  <https://github.com/WebKit/WebKit/blob/WebKit-7624.5.1.11.3/Source/WebCore/workers/WorkerGlobalScope.cpp>,
  read on 2026-12-29: "JSC::VM::create(JSC::HeapType::Medium)".
- A claim about draw.io or about Electron. This change does little for a page without
  garbage.
- Windows and Linux.

## 2. Spec refs

- docs/architecture/05-webview-and-native.md §1: the webview layer owns this script.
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
  - **Single fault:** remove only the installation of the script from the same build.
  - **At-risk precondition:** WebKit starts no collection of its own for this page.
  - **Expected RED:** the footprint stays above 60 MB for 5 seconds.

The limit of 60 MB is for this fixture. A page with more live data keeps more (E-1).

### AC-2: Focus that moves inside one page starts no collection by Keld
- **Given:** an active application, and a page with garbage and one frame of its own origin.
- **When:** the focus moves from the page to the frame, or back.
- **Then:** Keld causes no collection in the page. WebKit can still collect by itself.
- **Negative control:**
  - **Single fault:** the focus check of the script always answers no.
  - **At-risk precondition:** the window that loses the focus gets a `blur` event, and the
    collection timer of WebKit is off.
  - **Expected RED:** the page loses its garbage.

### AC-3: Keld starts a collection only in the page that lost the focus
- **Given:** two windows, and each page released objects that outlived one collection.
- **When:** the first page gets a `blur` event.
- **Then:** the first page loses its garbage. Keld causes no collection in the second page.
  WebKit can still collect there by itself.
- **Negative control:**
  - **Single fault:** remove the installation of the script.
  - **At-risk precondition:** the second page still has its garbage. WebKit can clean both
    pages, for example when memory is low. That round shows nothing, and a new one starts.
  - **Expected RED:** the first page keeps its garbage.

### AC-4: The script gives the page no sign of a user
- **Given:** a page that nobody clicked.
- **When:** the page loses the focus.
- **Then:** `navigator.userActivation.hasBeenActive` stays false.
- **Negative control:**
  - **Single fault:** start the same script with `evaluateJavaScript`.
  - **At-risk precondition:** WebKit runs an evaluated script as a user gesture.
  - **Expected RED:** the value becomes true.

### AC-5: A user who comes back at once stops the work
- **Given:** a page with live data, which lost the focus and collects.
- **When:** the page gets the focus back before the collection ends.
- **Then:** the script allocates nothing more, and a later loss of the focus collects the garbage.
  A late report of the first attempt does not end the second one.
- **Negative control:**
  - **Single fault:** remove the focus check, or one of the two attempt checks.
  - **At-risk precondition:** the engine can report an object of an ended attempt late.
  - **Expected RED:** allocation goes on after the return, or the second attempt ends early.

## 4. Design

No boundary change. The Host already owns the view and its script controller. No handle,
crash or principal gets a new owner. The page gets no message and no new name.

### D-1: Script
The Host adds one `WKUserScript` to each view before it creates the view. The script runs
in every frame at document start, in the default client content world. Page code cannot
read or change it. A page can only stop it: an element with the name `hasFocus` hides the
method that D-2 calls, and that page then keeps its garbage.

The script allocates buffers until JavaScriptCore collects the whole heap by itself:

- It creates 1 MB of buffers for each millisecond and never touches them. JavaScriptCore
  counts them, but the system gives no memory for them (E-4). This needs resizable buffers.
  An engine without them gets no script.
- The rate matters. The engine collects beside the page, and buffers that come during a
  collection raise its next limit. An earlier version without a rate raised the later peak
  of a page from 550 MB to about 830, and sometimes stopped before a full collection (E-8).
- WebKit can slow timers to one in a second. One step therefore covers the elapsed time, up
  to 64 MB.
- It drops all buffers after each collection. It keeps the next ones only every second
  time. Kept buffers bring the engine to its limit. Dropped ones give the limit its true size.
- It holds one object until the first collection ends. Only a full collection frees that
  object later. A `FinalizationRegistry` reports this, and the script stops.
- It stops at 4 GiB of counted buffers, or when an allocation fails. The garbage then stays.
- Each attempt has its own state. A report or a timer of an ended attempt changes nothing.

### D-2: Trigger
Each `blur` event of the window starts a new attempt and ends the one before it. Page code
can cancel the timer of an attempt, and the next event then repairs that.

Before each step the attempt asks `top.document.hasFocus()`. If that is true, the attempt
ends: the focus stays in the same page, or the user is back. In a frame of another origin
the check throws, and the attempt ends too.

FACT: WebKit sets the focused frame before it sends the event, so the check sees the new
state. <https://github.com/WebKit/WebKit/blob/WebKit-7624.5.1.11.3/Source/WebCore/page/FocusController.cpp>,
read on 2026-12-29: "Now that the frame is updated, fire events and update the selection
focused states of both frames."

| State | Focus to a frame of the page | Another window or application | Focus comes back |
|---|---|---|---|
| Page loaded | nothing | one collection | nothing |
| Collection runs | the attempt ends | a new attempt replaces it | the attempt ends |
| Focus in a frame of another origin | nothing | nothing | nothing |
| Page never had the focus | nothing | nothing | nothing |
| Page navigates or closes | the script ends with the document | the same | the same |

A window switch inside the application therefore collects too. That is intended: the page
that the user left has the garbage, and the cost is the pause of E-1.

A page can release its data after it lost the focus, or the user can come back too early.
The next loss of the focus then collects it.

A page can send itself a `blur` event and start a collection. It gains nothing, because it
can run the same allocations itself.

### D-3: No option
There is no setting for the application. The script changes no page behavior except the
time of a collection, which JavaScript cannot rely on.

### Options evaluated

| Option | Result |
|---|---|
| Private `_garbageCollectJavaScriptObjectsForTesting` | same memory in 0.4 s and a lower later peak (E-8), but no Mac App Store and no promise of Apple |
| Host observes the application, then evaluates the script | WebKit marks the page as used by the user (AC-4) |
| Allocation without a rate | faster, but the later peak rises (E-8) |
| Ordinary buffers | the peak of a small page rises by about 30 MB (E-4) |
| Timer after the last input | a new wake-up while idle, against #1710 |

Compatibility fallback: not required.

## 5. Boundaries

- Implement in: crates/keld-wv (src/wkwebview, AGENTS.md),
  crates/keld-core/tests/macos_original_custody.rs, docs/engineering/macos-page-memory.md.
- Must not touch: keld-ipc, keld-guard, packages, the Windows and Linux backends.

## 6. Tasks

### T-1: Install the script, with a native test for AC-3 and AC-5
- **Blocked by:** B-1, B-2

### T-2: Run AC-1, AC-2, AC-4 and AC-5 on a real Mac, with their negative controls
- **Blocked by:** T-1

## 7. Test plan & evidence

- AC-3: one native test with two real pages. A `blur` event that the test sends starts it,
  because CI cannot make an application active. The test turns the collection timer of
  WebKit off. Without the script it failed in each run. The same test shows that the script
  starts nothing without a `blur` and stops at 4 GiB.
- AC-5: the same native test runs the script with a focus, tasks and reports that it
  controls. It fails for each single fault. E-9 has the real focus changes.
- AC-1: E-5, with the real Host on a real Mac.
- AC-2: E-2. AC-4: E-6. A test host with one `WKWebView` runs the script of the Host.

The script of commit cee00a10a4 is the subject of all runs, except E-4 and the first two
rows of E-8. A later commit moved the check of the 4 GiB limit into the allocation loop. No
measured run came near that limit (E-7). The logs, the SHA-256 of both Hosts and the test pages are on
[#1727](https://github.com/gyldlab/keld/pull/1727).

### E-1: Memory and pause
- **Run:** a test host with one `WKWebView` runs the script of the Host. The page releases
  data, waits, and sends itself a `blur` event. The table has the footprint before and 4 seconds after.
- **n:** 2 runs for each cell.
- **Environment:** macOS 26.7.3, M4, 16 GB. One test host ran at a time.
- **Limits:** not a packaged application. The peak did not rise in any run.

| Page, MB | With the settings of #1724 | Longest pause | Without them | Longest pause |
|---|---|---|---|---|
| 50 MB JSON file, opened and closed | 303 to 304, then 17 to 18 | 34 ms | 303 to 304, then 17 to 18 | 32 ms |
| 2 million live records, 500,000 released | 405 to 406, then 347 | 22 ms | 410, then 346 to 347 | 15 ms |
| 1 million records released, strict CSP | 331, then 17 | 35 ms | 471 to 472, then 17 to 19 | 33 ms |
| Clip that plays, 1 million records released | 149, then 20 | 15 ms | 141 to 149, then 20 to 21 | 15 ms |
| Blank page | 14, then 14 to 15 | 9 ms | 14, then 14 | 9 ms |

The collection ended 47 to 375 ms after the event.

### E-2: Focus inside a page (AC-2)
- **Run:** the test host of E-1 with real focus changes and the settings of #1724. 1,000
  released objects show whether the page collected. The page logs each focus event.
- **n:** 9 runs with the check, 9 control runs.
- **Environment:** as E-1, with the collection timer of WebKit off.
- **Limits:** with the check, 27 of 27 moves inside the page collected nothing, and 18 of 18
  real departures collected. The log shows no other loss of the focus in these runs. The
  control lost the objects at the first move in 9 of 9 runs. At the second move to the
  frame it kept them in 9 of 9, and lost them at the next event. In the 5 control runs with
  a log of the script, that attempt did complete a full collection. So one collection did not free these
  objects; the reason is unknown. This explains the control run of the last version that kept
  them. Its run that lost them had no event log. In a later run with the same
  picture, the log showed that the application had lost the focus.

### E-3: A hidden window
- **Run:** as E-1 with the JSON page, but the window leaves the screen 2 seconds before the event.
- **n:** 1 run for 20 seconds, 2 for 4 seconds.
- **Environment:** as E-1, with the settings of #1724.
- **Limits:** 303 MB fell to 17 within 6 seconds, because WebKit slows the timers. After 4 seconds it was
  142 to 174. The event was sent: this does not prove that a hidden window loses the focus.

### E-4: Ordinary buffers instead of resizable ones
- **Run:** as E-1, with the buffers changed, in the version without a rate.
- **n:** 2 runs for each of three pages.
- **Environment:** as E-1.
- **Limits:** the peak of a blank page rose from 15 to 19 MB to 47. It did not rise for the
  JSON page and the page with live records, because their peak was already higher.

### E-5: A packaged application (AC-1)
- **Run:** a packaged application whose page opens and closes 60 MB of JSON, then a switch to
  Finder. The page sends a number that it drew at its start, 4 times each second.
- **n:** 3 runs with the script and 3 without, in turns. The Hosts differ only in the script.
- **Environment:** as E-1. `NSWorkspace` reported each switch.
- **Limits:** with the script, 385 MB fell to 16 to 17, and below 60 after 2.0 to 2.1 seconds.
  Without it, 384 to 385 MB did not change in 5 seconds. The peak was 510 to 517 MB with the
  script and 510 to 515 without. The process and the number stayed the same. Each run counts.

### E-6: User activation (AC-4)
- **Run:** as E-1. The page records each change of `navigator.userActivation`.
- **n:** 3 runs with the script, 2 with `evaluateJavaScript`.
- **Environment:** as E-1.
- **Limits:** the script completed its collection and the value stayed false.
  `evaluateJavaScript` made it true.

### E-7: Very large live heaps
- **Run:** as E-1, with 2.5 GB of live buffers in the page.
- **n:** 1 run with the settings of #1724 and 1 without.
- **Environment:** as E-1, with the collection timer of WebKit off.
- **Limits:** the garbage was freed after 1.2 seconds with the settings and 2.7 without.
  The script counted 1.2 and 2.4 GB of its 4 GiB. Larger heaps were not run.

### E-8: Memory of later work
- **Run:** a page with 2 million live records makes and releases much garbage in a loop, and sends
  itself a `blur` event in each cycle. The table has the peak of the page process.
- **n:** in the table.
- **Environment:** as E-1, with the settings of #1724.
- **Limits:** the first two rows ran for 10 seconds with 0.3 seconds between the cycles, the
  others with 1.5 seconds. One of 6 runs with the script reached 687 MB; the reason is unknown.
  Without the settings, a page without live data peaked at 274 to 291 MB with the script and at 209 to 274 without.

| Script | Runs | Peak, MB |
|---|---|---|
| Version without a rate; nothing in the same test | 2 and 2 | 827 to 831; 550 to 554 |
| Private call of WebKit, every 0.5 seconds | 1 | 538 |
| None | 6 | 472 to 526 |
| This script | 6 | 478 to 509, and once 687 |

### E-9: A user who comes back at once (AC-5)
- **Run:** the test host leaves for Finder and comes back at once. The page has 1.5 million live
  records. The script logs each step.
- **n:** 2 runs with the script, 3 without its focus check, 3 without a script.
- **Environment:** as E-2.
- **Limits:** the page was away for 18 to 32 ms. The script made at most 1 step after the return.
  Without the check it made 48 to 50, until 385 to 410 ms after the departure. The next frame came
  within 1 ms with the script and within 2 without any. Neither test measures a key press. In a third
  run the page got no event for the short switch.

## 8. Review gates triggered

unsafe

## 9. Perf impact

The memory of a page falls by the garbage that it holds. Live data, compiled code and live
native allocations remain. The footprint of a page without garbage can stay the same.
E-1 has the measured pauses. They are measurements and not limits. The start of a page runs
one small script more in each frame. No budget of architecture 01 §5 moves.

## 10. Open questions, blockers & unknowns

### B-1: The owner did not approve this specification
- **Status:** closed
- **Owner:** @0monish
- **Impact:** none. The owner approved the design at 05c5b251c6 on 2026-12-30, with one
  condition: AC-2 and AC-3 promise no collection by Keld, not that WebKit never collects.
- **Check:** #1727 has the record of the approval.

### B-2: The page heap settings are not on main
- **Status:** closed
- **Owner:** @0monish
- **Impact:** none. AC-1 needs those settings, and main has them.
- **Check:** #1724 is merged.

### U-1: Calls, protected content and live streams
E-1 has one local clip. A page with one of the others decides it.
