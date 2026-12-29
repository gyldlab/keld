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
| Collection when the user switches away | in use: `page_collection.rs` | private `WKProcessPool` method |
| Cleanup of a visible page when idle | tested in the test host only | private `WKWebView` methods |
| Collection through page script when idle | tested in the test host only | public |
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

### Collection when the user switches away

| Page, together with the growth settings | Without | With |
|---|---|---|
| 60 MB JSON document, opened and closed | 227 to 332 | 18 to 29 |
| Large data set built, 10% kept | 370 | 49 |
| draw.io | 246 to 248 | 210 to 212 |
| React sample | 198 to 226 | 195 to 197 |

- The table is from the test host. In a packaged application, the JSON page fell from 225 to 372 MB to
  16 to 17 MB after a switch to another application. It stayed at 337 to 383 without the call.
- It helps a page that released much. Compiled code stays in memory. draw.io is at 246 to
  248 MB 10 seconds after start, where the table measures, and falls to 211 to 219 MB
  without the call from 20 seconds on.
- It does not reach the heap of a Web Worker.
- A page that releases its data while another application is already active keeps it until
  the next switch away. An application that never becomes active gets no collection.
- The page did not answer for 6 to 32 ms. The user mostly looks at another application then,
  but one who comes back at once can notice it.
- Apple made the method for tests. App Review can reject an application that calls it. If
  a macOS update removes it, the page keeps its garbage and nothing else changes.
- One playing clip ran on without a stop. Calls, protected content and live streams are
  **not tested**, and nobody listened for a gap in the sound.
- The [specification](../specs/gh1722-macos-page-collection.md) has the trigger and the evidence.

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

### Collection through page script when idle

- It uses public API only and freed as much as the cleanup on the JSON page (472 to 18).
- It takes 200 to 580 ms, and it does almost nothing for draw.io or the React sample,
  because it cannot drop compiled code or join spread blocks.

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
| No JIT, or the small-device mode of JavaScriptCore | about two to five times slower in allocation or number work |
| Earlier removal of compiled code | about 20% slower in Speedometer 3 |
| Memory limit for the page process | WebKit ends the page when it passes the limit |
| System-wide low-memory notifications | they also reach Safari and other applications |
| Serving the page from a local port | saves 20 to 27 MB, but opens a port to other software |
| Turning off separate scrolling | about 20 MB, with a risk of uneven scrolling |
| No separate GPU process | about 9 MB, and it moves graphics access into the page process |
