# Size, RSS, latency, and installer scoreboard

Measured hello (and later app) artifacts against
[`docs/architecture/01-overview.md`](../architecture/01-overview.md) §5 budgets
and competitor hellos. Not the Electron API scoreboard
([`compat-scoreboard.md`](./compat-scoreboard.md)).

KEL-25 DoD until `keld-pack` and `bench/` exist. Append rows; do not invent
numbers, a fifth unique, a `bench/` crate, or CI that does not run.
Competitor apps live in [`gyldlab/keld-benches`](https://github.com/gyldlab/keld-benches),
not this monorepo.

**Read latency and memory as different tables.** Architecture 01 §5 budgets
cold start → first paint (≤ 300 ms) and idle RSS (≤ 90 MiB) separately. Keld
memory metrics use KiB and MiB; historical external quotations retain their source
labels and are not Keld budget units. A memory figure is never a paint pass/fail. A
paint-opportunity proxy is never an idle-RSS pass/fail.

## Public benchmark highlights

This file is the detailed engineering ledger. For a quick product-level reading,
the current **initial** evidence says:

| Signal | Current evidence | Interpretation |
|---|---|---|
| KELD vs Tauri host working set, Windows | **22,788 KiB vs 26,856 KiB** over 30 paired rounds; paired median ratio **0.8484**, CI95 **[0.846864, 0.849548]** | KELD's native host used about **15.2% less resident memory** in this paired campaign. Host scope only; KELD's supervised Bun child is outside the scored comparison. |
| KELD vs Electron main-process RSS, Windows direct-COM session | **19,552 KB vs 89,140 KB** | KELD's native host process used about **78% less RSS**; Electron's main process used about **4.6× as much**. This does **not** mean lower total application RSS; Electron's smaller process tree won total RSS in the broader Windows measurements. |
| KELD vs Tauri host executable, Windows | **484,864 B vs 8,634,880 B** | KELD's current direct-COM host is about **94.4% smaller by bytes**; Tauri's recorded host executable is about **17.8× as large**. This is not an installer comparison. |
| First paint, Windows direct-COM host-only `keld-host --hello` diagnostic | KELD **469 ms**, Tauri **479 ms**, Electron **275 ms** | Host-only diagnostic; the full product-boot arm remains unmeasured. KELD and Tauri were close; the 10 ms margin is too small against run noise for a directional speed claim. Electron led this session. |
| KELD vs Electron, whole draw.io on macOS | Installed **238 MB vs 365 MB**, or **171 MB** for the compiled trial; official Electron download **155.1 MB** vs **54.0 MB** for the compiled trial; idle wake-ups **2.6/s vs 3.9/s**; memory after 90 s **346 MiB vs 287 MiB** | KELD is smaller and quieter. **Electron uses less memory** once the app has settled. A trial packer made the draw.io packages, not `keld build`. Diagnostic: see [macOS applications](#macos-applications-2026-12-30-diagnostic). |

These rows are intentionally **metric-specific**. They show where the current
architecture is already lean, while preserving the places where KELD does not
lead. Do not turn them into an overall framework score.

### Plain-language metric guide

| Metric | What it tells a user |
|---|---|
| **Host working set / main-process RSS** | How much physical memory the framework's native host process is keeping resident while the app is running. Lower can leave more RAM for the user's actual application. |
| **Total process-tree RSS** | Memory across the whole owned process tree. This is broader than host RSS and can tell a different story. |
| **Host executable size** | The size of the native framework binary itself. It is not the same as download or installer size. |
| **First paint** | Time from launch until the harness observes a double-rAF paint opportunity. It is a proxy, not compositor completion or display scanout. Lower generally means the app feels visible sooner. |
| **IPC RTT** | Time for one message to travel to another KELD process and back. It describes framework communication overhead, not whole-app startup. |

## What is not first paint

| Signal | What it actually is | Use |
|---|---|---|
| Idle RSS / coalition RSS / `ps -o rss=` | Memory after the window is up | Memory tables only |
| Titled `HWND` / window-visible | Presentation policy (when the framework shows a window) | Weak Windows diagnostic; not architecture 01 §5 |
| [gyldlab/keld#10](https://github.com/gyldlab/keld/pull/10) `PageLoadEvent::Finished` | wry navigation completion; clock starts after process launch | **Wrong paint oracle. Do not merge as first paint.** |
| Debug `just hello` (~5.5M / host RSS) | Debug host | Never a `vs` cell |
| Traced-arm beacon or `webview_built` | KEL-64 attribution (AC4: scores from trace-disabled arms only) | Attribution table only; not a published score |
| Hopp / Youngju / blog citations | Other machines, other protocols | **Do not** fill `vs` cells |
| Electrobun launcher 72,032 KB @ `0308d55` | Incomplete RSS (Bun child unmatched; WebKit GPU/WebContent not up) | **Not** a vs-WK memory claim |
| Chromium `.app` / zip disk | Shipped engine bytes | **Not** a vs-WK paint or vs-WK host-Mach-O cell |

The architecture 01 §5 paint metric is **cold start → first paint**. On macOS
KEL-64 that is an **untraced** external double-rAF image beacon (paint-opportunity
**proxy**, not compositor completion or display scanout). On Windows it is the
committed `windows/bench` image-beacon harness (WebView2 / Chromium-derived;
not comparable to macOS WK numbers).

## Byte lanes

| Lane | What to weigh | Keld Phase 2 hello | Native floor |
|---|---|---|---|
| **host** | Privileged native executable | `keld-host` Mach-O | Swift `.app` executable (SwiftUI+WK or AppKit+WK) |
| **runtime** | JS runtime in the installer | **not packed** on this hello; packed in [macOS applications](#macos-applications-2026-12-30-diagnostic) | none |
| **engine** | Renderer bytes in the *bundle* | 0 (system WebKit) | 0 (system WebKit) |
| **wrapping** | `.app` / `.dmg` / MSI | **N/A** for this hello; `keld-pack` output is in [macOS applications](#macos-applications-2026-12-30-diagnostic) | SwiftUI 96K `.app` / 31,655 B UDZO; AppKit 88K `.app` / 29,774 B UDZO |
| **devtools CLI** | `keld` binary — not an app installer | `keld` | n/a |

`runtime: "none"` budget (≤ 6 MB) = host + wrapping vs Tauri / Native Swift.
`runtime: "bun"` budget (≤ 20 MB) must show Bun as its own lane. The pinned Bun's
compressed package lane is unmeasured; retain any historical version-and-compressor
figure as a diagnostic, never as a packaged-size verdict.

## Spec budgets (architecture 01 §5)

Hello-world, M-series Mac / mid Windows laptop. **CI does not gate these today.**
Regressions > 5% fail the PR once `bench/` lands (KEL-39 parked `bench/` as YAGNI).
Until that gate exists, the latency rows report measurements and attribution;
this scoreboard does not publish a ≤ 300 ms pass/fail label.

| Metric | Budget | Electron lead (KEL-11) | Phase 2 hello |
|---|---|---|---|
| Installer (runtime = bun) | ≤ 20 MB | 85–150 MB | No scored hello. The small app in [macOS applications](#macos-applications-2026-12-30-diagnostic) has a 51 MB disk image, above this budget |
| Installer (runtime = none) | ≤ 6 MB | — | N/A — no `.app` / DMG |
| Cold start → first paint | ≤ 300 ms | 1–3 s | **macOS WK, untraced double-rAF proxy (host-only `--hello` arm: an engine-class diagnostic per architecture 01 §5.1, not the product-census score):** last recorded `--publish` median **342.911 ms** (Keld `5ba4672`, benches recipe [`9e7c83d`](https://github.com/gyldlab/keld-benches/commit/9e7c83d1a5c94a790b2e3ed0a89855e3aed4ab9b); raw JSON not in keld-benches git). **Not** traced-arm beacon 352.211 ms. **Not** gyldlab/keld#10 `PageLoadEvent::Finished`. **Not** RSS. **Windows WebView2 (host-only `--hello` arm, same caveat):** **469 ms** (2026-08-15 direct-COM, [`windows-first-paint-kel65-direct-com.json`](https://github.com/gyldlab/keld-benches/blob/686d1ab632f023488227fcb5e7b44009df899653/windows/bench/windows-first-paint-kel65-direct-com.json) @ [`686d1ab`](https://github.com/gyldlab/keld-benches/commit/686d1ab632f023488227fcb5e7b44009df899653)); architecture 01 §5 records the Chromium controller-creation floor. Measurement only, not a scoreboard pass/fail. |
| Idle RSS, 1 window (host + guardian + Bun; WebKit XPCs excluded) | ≤ 90 MiB | vendor-reported 150–300 MB | **72.6–77.8 MiB** host-only @ Keld `b93ebb6` (host-only diagnostic, not the budget census: no Bun, no guardian, WebKit XPCs excluded; architecture 01 §5.1 scores host + guardian + Bun). Coalition (host+WebKit helpers) is a different column — see Memory |
| kipc small-message p99 | ≤ 100 µs | ~ms-class | **Windows Bun↔Rust diagnostic (KEL-99, 2026-08-23, Keld `1609dbd`):** fresh-process p50 **47.6 µs** / p90 66.3 / p99 **101.6 µs**; warm-cache p50 45.9 / p90 59.3 / p99 **100.5 µs**. 10,000 calls per session, handshake excluded and reported separately; the session used a 25-byte payload (41-byte frame), not the §5.1 small tier (6-byte payload). `publication.eligible` is **false** (1 session vs ≥ 20 required, 10k calls vs 100k, no paired Rust arm, no block-bootstrap CIs, thermal state unverified), so both p99 values sitting marginally over budget are **not** a pass/fail verdict. Raw + result JSON: [`windows/bench/results/ipc-rtt/`](https://github.com/gyldlab/keld-benches/tree/0330d6c37ed38c8529c59e256fb99e5e57a6fd62/windows/bench/results/ipc-rtt) @ [`0330d6c`](https://github.com/gyldlab/keld-benches/commit/0330d6c37ed38c8529c59e256fb99e5e57a6fd62); registry status `diagnostic` @ [`6b99cc9`](https://github.com/gyldlab/keld-benches/commit/6b99cc9). macOS and Linux **unmeasured**. |
| kipc bulk (shm) | ≥ 1 GB/s | n/a | no shm |
| Update patch, 1-line JS | ≤ 50 KB | full installer | no updater |
| `keld dev` cold → window | ≤ 2 s | — | not measured here |

KEL-11 freeze (survey, not this Mac, preserving vendor unit labels): Electron 85–150 MB
/ 150–300 MB RSS / 1–3 s; Tauri 2.5–10 MB / 30–80 MB / 0.2–0.8 s. This-Mac Release
hellos (2026-08-14) fill `vs` Electron/Tauri cells in the **disk and RSS** tables
only. Do not mix Chromium vs WK. Do not mix disk with paint.

## Fairness rules

| Rule | Detail |
|---|---|
| Release only | `just hello` is debug (~5.5M). Never put debug in a `vs` cell. |
| Split lanes | host / runtime / engine-in-bundle / wrapping — never blend. |
| Same engine class | Do not mix WKWebView / Chromium / Skia in one `vs` cell. |
| Host ≠ product | `keld-host --hello` does **not** spawn Bun; no `.app`/DMG. Hello-without-Bun is a host-lane diagnostic. |
| RSS lines | Main-process `ps` and engine helpers (`com.apple.WebKit.*` or Chromium GPU/utility) stay separate. |
| Latency ≠ memory | Untraced double-rAF and idle RSS never share a `vs` cell. Coalition RSS is not paint. |
| Same-protocol `vs` | Same Mac, official Release packages. Blog/Hopp/Youngju citations do **not** fill `vs` cells. |
| Native floor | Swift AppKit/SwiftUI + WKWebView + same `HELLO_HTML`. Not AppKit TextKit / NSTextView. |
| Electrobun RSS | Launcher-only sample is **incomplete** (Bun child unmatched; WebKit GPU/WebContent not up). Not a vs-WK claim. |
| Cite SHA + path | keld-benches rows MUST name an OS-qualified fixture path **and** an immutable commit. `/tmp` JSON is not an immutable cite. |

---

## Latency — untraced double-rAF (not compositor)

**Machine (macOS):** Apple M4, macOS 26.5.1 (25F80), darwin/arm64.

### macOS Keld / Tauri — historical last recorded untraced `--publish` (raw JSON gap)

KEL-64 Swift oracle: one external monotonic clock armed before spawn; loopback
port 0; unique nonce; canonical HTML; nested double-rAF `<img>` beacon on a
focused visible document. **Proxy, not compositor completion.**

AC4
[`c3030d5`](https://github.com/gyldlab/keld-benches/commit/c3030d579b606ac00d3ba9e0fba8f57987a41baa):
reported scores come only from **trace-disabled** arms. The 2026-08-16
interleaved run predates the trace seam, so every arm was untraced.

These are historical last-recorded `--publish` values, not a newly published
score. The missing raw JSON is explicit in the final column and below.

| Arm | Samples | Double-rAF proxy median / p90 | Recipe SHA | Keld source | Raw JSON |
|---|---:|---:|---|---|---|
| **Keld** adapter `--hello` | 11/11 | **342.911 / 393.103 ms** | [`9e7c83d`](https://github.com/gyldlab/keld-benches/commit/9e7c83d1a5c94a790b2e3ed0a89855e3aed4ab9b) | `5ba4672` | **Gap:** not in keld-benches git. Previously recorded on Keld [`4b70435`](https://github.com/gyldlab/keld/commit/4b7043505b84c488aa6213e59ae4c198c01d04e8) / Linear KEL-64 from `/tmp/keld-vs-tauri-20260816d.json` (`--publish` eligible at the time). |
| **Tauri** 2.11.5 | 11/11 | **346.034 / 353.070 ms** | same | n/a (Tauri recipe `9e7c83d`) | same gap |

Same-recipe Keld-only and Tauri-only `--publish` disk/RSS live in the
[Memory](#memory--idle-rss-not-paint) and [Disk](#disk--installer-not-paint)
tables (Keld `dc5dea2` coalition **199,568 KiB**; Tauri-only double-rAF
**378.758 / 749.492 ms** is a different session from the interleaved row
above — not a paint cell against Electron).

**Committed untraced sample after AC4:** none. keld-benches
[`MEASUREMENTS.md`](https://github.com/gyldlab/keld-benches/blob/aae2e12f998ff47805eed38083c624525d87b9a8/MEASUREMENTS.md)
@ [`aae2e12`](https://github.com/gyldlab/keld-benches/commit/aae2e12f998ff47805eed38083c624525d87b9a8)
records the traced attribution decision, not an untraced `--publish` JSON.
The last untraced `--publish` JSON lived at `/tmp/keld-vs-tauri-20260816d.json`
and is **not** in keld-benches. Do not invent a replacement median.

### macOS traced attribution (not a score)

Paired diagnostic, n=11 traced + 11 untraced, Finder-anchored. The **traced**
lane is attribution. File + SHA:

[`macos/keld/hello/kel64-startup-attribution.json`](https://github.com/gyldlab/keld-benches/blob/aae2e12f998ff47805eed38083c624525d87b9a8/macos/keld/hello/kel64-startup-attribution.json)
@ [`aae2e12`](https://github.com/gyldlab/keld-benches/commit/aae2e12f998ff47805eed38083c624525d87b9a8)
(`evidenceKind`: `spec-section-7-paired-diagnostic-not-a-published-score`).
Keld source `59e0987696d874f7f12120d5fc1a7fabe5b79aa7`, recipe
[`258756c`](https://github.com/gyldlab/keld-benches/commit/258756c051fb951590d69d16fbad96f85c605d8b).
Also in `MEASUREMENTS.md` at the same SHA.

| Attribution (traced arm; **not** a score) | Median / p90 | Bounds |
|---|---:|---|
| Keld `webview_built` construction | **149.031 / 168.192 ms** | wry/WebKit webview-construction boundary |
| External valid double-rAF beacon | **352.211 / 392.408 ms** | End-to-end contract on the **traced** arm; not compositor completion; **not** the untraced score |
| Residual after construction | **197.656 / 215.243 ms** | WebKit process/navigation/canonical-page scheduling |

Limitation `external_webkit_scheduling`. Construction does not explain the p90
tail. **No product `keld-wv` window-build optimisation** from this slice.
AC1 [`a5b517c`](https://github.com/gyldlab/keld-benches/commit/a5b517c281da5555dcf7d310151af105ce589d02),
AC4 [`c3030d5`](https://github.com/gyldlab/keld-benches/commit/c3030d579b606ac00d3ba9e0fba8f57987a41baa),
AC6 [`aae2e12`](https://github.com/gyldlab/keld-benches/commit/aae2e12f998ff47805eed38083c624525d87b9a8).

### macOS diagnostic reruns (not publish-eligible)

Valid samples under the same beacon contract, **not** publication-eligible
(dirty public Wails `Assets.car` and unbound competitor provenance). Raw JSON
lived under `/tmp` and is **not** in keld-benches git. Fixture/harness
[`495ae15`](https://github.com/gyldlab/keld-benches/commit/495ae156604a14e33b485ca4a6c5e967c2be35ba).
**Not** a warmed-session league table. **Do not** mix the Chromium row into a
WK `vs` cell.

WKWebView-class arms (2026-08-17 sequential, Finder-anchored):

| Framework | Valid samples | Double-rAF median / p90 | Coalition RSS median / p90 (memory, not paint) |
|---|---:|---:|---:|
| Keld adapter (`--hello`) | 11/11 | **351.717 / 765.689 ms** | **200,464 / 201,024 KiB** |
| Tauri 2.11.5 | 11/11 | **361.355 / 732.112 ms** | **204,800 / 205,280 KiB** |
| Wails v3.0.0-beta.8 | 11/11 | **341.356 / 366.036 ms** | **207,136 / 207,648 KiB** |
| Neutralino 6.9.0 (stock) | 0/11 | not reportable | not reportable — window key without WKWebView first responder |
| Neutralino 6.9.0 + local focus patch | 11/11 | **595.975 / 625.097 ms** | **206,976 / 207,216 KiB** — patched-runtime proof, not stock |
| Electrobun 1.18.1 | 11/11 | **709.551 / 732.686 ms** | **311,312 / 311,840 KiB** |

Chromium-class arms (same session, **different engine** — not vs-WK):

| Framework | Valid samples | Double-rAF median / p90 | Coalition RSS median / p90 |
|---|---:|---:|---:|
| Electron 43.4.0 | 11/11 | **276.784 / 295.568 ms** | **373,104 / 373,296 KiB** |
| NW.js 0.114.1 | 11/11 | **425.380 / 442.879 ms** | **682,304 / 682,848 KiB** |

Earlier 2026-08-16 competitor extension @ recipe
[`91fd3e66b402cb9e4ba79133dc68a270011444c6`](https://github.com/gyldlab/keld-benches/commit/91fd3e66b402cb9e4ba79133dc68a270011444c6): Wails
11/11, median **340.984 / 353.263 ms**, coalition **206,976 / 207,776 KiB**.
NW.js / stock Neutralino / Electrobun / Electron were fail-closed that day
(not slow scores). `/tmp` JSON; not in git.

### Windows first paint (WebView2 — not macOS WK)

Current session for architecture 01 §5 on Windows: 2026-08-15 direct-COM A/B,
median of 7, committed JSON.

| Stack | first paint | Cite |
|---|---:|---|
| **Keld** `39be9cc` direct COM | **469 ms** | [`windows-first-paint-kel65-direct-com.json`](https://github.com/gyldlab/keld-benches/blob/686d1ab632f023488227fcb5e7b44009df899653/windows/bench/windows-first-paint-kel65-direct-com.json) @ [`686d1ab`](https://github.com/gyldlab/keld-benches/commit/686d1ab632f023488227fcb5e7b44009df899653); also `MEASUREMENTS.md` |
| Tauri 2.11.5 (same session) | 479 ms | same files |
| Electron 43.4.0 (same session) | 275 ms | same files |
| Keld wry baseline `137633f` | 467 ms | [`windows-first-paint-kel65-baseline.json`](https://github.com/gyldlab/keld-benches/blob/686d1ab632f023488227fcb5e7b44009df899653/windows/bench/windows-first-paint-kel65-baseline.json) |

This is a measurement row, not a ≤ 300 ms pass/fail label. Architecture 01 §5
records the WebView2 controller-creation floor. Titled `HWND` is **not** this
metric. Historical Windows sessions (906 ms ad-hoc, 1,289 ms, 573 ms) are superseded; see
[Windows measured rows](#windows-measured-rows-2026-08-13) below. Do not
compare Windows WebView2 paint to macOS WK paint.

---

## Memory — idle RSS (not paint)

**Machine:** Apple M4, macOS 26.5.1 (25F80), darwin/arm64.

### Host-only `ps` (Phase 2 hello)

Keld `b93ebb6e0fb557b20ae312f155f3a33713212ccf`, release `keld-host --hello`,
no Bun. Method: `ps -o rss=` after the window is up. WebKit XPCs (`ppid=1`)
are **not** in the host figure.

| Stack | Main RSS | Helpers (not in main) | vs ≤ 90 MiB | Cite |
|---|---:|---|---|---|
| **Keld** host-only | **79,616 then 74,304 KiB (72.6–77.8 MiB)** | WebKit XPCs ~70 MiB extra (`phys_footprint` autopsy) | n/a — host-only diagnostic, not the architecture 01 §5.1 census (XPCs excluded; no Bun; no guardian) | this repo @ `b93ebb6` |
| Keld debug `just hello` | 73,184 then 70,752 KiB | — | not a `vs` | debug |
| Tauri 2.11.5 main | **102,896 KB (~100.5 MiB)** | WebKit XPCs **80,560 KB** | n/a (not a keld process sum) | [`MEASUREMENTS.md`](https://github.com/gyldlab/keld-benches/blob/0308d55f628797067985247000b30b43ea00cba1/MEASUREMENTS.md) @ [`0308d55`](https://github.com/gyldlab/keld-benches/commit/0308d55f628797067985247000b30b43ea00cba1) [`macos/tauri/hello`](https://github.com/gyldlab/keld-benches/tree/0308d55f628797067985247000b30b43ea00cba1/macos/tauri/hello) |
| Wails v3.0.0-beta.8 main | **95,648 KB (~93.4 MiB)** | WebKit XPCs **73,760 KB** | n/a | same SHA [`macos/wails/hello`](https://github.com/gyldlab/keld-benches/tree/0308d55f628797067985247000b30b43ea00cba1/macos/wails/hello) |
| Neutralino 6.9.0 main | **86,336 KB (~84.3 MiB)** | WebKit XPCs **81,200 KB** | n/a | same SHA [`macos/neutralino/hello`](https://github.com/gyldlab/keld-benches/tree/0308d55f628797067985247000b30b43ea00cba1/macos/neutralino/hello) |
| SwiftUI + WK main | **101,168 KB (~98.8 MiB)** | WebKit XPCs extra | n/a | same-day native floor; benches [`macos/swift/swiftui-wk`](https://github.com/gyldlab/keld-benches/tree/646be7972706158ff744a1cb33547eddfe127445/macos/swift/swiftui-wk) @ [`646be79`](https://github.com/gyldlab/keld-benches/commit/646be7972706158ff744a1cb33547eddfe127445) |
| AppKit + WK main | **97,344 KB (~95.1 MiB)** | WebKit XPCs extra | n/a | [`macos/swift/appkit-wk`](https://github.com/gyldlab/keld-benches/tree/646be7972706158ff744a1cb33547eddfe127445/macos/swift/appkit-wk) @ `646be79` |
| Electron 43.4.0 main | **138,064 KB (~134.8 MiB)** | GPU 79,760 + util 40,384 + renderer 84,640 KB | **not same engine** | [`macos/electron/hello`](https://github.com/gyldlab/keld-benches/tree/0308d55f628797067985247000b30b43ea00cba1/macos/electron/hello) @ `0308d55` |
| NW.js 0.114.1 main | **205,776 KB (~201 MiB)** | Chromium helpers **386,880 KB** | **not same engine** | [`macos/nwjs/hello`](https://github.com/gyldlab/keld-benches/tree/0308d55f628797067985247000b30b43ea00cba1/macos/nwjs/hello) @ `0308d55` |
| Electrobun 1.18.1 launcher | **72,032 KB** | Networking 17,328 KB only; Bun + GPU/WebContent **not up** | **incomplete — not vs-WK** | [`macos/electrobun/hello`](https://github.com/gyldlab/keld-benches/tree/0308d55f628797067985247000b30b43ea00cba1/macos/electrobun/hello) @ `0308d55` |

`0308d55` competitor rows are **disk/RSS (memory), not paint.** Swift RSS used
`WKNavigationDelegate.didFinish` as a settle signal for `ps`; that is still
not KEL-64 first paint.

### Coalition RSS (KEL-64, host + WebKit helpers) — non-publishable diagnostics

Different contract from host-only `ps`. Not comparable to 72.6–77.8 MiB.
Not paint. These rows are explicitly **non-publishable diagnostics** because
their raw JSON lived only under `/tmp` and cannot satisfy the immutable
SHA-plus-path rule.

| Arm | Samples | Coalition RSS median (min–max) | Recipe |
|---|---:|---:|---|
| Keld adapter (Keld-only `--publish`) | 11/11 | **199,568 KiB** (196,080–200,368) | `9e7c83d`, Keld `dc5dea2` |
| Keld adapter (interleaved `--publish`) | 11/11 | **199,968 KiB** (196,496–200,480) | `9e7c83d`, Keld `5ba4672` |
| Tauri-only `--publish` | 11/11 | **204,624 KiB** (203,744–207,840) | `9e7c83d` |
| Tauri interleaved `--publish` | 11/11 | **205,024 KiB** (199,264–206,032) | `9e7c83d` |

Raw JSON for these coalition rows was `/tmp`; not in keld-benches git. Recorded
on Keld [`4b70435`](https://github.com/gyldlab/keld/commit/4b7043505b84c488aa6213e59ae4c198c01d04e8).

### Windows paired MEM-IDLE (WebView2 — not macOS WK)

**Machine:** Windows 11 build 26200, AMD Ryzen 7 5800H, on AC. WebView2
Evergreen 151.0.4129.107. Keld [`2a8e8a4`](https://github.com/gyldlab/keld/commit/2a8e8a49fc4b253594861389e42aa973da164cfb),
Tauri 2.11.5, Bun 1.4.0, rustc 1.97.1.

The first **paired** measurement in this repository's history: 30 rounds,
round-major randomized interleaving (seed 202608252), each round running each
arm exactly once with the order within the round shuffled. That stops a
session-scale trend accumulating on one arm and stops either arm systematically
taking the first slot; it does **not** eliminate drift. Within a round the
second arm is still measured about one launch later, and shuffling randomizes
*which* arm that is rather than removing the gap. The claim is reduced
systematic order bias, not an absence of within-session drift. Both arms are handed the byte-identical 225-byte canonical page
(`26f6ad05…`), verified by extracting the embedded page from the Tauri artifact
the document cites rather than by trusting the build. Not comparable to the
macOS WK rows above: different engine, different counter, different machine.

| Arm | Scored host working set (median) | Min | Max | Cite |
|---|---:|---:|---:|---|
| **Keld** `keld dev` host | **22,788 KiB (22.3 MiB)** | 22,680 | 22,888 | [result document](https://github.com/gyldlab/keld-benches/blob/b30d145e400b382240d573bf6a14a0bc3f0bd040/windows/bench/results/mem-idle/2026-08-25.kel25-windows-keld-vs-tauri-canonical-30.fresh-process.json) @ [`b30d145`](https://github.com/gyldlab/keld-benches/commit/b30d145e400b382240d573bf6a14a0bc3f0bd040) |
| Tauri 2.11.5 host | **26,856 KiB (26.2 MiB)** | 26,732 | 27,008 | same document |

Paired percentile bootstrap over rounds, 10,000 resamples, resampling whole
rounds to preserve pairing: **median ratio 0.8484, CI95 [0.846864, 0.849548],
verdict PASS** — the Keld host process is ~15.2% smaller, and the interval
excludes 1.0. `publication.eligible` is **true**: zero blocking reasons. Under
architecture 01 §5.1 (2026-09-08) this host-to-host comparison is a host-lane
diagnostic; the scored census is host + supervised children, which this session
reports below as the non-reproducing sum.

**Host-to-host only — this is not a total-footprint claim.** The Keld arm
additionally runs application JavaScript in a supervised Bun child over
authenticated kipc; the Tauri fixture backend is `tauri::Builder::default().run()`
and runs no application JavaScript at all. Host + Bun child is recorded per run
as a diagnostic at a median of **73,620 KiB (71.9 MiB)** and is deliberately
excluded from the comparison. Despite the harness naming that field for the sum
of Keld processes, it is host + runtime only; the historical `keld dev` process
tree also included `conhost.exe`, a dev-loop helper excluded from the current
shipped-product census. The next subsection records that historical tree
diagnostic. The six WebView2 engine processes (**329,138 KiB** median) are
excluded from both arms, mirroring how the macOS rows exclude WebKit XPCs.

**The scored comparison replicates; the process-sum does not.** The session
above was repeated on 2026-08-26 under a matched protocol — 30 rounds, the same
seed, the same canonical payload, the same sha-verified `keld.exe`
(`b7f1e703…`), the same fixture tree, AC power — plus two shorter sessions. Across
all four:

| quantity | 2026-08-25 | 2026-08-26 (30r) | cross-session |
|---|---:|---:|---|
| **Keld host WS** — the scored value | 22,788 KiB | 22,754 KiB | **1.00×** |
| **Tauri host WS** — the baseline | 26,856 KiB | 26,848 KiB | **1.00×** |
| `conhost.exe` | 10,146 KiB | 10,144 KiB | **1.00×** |
| Bun child **private bytes** | 89,016 KiB | 88,916 KiB | **1.00×** |
| Bun child **working set** | 50,828 KiB | 22,968 KiB | **2.22×** |

**The headline replicated: median paired ratio 0.848386 then, 0.847364 now.**
Everything the comparison depends on reproduces. One diagnostic does not.

**The historical `keld dev` process-tree sum is therefore not a stable figure.** It
is 83,772 KiB in the published session and 55,858 KiB in the matched repeat.
Architecture 01 §5.1 now fixes the target at 90 MiB (92,160 KiB), but this
diagnostic is not the shipped-product census and its resident sum is not
reproducible. It is therefore **INCONCLUSIVE**, not a pass or a fail. Two further
sessions on 2026-08-26 landed at 55,832 and 55,876 KiB, so the published session
is the outlier of four. No single-session sum belongs in a budget verdict, and
this document gives none.

| Keld process | Working set | Private bytes |
|---|---:|---:|
| host | 22,788 KiB (reproduces) | 3,920 KiB (reproduces) |
| supervised Bun child | 50,828 KiB → 22,968 KiB (**2.22×**) | 89,016 KiB (reproduces) |
| `conhost.exe` | 10,146 KiB (reproduces) | not recorded |

Each sum above is the median of the per-run totals, which is what the harness
emits as `keld_processes_ws_kib`. It differs by ~10 KiB from adding the working-set
column, because a median of sums is not a sum of medians.

**What was ruled out.** The binary is byte-identical to the one the published
document cites; `windows/keld/hello/` is unchanged since that commit and carries
no `node_modules`; the canonical payload makes no difference (22,972 KiB with it,
22,896 KiB without); and the Bun child's working set is flat within a run —
tracked once per second for 20 s it moved 22,868 → 22,928 KiB, so this is not a
capture-time artefact. Within each session the spread is under 0.2%. The cause
is not established; what is established is that it is not in the measured system.

**The target names the counter that does not reproduce here.** Architecture 01 §5
budgets idle RSS, and RSS is the working set — an OS residency decision, not a
property of the program. On this evidence private bytes is the reproducible
counter for the Bun child and the working set is not. That was an input to the
spec decision, not a change to it. Architecture 01 §5.1 (2026-09-08) has since
ruled: the resident set stays the scored counter, the private counter is a
mandatory diagnostic, and a keld-owned resident sum that does not reproduce
across otherwise matched sessions in the same cache class is `INCONCLUSIVE`, not
a pass — which is exactly the state this diagnostic describes.

**Why the asymmetry in the third process is real.** No binary in `crates/` sets
`#![windows_subsystem = "windows"]`, so every Keld executable is console
subsystem and Windows attaches a `conhost.exe`; the Tauri fixture sets
`windows_subsystem = "windows"` for release builds, so it has none — 0 KiB in
30 of 30 Tauri samples in every session measured. Confirmed by direct
observation of a live `keld dev` tree and by the PE subsystem byte: `keld.exe`
and `keld-host.exe` are `CONSOLE (3)`, `tauri-hello.exe` is `GUI (2)`.

**The conhost measured here is `keld.exe`'s, not the shipping host's.** The Keld
arm runs `keld dev`, and at that session's Keld `2a8e8a4` `keld dev` did not spawn
`keld-host` — it *was* the host process. Historical: since PR #122 (2026-08-31)
Windows `keld dev` stages and launches a no-flag `keld-host` that owns the
window (macOS did so from PR #111, 2026-08-29). A terminal tool having a console
is correct, so this is not a product defect; it is a concrete consequence of the
scope mismatch this document already discloses, a dev CLI flow measured against
a packaged release exe. `keld-host`
being console subsystem is a separate, forward-looking product question, and it
is **not** what was measured here.

**The scored host-to-host comparison is unaffected by any of it.** The headline
scores each arm's native host process, read directly from the host PID rather than
from the descendant walk. `conhost.exe` is neither arm's host, and both arms' host
values reproduce at 1.00× across four sessions. The six WebView2 engine processes
(329,138 KiB) are excluded from every column above, as architecture 01 §5.1 now
requires for the Keld budget census.

This is a historical `keld dev` diagnostic, not a product-budget verdict. It
demonstrates that the measured resident sum is non-reproducible; it does not show
that the shipped census passes or fails ≤ 90 MiB. A claim about the idle-RSS target
needs a reproducible product census in one cache class, with the engine coalition
and private footprint reported separately.

**A working set is not comparable across sessions.** An earlier session on this
machine recorded that host+Bun diagnostic at 48,688 KiB, but its
`runtime_private_kib` was 88,918 against this session's 89,016 — flat — with one
runtime process in both. Private bytes is the allocation-side counter and did not
move; only residency did. Working set tracks system memory pressure as well as
the program, which is exactly why the headline is paired **within** a round
(both arms measured seconds apart under the same pressure) and why no working-set
number here may be quoted against a different document.

**The session was not uniformly nominal.** The fixed-work thermal gate after
round 20 measured ratio 1.1132 against a 1.05 band, idled the machine 63.6 s,
and re-probed at 0.9729 before continuing; rounds 21–30 ran after that recovery.
Both boundary probes were nominal (1.0202 start, 0.9655 end) and neither was
`reference_suspect`. Every probe ratio is citable from the raw session record
the emitter writes alongside the document. Temperature is recorded as context
only and is **not** the decision variable: idle sweeps on this machine ranged
70–91 °C and the opening probe read 82 °C while running nominal.

Fixtures: [`windows/keld/hello`](https://github.com/gyldlab/keld-benches/tree/b30d145e400b382240d573bf6a14a0bc3f0bd040/windows/keld/hello) and
[`windows/tauri/hello`](https://github.com/gyldlab/keld-benches/tree/b30d145e400b382240d573bf6a14a0bc3f0bd040/windows/tauri/hello).
Narrative and caveats:
[`MEASUREMENTS.md`](https://github.com/gyldlab/keld-benches/blob/b30d145e400b382240d573bf6a14a0bc3f0bd040/MEASUREMENTS.md) @ [`b30d145`](https://github.com/gyldlab/keld-benches/commit/b30d145e400b382240d573bf6a14a0bc3f0bd040).

That document's `session.notes` still carries the stronger wording this section
just qualified. It is corrected at its source (the emitter) but the document is
deliberately not re-emitted: `environment.power.ac_power` was sampled at
emission rather than during the session, so re-emitting today would write a
false power claim into it. The corrected sentence lands with the next
measurement. Both are recorded in
[`CORRECTIONS.md`](https://github.com/gyldlab/keld-benches/blob/main/windows/bench/results/CORRECTIONS.md).

macOS and Linux MEM-IDLE remain **unmeasured**; KEL-25 is not complete on the
strength of this row.

---

## Disk / installer (not paint)

Same machine as the RSS table. Competitor hellos 2026-08-14,
[`0308d55`](https://github.com/gyldlab/keld-benches/commit/0308d55f628797067985247000b30b43ea00cba1)
[`MEASUREMENTS.md`](https://github.com/gyldlab/keld-benches/blob/0308d55f628797067985247000b30b43ea00cba1/MEASUREMENTS.md).
Keld host `b93ebb6`. Electron/NW.js = Chromium **disk** ceiling; Native Swift =
WK wrapping floor. Flutter = Skia (do not put on the WK floor).

| Stack | Lane | Disk / bytes | Engine | Runtime | Conf. | Cite |
|---|---|---|---|---|---|---|
| **Keld** `b93ebb6` | **host** Mach-O | **1,010,464 B (987K)** | system WKWebView | **none** | **high** | `cargo build --release -p keld-host`; `stat`. No `.app` / DMG. |
| Keld | host | 5,793,368 B | same | none | high | **debug** `just hello` — not for `vs`. |
| Keld | cli | 2,531,600 B | n/a | n/a | high | `keld` binary — devtools, not an installer. |
| Keld | create hello source | 1,316 B | n/a | n/a | high | embedded template; no `node_modules`. |
| Keld KEL-64 adapter `.app` | wrapping diagnostic | **1,043,880 B** file sum / 1,024K `du` | system WKWebView | none | high | oracle artifact @ `9e7c83d`; no Bun. |
| **Electron** 43.4.0 | zip + wrapping | zip **122,121,746 B**; `.app` **288,448,512 B** | Chromium (in zip) | Node (in zip) | **high** | [`macos/electron/hello`](https://github.com/gyldlab/keld-benches/tree/0308d55f628797067985247000b30b43ea00cba1/macos/electron/hello) @ `0308d55`. Forge did not write `out/`; weighed official zip via ditto. **Not** `electron .`. **Not** a vs-WK paint cell. |
| **Tauri** 2.11.5 | wrapping | `.app` **8,265,728 B**; exe **8,153,472 B**; DMG **2,910,772 B** | system WKWebView | none | **high** | [`macos/tauri/hello`](https://github.com/gyldlab/keld-benches/tree/0308d55f628797067985247000b30b43ea00cba1/macos/tauri/hello) @ `0308d55`. KEL-64 recipe artifact **8,292,272 B** file sum @ `9e7c83d`. |
| **Wails** v3.0.0-beta.8 | wrapping | `.app` **9,818,112 B**; exe **8,271,424 B**; UDZO **5,320,599 B** | system WKWebView | none (Go in binary) | **high** | [`macos/wails/hello`](https://github.com/gyldlab/keld-benches/tree/0308d55f628797067985247000b30b43ea00cba1/macos/wails/hello) @ `0308d55`. |
| **Neutralino** 6.9.0 | wrapping | wrapped `.app` **2,953,216 B**; UDZO **1,322,015 B** | system WKWebView | none | **high** | [`macos/neutralino/hello`](https://github.com/gyldlab/keld-benches/tree/0308d55f628797067985247000b30b43ea00cba1/macos/neutralino/hello) @ `0308d55`. `--macos-bundle` only renames the Mach-O. |
| **NW.js** 0.114.1 | zip + wrapping | zip **169,495,010 B**; `.app` **410,271,744 B** | Chromium | Node | **high** | [`macos/nwjs/hello`](https://github.com/gyldlab/keld-benches/tree/0308d55f628797067985247000b30b43ea00cba1/macos/nwjs/hello) @ `0308d55`. Runtime zip not in git. |
| **Electrobun** 1.18.1 | wrapping vs runtime | wrapped `.app` **18,710,528 B**; zstd **18,514,771 B**; extracted **42,360,832 B** (Bun **32,287,232 B**) | system webview | **Bun** | high (disk) | [`macos/electrobun/hello`](https://github.com/gyldlab/keld-benches/tree/0308d55f628797067985247000b30b43ea00cba1/macos/electrobun/hello) @ `0308d55`. `bundleCEF: false`. |
| **Native Swift** SwiftUI + WK | host + wrapping | **96K** `du` / **92,740 B** file sum; exe **89,696 B**; DMG **31,655 B** | WKWebView | none | **high** | `swiftc -O`; [`macos/swift/swiftui-wk`](https://github.com/gyldlab/keld-benches/tree/646be7972706158ff744a1cb33547eddfe127445/macos/swift/swiftui-wk) @ `646be79`. |
| **Native Swift** AppKit + WK | host + wrapping | **88K** `du` / **80,976 B** file sum; exe **77,936 B**; DMG **29,774 B** | WKWebView | none | **high** | Closest floor to wry NSWindow+WKWebView. [`macos/swift/appkit-wk`](https://github.com/gyldlab/keld-benches/tree/646be7972706158ff744a1cb33547eddfe127445/macos/swift/appkit-wk) @ `646be79`. |
| Flutter macOS | — | unmeasured (survey) | **Skia — not a webview** | Dart | low | Do not put on the WKWebView floor. |

Host-lane `vs` (exe-to-exe, not wrapping, not Chromium zip): Keld 1,010,464 B
vs Swift AppKit 77,936 B vs SwiftUI 89,696 B. Tauri `.app` 8,265,728 B and
Electron `.app` 288,448,512 B are **other lanes**.

**Do not misread:**

| Trap | Why it lies |
|---|---|
| Bare Mach-O vs `.app` vs zip vs zstd/DMG | Different lanes. |
| Host-only RSS vs engine-inclusive / coalition | Keld 72.6–77.8 MiB is host process only; KEL-64 coalition ~200,000 KiB includes WebKit helpers. |
| RSS as ≤ 300 ms paint | Memory is not paint. |
| Vendor RSS that omits WebKit | Wails vendor ~10 MB is Go-side; this-Mac Wails main is 95,648 KB plus 73,760 KB XPCs. |
| Compressed download vs unpacked `.app` | Electrobun zstd 18,514,771 vs wrapped 18,710,528 vs extracted 42,360,832; Electron zip 122,121,746 vs `.app` 288,448,512. |
| Tiny Swift `.app` vs future Keld installer | 88–96K because WebKit is system. Packed Keld adds Bun. |
| Swift exe vs Keld Mach-O vs Swift `.app` | Compare exe-to-exe (89,696 / 77,936 vs 1,010,464). |
| Electrobun launcher RSS vs Tauri/Wails | 72,032 KB is incomplete; Bun child and WebKit GPU/WebContent were not up. |
| Neutralino `--macos-bundle` vs wrapped `.app` | Official dist name is a renamed Mach-O. Weighed wrapped `.app` 2,953,216 B. |
| Chromium disk vs WK paint | Different metrics and different engines. |

### Still waiting

| Item | Why |
|---|---|
| Electrobun complete RSS @ `0308d55` | Launcher 72,032 KB only; Bun child + WebKit GPU/WebContent not enumerated |
| Committed untraced macOS `--publish` JSON | Last untraced median 342.911 ms is a Keld-scoreboard/Linear record; not a file in keld-benches after AC4 |
| First-paint measurement evidence | Windows **469 ms** (JSON @ `686d1ab`). macOS last recorded untraced proxy **342.911 ms**; traced beacon **352.211 ms** is not that score. Construction ~149 ms vs traced beacon ~352 ms is residual WebKit, not a `keld-wv` build target. Do not use gyldlab/keld#10 `PageLoadEvent::Finished`. Linux has a live backend and an Xvfb/`xdotool` attachment smoke after the `default_vbox` fix, but no first-paint measurement. No ≤ 300 ms pass/fail label until the gate exists. |
| kipc p99 (macOS/Linux) / shm / update patch | Windows kipc p99 has a committed diagnostic (KEL-99 @ `0330d6c`); macOS and Linux have none. Still no shm lane, no updater, no `bench/` crate |
| CI > 5% regression gate | Architecture 01 §5 once `bench/` lands (KEL-39) |
| Windows / Linux competitor hellos | keld-benches stubs; not this machine |
| Six-framework notes-app bench | Guard-on-IPC (KEL-69) and host `fs.read`/`fs.write` (KEL-71) landed, but the separate bench epic has not started. |

## Byte / RSS autopsy

Same SHA (`b93ebb6`). `nm` split used an unstripped rebuild; shipped host is
`strip = "symbols"`. `bloaty` / `cargo-bloat` were not installed.

**987K vs 78K is static Rust + tao/wry + URL, not Keld logic.** Own crates are
~2% of `__text`. This hello has no Bun and no installer. Diagnostic disk
images of packed applications are in
[macOS applications](#macos-applications-2026-12-30-diagnostic).

| | Keld release host | Swift AppKit exe | Ratio |
|---|---:|---:|---|
| File | 1,010,464 B | 77,936 B | ~13× |
| `__text` | 645,464 B | 1,816 B | ~355× |

| `__text` owner | Share | Notes |
|---|---:|---|
| Rust `std` / panic backtrace (`gimli`, `addr2line`, `rustc_demangle`) | ~51% | `panic = "abort"` on; default hook still pulls DWARF symbolizer |
| tao + wry + objc2 | ~29% | Full window toolkit |
| `url` / `idna` / `icu_*` | ~15% | wry navigation / `with_html` |
| **`keld_host` + `keld_core` + `keld_wv`** | **~2%** | Hello + error strings |

| Metric | Keld | Swift AppKit | Read as |
|---|---|---|---|
| Host `ps -o rss=` | ~76 MiB | ~89–97 MiB | Shared-library TEXT **counts**. Scoreboard “Keld lower.” |
| Host `phys_footprint` | ~27 MB | ~30 MB | Owned dirty. Gap is accounting, not a WebKit win; a historical quotation, not a Keld budget unit (unsourced, no raw path). |
| WebKit XPCs (WebContent + GPU + Networking) | ~70 MiB | ~70 MiB | `ppid=1`; not in host RSS; not a keld process |

Architecture 01 §5's Keld-owned census can pass while engine-inclusive idle does
not. The historical empty-Bun observation is not a reproducible floor, so it
cannot establish whether host + Bun meets ≤90 MiB before application JS heap;
XPCs remain a separate diagnostic.

Real disk cuts (do not destroy a unique): strip panic backtrace stack; stop
compiling wry surfaces hello never uses; `lto = "fat"` is marginal. An objc2
rewrite does **not** reach 78K — Rust `std` stays statically linked
(`decisions.md` §2, §11).

## Win conditions

Product to beat: Electron’s *architecture* (privileged JS in-process + shipped
Chromium). Not Swift’s 78 KB exe. Not Flutter Skia. Not Neutralino’s empty shell.
Four uniques only — no fifth.

| # | Lane | Score | Why |
|---|---|---|---|
| 1 | Host Mach-O vs Swift AppKit+WK (77,936 B / 88K `.app`) | **cannot win honestly** | Swift dylibs OS frameworks; Rust statically links libstd. 987K vs 78K is that fact. |
| 2 | Idle RSS vs Swift ~95 MiB / Tauri 102,896 KiB / Wails 95,648 KiB / Neutralino 86,336 KiB (WK mains); Electron 138,064 KiB Chromium main | **unmeasured — blocked on the product census** | Host-only 72.6–77.8 MiB sits below those WK mains, but it is a host-only diagnostic, not the architecture 01 §5.1 census (no Bun, no guardian, no XPCs). **Not** a claim against Electron. **Not** a first-paint claim. Electrobun 72,032 KiB launcher is incomplete. **host+Bun was measured on Windows/WebView2 and did not reproduce** (see Memory § Windows paired MEM-IDLE): the historical `keld dev` process-tree diagnostic read 81.8 MiB in one session and 54.5 MiB in three others under a matched protocol and a sha-identical binary, because the Bun child's working set swings 2.22× while its private bytes does not move. Under §5.1 this is INCONCLUSIVE, not a product score. The macOS host+Bun product census remains unmeasured. |
| 3 | Installer no-Bun (≤6 MB) vs Tauri / Neutralino | **can win with work** vs Tauri | Host already 987K. Pack `.app`/DMG vs this-Mac Tauri `.app` 8,265,728 / DMG 2,910,772. **Cannot** claim smallest shell vs Swift 88K / Neutralino wrapped `.app` 2,953,216. |
| 4 | Installer **with Bun** (≤20 MB) vs Electrobun / Electron | **can win with work** vs Electron | gzip-9 Bun alone is over 20 MB; zstd-19 = 16,838,595 for Bun alone — no scored hello installer. A diagnostic small app is a 51 MB disk image ([macOS applications](#macos-applications-2026-12-30-diagnostic)). This-Mac Electrobun zstd 18,514,771 (extracted 42,360,832; bundled Bun 32,287,232) is the compressed Bun-class ceiling to beat once packed. Electron zip 122,121,746 / `.app` 288,448,512. |
| 5 | Cold start first paint (architecture target ≤300 ms) | **measurement only — no current gate** | Windows JSON @ `686d1ab`: Keld **469 ms** vs Tauri 479; Electron 275; floor is Chromium boot inside `CreateCoreWebView2Controller`. macOS: KEL-64 **untraced** double-rAF proxy **342.911 ms** (recipe `9e7c83d`; JSON not in benches git). Traced construction **149.031 ms** vs traced beacon **352.211 ms** @ `aae2e12` is residual WebKit (`external_webkit_scheduling`), **not** a paint score and **not** a `keld-wv` rewrite. Do not use gyldlab/keld#10 `PageLoadEvent::Finished`. Do not use RSS. |
| 6 | Chromium-complete web platform **and** beat Electron on disk | **cannot win honestly** | Chromium *is* the disk (this-Mac Electron `.app` 288,448,512; NW.js `.app` 410,271,744). Spec 01 §6: no CEF-by-default. |
| 7 | Default-deny / crash isolation / zero ambient OS authority | **can win with work** | The product bet (architecture 01 §1). Specified, not enforced on hello. |
| 8 | Flutter Skia hello | **cannot win honestly** | Different engine. Spec 01 §6: not a UI toolkit. |

Zero lanes are **already winning** as a public claim. Host-only RSS vs Swift/Tauri
is a labeled diagnostic, not a launch tweet.

**Open package question:** the 20 MB target is for the complete compressed
`runtime = bun` download; no package has been produced at the pinned Bun. Historical
version-and-compressor observations are diagnostic only, so neither host trimming nor
a runtime rewrite can claim to settle this lane.

**Refuse:** CEF-by-default; drop Bun to win installer; count hello-without-Bun as
the product; mix WK/Chromium/Skia in one `vs`; debug 5.5M in `vs`; time-to-RSS,
time-to-titled-`HWND`, or wry `PageLoadEvent::Finished` (gyldlab/keld#10) as first
paint; fill `vs` from blog citations; treat Electrobun launcher RSS as vs-WK;
fake `bench/` CI; treat traced-arm construction or traced-arm beacon as a paint
score; claim ≤300 ms pass/fail from RSS or from PR #10.

## Related

Fixtures are public and OS-first (`{macos|windows|linux}/<framework>/...`).
Cite the path **and** an immutable SHA — not only `main`. Not in this monorepo.

- Competitor hellos (disk/RSS, **not** paint) @ [`0308d55`](https://github.com/gyldlab/keld-benches/commit/0308d55f628797067985247000b30b43ea00cba1) ([MEASUREMENTS.md](https://github.com/gyldlab/keld-benches/blob/0308d55f628797067985247000b30b43ea00cba1/MEASUREMENTS.md)): [`macos/electron/hello`](https://github.com/gyldlab/keld-benches/tree/0308d55f628797067985247000b30b43ea00cba1/macos/electron/hello), [`macos/tauri/hello`](https://github.com/gyldlab/keld-benches/tree/0308d55f628797067985247000b30b43ea00cba1/macos/tauri/hello), [`macos/neutralino/hello`](https://github.com/gyldlab/keld-benches/tree/0308d55f628797067985247000b30b43ea00cba1/macos/neutralino/hello), [`macos/wails/hello`](https://github.com/gyldlab/keld-benches/tree/0308d55f628797067985247000b30b43ea00cba1/macos/wails/hello), [`macos/nwjs/hello`](https://github.com/gyldlab/keld-benches/tree/0308d55f628797067985247000b30b43ea00cba1/macos/nwjs/hello), [`macos/electrobun/hello`](https://github.com/gyldlab/keld-benches/tree/0308d55f628797067985247000b30b43ea00cba1/macos/electrobun/hello)
- KEL-64 macOS oracle + recipes @ [`9e7c83d`](https://github.com/gyldlab/keld-benches/commit/9e7c83d1a5c94a790b2e3ed0a89855e3aed4ab9b): [`macos/harness`](https://github.com/gyldlab/keld-benches/tree/9e7c83d1a5c94a790b2e3ed0a89855e3aed4ab9b/macos/harness), [`macos/keld/hello`](https://github.com/gyldlab/keld-benches/tree/9e7c83d1a5c94a790b2e3ed0a89855e3aed4ab9b/macos/keld/hello), [`macos/tauri/hello`](https://github.com/gyldlab/keld-benches/tree/9e7c83d1a5c94a790b2e3ed0a89855e3aed4ab9b/macos/tauri/hello)
- KEL-64 attribution fixture [`macos/keld/hello`](https://github.com/gyldlab/keld-benches/tree/aae2e12f998ff47805eed38083c624525d87b9a8/macos/keld/hello): AC1 [`a5b517c`](https://github.com/gyldlab/keld-benches/commit/a5b517c281da5555dcf7d310151af105ce589d02), AC4 [`c3030d5`](https://github.com/gyldlab/keld-benches/commit/c3030d579b606ac00d3ba9e0fba8f57987a41baa), AC6 [`aae2e12`](https://github.com/gyldlab/keld-benches/commit/aae2e12f998ff47805eed38083c624525d87b9a8); JSON [`kel64-startup-attribution.json`](https://github.com/gyldlab/keld-benches/blob/aae2e12f998ff47805eed38083c624525d87b9a8/macos/keld/hello/kel64-startup-attribution.json)
- Native Swift @ [`646be79`](https://github.com/gyldlab/keld-benches/commit/646be7972706158ff744a1cb33547eddfe127445): [`macos/swift/appkit-wk`](https://github.com/gyldlab/keld-benches/tree/646be7972706158ff744a1cb33547eddfe127445/macos/swift/appkit-wk), [`macos/swift/swiftui-wk`](https://github.com/gyldlab/keld-benches/tree/646be7972706158ff744a1cb33547eddfe127445/macos/swift/swiftui-wk)
- Windows first-paint JSON @ [`686d1ab`](https://github.com/gyldlab/keld-benches/commit/686d1ab632f023488227fcb5e7b44009df899653) `windows/bench/`
- Budgets: [`docs/architecture/01-overview.md`](../architecture/01-overview.md) §5
- Packing / Bun size: [`docs/architecture/06-runtime-and-tooling.md`](../architecture/06-runtime-and-tooling.md) §1, §3
- Four uniques / parked `bench/`: [`decisions.md`](./decisions.md) §1, §11
- Electron API scores: [`compat-scoreboard.md`](./compat-scoreboard.md)
- Linear: KEL-11, KEL-25, KEL-26, KEL-39, KEL-64


## Windows measured rows (2026-08-13)

**Machine:** Windows 11 Home Single Language 10.0.26200, x64.
**Engine:** WebView2 Evergreen **151.0.4129.78** (system webview on Windows is
Chromium-derived — the macOS WK-vs-Chromium lane split does **not** transfer).
**Build:** `cargo build --release -p keld-host -p keld-cli`, rustc
1.93.0-x86_64-pc-windows-msvc.
**SHA:** `44d23b2` (`agent/kel-27-window-windows-via-webview2`) — the immutable
commit these binaries were built from; the branch name alone would not stay
reproducible once it advances.
**wry:** 0.56.1 on both platforms. Keld's Windows arm was first measured on
0.55.1 and **re-measured** after KEL-59 bumped macOS to 0.56.1, because pinning
Windows to 0.55.1 would have reintroduced its camera/mic auto-grant. The bump
cut Keld startup from 657 ms to ~205 ms — the older figure is superseded.
**Competitor fixtures:**
[`gyldlab/keld-benches@f54a3c4`](https://github.com/gyldlab/keld-benches/commit/f54a3c406f861d9f55d2c1518fde89f75e817bf5)
under `windows/<framework>/hello`. Release builds, median of 3.
**Session drift:** Keld and Tauri were re-measured together after the wry bump; Electron, Wails, Neutralino and NW.js startup figures are from the earlier session. Absolute `window-visible` numbers drift with cache warmth (Tauri moved 61 -> 31 ms on identical bits), so **compare ratios within a session**, not absolutes across them.
**RSS method:** `WorkingSet64` 4 s after the window appears; helpers are the
recursive descendant tree of our own PID only (a global `msedgewebview2` sweep
counts 6 unrelated WebView2 processes this machine idles with). Main and helper
RSS stay separate, as in the macOS rows. `window-visible` = first titled `HWND`;
**not** first paint, not comparable to the macOS rows, and — see
[Time to first paint](#time-to-first-paint-2026-08-14-median-of-5) — **not
comparable across frameworks either**. Kept for continuity only.

| Stack | Version | Binary | Installer | window-visible (weak) | Main RSS | Helper RSS | Procs | Fixture |
|---|---|---|---|---|---|---|---|---|
| **Keld** `keld-host --hello` | `44d23b2` | **625,152 B** | none (`keld-pack` is a `Format` enum) | ~205 ms | **21,880 KB** | 333,416 KB | 7 | this repo |
| Keld `keld.exe` CLI | same | 2,445,312 B | n/a | — | — | — | — | this repo |
| Tauri | 2.11.5 | 8,634,880 B | MSI 2,846,720 B; NSIS 1,828,010 B | **~31 ms** | 26,700 KB | 337,732 KB | 7 | [`windows/tauri/hello`](https://github.com/gyldlab/keld-benches/tree/f54a3c406f861d9f55d2c1518fde89f75e817bf5/windows/tauri/hello) |
| Neutralino | 6.9.0 | 2,490,880 B | zip 8,291,997 B | 566 ms | 26,548 KB | 351,844 KB | 7 | [`windows/neutralino/hello`](https://github.com/gyldlab/keld-benches/tree/f54a3c406f861d9f55d2c1518fde89f75e817bf5/windows/neutralino/hello) |
| Wails | v3.0.0-beta.8 | 10,295,296 B | none from `wails3 build` | 766 ms | 30,264 KB | 344,884 KB | 7 | [`windows/wails/hello`](https://github.com/gyldlab/keld-benches/tree/f54a3c406f861d9f55d2c1518fde89f75e817bf5/windows/wails/hello) |
| Electron | 43.4.0 | forge `package` dir | not made | 185 ms | 89,500 KB | **215,536 KB** | **4** | [`windows/electron/hello`](https://github.com/gyldlab/keld-benches/tree/f54a3c406f861d9f55d2c1518fde89f75e817bf5/windows/electron/hello) |
| NW.js | 0.114.1 | runtime zip 209,290,666 B | unpacked 552,990,288 B | 926 ms | 143,456 KB | 248,940 KB | 6 | [`windows/nwjs/hello`](https://github.com/gyldlab/keld-benches/tree/f54a3c406f861d9f55d2c1518fde89f75e817bf5/windows/nwjs/hello) |
| Electrobun | 1.18.1 | Setup.exe 423,936 B | `.tar.zst` 33,164,123 B | **never opened** | 9,396 KB | 553,416 KB | 8 | [`windows/electrobun/hello`](https://github.com/gyldlab/keld-benches/tree/f54a3c406f861d9f55d2c1518fde89f75e817bf5/windows/electrobun/hello) |

### Time to first paint (2026-08-14, median of 5)

`window-visible` above is a **weak** metric. Frameworks differ in *when* they
present the window relative to webview construction, so a titled `HWND` can
appear before, during, or after the engine has anything to show — the column
compares presentation policy, not speed, and is **not comparable across
frameworks**. It is also not the metric
[`docs/architecture/01-overview.md`](../architecture/01-overview.md) §5 budgets.
That metric is **cold start → first paint ≤ 300 ms**, and this is it.

**Instrumentation — identical for every arm.** Every arm serves byte-identical
hello HTML (M-01). The page fires an image beacon —
`new Image().src = "http://127.0.0.1:45877/painted"` — from inside a double
`requestAnimationFrame`, as a paint-opportunity proxy; it does not establish
compositor completion or display scanout. A
single local `HttpListener` timestamps arrival, so **every arm shares one clock**
and none gets privileged in-process instrumentation the others lack.

**Image beacon, not `fetch()`.** The hello page runs on an opaque origin (wry
`with_html` / WebView2 `NavigateToString`), so `fetch()` is CORS-restricted;
`<img>` is not.

**`document.title` does not work — do not retry it.** Setting the document title
and watching for the native window caption is a dead end in an embedded webview:
the native window title is owned by the framework, not the document. That attempt
failed on **every** arm.

The beacon HTML was injected for the measurement session only and reverted
afterwards. It is **not** in product code, and by construction no committed SHA
reproduces the instrumented binaries.

| Stack | first paint (budgeted metric) | titled `HWND` (weak) | Historical relation to ≤ 300 ms target |
|---|---|---|---|
| **Keld** `keld-host --hello` | **906 ms** | 433 ms | 906 ms recorded; no current gate |
| Tauri 2.11.5 | **504 ms** | 32 ms | 504 ms recorded; no current gate |
| Electron 43.4.0 | **not measured** | 125 ms | — |

Raw first-paint runs (ms): Keld 906 / 943 / 867 / 857 / 977 · Tauri 504 / 568 /
464 / 500 / 510. Full method and per-arm notes:
[`keld-benches@f0d042d` MEASUREMENTS.md](https://github.com/gyldlab/keld-benches/blob/f0d042dea36f99b448a01be03b679a07eb9e4c80/MEASUREMENTS.md).

These dated values are retained for provenance, not as a current ≤ 300 ms
pass/fail label. The later committed direct-COM session supersedes them.

**The Electron first paint is missing, not fast.** `electron-forge package` had
already baked `out/` before the fixture HTML was edited, so the packaged app
served a stale copy of the page without the beacon. Reproducing this row needs a
repackage.

Titled-`HWND` medians are not stable across sessions either: Keld's moved
205 -> 433 ms between the 2026-08-13 and 2026-08-14 sessions while Tauri's held
(31 -> 32 ms). Run count differs (3 vs 5) and the instrumented tree carries the
beacon, so read that as session drift rather than a regression — and as one more
reason not to build a claim on that column.

### What these rows do and do not support

| Claim | Supported? |
|---|---|
| Keld has the smallest binary on Windows | **Yes.** 625,152 B is 13.8x under Tauri's exe, 16.5x under Wails'. |
| Keld has the lowest main-process RSS on Windows | **Yes** — 21,880 KB, lowest of every arm that opened a window; main-process only, not the architecture 01 §5.1 census, so it is no reading against the ≤ 90 MiB budget. |
| Keld starts faster than Tauri | **No.** On the budgeted metric — cold start → first paint — Tauri is **504 ms against Keld's 906 ms: 1.8x against us** (2026-08-14, median of 5). The earlier entry here said 6.6x; that figure came from titled-`HWND` times and was **inflated by a metric artifact** — that column times when a framework chooses to present its window, not when either renders. Fixing the metric shrinks the gap; it does **not** close it. Keld is still ~400 ms behind Tauri. Do not publish a startup claim. See KEL-62. |
| Historical 2026-08-14 relation to the ≤ 300 ms target | Keld **906 ms**, Tauri **504 ms**. This dated row is superseded by the 2026-08-15 direct-COM JSON median **469 ms** and is not the current scoreboard pass/fail label. |
| Keld uses less total memory than Electron | **No.** Electron 305,036 KB total beats every WebView2 arm because it runs 4 processes to WebView2's 7. |
| Keld beats Tauri on total RSS | **Not meaningfully** — ~3%, inside run-to-run noise. The ~330 MB helper tier is engine-fixed and near-identical across all WebView2 arms. |
| Electrobun comparison | **No.** Windows `--env=stable` emitted a macOS-shaped bundle and no window opened; the sample is a launcher that never rendered. |
| Installer-to-installer vs Tauri MSI / NW.js zip | **No.** Keld has no installer; `keld-host --hello` is a host-lane diagnostic and does not spawn Bun. |


## Windows first paint, reproducible harness (2026-08-14)

Supersedes the 2026-08-14 ad-hoc first-paint figures above. Those came from a
throwaway fixed-port beacon that was reverted, so they were not reproducible.
Re-measured with the committed harness
[`windows/bench/Measure-FirstPaint.ps1`](https://github.com/gyldlab/keld-benches/blob/e3f65f42aa550ed8d6ccfdf0d5c8cad74b85704f/windows/bench/Measure-FirstPaint.ps1)
at [`gyldlab/keld-benches@e3f65f42aa550ed8d6ccfdf0d5c8cad74b85704f`](https://github.com/gyldlab/keld-benches/commit/e3f65f42aa550ed8d6ccfdf0d5c8cad74b85704f);
raw samples (git SHAs, exe SHA-256, versions, exact command) in
[`windows/bench/windows-first-paint.json`](https://github.com/gyldlab/keld-benches/blob/e3f65f42aa550ed8d6ccfdf0d5c8cad74b85704f/windows/bench/windows-first-paint.json).
Median of 5, same machine/session.

> **Evidence caveat:** that generic path was later overwritten by the
> 2026-08-15 `f28d696` median-of-7 session. The table below is derivable from the
> immutable `e3f65f4` blob linked above, not from the file at `main`'s tip. New
> result files are session-named and immutable because of this overwrite.

| Stack | first paint | main RSS | helper RSS | total RSS | procs |
|---|---|---|---|---|---|
| **Electron** 43.4.0 | **444 ms** | 87,088 KB | **217,284 KB** | **304,372 KB** | **4** |
| Tauri 2.11.5 | 688 ms | 24,584 KB | 336,852 KB | 361,436 KB | 7 |
| **Keld** `keld-host --hello` | **1,289 ms** | **19,860 KB** | 337,192 KB | 357,052 KB | 7 |

### What these rows support

| Claim | Supported? |
|---|---|
| Keld has the lowest main-process RSS on Windows | **Yes** — 19,860 KB, lowest of all three; main-process only, not the architecture 01 §5.1 census, so it is no reading against the ≤ 90 MiB budget. |
| Keld has the smallest binary | **Yes** — unchanged; 625,152 B, 13.8x under Tauri. |
| Keld starts fast | **No. Keld is the slowest arm measured** — 1,289 ms, 1.87x Tauri on the *same* WebView2 engine and 2.9x Electron. Not an engine cost; it is Keld's own startup path. See KEL-62. |
| Historical relation to the ≤ 300 ms target | Keld **1,289 ms**, Tauri **688 ms**, Electron **444 ms**. Retained as a superseded session, not a current pass/fail label. |
| Keld uses less total memory than Electron | **No** — Electron's 4-process tree beats both 7-process WebView2 arms. |
| Keld beats Tauri on total RSS | **Not meaningfully** — ~1%, inside noise. The ~337 MB helper tier is engine-fixed. |

Absolutes here run higher than the earlier ad-hoc pass (Keld 906 ms, Tauri
504 ms) on the same machine; the **ratio** is stable at ~1.8x. Compare within a
session, never across.


## Windows first paint after the controller-bounds fix (2026-08-15, median of 7)

Supersedes the table above. Two defects moved every number:

1. **Product (Keld):** wry sets WebView2 controller bounds only from its WM_SIZE
   hook, so Keld's never-resized webview stayed 0x0 and Chromium deferred the
   first composited frame ~640 ms. Fixed on `agent/kel-62-initial-controller-bounds`
   by sizing the controller once at attach.
2. **Harness (all arms):** PowerShell `Start-Process` costs 450-700 ms between
   the call and the child's `main()` (measured by a wall clock printed at child
   entry). Replaced with .NET `Process.Start` (~11-47 ms), and the spawn wall
   time is now recorded per sample.

Harness at [`windows/bench/`](https://github.com/gyldlab/keld-benches/tree/39bab061951283901023a34e885de41d432e3483/windows/bench)
@ [`39bab06`](https://github.com/gyldlab/keld-benches/commit/39bab061951283901023a34e885de41d432e3483)
(raw samples `windows-first-paint.json`, spawn wall clock included per run).

| Stack | first paint | main RSS | helper RSS | procs |
|---|---|---|---|---|
| **Electron** 43.4.0 | **372 ms** | 91,988 KB | 224,252 KB | **4** |
| **Keld** `f28d696` | **573 ms** | **23,068 KB** | 351,472 KB | 7 |
| Tauri 2.11.5 | 589 ms | 28,256 KB | 352,316 KB | 7 |

Corrected from the committed raw after the PowerShell median-index defect was
found; the shared derivation check is in
[`gyldlab/keld-benches#10`](https://github.com/gyldlab/keld-benches/pull/10).

Raw (ms): Keld 759/627/527/573/558/555/590 · Tauri 912/585/596/565/614/584/589 ·
Electron 1165/395/321/333/410/317/372. First run of each arm is cold. 7/7 valid.

### Claims this changes

| Claim | Now |
|---|---|
| "Keld first-paints 1.87x slower than Tauri" | **Retired.** 573 vs 589 ms is numerically close in this session, with no demonstrated lead because the evidence has no paired uncertainty analysis. The published gap was the bounds defect plus harness spawn overhead, both fixed. |
| Keld starts fast | **Near parity with Tauri in this session, not leadership.** Electron still first-paints ~1.5x faster than both WebView2 arms. |
| Historical relation to the ≤ 300 ms target | Keld **573 ms**, Tauri **589 ms**, Electron **372 ms**. The remaining Keld cost is `WebViewBuilder::build` (~550 ms: WebView2 environment + controller creation), which is engine-inherent on this path. Measurement only; no current pass/fail label. Tracked on KEL-62. |
| Keld has the lowest main-process RSS | **Yes** — unchanged (23,068 KB this session; absolutes drift with machine warmth, ordering does not). |

Absolutes in this table are lower than the previous one for every arm because the
spawn overhead left the measurement. Ratios between arms are the durable signal;
never compare absolutes across sessions.

## Windows first paint on the direct-COM backend (2026-08-15, controlled A/B, median of 7)

KEL-65 replaced wry with direct `webview2-com` calls on Windows. Instrumentation
had shown wry blocking the UI thread 96–109 ms injecting its unused `window.ipc`
bridge, predicting ~100 ms of first-paint win. **The controlled same-session A/B
refuted the prediction** — that time overlapped renderer boot and was never on
the paint critical path:

| Stack | Run A (direct COM `39be9cc`) | Run B (wry baseline `137633f`) |
|---|---|---|
| Electron 43.4.0 | 275 ms | 286 ms |
| **Keld** | **469 ms** | **467 ms** |
| Tauri 2.11.5 | 479 ms | 490 ms |

Both runs: [`windows/bench/`](https://github.com/gyldlab/keld-benches/tree/686d1ab632f023488227fcb5e7b44009df899653/windows/bench)
@ `686d1ab` (raw samples `windows-first-paint-kel65-*.json`). Across the two
A/B runs, each arm sits 86–110 ms below the earlier 2026-08-15 `f28d696`
session — session conditions, which is why absolutes are never compared across
sessions. Corrected raw derivation: [`gyldlab/keld-benches#10`](https://github.com/gyldlab/keld-benches/pull/10).

What the rewrite *did* measurably change:

| Metric | wry backend | direct COM |
|---|---|---|
| `keld-host.exe` (release) | 625,152 B | **484,864 B** (−22.4%) |
| Effective browser args | `--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection` | **none** (SmartScreen on, KEL-66) — live cmdline verified |
| SmartScreen comparison | — | ON 469 ms vs OFF 453 ms: **inconclusive** without a confidence interval |
| UI-thread block before navigate | 96–109 ms (bridge injection) | ~0 (matters for input responsiveness and future multi-webview creation, not paint) |

### Claims this changes

| Claim | Now |
|---|---|
| "Dropping wry's bridge injection speeds first paint ~100 ms" | **Refuted by the A/B.** The blocking wait overlapped renderer boot. First paint is engine-floor-bound: `CreateCoreWebView2Controller` is "the bulk of starting a WebView2 control" (Microsoft, WebView2Feedback #1536) and not reducible from app code; environment creation is 3–6 ms. |
| Keld vs Tauri | **Keld led in both same-session runs** (469 vs 479; 467 vs 490). Margin 10–23 ms is small against noise — claim "consistently ahead this session", not a ratio. |
| Keld ships SmartScreen-disabled (inherited wry default) | **Fixed.** No browser args, verified on the live process. The one-session 469 ms ON vs 453 ms OFF comparison is inconclusive and does not establish a startup cost. |
| Smallest Windows binary of the measured stacks | **Strengthened** — 484,864 B vs Tauri 8,634,880 B (17.8x) and the Electron ~120 MB class. |
| Historical relation to the ≤ 300 ms target | Direct COM **469 ms**, wry baseline **467 ms**. Measurement only; no current pass/fail label. The floor is Chromium process boot inside controller creation. Supported levers per Microsoft: early env creation (already done, 3–6 ms), hidden-webview prewarm + `put_ParentWindow` reparent (a memory-for-latency trade that fits real apps with init work, not the hello bench). Tracked on KEL-62. |

## macOS applications (2026-12-30, diagnostic)

Whole applications, all their processes, on one machine. Not a scored benchmark:
[`gyldlab/keld-benches`](https://github.com/gyldlab/keld-benches) owns those.
Every run and the scripts are in
[#1632](https://github.com/gyldlab/keld/issues/1632#issuecomment-8212098559).

- **Machine:** Apple M4, 16 GB, macOS 26.7.3. Other programs were running (load 2 to 13).
- **Keld:** `093c80e21423c6d410303c5c59aff888b8f1651b`, Bun 1.5.0+9749a871a, ad hoc signature.
- **Electron:** the official draw.io 33.0.9 (Electron 45.8.2) and 31.7.0 (44.5.1). The small app
  is one page and one main file, the same on both frameworks, on Electron 45.8.2.
- **Compiled:** a hand-built trial of [GH-1704](https://github.com/gyldlab/keld/issues/1704), made before
  `keld build --aot`. [The specification](../specs/gh1704-compiled-main.md), E-13, has draw.io
  numbers with the compiler step of that option, still packed by the trial packer.
- **Released command:** `keld build` at `3f910bffbc9612f17a86d3e60468a427fccfd262` packaged Keld's
  minimal test app: disk image 50,502,020 bytes, with `--aot` 22,219,212; installed 142,963,312 and
  68,509,700. [Steps and script](https://github.com/gyldlab/keld/issues/1632#issuecomment-8218394553).
  This is a different small app from the one in the tables below.
- **Launch:** ordinary `open`, or in the background with `open -g`. Window visibility was not checked.
- Sizes are in MB (10^6 bytes), memory in MiB (2^20 bytes). Cells are medians, with the range in brackets.

### Memory

Physical footprint in MiB, ordinary launch, 3 runs with a fresh profile.

| Application | Stack | 20 s | 45 s | 90 s |
|---|---|---|---|---|
| draw.io 33.0.9 | Electron | 390 (386 to 396) | 293 (292 to 301) | **287** (285 to 295) |
| | Keld | 375 (364 to 379) | 350 (347 to 366) | 346 (335 to 347) |
| | Keld, second set | 376 (356 to 380) | 350 (339 to 350) | 344 (339 to 350) |
| | Keld compiled | 358 (355 to 359) | 330 (328 to 331) | 330 (320 to 331) |
| draw.io 31.7.0 | Electron | 333 (331 to 334) | 264 (262 to 273) | **259** (255 to 266) |
| | Keld | 325 (315 to 348) | 323 (314 to 325) | 323 (309 to 325) |
| | Keld compiled | 293 (284 to 299) | 292 (292 to 298) | 291 (286 to 298) |
| Small app | Electron | 82 (81 to 84) | 82 (81 to 84) | 78 (78 to 80) |
| | Keld | 83 (80 to 87) | 80 (79 to 81) | 81 (76 to 83) |
| | Keld compiled | 71 (69 to 75) | 71 (67 to 75) | **71** (67 to 73) |

After a background launch the gap is smaller. MiB at 90 s, 2 runs:

| Application | Electron | Keld | Keld compiled |
|---|---|---|---|
| draw.io 33.0.9 | 307 (305 to 309) | 333 (328 to 338) | 315 (314 to 316) |
| draw.io 31.7.0 | 282 (276 to 287) | 309 (307 to 312) | 289 (287 to 292) |
| Small app | 78 (78 to 78) | 78 (77 to 78) | 70 (70 to 70) |

Keld of 28 December used 365 (347 to 377) MiB for 33.0.9 and 427 (416 to 436) MiB for 31.7.0 at 90 s
after an ordinary launch.

### Idle work

From 50 s to 90 s after start, all processes added up. Every run had the same processes at both
times. Bun is still settling before 50 s. The CPU numbers are too
noisy at 3 runs to compare the stacks, so they are only in the raw data.

| Application | Stack | Wake-ups per second, ordinary launch (3 runs) | Background launch (2 runs) |
|---|---|---|---|
| draw.io 33.0.9 | Electron | 3.9 (3.8 to 4.2) | 6.3 (3.9 to 8.7) |
| | Keld | 2.6 (1.9 to 3.3) | 2.5 (2.5 to 2.6) |
| | Keld, 28 December | 242 (229 to 249) | 211 (211 to 212) |
| draw.io 31.7.0 | Electron | 3.6 (3.2 to 3.8) | 3.3 (3.3 to 3.4) |
| | Keld | 2.4 (1.8 to 5.1) | 2.3 (2.3 to 2.4) |
| Small app | Electron | 3.1 (3.1 to 6.2) | 3.2 (2.8 to 3.5) |
| | Keld | 1.5 (1.1 to 2.9) | 1.3 (0.9 to 1.8) |

### Start

Milliseconds from launch, 8 alternating runs. "First content" is the first window image that
is not one colour. The last column asks macOS to drop the application's own
files from its cache before each start. Whether macOS did so was not checked. Its WebKit stays
cached, which helps Keld and not Electron.

| Application | Stack | Window | First content | First content after attempted cache invalidation |
|---|---|---|---|---|
| draw.io 33.0.9 | Electron | 755 (414 to 2166) | 1336 (861 to 2678) | 1538 (1499 to 2038) |
| | Keld | 629 (575 to 684) | 1362 (1300 to 1444) | 1444 (1357 to 1466) |
| | Keld compiled | 627 (572 to 808) | 1336 (1281 to 1574) | 1328 (1260 to 1515) |
| draw.io 31.7.0 | Electron | 810 (769 to 965) | 936 (878 to 1114) | 1072 (1017 to 1146) |
| | Keld | 649 (412 to 794) | 785 (547 to 1007) | 805 (752 to 964) |
| | Keld compiled | 496 (361 to 614) | 627 (488 to 729) | 719 (634 to 791) |
| Small app | Electron | 692 (669 to 889) | 784 (756 to 1018) | 998 (885 to 1006) |
| | Keld | 306 (288 to 351) | 451 (399 to 462) | 465 (435 to 497) |
| | Keld compiled | 309 (301 to 351) | 398 (386 to 490) | 399 (366 to 424) |

The last visible change of 33.0.9 comes later on Keld: 2468 (2425 to 2549) against 1506 (1068 to
3837). It has two values on both stacks, about 660 to 1000 ms apart, so compare it only within one session.
The Keld build of 28 December had 2501 in this session. The test app has an ad hoc signature, so macOS keeps no page storage for it, and
draw.io shows its first-run notice at every start. A signed app is not measured.

### Size

Sizes in MB. All disk images here use Keld's own format (`ULMO`), to compare the same compression.
draw.io's own 33.0.9 download is 155 MB. Exact bytes and the commands are in
[#1632](https://github.com/gyldlab/keld/issues/1632#issuecomment-8212098559).

| Application | Installed: Electron | Keld | Keld compiled | Disk image: Electron | Keld | Keld compiled |
|---|---|---|---|---|---|---|
| draw.io 33.0.9 | 365 | 238 | 171 | 122 | 80 | 54 |
| draw.io 31.7.0 | 390 | 248 | 184 | 123 | 90 | 64 |
| Small app | 264 | 143 | 68 | 91 | 51 | 22 |

### What these rows support

| Claim | Verdict |
|---|---|
| Keld apps are smaller | Yes, in every row. |
| Keld is quieter when idle | Yes by the medians. The ranges of 31.7.0 overlap after an ordinary launch. |
| Keld starts sooner | Yes for the small app, and for both draw.io versions after the attempted cache invalidation. Without it the draw.io ranges overlap, and 33.0.9 shows no difference. |
| Keld uses less memory than Electron | **No** for draw.io. At 90 s Electron uses 59 to 63 MiB less after an ordinary launch and 26 to 28 MiB less after a background launch. The small app is equal within the spread. |
| A compiled main saves memory | Yes in this trial: 10 to 31 MiB at 90 s after an ordinary launch, 8 to 20 MiB after a background launch. draw.io still stays above Electron. |
