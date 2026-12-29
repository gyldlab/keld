# macOS page memory: what helps, and what each gain costs

This page owns the known ways to lower the memory of a Keld page on macOS, with the
caveats of each one. Read it before you add, change or remove such a setting, and before
you publish a memory number.

Measured on 28 and 29 December 2026: M4 Mac, 16 GB, macOS 26.7.3 (WebKit
21624.5.1.11.3), a screen without Retina scaling, system memory pressure at "warning" for
most runs. The number is the physical footprint of the page process in MB, from
`footprint -p PID`, in a small test host with one `WKWebView`. Ranges show the lowest and
the highest run. These are not results of a released Keld application.
The test host, the steps and the single runs of the heap growth settings are in
[#1721](https://github.com/gyldlab/keld/issues/1721).

## Why a page keeps memory that it does not need

- **The heap spreads.** On a Mac with 16 GB or more, JavaScriptCore lets its heap grow up
  to four times between two collections. Objects never move, so one live object keeps a
  16 KB block. draw.io had about 70 MB of blocks for about 20 MB of live objects.
- **Collection can stop.** After a collection that saw the heap grow, the timer for the
  next one gets an infinite delay. A page that then goes idle keeps its garbage. This is
  [WebKit bug 164472](https://bugs.webkit.org/show_bug.cgi?id=164472), open since 2016.
- **WebKit cleans hidden pages, not visible ones.** A page that was never visible gets a
  full cleanup about 3 seconds after it loads. A page that was visible once gets it only
  after 8 minutes hidden.

## Status of each option

| Option | Status | API |
|---|---|---|
| Heap growth settings | in use: `MACOS_PAGE_ENVIRONMENT` | undocumented environment names |
| Collection when a page loses the focus | in use: `page_collection.js` | public |
| Cleanup of a visible page when idle | tested in the test host only | private `WKWebView` methods |
| Early cleanup of a hidden window | tested in the test host only | public call, undocumented key |
| One page process for several windows | tested in the test host and a patched sample | private, or a public workaround |

## Gains and caveats

### Heap growth settings

| Page | Without | With |
|---|---|---|
| draw.io, idle | 289 | 212 to 214 |
| draw.io, after clicks | 300 | 218 to 230 |
| React sample | 238 to 241 | 216 to 233 |

- Speedometer 3 gave 48.2 with the settings and 47.0 without (mean of five runs each). That
  shows no loss. It does not show a gain.
- A growth factor of 1.2 saves about 10 MB more, but was about 5% slower in the same test.
- WebKit reads the values when the page process starts. They must be in the environment
  of the Host at its start; a value that the Host sets itself has no effect.
  They therefore do not apply when the Host executable is run directly.
- An installed application starts Bun and the Guardian with a cleared environment. Under
  `keld dev` both inherit the names, and Bun ignores them because of the prefix.
- Apple can rename or remove the settings. WebKit skips an unknown name, so the
  application still works and the memory use returns to the old value.
- They do not lower the highest use while a page loads a large document.
- Not tested on a Mac with less than 16 GB or on another macOS version. Such a Mac already
  has the growth rule of the first setting, and the second makes it collect more often.

### Collection when a page loses the focus

A script of the Host allocates buffers until JavaScriptCore collects the whole heap.

| Page in the test host | Growth settings | Without | With |
|---|---|---|---|
| 50 MB JSON file, opened and closed | on | 303 to 304 | 17 to 18 |
| the same | off | 303 to 304 | 17 to 18 |
| 2 million live records, 500,000 released | on | 405 to 406 | 347 |
| 1 million records released, strict CSP | on | 331 | 17 |
| Clip that plays, 1 million records released | on | 149 | 20 |

- In a packaged application, a page that closed 60 MB of JSON fell from
  385 MB to 16 to 17 within 2.1 seconds. Without the script it stayed at 384 to 385.
- It helps a page that released much. Compiled code stays in memory. draw.io and the React
  sample changed by less than 35 MB, the same as with the private call of WebKit.
- The buffers are never touched, so the highest use stays the same. With ordinary buffers
  it rose by about 30 MB on a blank page.
- The page did not answer for at most 35 ms in the test pages. The script stops when the user
  comes back, and the garbage then waits for the next time.
- The script allocates 1 MB for each millisecond. A faster version raised the next limit of the
  engine: the later peak of a page with 350 MB of live data rose from 550 MB to about 830.
  With the rate it was 478 to 509 in 5 runs and 687 in one, against 472 to 526 without the script.
- A hidden window needs about 6 seconds, because WebKit slows its timers.
- It does not reach the heap of a Web Worker.
- A page that releases its data after it lost the focus keeps it until the next time.
- A page that is in front and never loses the focus gets no collection. The same is true while
  the focus is in a frame of another origin, so an application whose interface is in such a
  frame gets none.
- With 2.5 GB of live data it took 1.2 to 2.7 seconds. Larger heaps are **not tested**.
- Calls, protected content and live streams are **not tested**, and nobody listened for a
  gap in the sound.
- The [specification](../specs/gh1722-macos-page-collection.md) has the evidence.

### Cleanup of a visible page when idle

| Page | Without | With |
|---|---|---|
| 60 MB JSON document, opened and closed | 471 to 518 | 17 |
| Large data set built, 10% kept | 379 | 50 |
| draw.io, together with the growth settings | 212 to 214 | 161 to 177 |

- It uses private methods that Apple made for tests. App Review can reject an application
  that calls them, and a macOS update can remove them. Check that they exist before each
  use, and let an application turn the cleanup off.
- The methods hide the page for a moment. The Host must put the layers back in the same
  turn; 60 cleanups then showed no blank frame.
- The page does not answer for 15 to 95 ms. The first click afterwards is slower, because
  WebKit compiles the code again.
- Repeating it after every action made the first click slower (118 to 229 ms instead of 25
  to 101 ms). Run it when the application is idle, not on a short timer.
- Typing focus, inner scroll position, video and audio survived. VoiceOver, input methods,
  drag and drop, and open dialogs are **not tested**.
- A second call does nothing until a page has entered a window again.

### Early cleanup of a hidden window

| Page | Without | With |
|---|---|---|
| Script-heavy sample | 209 to 210 | 97 |
| draw.io | 264 to 288 | 211 to 215 |
| React sample | 237 to 257 | 186 to 208 |

- It needs `inactiveSchedulingPolicy = .throttle`. With `.suspend`, page timers stop while
  the window is hidden. With `.none`, no cleanup happens.
- The delay uses the key `DebugWebProcessSuspensionDelay`. If Apple removes it, the delay
  returns to 8 minutes.
- The tests used 2 to 4 seconds. A real application needs a longer delay, so that a quick
  window switch does not make it slower. No longer value is tested.
- WebKit cleans only at the first hide of a process, because it sets the "was visible"
  flag when a view enters a window and not when the window is shown.

### One page process for several windows

| Case | Own processes | Shared |
|---|---|---|
| draw.io, two windows | 516 to 518 | 361 to 369 |
| Sample application, three small windows | 47 to 48 | 24 to 25 |

- A crash ends every window that shares the process, and a busy window blocks the others.
- A page that is taken over could reach the native channels of the other windows. Share
  only between windows with the same origin and the same permissions.
- This changes who owns a crash, so it needs an approved spec first.

## Rules for memory numbers

- Compare applications with the window **visible**. A window opened in the background
  already had WebKit's cleanup.
- Give the time after start. Electron falls by about 70 MB between 20 and 90 seconds,
  while Keld stays flat, so the time can decide which one looks better.
- Add up all processes, WebKit's included. Memory often only moves between them.
- Test on a Retina display too. At twice the scale, graphics memory for draw.io rose from
  24 to 63 MB.
- State the memory pressure and the number of runs. Alternate the two sides.
- Do not claim that Keld uses less memory than Electron in general. See the next table.

## draw.io 31.7.0, whole application, window visible

Sum of all processes in MB, mean of four alternating runs, with the range. "Cleanup" is a
prototype that cleans the page once, 8 seconds after it loads.

| Time after start | Keld, growth settings | Keld, settings and cleanup | Electron |
|---|---|---|---|
| 20 s | 329 (319 to 332) | 283 (278 to 288) | 326 (320 to 330) |
| 45 s | 328 (318 to 332) | 282 (280 to 285) | 266 (260 to 282) |
| 90 s | 325 (318 to 332) | 275 (267 to 282) | 258 (253 to 268) |

Keld with the cleanup is lower at 20 seconds and higher from 45 seconds on. Its main
process ran on Bun, not as a compiled program.

## Rejected

| Option | Reason |
|---|---|
| Private WebKit call for one collection | the same memory as the page script, but Apple does not allow it in the Mac App Store |
| Host evaluates the page script | WebKit then treats the page as used by the user |
| No JIT, or the small-device mode of JavaScriptCore | about two to five times slower in allocation or number work |
| Earlier removal of compiled code | about 20% slower in Speedometer 3 |
| Memory limit for the page process | WebKit ends the page when it passes the limit |
| System-wide low-memory notifications | they also reach Safari and other applications |
| Serving the page from a local port | saves 20 to 27 MB, but opens a port to other software |
| Turning off separate scrolling | about 20 MB, with a risk of uneven scrolling |
| No separate GPU process | about 9 MB, and it moves graphics access into the page process |
