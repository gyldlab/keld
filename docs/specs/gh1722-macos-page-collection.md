# Spec: collect a page's garbage when the page loses the focus (macOS)

- Status: draft
- Tracker: GH-1722
- Owner: @0monish
- Updated: 2026-12-29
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

### AC-2: Focus that moves inside one page collects nothing
- **Given:** an active application, and a page with garbage and one frame of its own origin.
- **When:** the focus moves from the page to the frame, or back.
- **Then:** the page keeps its garbage.
- **Negative control:**
  - **Single fault:** remove the focus check from the script.
  - **At-risk precondition:** the window that loses the focus gets a `blur` event.
  - **Expected RED:** the page loses its garbage.

### AC-3: Only the page that lost the focus collects
- **Given:** two windows, and each page released objects that outlived one collection.
- **When:** the first page gets a `blur` event.
- **Then:** the first page loses its garbage, and the second page keeps all of it.
- **Negative control:**
  - **Single fault:** remove the installation of the script.
  - **At-risk precondition:** the collection timer of WebKit is off. WebKit can still clean
    both idle pages about 3 seconds after load. The second page then fails the test.
  - **Expected RED:** the first page keeps its garbage.

### AC-4: The script gives the page no sign of a user
- **Given:** a page that nobody clicked.
- **When:** the page loses the focus.
- **Then:** `navigator.userActivation.hasBeenActive` stays false.
- **Negative control:**
  - **Single fault:** start the same script with `evaluateJavaScript`.
  - **At-risk precondition:** WebKit runs an evaluated script as a user gesture.
  - **Expected RED:** the value becomes true.

## 4. Design

No boundary change. The Host already owns the view and its script controller. No handle,
crash or principal gets a new owner. The page gets no message and no new name.

### D-1: Script
The Host adds one `WKUserScript` to each view before it creates the view. The script runs
in every frame at document start, in the default client content world. Page code cannot
read or change it. A page can only stop it: an element with the name `hasFocus` hides the
method that D-2 calls, and that page then keeps its garbage.

The script allocates buffers until JavaScriptCore collects the whole heap by itself:

- It creates 16 MB of buffers in each task and never touches them. JavaScriptCore counts
  them, but the system gives no memory for them (E-4). This needs resizable buffers. An
  engine without them gets no script.
- It drops all buffers after each collection. It keeps the next ones only every second
  time. Kept buffers bring the engine to its limit. Dropped ones give the limit its true size.
- It holds one object until the first collection ends. Only a full collection frees that
  object later. A `FinalizationRegistry` reports this, and the script stops.
- It stops at 4 GB of counted buffers, or when an allocation fails. The garbage then stays.
  Without the settings of #1724 this happened with 2.5 GB of live buffers, and not with 1.5 GB (E-7).
- It continues with messages, not with timers, because WebKit slows the timers of a hidden page.

### D-2: Trigger
The script listens for the `blur` event of its window. It does nothing if
`top.document.hasFocus()` is true, because the focus then stays in the same page. In a frame
of another origin that check throws, and the script does nothing.

FACT: WebKit sets the focused frame before it sends the event, so the check sees the new
state. <https://github.com/WebKit/WebKit/blob/WebKit-7624.5.1.11.3/Source/WebCore/page/FocusController.cpp>,
read on 2026-12-29: "Now that the frame is updated, fire events and update the selection
focused states of both frames."

| State | Focus to a frame of the page | Another window or application | Focus comes back |
|---|---|---|---|
| Page loaded | nothing | one collection | nothing |
| Collection runs | nothing | nothing, it continues | nothing, it continues |
| Focus in a frame of another origin | nothing | nothing | nothing |
| Page never had the focus | nothing | nothing | nothing |
| Page navigates or closes | the script ends with the document | the same | the same |

A window switch inside the application therefore collects too. That is intended: the page
that the user left has the garbage, and the cost is the pause of E-1.

A page can release its data after it lost the focus. The next loss of the focus then
collects it.

A page can send itself a `blur` event and start a collection. It gains nothing, because it
can run the same allocations itself.

### D-3: No option
There is no setting for the application. The script changes no page behavior except the
time of a collection, which JavaScript cannot rely on.

### Options evaluated

| Option | Result |
|---|---|
| Private `_garbageCollectJavaScriptObjectsForTesting` | same memory in 0.4 s, but no Mac App Store and no promise of Apple |
| Host observes the application, then evaluates the script | WebKit marks the page as used by the user (AC-4) |
| Ordinary buffers | the peak of a small page rises by about 30 MB (E-4) |
| Timer after the last input | a new wake-up while idle, against #1710 |

Compatibility fallback: not required.

## 5. Boundaries

- Implement in: crates/keld-wv (src/wkwebview, AGENTS.md),
  crates/keld-core/tests/macos_original_custody.rs, docs/engineering/macos-page-memory.md.
- Must not touch: keld-ipc, keld-guard, packages, the Windows and Linux backends.

## 6. Tasks

### T-1: Install the script, with a native test for AC-3
- **Blocked by:** B-1, B-2

