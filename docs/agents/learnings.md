# Learnings

Facts that cost somebody more than 10 minutes. Search this file by area. Do not read all of it.

Add one line at the end of its area, in the PR that taught you the fact:

```
- YYYY-MM-DD [area] fact. (evidence: path, issue, or command)
```

- Write one fact in at most about 40 words. Add the OS when it matters: `[wv/macos]`.
- An area is a crate without `keld-`, or a topic that has a heading below. Add a heading when you
  need a new area. `just agents-md` checks the area, the evidence and the length.
- Correct a wrong line. Do not add a second one.
- Do not add a fact that a test, a lint, a comment, a spec or an `AGENTS.md` already tells.
- Delete a line when its code is gone or when its fact moves to one of those owners.

## bench

- 2026-08-17 [bench/macos] Neutralino 6.9.0 makes its window key but does not give the WKWebView focus, so the KEL-64 beacon fails. One `makeFirstResponder:` call on the WKWebView after `window.focus()` fixed it (11 of 11 runs). (evidence: gyldlab/keld-benches@4666d0a)
- 2026-08-17 [bench] KEL-64 sets `KELD_BENCH_TOKEN` in every arm. An optional fixture trace must turn itself off when its trace-path variable is absent, not when the token is absent. Otherwise normal arms exit too early. (evidence: gyldlab/keld-benches@258756c)
- 2026-08-24 [bench/windows] A process-tree RSS sample can be stable before the tree is complete: one of 30 runs settled at 55,336 KiB with no `msedgewebview2` process (median about 372,000 KiB). Require the same process list across the window and at least one engine process. (evidence: gyldlab/keld-benches#12, `Measure-KeldIdleRss.ps1`)
- 2026-08-24 [bench] Derive the provenance in a result file; do not type it. Three keld-benches files recorded a harness hash that did not exist at the recorded commit. Check with `git show <sha>:<path>` and refuse a dirty tree. (evidence: gyldlab/keld-benches#12, `Emit-Kel25Documents.ps1`)

## bridge

- 2026-08-15 [bridge] In Bun, `socket.write()` returns the number of bytes written: it can be partial or 0 under backpressure, and -1 on a closed socket. Loop over the rest and wait for the `drain` handler; one call does not send everything. (evidence: KEL-30, `writeOneFrame` in `packages/@keld/kipc/src/transport.ts`)

## build

- 2026-08-28 [build] Put the `//!` docs of an integration test before its `#![cfg(...)]`. Otherwise, on another OS, the cfg removes the docs and `-D missing-docs` fails the empty crate. (evidence: KEL-78, PR #108 Windows CI)
- 2026-10-05 [build] Worktrees that share one `CARGO_TARGET_DIR` can test the build of another worktree and pass falsely, because Cargo compares relative paths and file times. Use one target directory for each worktree. To check a result, find `Compiling` or `Checking <crate> (<this worktree path>)` for each changed crate. (evidence: PR #383; `docs/specs/kel245-local-agent-workspace.md`)

## ci

- 2026-08-17 [ci] In nested `bash -c "..."` or `wsl ... -c "..."` strings, an outer shell can expand `\$?` first and store an old status. Put a script with more than one shell layer in a file. (evidence: local WSL run of the `linux-gui-smoke` job in `.github/workflows/ci.yml`)
- 2026-08-27 [ci] A PR can merge while required checks are only `skipped`: PR #95 did. To prove that checks ran on a merged head, use `gh api repos/<o>/<r>/commits/<merged-head>/check-runs`, not the PR summary. (evidence: run 32980053859)
- 2026-08-31 [ci/windows] PowerShell or `just` can start Git Bash with `MSYSTEM` unset, while `uname -s` still reports `MINGW*`. A check of `MSYSTEM` alone then skips `cygpath` and the Docker bind permissions without an error. Check both. (evidence: PR #131, `running_under_msys` in `tools/mermaid_render_check.sh`)
- 2026-09-02 [ci/windows] A workflow `run` step without `shell:` uses PowerShell on `windows-latest`. There, `mkdir -p` fails if the directory exists, for example after a cache restore. Set `shell: bash` for POSIX commands. (evidence: PR #136, GHA 33622370474)
- 2026-10-28 [ci] `CLAUDECODE=1` hides the `(pass)` lines of `bun test` (also in Bun 1.5.0), so keld-compat corpus admission fails locally. Run the gates with `env -u CLAUDECODE`. (evidence: #1073, `docs/specs/gh532-first-proof-evidence-rules.md` §7)

## cli

- 2026-08-23 [cli] `keld dev` prints the output of the Bun app only after the app ends, not live. Missing output during a run does not prove an IPC failure; use another witness. (evidence: `finish_direct_primary_output` in `crates/keld-core/src/app_session.rs`, `forward_guardian_report` in `crates/keld-host/src/main.rs`)
- 2026-08-30 [cli/windows] A protected DACL on a file does not protect its path. If the parent grants `FILE_DELETE_CHILD`, another user can rename the file and put a different one there before `CreateProcess`. Hold each parent directory open without `FILE_SHARE_DELETE`. (evidence: KEL-96 T4, `open_windows_launch_guard` in `crates/keld-cli/src/boot.rs`)
- 2026-10-31 [cli] `bun fmt --check .` inside a directory that Git ignores checks nothing and exits 0 without output. A formatter test with a temporary directory below `.keld-work` can thus pass falsely. Set `TMPDIR`, `TEMP` and `TMP` to a path that is not ignored. Same in Bun 1.5.0. (evidence: #569)

## compat

- 2026-08-18 [compat] A Bun fixture that awaits `app.quit()` but keeps a kipc read loop open does not exit, and the host `wait()` hangs. Call `process.exit(0)` after the Quit reply. (evidence: KEL-72, `packages/@keld/electron/fixtures/lifecycle.ts`)

## core

- 2026-08-29 [core] Do not read the `keld dev` lease on stdin with a blocking, joined thread. `keld dev` keeps the writer open until the host exits, so a normal Quit deadlocks. Poll it without blocking and with a fixed read limit. (evidence: KEL-96/T2, `crates/keld-core/src/app_session.rs` `poll_dev_lease_reader`)
- 2026-09-28 [core/macos] A retired generation reader can stay in `recvfrom` while its peer is alive, so the terminal join hangs. Set the stop flag of that generation before you close its link; do not use the session flag, which also stops the successor. (evidence: #336, `reader_stop` in `crates/keld-core/src/app_session.rs`)

## docs

- 2026-08-24 [docs] Crate `//!` headers and Cargo `description` fields can state the target scope as the current state: an audit found this in 7 of 11 crates, while architecture 01 §3 was mostly right. Check both against the code in a review. (evidence: research note 191 §7, KEL-110)
- 2026-08-27 [docs/windows] Windows PowerShell 5.1 `Get-Content` does not read UTF-8 by default, so a hash of the decoded text is stable but wrong. Add `-Encoding utf8` or hash the raw bytes. (evidence: KEL-96, PowerShell and Bun SHA-256 comparison)
- 2026-12-29 [docs] In the 25 PRs with the most review rounds, 6% of 334 rounds reported an original defect at the first review, 36% reported one late, and 34% reported a defect of the previous fix. The effect of the new `.agents/review.md` rules is not measured. (evidence: GH-1217 study, one labeller; PR #1705)
- 2026-12-29 [docs] In 100 Keld PR and issue texts, a reader needed about 29% of the words. Findings under 60 words were resolved as often as long ones. (evidence: GH-1217 study, one reader; PR #1705)

## git

- 2026-08-24 [git] The nested `docs/research` checkout can be on another branch. Then `git push origin main` pushes the old local `main`, exits 0, and leaves your commits unpublished. Check the branch first, and check the note on `origin/main` after the push. (evidence: 2026-08-24 audit, notes 187, 188, 192, 196, 212)
- 2026-08-25 [git] `git checkout -B <branch> origin/main` sets the upstream of the branch to `main`, so a bare `git push` can fail or target `main`. Use `--no-track`, or push with `git push --force-with-lease origin HEAD:refs/heads/<branch>`. (evidence: KEL-111, test repository)
- 2026-08-27 [git] After a squash merge, `git range-diff` shows each branch commit as unmerged. Compare content: `B=$(git merge-base origin/main HEAD); git diff origin/main HEAD -- $(git diff --name-only $B..HEAD)`. Empty output means that `main` has everything. (evidence: research note 217 R29, R37)

## host

- 2026-10-10 [host/macos] The `macos-no-flag-gui` group serializes GUI tests only inside one nextest run, so a run in a second worktree can cover the window. Wry also drops the first click on an inactive window. Click only when the host is active and its window is the topmost hit target. (evidence: GH-652, `.config/nextest.toml`, `crates/keld-host/tests/no_flag/macos/renderer_bridge.rs`)

## ipc

- 2026-08-19 [ipc] Removing the path of a Unix socket does not close its listener. For one-time admission, the Host must take and drop the listener and remove the path in the same step, for success, deadline and shutdown. (evidence: KEL-75, `close_endpoint` in `crates/keld-ipc/src/bootstrap.rs`)
- 2026-08-19 [ipc/macos] `shutdown()` on the connection that only wakes a blocked `accept` can race the accepting side and return `NotConnected`. Treat it as a successful cancellation, not as a listener failure. (evidence: KEL-75, `BootstrapCancellation::cancel` in `crates/keld-ipc/src/bootstrap.rs`)
- 2026-08-31 [ipc/windows] A byte-mode named pipe reports a closed peer as error 109 (`ERROR_BROKEN_PIPE`), 232 (`ERROR_NO_DATA`) or 233 (`ERROR_PIPE_NOT_CONNECTED`), not as EOF. Map these read errors to zero bytes, so that framing decides between a clean end and `KELD-IPC-001`. (evidence: KEL-101/T3, `crates/keld-ipc/src/windows_named_pipe.rs`)
- 2026-10-24 [ipc/test] Bun 1.4.2 Inspector heap snapshots leave out the edges from a Map to its values and the indexed storage of an Array: an Array with 32,768 entries reports 16 B. To prove release, use `WeakRef` with live controls, not snapshot sizes. (evidence: GH-1149, `packages/@keld/api/src/window-source-release.test-role.ts`)
- 2026-10-24 [ipc/perf] In the Linux x64 Bun 1.4.2 allocator (mimalloc 3.5.0), `mi_good_size(1572880)` returns 1576960 but the usable allocation is 1638400. A shrinking realloc can also keep the larger block. Measure the usable size. (evidence: GH-1149 allocator follow-up)
- 2026-10-28 [ipc] On Bun 1.4.4 macOS arm64, `shift` and refill can keep a larger array backing, and sealing a dense array makes a larger sparse map. `stateSlots` is therefore unsealed with fixed slots, and has a null prototype against inherited numeric setters. It kept 163840 bytes across 358528 puts and takes. (evidence: GH-1149, `packages/@keld/kipc/src/transport.ts` `stateSlots`)
- 2026-10-28 [ipc] In Bun 1.4.4, a captured `Worker.postMessage` still looks up the mutable `MessagePort` prototype, so app code can replace it. Call a captured `MessagePort.prototype.postMessage` on a private port. (evidence: GH-1149, PR #1181, `packages/@keld/kipc/src/transport.ts` `intrinsicPortPost`)

## native

- 2026-10-14 [native/macos] `ASWebAuthenticationSession` can open the user's default browser. An external browser tab therefore does not prove that Keld used its loopback fallback. Trace which path started. (evidence: KEL-89, `docs/specs/keld-auth.md`, Apple `ASWebAuthenticationSession` documentation)

## pack

- 2026-10-20 [pack/macos] `codesign --verify --deep --strict` detects a changed file or symlink target, but not a changed POSIX mode: after `chmod 0644` on the host or Bun it still passes, and Bun fails with exit 126. Check the mode separately. (evidence: KEL-137 comment `4a9b3cd1`, macOS 26.5.1 arm64; `crates/keld-pack/src/macos.rs`)
- 2026-10-20 [pack/macos] Bun 1.4.2 arm64 alone is 19,106,102 B with `zstd -19`. With a 12,648,784 B `keld-host` the archive is 21,176,773 B, above the 20,000,000 B installer budget. Bun 1.5.0 is not measured here. (evidence: KEL-129 comment `ad1f7903`; architecture 01 §5.1)

## process

- 2026-08-13 [process] just 1.58 ends a recipe at the first line without indentation, also inside a `<<'EOF'` body (`unknown start of token '-'`). Indent the heredoc body; just removes the indentation before the shell runs. (evidence: `just --list` on both forms, just 1.58.0)
- 2026-08-14 [process] On macOS, Electron Forge `package` can exit 0 without writing `out/`, because `extract-zip` aborts. Unpack the official `electron-v*-darwin-arm64.zip` with `ditto`. (evidence: gyldlab/keld-benches@0308d55)
- 2026-08-16 [process/linux] `wsl --version` can report WSLg while no display exists: `/tmp/.X11-unix` is empty and `$DISPLAY` and `$WAYLAND_DISPLAY` are unset. Then `gtk::init()` fails with "Failed to initialize GTK". This is not a Keld defect. (evidence: KEL-28)
- 2026-08-22 [process] A test that searches source text (`include_str!`, grep) for a helper passes even when production code never registers the callback. Call the real handler and check the state that it changes. (evidence: KEL-62; current source-text test: `crates/keld-wv/src/webview2/mod.rs`)
- 2026-08-24 [process] A check that recomputes published numbers from raw data must pin the inputs by commit and hash. Otherwise it still passes when someone changes both the raw data and the table. (evidence: gyldlab/keld-benches PR #10, `Check-PublishedMeasurements.ps1`)
- 2026-08-24 [process] Each worktree has its own `target/` of several GB. Four worktrees filled a 228 GB disk, and then no tool could write, not even an output file. Delete `target/` when a task ends; `just work-status --sizes` shows the sizes. (evidence: 2026-08-24 session, `du -sh`)
- 2026-08-25 [process] After a force-push that removes commits, `@coderabbitai review` can answer "Review triggered" and post no review, because it skips commits that it reviewed before. Check the commit with `gh api repos/<o>/<r>/pulls/<n>/reviews`. (evidence: #85, #86, #87, #89)
- 2026-08-30 [process/macos] SIP removes an inherited `DYLD_INSERT_LIBRARIES` when a test starts `/bin/sh`. Set it inside the shell immediately before `exec` of the unsigned host. Use a `__DATA,__interpose` entry, not symbol replacement. (evidence: `PolicyReadFault` in `crates/keld-host/tests/no_flag/macos/support/admission.rs`)
- 2026-10-31 [process] Linear MCP `list_comments` returns one page, newest first. Follow `cursor` while `hasNextPage` is true, or you can miss the earliest claim. `get_issue` can cut a long description. (evidence: 2026-10-31 run, first page had 40 comments; PR #1369)

## runtime

- 2026-08-19 [runtime] A digest of several files needs a length or separator for each field: without it `("ab","c")` and `("a","bc")` give the same SHA-256. A test that changes one byte does not find this; rename a file and move content. (evidence: KEL-77, `corpus_digest_rename_plus_content_shuffle_does_not_collide`)
- 2026-08-23 [runtime] Keep the virtual-port table of `RoleRegistry` private. Each route operation must first drain the role events; direct access skips that step and can use a revoked generation. The drain must also keep the `Revoked` event for the public feed. (evidence: KEL-75, `crates/keld-runtime/src/registry.rs` `with_synchronized_virtual_ports`)
- 2026-08-23 [runtime/test] The test-only `ProvisionedProbe` is sent after the `Spawned` event, in spite of its name. A probe sent at `Provisioned` does not prove that `Spawned` is in the queue, so an event-order test becomes a race. (evidence: KEL-75, PR #59, `crates/keld-runtime/src/role.rs`)
- 2026-08-24 [runtime] BSD `accept()` copies the listener's `O_NONBLOCK` to the accepted socket, so on macOS `SO_RCVTIMEO` has no effect and reads return `WouldBlock` at once. Linux does not copy it. Call `set_nonblocking(false)` on each accepted stream. (evidence: KEL-113, KEL-75, `crates/keld-ipc/src/bootstrap.rs` accept paths)
- 2026-08-24 [runtime] Killing a child does not close its stdout pipe while a grandchild holds it. `sh -c "sleep 5"` execs, but `sh -c "sleep 5 & wait"` and `cmd /C "ping ..."` leave a grandchild. Start test children directly unless the shell is under test. (evidence: KEL-118, `crates/keld-runtime/src/lib.rs` `finish_capture_threads_after_direct_child`)
- 2026-08-24 [runtime] `bun --version` can print a release number for a canary build (`1.4.1` for `1.4.1-canary.1+abe2ad4f0`). Check `bun --revision`; `bun upgrade --stable` restores the release. (evidence: KEL-77, KEL-101 DACL probe)
- 2026-08-29 [runtime] On macOS, both ends of a `pipe(2)` pipe are inheritable until you set `FD_CLOEXEC`. If a child holds a copy of the writer, the reader never gets EOF and waits forever. Set the flag before you spawn. (evidence: KEL-78/T2b, `crates/keld-runtime/src/macos_guardian/host_liveness.rs` `require_close_on_exec`)
- 2026-08-29 [runtime] On a stream with a read timeout, `read_exact` can consume part of a record and then return `WouldBlock`. A retry with a new buffer then corrupts the next record. Keep the bytes already read across timeouts. (evidence: KEL-96/T3, `GenerationControlReader` in `crates/keld-runtime/src/macos_guardian/generation_wire.rs`)
- 2026-08-29 [runtime] A role principal made only from the lifecycle category and a coordinator generation collides when there are several `window-bound` declarations or the coordinator resets. The app-session owner must keep a stable role id and a generation that only increases. (evidence: KEL-75/T4a, `crates/keld-runtime/tests/window_bound_contract.rs`)
- 2026-10-10 [runtime] To reproduce a teardown race, force the order with a temporary delay. Do not loop: 700 runs under load never failed, but a 55-90 ms delay before teardown changed the result (Apple M4). (evidence: GH-674, `crates/keld-core/src/hello_session.rs` successor gate)
- 2026-10-28 [runtime/windows] Bun 1.4.4 can load one file as two modules when a preload path uses an 8.3 alias (usual for `TEMP`) and the imports use the long path. Pass the stage directory through `realpathSync.native` first. (evidence: GH-1149, PR #1181, `packages/@keld/api/src/window-state-phase.test.ts`)

## shell

- 2026-08-19 [shell] In zsh, the variable `path` is tied to `PATH`. A loop variable named `path` breaks command lookup in the rest of the script. Use another name. (evidence: KEL-75 review command)
- 2026-09-10 [shell] The Cursor shell leaves Unix sockets open on fds 3 and 4, and child processes inherit them. An `lsof` count of Unix sockets then includes them. Run with `3>&- 4>&-` to confirm the source. (evidence: KEL-222)
- 2026-10-06 [shell/windows] PowerShell 5.1 runs `<name>.ps1` from PATH before it loads a cmdlet's module, and elevation keeps the user's PATH. In an elevated script, first pin `PATH` to System32 and `WindowsPowerShell\v1.0`, and `PSModulePath` to its `Modules`, with .NET calls only. Before elevation, refuse `COR_ENABLE_PROFILING`, `COR_PROFILER*` and `COMPlus_*`, also in HKCU `Environment` and `Volatile Environment`. (evidence: KEL-270 comments `8a5fc164`, `546b1a44`, `ae92b7e0`)
- 2026-10-06 [shell/windows] Start an elevated script with `powershell.exe -NoProfile -NonInteractive`. Resolve `git` and other tools one time to an absolute path without a reparse point, whose parent directories only administrators, SYSTEM or TrustedInstaller can write. (evidence: KEL-270 comments `8a5fc164`, `546b1a44`, `ae92b7e0`)

## test

- 2026-08-31 [test/windows] An abrupt exit or a Winsock reset discards bytes that the peer did not read (`WSAECONNRESET`, 10054). `Socket.flush()` in Bun does not prove delivery. Wait for a peer acknowledgment before the exit, and read every line before a slow process census. (evidence: KEL-151, KEL-270, `crates/keld-host/tests/no_flag/windows/profiles/facade_browser_fixture.rs`)
- 2026-09-10 [test] To test mutations outside the worktree, use `git clone --no-hardlinks` and a separate `CARGO_TARGET_DIR`. In a copy without `.git`, tests that run `git rev-parse HEAD` fail with exit 128, which looks like a caught mutation. Run the unchanged copy first. (evidence: KEL-223, KEL-224, KEL-225)
- 2026-09-10 [test] A soak test that reports only pass or fail does not prove bounded memory. Record the peak, the sampling tool, the interval and the sample count. First show that the sampler sees a known allocation grow. (evidence: KEL-134 comment `749c3aa6`, `continuous_output_soak_keeps_memory_bounded` in `crates/keld-runtime/src/lib.rs`)
- 2026-09-11 [test/linux] Bash process substitution hides a failure of `git ls-files -z`. Use a pipe with `set -o pipefail`. (evidence: PR #227)
- 2026-10-10 [test/macos] In a Swift CLI helper, `NSWorkspace` observers run only while the main run loop runs. `RunLoop.main.run(mode:before:)` did not return after a `queue: nil` observer. Use `queue: .main` and zero-timeout `CFRunLoopRunInMode` passes before each check. (evidence: GH-652, `crates/keld-host/tests/no_flag/macos/renderer_bridge.rs`)
- 2026-10-30 [test] Bun uses the concurrent JIT for a file but not for `bun -e`, so `BUN_JSC_dumpOptions=2 bun -e` shows the wrong `useConcurrentJIT` value for a file run. Heap and release tests can differ between the two modes. Same in Bun 1.5.0. (evidence: #1287)
- 2026-11-05 [test/windows] `WindowFromPoint` skips a STATIC control, because its caption returns `HTTRANSPARENT`. A BUTTON returns `HTCAPTION`, but another window can cover it. Make the test window topmost for the click, and check delivery: a successful `SetWindowPos` does not prove visibility. (evidence: PR #1403, `crates/keld-host/tests/no_flag/windows/support/window/native_caption_click.rs`)

## tooling

- 2026-07-08 [tooling] cargo-deny `unmaintained` accepts `all|workspace|transitive|none`, not `warn`. (evidence: `deny.toml`, cargo-deny 0.19)
- 2026-10-31 [tooling] `session_closeout.py` errors do not name the field. `unknown fields`: a finding link is `remote_receipt`, not `url`. `empty text`: a tracked or implemented finding also needs `owner` and `next_action`. `retained source ref changed`: `source_ref` must resolve to the receipt `head`. (evidence: PR #1369, `tools/session_closeout.py`)

## ts

- 2026-08-18 [ts] Bun reports `unhandledRejection` in a later macrotask: after two `await Promise.resolve()` the count is still 0. Await `setImmediate` before you read the count. Same in Bun 1.5.0. (evidence: `packages/@keld/electron/fixtures/app_ready.ts`)
- 2026-08-18 [ts] `bun test` shares one module cache across files, so a stub in one file changes the next file, and the file order is not alphabetical. Use a child process for the stub. Same in Bun 1.5.0. (evidence: `packages/@keld/electron/src/app.test.ts`)
- 2026-10-08 [ts/macos] `Bun.connect` cannot half-close a Unix socket: `shutdown(true)` and `end()` close both directions. `end()` of `node:net` does half-close. Same in Bun 1.5.0. (evidence: `docs/specs/gh527-worker-owned-blocking-call-transport.md` §4.9)

## update

- 2026-09-27 [update/windows] PowerShell redirection treats the `?` in a `\\?\Volume` path as a wildcard. Write such files with .NET calls that take a literal path. (evidence: KEL-266)

## wv

- 2026-07-08 [wv/macos] The macOS backend is interim: it uses Tao and Wry. Architecture 05 §1 asks for direct objc2 bindings. (evidence: `crates/keld-wv/src/wkwebview/mod.rs`, `docs/engineering/decisions.md`)
- 2026-08-12 [wv/macos] A normal unit test must not create `WkWebViewEngine` or a Tao `EventLoop`: it starts AppKit and needs the main thread. Test pure parts there; use a `harness = false` test or `just hello` for the GUI. (evidence: KEL-26, `crates/keld-wv/src/wkwebview/mod.rs`, `crates/keld-core/Cargo.toml`)
- 2026-08-15 [wv/windows] Creation of the WebView2 controller starts the browser processes and took 313-506 ms; creation of the environment took 3-6 ms. `AddScriptToExecuteOnDocumentCreated` blocked the UI thread for 96-109 ms in Wry 0.56.1, so use its asynchronous completion handler. (evidence: KEL-65, `crates/keld-wv/src/webview2/mod.rs`)
- 2026-09-26 [wv/windows] WebView2 can open HTTP connections and send nothing on them. A test server that reads one connection at a time then stalls. Read the accepted connections concurrently. (evidence: KEL-229, `crates/keld-host/tests/no_flag/windows/renderer_connections.rs`)
- 2026-11-05 [wv/windows] After `SW_MINIMIZE`, Windows 11 26H2 reported no active or focused window on the Host thread, but the public focus state stayed stale (Tao 0.35.3). Keld samples the foreground at Tao's outer message hook; do not add a second WndProc or a timer. (evidence: PR #1403, `crates/keld-wv/src/webview2/activation_observer.rs`)