### T-2: Run AC-1, AC-2 and AC-4 on a real Mac, with their negative controls
- **Blocked by:** T-1

## 7. Test plan & evidence

- AC-3: one native test with two real pages. A `blur` event that the test sends starts it,
  because CI cannot make an application active. The test turns the collection timer of
  WebKit off. Without the script it failed in each run.
- AC-1: E-5, with the real Host on a real Mac.
- AC-2: E-2. AC-4: E-6. A test host with one `WKWebView` runs the script of the Host.

### E-1: Memory and pause
- **Run:** a test host with one `WKWebView` runs the script of the Host. The page releases
  data, waits, and sends itself a `blur` event. The table has the footprint before and 3 seconds after.
- **n:** 2 runs for each cell.
- **Environment:** macOS 26.7.3, M4, 16 GB. Two test hosts ran at a time.
- **Limits:** not a packaged application. The peak did not rise in any run.

| Page, MB | With the settings of #1724 | Longest pause | Without them | Longest pause |
|---|---|---|---|---|
| 50 MB JSON file, opened and closed | 302 to 303, then 17 | 33 ms | 304, then 17 | 33 ms |
| 2 million live records, 500,000 released | 405 to 406, then 346 to 347 | 49 ms | 410, then 346 to 347 | 105 ms |
| 1 million records released, strict CSP | 332, then 18 to 19 | 30 ms | 472, then 18 to 19 | 37 ms |
| Clip that plays, 1 million records released | 148 to 149, then 21 to 22 | 12 ms | 148 to 149, then 21 to 22 | 16 ms |
| Blank page | 14, then 14 | 9 ms | 14, then 15 | 9 ms |

### E-2: Focus inside a page (AC-2)
- **Run:** the test host of E-1 with real focus changes. 1,000 released objects show whether
  the page collected. The control has the script without its focus check.
- **n:** 9 runs with the check, 4 control runs. A focus change counts only if the application was in front.
- **Environment:** as E-1, with the collection timer of WebKit off.
- **Limits:** with the check, the page kept all 1,000 objects at the first move to the frame in
  the 3 earlier runs that count. Without the check, it lost them at the first such move in the 3 control
  runs that count. One of these runs kept them at the second move, for an unknown reason.
  One of the first 4 runs with the check lost them at the second such move. The next 5 runs had an
  event log. There, each collection followed a real loss of the focus, and 6 of 6 moves in a
  focused window collected nothing. With the check, a change to another window, and to Finder
  from inside the frame, collected each time.

### E-3: A hidden window
- **Run:** as E-1 with the JSON page, but the window leaves the screen 2 seconds before the event.
- **n:** 2 runs.
- **Environment:** as E-1.
- **Limits:** 303 to 304 MB fell to 16 to 17. The event was sent: this does not prove that a
  hidden window loses the focus.

### E-4: Ordinary buffers instead of resizable ones
- **Run:** as E-1, with the buffers changed.
- **n:** 2 runs for each of three pages.
- **Environment:** as E-1.
- **Limits:** the peak of a blank page rose from 15 to 19 MB to 47. It did not rise for the
  JSON page and the page with live records, because their peak was already higher.

### E-5: A packaged application (AC-1)
- **Run:** a packaged application whose page opens and closes 60 MB of JSON, then a switch to
  Finder. The page sends a number that it drew at its start, 4 times each second.
- **n:** 3 runs with the script and 3 without. The Hosts differ only in the script.
- **Environment:** as E-1. `NSWorkspace` reported each switch.
- **Limits:** with the script, 386 MB fell to 17 to 18, and below 60 after 1.5 seconds. Without
  it, 363 to 382 MB did not change in 5 seconds. The peak was 513 to 516 MB with the script and
  492 to 518 without. The process and the number stayed the same. 9 more runs do not count,
  because the Mac was in use: the page was hidden, or the switch was missing or not the only one.

### E-6: User activation (AC-4)
- **Run:** as E-1. The page records each change of `navigator.userActivation` and its garbage.
- **n:** 8 runs with the script and counters in it, 1 with `evaluateJavaScript`.
- **Environment:** as E-1.
- **Limits:** with the script the garbage left and the value stayed false. `evaluateJavaScript` made it true.

### E-7: Very large live heaps
- **Run:** as E-1, by the independent reviewer, with 0 to 3.5 GB of live buffers in the page.
- **n:** 2 runs for each size and setting from 2.5 GB, 24 runs below.
- **Environment:** as E-1, with the collection timer of WebKit off.
- **Limits:** without the settings, the script reached 4 GB with 2.5 and 3.5 GB live, and the
  garbage stayed. With the settings it was freed. Up to 1.5 GB it was freed in every run.

## 8. Review gates triggered

unsafe

## 9. Perf impact

The memory of a page falls by the garbage that it holds. Live data, compiled code and live
native allocations remain. The footprint of a page without garbage can stay the same.
E-1 has the measured pauses. They are measurements and not limits. The start of a page runs
one small script more in each frame. No budget of architecture 01 §5 moves.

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

### U-1: Calls, protected content and live streams
E-1 has one local clip. A page with one of the others decides it.
