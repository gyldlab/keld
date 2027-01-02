# KELD error codes

Canonical registry for `docs/architecture/07-agent-experience.md` §2.
This file **is** the docs stub: one `## KELD-…` heading per code. There is no
error website in v0; `KeldErrorObject.docs` still uses the
`https://keld.dev/e/<code>` URL shape for agents.

CI: `crates/keld-cli/tests/error_registry.rs` (runs with workspace nextest).

- Duplicate `## KELD-…` headings fail the test.
- A `KELD-*` code in `keld-ipc` / `keld-wv` / `keld-cli` / `keld-guard` /
  `keld-runtime` / `keld-native` / `keld-compat` / `keld-core` / `keld-update` /
  `keld-pack` / `keld-host` / `keld-updater-helper` `src`, `keld-cli` templates, the
  `@keld/kipc` TypeScript transport `src`, the `@keld/api` public API `src`, the
  `@keld/electron` compatibility facade `src`, the `@keld/electron-updater`
  compatibility updater `src`, or workspace `tools/`
  that has no heading here fails the test.
- A heading here that is not emitted in those trees fails the test.
- Every entry MUST have non-empty `crate`, `message`, and `fix` lines.

Hyphenated (`KELD-CLI-020`) and compact (`KELD-MCP001`) forms are both valid;
match the crate that already emits the code. Do not invent a third spelling.

## Adding a code

1. Pick the next free number in that area (do not reuse).
2. Add a heading + the three fields below.
3. Emit the same code from `Display` / `KeldErrorObject`, with the `fix` in the
   message.
4. Run `cargo nextest run -p keld-cli -- error_registry`.

## KELD-API-001

- crate: @keld/api
- message: Application channel call failed, so application code may have run; or the declared channel configuration is invalid
- fix: Do not resend a failed call automatically: its handler may have run. Check the declared application channel, handler registration, request/reply codecs and kipc frame-size bounds; diagnose handler failures in the application code.

## KELD-API-002

- crate: @keld/api
- message: Application channel has no registered handler; the call reached Bun and no application code ran
- fix: Register every channels.handle handler synchronously at module top level, before the first app.whenReady() and before any fs or auth call; then the page may resend the call once.

## KELD-IPC-001

- crate: keld-ipc
- message: I/O error on the kipc control plane
- fix: Check the app-link path is live and the peer has not closed the socket.

## KELD-IPC-002

- crate: keld-ipc
- message: Bad kipc frame header
- fix: Peers must speak kipc v2 with magic 'KI'.

## KELD-IPC-003

- crate: keld-ipc
- message: Postcard codec failure on a kipc payload
- fix: Payload must be postcard for the channel's schema type.

## KELD-IPC-004

- crate: keld-ipc
- message: Frame payload exceeds MAX_FRAME_LEN
- fix: Shrink the payload to at most MAX_FRAME_LEN (16 MiB). The shared-memory and `keld://` bulk planes are future designs, not available transports in the current implementation.

## KELD-IPC-005

- crate: keld-ipc
- message: Unexpected kipc frame or session state; a valid guarded call may instead be refused because its host-owned admission capacity is exhausted.
- fix: For terminal protocol rejection, check frame kind and channel match the session contract. For a correlated capacity refusal, wait for admitted work to finish before issuing new work; that call was not admitted and the link remains usable.
- status: Capacity refusal uses the IPC-owned `CallError::admission_capacity` constant only after the complete bounded frame is consumed under its original first-byte deadline. It is nonterminal and resource-free. Duplicate/invalid correlations, closed or poisoned admission, malformed headers, truncated bodies and deadline failures retain their terminal behavior.

## KELD-IPC-006

- crate: keld-ipc
- message: App-link I/O deadline exceeded
- fix: Check the peer is still running and sending kipc frames; a silent or wedged process will not be waited on forever.

## KELD-IPC-007

- crate: keld-ipc
- message: HELLO session token rejected
- fix: Mint the token with the host (`keld dev`) into KELD_APP_LINK as `<endpoint>#<64 hex chars>` and send those exact 32 bytes as the HELLO payload. A wrong HELLO semantic shape is `KELD-IPC-005`; `KELD-IPC-007` is reserved for invalid bootstrap token text or an exactly shaped foreign token.

## KELD-IPC-008

- crate: keld-ipc
- message: keld-attempt endpoint name refused before any open
- fix: Pass exactly one local `\\.\pipe\keld-attempt-<64 lowercase hex>` name; UNC, `\\?\`, other `keld-*` namespaces, uppercase hex and other lengths are refused.

## KELD-IPC-009

- crate: keld-ipc
- message: keld-attempt endpoint name already exists
- fix: Refuse this attempt before any protected write; never reuse, wait for or connect to a name that another process created.

## KELD-IPC-010

- crate: keld-ipc
- message: keld-attempt endpoint security readback mismatch
- fix: Refuse the endpoint without sending anything: only the owner's exact form (owner, protected DACL, Medium no-write-up label, remote clients rejected, non-inheritable handle) is admitted.

## KELD-IPC-011

- crate: keld-ipc
- message: SID is not a valid binary Windows SID
- fix: Pass the exact TokenUser SID bytes from query_windows_peer_token_facts.

## KELD-IPC-012

- crate: keld-ipc
- message: Windows call failed for a keld-attempt endpoint
- fix: Check that the endpoint exists, and that the creating token can assign the form's owner (a Medium token cannot assign BUILTIN Administrators).

## KELD-IPC-013

- crate: keld-ipc
- message: keld-attempt server runs in another session than the client
- fix: Refuse the endpoint without sending anything: only an owner in the client's own session is admitted.

## KELD-IPC-014

- crate: keld-ipc
- message: keld-attempt locator input refused
- fix: Pass the provenance-derived installation ID and the attempt and health-channel IDs that keld-update minted: each nonzero and no two equal.

## KELD-IPC-015

- crate: keld-ipc
- message: keld-attempt record refused (magic not admitted at its position, truncated, trailing bytes, or a class or result byte outside its closed set or position)
- fix: End the exchange without reading further: before KELD-AR1 refuse the claimant, which then refuses its own start with WriterActive; after it, the owner cannot commit health and rolls back, and a candidate that cannot read a valid KELD-AK1 never arms its recovery gate.

## KELD-IPC-016

- crate: keld-ipc
- message: keld-attempt record does not bind this attempt (foreign installation, process ID, locator, transcript or boot acknowledgement mismatch)
- fix: The peer is not bound to this attempt. End the exchange: before KELD-AR1 refuse the claimant; after it, the owner rolls back.

## KELD-IPC-017

- crate: keld-ipc
- message: keld-attempt record I/O failed (end of file, read or write failure, or expired deadline)
- fix: End the exchange; never retry or wait past the deadline: before KELD-AR1 refuse the claimant; after it, the owner cannot commit health and rolls back, and a candidate that cannot read a valid KELD-AK1 never arms its recovery gate.

## KELD-IPC-018

- crate: keld-ipc
- message: no keld-attempt claimant was accepted before the claim deadline; the endpoint is closed
- fix: Roll the attempt back: health cannot commit, and refused claimants never extend this deadline.

## KELD-IPC-019

- crate: keld-ipc
- message: keld-attempt exchange step refused out of order; nothing was sent or read
- fix: Follow the KEL-53 health sequence: the claim, KELD-AB1, KELD-AY1 (or KELD-AF1), the owner's health window, then one KELD-AK1; after a failure the owner only rolls back and the candidate never arms.

## KELD-IPC-020

- crate: keld-ipc
- message: keld-attempt health not proven (the candidate reported KELD-AF1, or the owner's health window saw a byte, end of file, an exited or unreadable launched process, or a window already over when first awaited)
- fix: The owner cannot commit health: roll the attempt back, writing KELD-AK1 rolled back once while the connection is still open, then end the candidate family.

## KELD-IPC-021

- crate: keld-ipc
- message: keld-attempt health rolled back by the owner (KELD-AK1 result 2)
- fix: Never arm the recovery gate: end the host on any later application-generation exit.

## KELD-IPC-022

- crate: @keld/kipc
- message: link closed before the host replied; no reply was received and the call's host effect is unknown
- fix: Treat the call as not answered. The role's link is gone: check the host log for the close cause, and do not retry on this link, because it cannot reconnect.

## KELD-IPC-023

- crate: keld-ipc
- message: role generation retired before this call completed
- fix: The role instance is being replaced or stopped, and the call's host effect is unknown: its handler may have run. Do not replay it, here or from the successor generation, without an idempotency contract for that call.

## KELD-IPC-024

- crate: keld-ipc
- message: session ended by an accepted Quit before this call completed
- fix: The application is quitting. Do not issue new work; finish only the shutdown path.

## KELD-IPC-025

- crate: @keld/kipc
- message: transport Worker dead or unresponsive; the role's link is lost
- fix: The role has no link and cannot reconnect. Report the crash. The host restarts the role per its policy; check the role log for the Worker's last error.

## KELD-IPC-026

- crate: @keld/kipc
- message: parked ring or reply slot full; the link was closed rather than drop a frame
- fix: Raise ringBytes, ringRecords or replyBytes at WorkerLink.open, or reduce the host event rate toward this role. Retained events were delivered in order.

## KELD-IPC-027

- crate: @keld/kipc
- message: too many unanswered calls; the link was closed rather than track another abandoned id
- fix: The host is not answering this role's calls. Check the host log for the stalled handler; raise call deadlines only if the host is slow rather than stuck. The role's link is gone and cannot reconnect.

## KELD-IPC-028

- crate: keld-ipc
- message: the keld-attempt claim wait was cancelled by its owner before a claimant was accepted (the launched candidate's handle signaled, or the owner ended the wait); the endpoint is closed
- fix: Roll the attempt back: health cannot commit, and end the candidate family if any of it still runs.

## KELD-IPC-029

- crate: @keld/kipc
- message: A present Host launch-facts record is malformed, unsupported or oversized, or installed startup has no installed record
- fix: Rebuild and launch through the qualified Host. Do not substitute application globals, environment values or mixed development/installed records for the private Host data.

## KELD-WV-001

- crate: keld-wv
- message: No webview backend for this OS
- fix: Track the named issue, or run on macOS, Windows, or Linux — all three have live backends since KEL-28 (2026-08-16).

## KELD-WV-002

- crate: keld-wv
- message: Window creation failed
- fix: Check display permissions and that a window server is available.

## KELD-WV-003

- crate: keld-wv
- message: Webview creation failed
- fix: On macOS ensure WKWebView is available (10.13+); on Windows inspect the WebView2 HRESULT, profile permissions and controller state.

## KELD-WV-004

- crate: keld-wv
- message: Event loop error
- fix: Check the window server is running and the event loop was started on the UI thread.

## KELD-WV-005

- crate: keld-wv
- message: Navigation (load HTML/URL) failed, or the Host refused what a page asked for
- fix: Check the target URL scheme and that the webview still exists. A page cannot reload or leave its own document; load the page again from the app main instead. For a refused page resource, request fewer files at once.

## KELD-WV-006

- crate: keld-wv
- message: Script evaluation failed
- fix: Verify the script parses and the webview finished creating.

## KELD-WV-007

- crate: keld-wv
- message: Unknown webview id
- fix: Create one with `WebEngine::create` and drop stale ids after `destroy`.

## KELD-WV-008

- crate: keld-wv
- message: WebView2 runtime unavailable
- fix: Install the Evergreen Runtime from https://developer.microsoft.com/microsoft-edge/webview2/ and re-run. Keld will not download or execute an installer for you.

## KELD-WV-009

- crate: keld-wv
- message: Persistent profile identity, namespace, ownership, or lifecycle selection failed closed
- fix: Use a platform-verified package identity for release or a fresh host-minted ephemeral development session; then repair the exact marker, registry intent, lease, lock order, or lifecycle release condition named by the error before starting a webview. Never select a default, suffixed, shared temporary, or caller-provided fallback store.

## KELD-WV-010

- crate: keld-wv
- message: Linux GPU safe-mode preparation failed
- fix: Launch through Keld's process entry before creating a webview; Keld exact-self re-execs with the mitigation, so do not mutate or export the process environment manually.

## KELD-WV-011

- crate: keld-wv
- message: Renderer bridge request refused before the host attempted any write: invalid, busy, stale, undeclared, or the application is quitting
- fix: Never resend the call automatically, whatever the detail says; a new invoke from a later user action is a new request. Invoke only the declared Keld renderer API with a valid payload, one call at a time, and never supply stale document state, undeclared channels, oversized payloads, or page-selected authority. Do not reload the document to recover. The `ipcRenderer.send` and preload paths also return this code; GH-1095 does not classify them.

## KELD-WV-012

- crate: keld-core
- message: Renderer request definitely not dispatched: no application generation was admitted, so the host wrote nothing and no application code ran
- fix: Resend at most once, as a new invoke, after a later user action or a reliable app signal; never from a timer or a retry loop. If the resend also fails with KELD-WV-012, surface it to the user. Keld itself never resends.

## KELD-WV-013

- crate: keld-core, keld-wv
- message: Renderer request outcome unknown: the host attempted the application write, or the page navigated while the call was pending, so the handler may have run
- fix: Never resend automatically. Treat the call as possibly run. Keld itself never resends.

## KELD-WV-014

- crate: keld-wv
- message: Original preload source was refused
- fix: Restore the independently pinned package image and create the window again; inspect the reported source-refusal detail rather than substituting another preload.

## KELD-WV-015

- crate: keld-wv
- message: A file that macOS asked the app to open, or a Dock click, did not reach the app
- fix: Open the file again once the app window is running. The app must listen for `open-file` and `activate` from its main module or `will-finish-launching`. Each item must be a local file whose path is valid UTF-8 and at most 4096 bytes; web addresses and other URL schemes are not files.

## KELD-CLI-010

- crate: keld-cli
- message: KELD_APP_LINK is unset in the app process
- fix: run the app with `keld dev`, not `bun` directly.

## KELD-CLI-020

- crate: keld-cli
- message: Invalid project name
- fix: Use lowercase letters, numbers, and hyphens.

## KELD-CLI-021

- crate: keld-cli
- message: Target directory already exists
- fix: Choose another name or remove the folder.

## KELD-CLI-022

- crate: keld-cli
- message: Failed to write the hello template
- fix: Resolve the reported I/O error and check that the parent path exists and is a writable directory. If the target directory was created, it may contain incomplete files. Inspect and preserve any files in that directory, then retry with an unused project name.

## KELD-CLI-030

- crate: keld-cli
- message: Dev session I/O error
- fix: Check that `bun` is on PATH and the project files are readable.

## KELD-CLI-031

- crate: keld-cli
- message: Dev session failed
- fix: Re-run `keld doctor` and fix the reported checks.

## KELD-CLI-032

- crate: keld-cli
- message: Environment checks failed
- fix: Fix the failed doctor checks listed in the message.

## KELD-CLI-033

- crate: keld-cli
- message: Bun runtime not found on PATH
- fix: install Bun from https://bun.sh and ensure `bun` is on PATH

## KELD-CLI-034

- crate: keld-cli
- message: Project layout incomplete
- fix: missing keld.config.ts or src/main.ts — run `keld create <name>` first

## KELD-CLI-035

- crate: keld-cli
- message: Cannot load renderer
- fix: Set `renderer` in keld.config.ts to a project-relative HTML file (no `..` or absolute paths) and create it.

## KELD-CLI-040

- crate: keld-cli
- message: Missing --link for ipc-client echo
- fix: set KELD_APP_LINK from `keld dev`

## KELD-CLI-041

- crate: keld-cli
- message: --message requires a value
- fix: Pass `--message <text>`.

## KELD-CLI-042

- crate: keld-cli
- message: --count missing or not a u32
- fix: Pass `--count <u32>`.

## KELD-CLI-043

- crate: keld-cli
- message: Unknown ipc-client echo flag
- fix: Use only `--link`, `--message`, and `--count`.

## KELD-CLI-044

- crate: keld-cli
- message: Unknown CLI flag
- fix: Use only the flags that verb documents (`keld doctor --json`; `keld create <name>` / `keld hello` / `keld dev` take none besides create's name).

## KELD-CLI-045

- crate: keld-cli
- message: Reserved CLI verb is not implemented
- fix: Use `keld create <name>` then `keld dev`; the implemented local packaging cell is `keld build --target macos-arm64` on Apple Silicon macOS. Track KEL-17 (migrate), KEL-19 (remaining packaging/ext), or KEL-13 (gen) for reserved verbs.

## KELD-CLI-046

- crate: keld-cli
- message: Unknown CLI command
- fix: Use a live verb: create, dev, build, doctor, mcp, hello, ipc-echo, ipc-client. The build command currently accepts only native macOS arm64 local packaging.

## KELD-CLI-047

- crate: keld-cli
- message: Owner-private no-flag boot staging failed
- fix: Fix the named project or installation input, or the reported staging integrity failure, then generate a fresh owner-private dev stage.

## KELD-CLI-048

- crate: keld-cli
- message: The delegated staged host exited unsuccessfully
- fix: Fix the preceding host diagnostic, then re-run `keld dev`.

## KELD-CLI-049

- crate: keld-cli
- message: Project path is not owned by the invoking OS principal
- fix: Move the project below a directory owned by the invoking user and correct the path's ownership before running Keld.

## KELD-CLI-050

- crate: keld-cli
- message: Owner-private staged host could not be launched
- fix: Verify `keld` and `keld-host` came from the same installation and the named staged path is executable. If cleanup also failed, remove only the named launch directory after confirming no staged process remains.

## KELD-CLI-051

- crate: keld-core
- message: A process argument is not valid Unicode
- fix: Pass every argument, including the program path, as valid Unicode text; rename or re-quote the offending path or name.

## KELD-CLI-052

- crate: keld-cli
- message: Local macOS packaging was refused during the named build phase
- fix: Use `keld build --target macos-arm64` on Apple Silicon macOS with closed literal application/build configuration, an explicitly declared Legacy permission profile, pinned Host/Bun inputs and a new output directory. Correct the named input or native-tool failure; do not bypass admission or edit a signed bundle.

## KELD-MCP001

- crate: keld-cli
- message: Failed to start the MCP tokio runtime
- fix: Reinstall the `keld` binary or report a bug.

## KELD-MCP002

- crate: keld-cli
- message: MCP stdio session ended with error
- fix: Ensure the client speaks MCP over stdio and keeps stdin open.

## KELD-MCP010

- crate: keld-cli
- message: Permissions manifest not found
- fix: create keld.permissions.jsonc at the tried path (expected file name: keld.permissions.jsonc)

## KELD-MCP011

- crate: keld-cli
- message: Permissions manifest is ambiguous, malformed, or exceeds 64 KiB
- fix: Remove duplicate keys, fix the JSONC, or reduce the file to 64 KiB or less.

## KELD-MCP012

- crate: keld-cli
- message: Unknown principal for permissions explain
- fix: v0 evaluate only supports principal "app"

## KELD-MCP013

- crate: keld-cli
- message: Permissions manifest exists but cannot be read
- fix: Check that the path is a readable file (not a directory) and retry.

## KELD-MCP014

- crate: keld-cli
- message: Channel grants are not evaluated in v0
- fix: omit `channel` — v0 evaluate covers app path/host scopes only

## KELD-MCP020

- crate: keld-cli
- message: Failed to serialize doctor findings
- fix: Re-run `keld doctor` without --json or report a bug.

## KELD-GUARD001

- crate: keld-guard
- message: Capability is not granted
- fix: Add a grant for that capability in keld.permissions.jsonc.

## KELD-GUARD002

- crate: keld-guard
- message: Capability denied by scope
- fix: Widen that grant's scope in keld.permissions.jsonc so it includes the requested path.

## KELD-GUARD003

- crate: keld-guard
- message: Channel is not granted to this principal
- fix: Add the channel to this principal's channels list in keld.permissions.jsonc.

## KELD-GUARD004

- crate: keld-guard
- message: Permissions manifest not found or unreadable
- fix: Create keld.permissions.jsonc at that path.

## KELD-GUARD005

- crate: keld-guard
- message: Permissions manifest is not UTF-8, is ambiguous, is not valid JSONC, or contains a malformed auth issuer grant
- fix: Write UTF-8, remove duplicate object keys, fix the JSON, or remove `**` and control characters from `app.auth.begin`/`app.auth.token` issuer literals (comments are allowed; trailing commas are not).

## KELD-GUARD006

- crate: keld-guard
- message: v0 evaluate does not apply app grants to this principal
- fix: Do not apply `/app` scopes to a webview or plugin principal; window-level grants are not in this slice.

## KELD-GUARD007

- crate: keld-guard
- message: Camera/microphone requires a minted webview principal
- fix: Mint the requesting webview principal before evaluating the capability. Do not present AppProcess.

## KELD-GUARD008

- crate: keld-guard
- message: Required strict-profile OS primitive is unavailable
- fix: Do not start a child and do not restart unsandboxed; keep requested=Strict or declare explicit Keld legacy.

## KELD-GUARD009

- crate: keld-guard
- message: Unexpected grant while requesting Strict
- fix: Do not start. Electron sandbox/appSandbox is not the Keld profile key; do not inherit the host sandbox.

## KELD-GUARD010

- crate: keld-guard
- message: Host handle would leak into the Strict child
- fix: Strip inherited handles to app-link + log sinks, then retry admission. Do not start.

## KELD-GUARD011

- crate: keld-guard
- message: Strict requested but the OS-containment proof is missing
- fix: Do not start a child and do not restart unsandboxed; keep requested=Strict or declare explicit Keld legacy.

## KELD-GUARD012

- crate: keld-guard
- message: Strict proof archive is stale for this artifact or policy generation
- fix: Do not start a child and do not restart unsandboxed; keep requested=Strict or declare explicit Keld legacy.

## KELD-GUARD013

- crate: keld-guard
- message: Strict proof identity does not match this spawn
- fix: Do not start a child and do not restart unsandboxed; keep requested=Strict or declare explicit Keld legacy.

## KELD-GUARD014

- crate: keld-guard
- message: Strict OS-containment catalog is incomplete
- fix: Do not start a child and do not restart unsandboxed; keep requested=Strict or declare explicit Keld legacy.

## KELD-GUARD015

- crate: keld-guard
- message: Strict archive row used the wrong layer or oracle (Display names recorded oracle, not only layer)
- fix: Do not start a child and do not restart unsandboxed; keep requested=Strict or declare explicit Keld legacy.

## KELD-GUARD017

- crate: keld-guard
- message: Permissions manifest exceeds the 64 KiB input limit
- fix: Reduce keld.permissions.jsonc to 64 KiB or less and retry.

## KELD-GUARD018

- crate: keld-guard
- message: A Windows token open, query, privilege lookup, duplication or impersonation call failed or returned malformed data
- fix: Retry from a fresh launch of the installed host; Keld never substitutes another token, changes a token's owner or DACL, or enables a privilege to get past this.

## KELD-GUARD019

- crate: keld-guard
- message: The updater helper runs in another session than the initiating token
- fix: Approve the elevation prompt in the initiating user's interactive session; a process in another session cannot launch the candidate there.

## KELD-GUARD020

- crate: keld-guard
- message: The updater helper token does not hold SeImpersonatePrivilege enabled
- fix: Approve the full elevated administrator prompt; Keld never enables a privilege as a fallback.

## KELD-GUARD021

- crate: keld-guard
- message: The calling thread is already impersonating when token-based impersonation starts
- fix: Revert the existing impersonation first; Keld refuses nested impersonation.

## KELD-GUARD022

- crate: keld-guard
- message: The logon-session query returned a status other than success or STATUS_NO_SUCH_LOGON_SESSION, or unusable data
- fix: Retry the update or recovery as an administrator; Keld accepts only success or STATUS_NO_SUCH_LOGON_SESSION from this query and halts on every other status.

## KELD-GUARD023

- crate: keld-guard
- message: The initiating logon session still exists with its recorded logon time
- fix: Sign out the initiating user or restart Windows, close every process that holds a token of that session, then run recovery again.

## KELD-GUARD024

- crate: keld-guard
- message: The initiating logon session does not exist or has no positive logon time to record
- fix: Start the update again from a live interactive sign-in.

## KELD-GUARD025

- crate: keld-guard
- message: The initiating token is elevated or not at Medium integrity
- fix: Start the update from the installed host as the signed-in user without elevation; Keld never substitutes another token.

## KELD-DOCS001

- crate: llms-docs
- message: Required documentation source is missing
- fix: Restore the source or remove its entry from the generator source list.

## KELD-DOCS002

- crate: llms-docs
- message: Required documentation source is empty
- fix: Add authoritative Markdown content or remove its source-list entry.

## KELD-DOCS003

- crate: llms-docs
- message: Documentation source is outside the authoritative corpus
- fix: Remove it from the source list and include only reviewed public Markdown.

## KELD-DOCS004

- crate: llms-docs
- message: Generated documentation output is missing or stale
- fix: Run `just llms` and commit both generated outputs.

## KELD-DOCS005

- crate: llms-docs
- message: Documentation generator invocation or file I/O failed
- fix: Follow the command-specific fix, correct the path or permissions, and rerun the generator.

## KELD-DOCS006

- crate: Mermaid documentation tools
- message: Mermaid documentation policy or pinned SVG rendering failed
- fix: Add the required accessibility metadata and canonical palette, then run `just mermaid-test`, `just mermaid-check`, and `just mermaid-render-check` with Docker available.

## KELD-DOCS007

- crate: product-status
- message: Product-status ledger generation or contract validation failed
- fix: Follow the emitted condition-specific repair, then run `just product-status-test`, `just product-status`, and `just product-status-check`.

## KELD-RUNTIME-001

- crate: keld-runtime
- message: The supervisor's first spawn of the app-process child failed
- fix: Check that `bun` is on PATH and re-run `keld doctor`.

## KELD-RUNTIME-002

- crate: keld-runtime
- message: The app-process child crashed repeatedly; the crash-loop breaker tripped
- fix: Fix the crash shown in the captured stderr, then re-run `keld dev`.

## KELD-RUNTIME-003

- crate: keld-runtime
- message: Prepared child lifecycle provisioning or revocation failed
- fix: Check the role bootstrap endpoint and its owner-only directory, then retry `keld dev`.

## KELD-RUNTIME-004

- crate: keld-runtime
- message: Virtual port end is not owned by the presented principal
- fix: Use the capability minted for the live role generation.

## KELD-RUNTIME-005

- crate: keld-runtime
- message: Virtual port principal generation is stale
- fix: Provision a fresh role generation before routing or transferring ports.

## KELD-RUNTIME-006

- crate: keld-runtime
- message: Virtual port end is closed or its pair was revoked
- fix: Create a new host-owned pair for the live role generations.

## KELD-RUNTIME-007

- crate: keld-runtime
- message: Virtual port transfer target is the current owner
- fix: Choose a different authenticated role generation.

## KELD-RUNTIME-008

- crate: keld-runtime
- message: Virtual port end was already transferred once
- fix: Port transfer is one-shot per end generation.

## KELD-RUNTIME-009

- crate: keld-runtime
- message: Original virtual port owner cannot transfer after relinquishing the end
- fix: Use the current owner's capability.

## KELD-RUNTIME-010

- crate: keld-runtime
- message: Virtual port queue is full
- fix: Drain the peer or close the end before sending more.

## KELD-RUNTIME-011

- crate: keld-runtime
- message: Virtual port message exceeds inline length limit
- fix: Split the payload or use a later bulk lane when available.

## KELD-RUNTIME-012

- crate: keld-runtime
- message: A supervised app-process generation self-terminated without tripping the crash-loop breaker, including status zero
- fix: Apply the owning session policy. The no-flag host tears down on an unrequested status-zero exit; an accepted correlated Quit or completed windowless work may accept status zero. For non-zero or signal termination, fix the captured stderr and relaunch the owning session.

## KELD-RUNTIME-013

- crate: keld-runtime
- message: The private macOS host-death guardian exited while the host session was still live
- fix: Confirm the registered-group fail-safe completed; restart the host session, diagnose the guardian exit, then relaunch the app.

## KELD-RUNTIME-014

- crate: keld-runtime
- message: Windows host-death Job installation failed before child creation
- fix: Stop before spawning Bun, verify nested Job support and exact non-breakaway `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` configuration, then retry.

## KELD-RUNTIME-015

- crate: keld-runtime
- message: Windows zero-capability LPAC admission failed
- fix: Do not start an unconfined replacement. Repair the AppContainer profile, reviewed path ACLs, explicit environment, or private inherited-handle allowlist and refresh the hostile proof.

## KELD-RUNTIME-016

- crate: keld-runtime
- message: Linux strict-profile construction, namespace, mount, seccomp, Landlock, FD isolation, readiness, or target exec failed
- fix: Do not start an uncontained replacement. For an unsupported architecture or unavailable unprivileged user namespaces, move the workload to a supported x86_64 host with unprivileged user namespaces. Otherwise install or repair the reviewed Bubblewrap and Keld launcher artifacts and the exact runtime-file, mount, seccomp, enabled-Landlock, readiness-channel, or target configuration, then refresh the hostile proof. A kernel without Landlock is recorded rather than treated as this error; `legacy` remains an explicit policy choice that forfeits the zero-authority claim and is never selected automatically.

## KELD-RUNTIME-017

- crate: keld-runtime
- message: A Windows connect-back claimant was not the exact launched and retained candidate process
- fix: No operator action for one refusal: the attempt owner disconnects that client and re-arms the endpoint, and a process that keeps connecting can at most cause a health timeout and the ordinary rollback. If the launched candidate itself is refused, report the refusal detail; do not weaken the process-object comparison.

## KELD-RUNTIME-018

- crate: keld-runtime
- message: Restricting a Windows process's DLL search to System32 failed
- fix: The process exits before loading any library or doing protected work; it never continues on the standard search path, which includes the current directory and PATH. Report the Windows error; the updater helper cannot run on a system that refuses `SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32)`.

## KELD-RUNTIME-019

- crate: keld-runtime
- message: An elevated `runas` launch of the Windows updater helper was refused or failed, and no helper process handle is retained
- fix: Follow the variant's guidance. For a path or argument refusal, derive the helper path again from the selected tree's admitted provenance and pass the host's own bootstrap endpoint name unchanged; never search for or substitute a helper. If the user declined the UAC prompt, nothing was launched and no protected state changed; offer the elevated action again only on a new user request. For a COM or shell failure, report the detail. When the shell returned no process handle, or the handle could not report its process ID, an elevated helper may already be running unbound: close the bootstrap endpoint so that the helper's server check refuses and it exits without a protected write, then report the detail.

## KELD-RUNTIME-020

- crate: keld-runtime
- message: The PerUserDirect candidate's same-token suspended launch, or an operation on its suspended child, failed
- fix: Start no candidate in its place: end the attempt Job and roll the attempt back, and never resume a child whose creation, Job membership or launch record was not proved. Correct the reported program path, working directory, environment or creation failure before the next attempt.

## KELD-NATIVE-001

- crate: keld-native
- message: A retained filesystem operation failed before a confirmed content effect
- fix: Repair the path, access, or storage failure and issue a fresh request.

## KELD-NATIVE-002

- crate: keld-native
- message: Retained traversal escaped, raced, or selected a forbidden final alias
- fix: Move the target beneath the granted root or use a direct approved scope.

## KELD-NATIVE-003

- crate: keld-native
- message: The selected filesystem object is non-regular, crosses a mount or volume boundary, or uses an unsupported reparse form
- fix: Use a local regular file under one retained filesystem root.

## KELD-NATIVE-004

- crate: keld-native
- message: A filesystem path, content, processed-component, or link-expansion limit was exceeded
- fix: Shorten the path/traversal or transfer at most 8 MiB in one request.

## KELD-NATIVE-005

- crate: keld-native
- message: The five-second cooperative filesystem budget expired before a write-content effect, or a read expired
- fix: Diagnose the filesystem and issue a fresh request only when it is safe.

## KELD-NATIVE-006

- crate: keld-native
- message: The filesystem operation observed cancellation before a write-content effect, or a read was cancelled
- fix: Wait for a fresh session generation before issuing another request.

## KELD-NATIVE-007

- crate: keld-native
- message: A write failed, expired, or was cancelled after create/truncate/write crossed the content-effect boundary
- fix: Inspect or explicitly rewrite the target using the reported acknowledged/requested byte counts; never auto-retry.

## KELD-NATIVE-008

- crate: keld-native
- message: Filesystem broker preparation failed or a call presented a different verified manifest snapshot
- fix: Repair the absolute serviceable scopes or use the same verified snapshot, then start a fresh session.

## KELD-NATIVE-009

- crate: keld-core
- message: The bounded native dialog request or generation nonce is invalid or was already accepted
- fix: Use positive increasing nonces from the current authenticated app-link generation and source-exact bounded options for the requested dialog.

## KELD-NATIVE-010

- crate: keld-core
- message: This form of native dialog presentation is not yet supported by the current platform adapter
- fix: Supply a live, visible parented BrowserWindow and only the dialog operation and options this platform admits; do not enter a synchronous modal loop inside Tao. Parentless presentation and hidden-parent synchronous fallback remain unqualified.

## KELD-NATIVE-011

- crate: keld-core
- message: The requested native dialog parent is not an authenticated current-role BrowserWindow
- fix: Use the Host-minted current-window reference, not a forged object or numeric native pointer.

## KELD-NATIVE-012

- crate: keld-core
- message: The native dialog parent was destroyed, closed, or belongs to a retired generation
- fix: Wait for the successor's current window admission before requesting a new native dialog.

## KELD-NATIVE-013

- crate: keld-core
- message: Another native dialog still owns this role's bounded panel capacity
- fix: Wait until the prior panel and its native callback have physically drained, then make a fresh request.

## KELD-NATIVE-014

- crate: keld-core
- message: The authenticated native dialog exceeded its own finite native interaction deadline
- fix: Inspect the real OS session and perform a new user-directed action; never automatically replay an unknown effect.

## KELD-NATIVE-015

- crate: keld-core
- message: The original native dialog operation was canceled before its terminal result committed
- fix: Treat the original correlation as canceled, not as a clicked Cancel button or an acknowledgement of the new Cancel correlation.

## KELD-NATIVE-016

- crate: keld-core
- message: The native dialog presentation or callback failed without a confirmed native result
- fix: Inspect the Host's reported native cause and retry only as a fresh user-directed action after physical cleanup.

## KELD-NATIVE-017

- crate: keld-native
- message: Native application-menu materialization failed without a confirmed installation receipt
- fix: Inspect Host/AppKit diagnostics and correct the cause before a fresh deliberate install; never replay an unknown effect automatically.

## KELD-COMPAT-001

- crate: keld-compat
- message: Compatibility evidence or denominator JSON exceeded the size cap
- fix: Split the ledger or shrink the document.

## KELD-COMPAT-002

- crate: keld-compat
- message: Compatibility evidence bytes are not UTF-8
- fix: Re-encode the document as UTF-8 without a BOM.

## KELD-COMPAT-003

- crate: keld-compat
- message: Compatibility evidence JSON is invalid or has trailing bytes
- fix: Supply a single UTF-8 JSON object with no trailing bytes.

## KELD-COMPAT-004

- crate: keld-compat
- message: Compatibility evidence schema is not a known v1 id
- fix: Use `keld.compat.evidence/v1` or `keld.compat.denominator/v1`.

## KELD-COMPAT-005

- crate: keld-compat
- message: Compatibility evidence record failed closed-set validation
- fix: Use the closed field set in docs/specs/kel74-compat-evidence-schema.md.

## KELD-COMPAT-006

- crate: keld-compat
- message: Compatibility waiver is missing, extra, or expired
- fix: Waive only with owner, reason, and a future YYYY-MM-DD expiry.

## KELD-COMPAT-007

- crate: keld-compat
- message: Compatibility evidence URI is a lead, not an immutable location
- fix: Use sha256:<64 lowercase hex> or an https URL with a public host (not loopback, RFC1918, CGNAT, NAT64/6to4, link-local, or unique-local; a colon in an unbracketed authority must be a decimal u16 port) whose blob/tree/raw (or GitHub raw CDN) ref is itself a 40- or 64-character lowercase-hex git object id — not a later path segment on a live branch; turn citations, sandbox paths, and mutable branch URLs are non-normative leads only.

## KELD-COMPAT-008

- crate: keld-compat
- message: Compatibility denominator is empty, duplicated, or unusable
- fix: Commit a v1 denominator with unique cells before scoring.

## KELD-COMPAT-009

- crate: keld-compat
- message: Two evidence records named the same denominator cell
- fix: Keep one record per (operation_id, oracle_id).

## KELD-COMPAT-010

- crate: @keld/electron
- message: BrowserWindow options would escalate renderer authority, or a native window reply did not meet the compatibility contract
- fix: Keep contextIsolation and webSecurity enabled, Node integration and insecure content disabled, then correct the named native response before retrying.

## KELD-COMPAT-011

- crate: @keld/electron
- message: An Electron window or its WebContents has already been destroyed
- fix: Stop using the destroyed window; create a new BrowserWindow after Host Ready.

## KELD-COMPAT-012

- crate: @keld/electron
- message: `app.quit()` asks every open window to close and ends the app after the last one, but it closed no window here: a window cannot be asked now because its page is still loading or already gone, the Host has not confirmed the open windows, or the app does not run as an installed Keld app. A direct Host Quit would skip the unsaved-document close veto
- fix: Quit again in a moment, or close each window first. `will-quit` and the rest of the Electron quit order belong to GH451; do not claim application compatibility until independently reviewed.

## KELD-COMPAT-013

- crate: @keld/electron
- message: An Electron main-process member that `@keld/electron` links but does not implement yet was called, read or constructed; the message names the member and its gyldlab/keld tracking issue
- fix: Follow the named tracking issue for the first supported release and guard or remove the call site until then. The binding exists only so the module links; a silent stub is forbidden.

## KELD-COMPAT-014

- crate: @keld/electron
- message: A second owner defined a conflicting or incompatible main-role process fact before the canonical installer
- fix: Remove the competing definition and use the process-facts owner through the Host-selected preload or facade import. A conflict refuses the complete set before writing another property.

## KELD-COMPAT-015

- crate: keld-core
- message: Host-owned macOS application-menu diagnostic for a refused install, an install with an unknown outcome, or a native activation failure
- fix: Inspect the Host menu diagnostic phase, result and cause code. A refusal can occur before native admission and does not establish that native work started. Correct the recorded cause before a fresh deliberate install; never replay an unknown effect.

## KELD-COMPAT-040

- crate: @keld/electron
- message: An app session fact was read but the Host did not deliver that fact to this role
- fix: Launch through a qualified Host that supplies the named fact, or handle the typed absence. Do not derive it from environment variables, cwd, argv, Intl or package.json.

## KELD-COMPAT-041

- crate: @keld/electron
- message: app.getPath received a non-string or an undocumented path name
- fix: Pass one of the documented names listed in the error. A recognized name can still have a typed absent Host fact.

## KELD-COMPAT-042

- crate: @keld/electron
- message: The application tried to assign app.name, which this bounded session-facts surface does not support
- fix: Declare the application name in keld.config.ts and rebuild. The Host owns the admitted name; setName remains separate work.

## KELD-COMPAT-050

- crate: @keld/electron-updater
- message: A packaged migrated app called checkForUpdates while its Host exposes no updater path
- fix: Keep updates disabled in the migrated app until the Host update channel exists (F09-T5, KEL-53). Do not restore an application-owned feed; setFeedURL is intentionally inert.

## KELD-COMPAT-051

- crate: @keld/electron
- message: A second Electron compatibility entry was evaluated within one application role
- fix: Use one installed @keld/electron package for all Electron imports; remove the competing evaluation rather than replacing the process-local identity marker.

## KELD-COMPAT-052

- crate: keld-native
- message: The menu projection is outside the approved bounded grammar or local ownership contract
- fix: Use this facade's Menu/MenuItem objects and the approved fields, types, roles and limits before requesting installation.

## KELD-COMPAT-053

- crate: keld-native
- message: Native custom-click or checkbox activation is unsupported until GH556
- fix: Keep the initial checkbox state and app data unchanged; use a supported role or wait for GH556's approved callback protocol.

## KELD-COMPAT-054

- crate: keld-native
- message: Native application-menu Quit/Cmd+Q is held until GH563's cancelable OS-quit integration
- fix: Close windows through their vetoable close policy; do not bypass the hold with native terminate or infer before-quit parity.

## KELD-COMPAT-098

- crate: @keld/electron
- message: A second ipcMain invoke handler was registered for an existing channel
- fix: Call ipcMain.removeHandler for that channel before registering a replacement; Electron keeps only one invoke handler per channel.

## KELD-COMPAT-099

- crate: @keld/electron
- message: The ipcMain invoke handler argument is not a function
- fix: Pass a function as the second argument of ipcMain.handle(channel, handler).

## KELD-COMPAT-100

- crate: @keld/kipc
- message: Unsupported value encountered by the bounded Electron endpoint-value codec
- fix: Replace the unsupported value with a supported, snapshot-safe endpoint value before sending; do not substitute an unbounded or ambient-authority object.

## KELD-COMPAT-101

- crate: @keld/kipc
- message: Malformed endpoint value or renderer argument encoding was refused
- fix: Correct the endpoint value encoding and declared value domain before sending it through the renderer channel.

## KELD-COMPAT-102

- crate: @keld/kipc
- message: Endpoint value exceeded the codec's bounded byte, depth, or node budget
- fix: Shrink or simplify the endpoint value to the approved codec limits before sending it.

## KELD-COMPAT-103

- crate: @keld/electron
- message: Original preload runtime refused a local page-to-application crossing or its callback did not complete
- fix: Correct the reported preload request, binding, document identity or value-bound failure; never infer that a missing page callback means the application effect did not run.

## KELD-CORE-030

- crate: keld-core
- message: Host-owned app-link I/O error
- fix: Check that the temp/session directory is writable.

## KELD-CORE-031

- crate: keld-core
- message: Host-owned hello session failed
- fix: Re-run `keld doctor` and fix the reported checks.

## KELD-CORE-032

- crate: keld-core
- message: Timed out waiting for a Bun ready marker
- fix: Confirm Bun is on PATH and the project entry speaks kipc.

## KELD-GUARD016

- crate: keld-guard
- message: Retained permissions-manifest bytes do not match the validated boot digest
- fix: Rebuild or re-sign the boot artifact so its digest matches the exact policy bytes.

## KELD-CORE-033

- crate: keld-core
- message: The supervised app process stopped while the host owned the window
- fix: Fix the cause named by the nested `KELD-RUNTIME-*` diagnostic, then relaunch the no-flag host or re-run `keld dev`.

## KELD-CORE-034

- crate: keld-core
- message: No-flag application boot is unavailable on this platform
- fix: Complete and prove the named KEL-96/T4 platform slice before launching the no-flag host.

## KELD-CORE-035

- crate: keld-core
- message: The private schema-v1 boot descriptor is invalid
- fix: Remove duplicate or unknown fields and regenerate a bounded strict schema-v1 `keld.boot.json`.

## KELD-CORE-036

- crate: keld-core
- message: The staged app root or a fixed boot target failed validation
- fix: For a staged app, regenerate the owner-private stage with exact mode, readable regular files, and no symlink or path escape. For an installed macOS app, reinstall the intact signed `.app`; do not edit its contents.

## KELD-CORE-037

- crate: keld-core
- message: The no-flag authenticated app session failed
- fix: Fix the named dev lease, guardian, app-link, Bun, window, or ordered-cleanup failure and relaunch the staged host.

## KELD-CORE-038

- crate: keld-core
- message: The window reference is stale, forged, or unavailable for this operation
- fix: Drop the reference in the 'closed' listener and use a live host-minted window reference admitted by this host.

## KELD-CORE-039

- crate: keld-core
- message: A host window identity counter is exhausted
- fix: End this app session and start a new one; never wrap or reuse window identities.

## KELD-CORE-040

- crate: keld-core
- message: The host window registry is not ready
- fix: Wait for the admitted facade readiness barrier on a live app session before creating or addressing windows.

## KELD-CORE-041

- crate: keld-core
- message: Native window or webview construction failed at the reported stage
- fix: Inspect the host's native error log, correct the reported construction failure, and start a new creation request.

## KELD-CORE-042

- crate: keld-core
- message: This platform has no admitted native window command implementation
- fix: Use a host with the qualified window backend; do not emulate native success or widen permissions.

## KELD-CORE-043

- crate: keld-core
- message: The window belongs to another or retired role instance
- fix: Subscribe through the current authenticated primary link and use only its replayed host-owned references.

## KELD-CORE-044

- crate: keld-core
- message: The application Ready milestone came from the wrong boot kind or was delivered more than once
- fix: Deliver only the selected boot kind's first Ready milestone; treat duplicate or foreign Ready as a terminal contract failure.

## KELD-CORE-045

- crate: keld-core
- message: The calling link has not subscribed to host window facts
- fix: Complete the admitted window subscription on this same live primary link before sending window calls.

## KELD-CORE-046

- crate: keld-core
- message: One native window has reached its Host-owned limit of 64 outstanding Destroy correlations awaiting physical release
- fix: Wait for that window's native Released event and its deferred replies, or retire the calling role; do not retry Destroy in a loop while release is outstanding.

## KELD-CORE-047

- crate: keld-core
- message: This Host session has reached its cumulative distinct-window admission capacity, including destroyed window identities
- fix: Start a fresh Host session to mint further window identities. Do not retry Create within this session, recycle a retired identity, or bypass the native admission limit. The candidate numeric capacity remains unapproved pending GH1149.

## KELD-CORE-048

- crate: keld-core
- message: The Host session has reached its limit of 1,024 outstanding Destroy correlations across all windows
- fix: Wait for native Released to retire admitted correlations, or retire the owning primary role; do not retry Destroy in a loop while the session budget is exhausted.

## KELD-CORE-049

- crate: keld-core
- message: The Host's native desktop display or appearance snapshot is unavailable
- fix: Correct the native display or appearance capture error reported by the Host and relaunch; do not fabricate desktop facts.

## KELD-CORE-050

- crate: keld-core
- message: An original document load is already pending for this window
- fix: Wait for that window's actual native load finish or failure before issuing another original load.

## KELD-CORE-051

- crate: keld-core
- message: Verified original document source, selected URI, preload or native admission is unavailable or refused
- fix: Prepare the verified original resource graph and exact selected entry or preload with bounded arguments; resolve the reported source or native admission failure before a new explicit request.

## KELD-CORE-052

- crate: keld-core
- message: The admitted original native navigation failed or its document was revoked
- fix: Treat the original load as failed; use a new explicit load against a current live window after correcting the native failure or revocation cause.

## KELD-CORE-053

- crate: keld-core
- message: A window closed before its admitted original document load finished
- fix: Use a current live window for a new explicit load; do not reuse the closed window's pending correlation.

## KELD-CORE-054

- crate: keld-core
- message: The original document close was not admitted because its current document or ownership is stale or unavailable
- fix: Preserve the current window and document, ignore the old result, and wait for a new explicit current-document close action; do not infer that a stale event can close the latest document.

## KELD-CORE-055

- crate: keld-host
- message: A private keld-host role was started with arguments that it does not accept, or this build does not have that role
- fix: Do not start a private role by hand. Use `keld dev` or the staged host, which start it with the exact arguments; build the test host with the feature that the test role needs.

## KELD-UPDATE-001

- crate: keld-update
- message: Direct-update provenance is missing or not OS-protected
- fix: Reinstall with a supported direct installer and restore its protected commit record before checking for updates.

## KELD-UPDATE-002

- crate: keld-update
- message: A package manager or store owns this installation
- fix: Use the mechanism named by protected provenance; Keld must not mutate the installation directly.

## KELD-UPDATE-003

- crate: keld-update
- message: Protected direct-install provenance does not match the running host or baseline contract
- fix: Stop before feed access and repair or reinstall the direct package.

## KELD-UPDATE-004

- crate: keld-update
- message: Detached update-manifest authentication failed
- fix: Do not parse or activate the feed; publish the literal manifest bytes signed by the compiled-in release key.

## KELD-UPDATE-005

- crate: keld-update
- message: Authenticated update-manifest JSON is ambiguous or invalid for schema v0
- fix: Publish one closed, duplicate-free v0 manifest with canonical sizes, digests, and strict semantic versions.

## KELD-UPDATE-006

- crate: keld-update
- message: The signed manifest names another app, channel, or target
- fix: Fetch the feed for the protected direct installation's exact app, channel, and compiled target.

## KELD-UPDATE-007

- crate: keld-update
- message: The protected semantic-version floor is missing or invalid
- fix: Restore the protected updater state from the installer or known-good record before polling.

## KELD-UPDATE-008

- crate: keld-update
- message: Compressed or decompressed full-artifact bytes do not equal the signed exact count
- fix: Discard the candidate and fetch the signed full artifact again.

## KELD-UPDATE-009

- crate: keld-update
- message: Downloaded or decompressed full-artifact BLAKE3 does not match the signed digest
- fix: Discard the candidate and fetch the signed full artifact again.

## KELD-UPDATE-010

- crate: keld-update
- message: Full-artifact stream I/O or zstd decoding failed
- fix: Preserve the current installation, repair the stream or staging sink, and retry.

## KELD-UPDATE-011

- crate: keld-update
- message: Verified package bytes do not match the canonical Windows v0 archive profile or exact no-migration policy
- fix: Discard the candidate and publish a canonical package containing the exact required update policy, signed by the release key.

## KELD-UPDATE-012

- crate: keld-update
- message: Protected Windows root admission or unpublished package extraction failed
- fix: Preserve any named incomplete stage for diagnosis, keep the current installation, and repair the protected staging root or artifact before retrying. Directory presence does not prove a runnable version.

## KELD-UPDATE-013

- crate: keld-update
- message: Exact baseline authentication or native bootstrap refused
- fix: Preserve incomplete state and repair the trusted installer configuration or protected scaffold. Do not reseed an existing installation.

## KELD-UPDATE-014

- crate: keld-update
- message: Local installer record is malformed, noncanonical or unsupported
- fix: Preserve the record for diagnosis and repair or reinstall through the trusted installer. Record presence never proves protected state.

## KELD-UPDATE-015

- crate: keld-update
- message: An immutable Windows version could not be confirmed at its final publication boundary
- fix: Preserve the named stage and any transaction journal. If the destination may exist, do not select it from directory presence; inspect protected state and use journal-bound recovery before retrying.

## KELD-UPDATE-016

- crate: keld-update
- message: The common journaled activation transaction refused or could not confirm a step
- fix: Follow the reported effect. Without a journal, correct the refused input before a new attempt. Outside `MachineUacDirect`, with a journal, preserve it and the versions and continue only through journal-bound recovery under the writer lease. Resolved leftovers need no action. An unjournaled published version halts later writers until the explicit unjournaled-version repair retires it under the writer lease; an unknown or damaged entry that the repair refuses needs manual recovery. When a conflicting handle, normally the updater's exclusive writer lease, holds the activation lock, or an accepted connect-back candidate's boot read finds that the pending attempt is not the one whose owner accepted it, nothing was written: start nothing, and select again after that handle is released. When a `MachineUacDirect` startup reports that machine recovery is required, the ordinary process wrote nothing and preserved any activation journal, the pointers and the versions: start nothing, and follow the reported guidance, which names the recovery-only role of the elevated `keld-updater-helper.exe`; while this release does not provide that role, no supported resolution exists other than administrator action.

## KELD-UPDATE-017

- crate: keld-update
- message: The executable's build-time expected app identity is not a valid expectation
- fix: Rebuild `keld-host.exe` or `keld-updater-helper.exe` so keld-pack embeds a supported channel and the release's valid Ed25519 public key; the installed image refuses to run until then.

## KELD-UPDATE-018

- crate: keld-update
- message: The running executable is not bound to the installation it locates
- fix: Launch keld-host.exe from its installation's selected version tree, and start keld-updater-helper.exe only from its installation's protected version tree, as keld-host.exe or an administrator starts it; repair or reinstall through the trusted installer if the layout is damaged.

## KELD-UPDATE-019

- crate: keld-update
- message: The verified executable image does not carry exactly one readable, canonical expected-identity container
- fix: For nested `KELD-PACK-012`, make sure the volume is readable and relaunch; reinstall only if the failure persists. Reinstall the signed package if its executable image is damaged. For a new image, the packaging integration must embed one valid expected-identity container before signing; `keld build` packages only local macOS arm64 apps and cannot perform this repair. The installed image refuses to run until it carries a valid container.

## KELD-UPDATE-020

- crate: keld-update
- message: The verified signer of an installed executable is not the publisher or the app that the installation's protected provenance records
- fix: Reinstall the package from the publisher its installer recorded, signed for the app it recorded; an executable signed by another publisher or for another app never runs against this installation.

## KELD-UPDATE-021

- crate: keld-update
- message: The updater helper refused to anchor itself to its installation, or its image was not derived for a launch
- fix: Only a MachineUacDirect installation runs keld-updater-helper.exe, and only its journaled image or the image of the version its role requires; start nothing in its place, and repair or reinstall through the trusted installer if the installation is damaged.

## KELD-PACK-001

- crate: keld-pack
- message: Windows v0 package production requires a Windows host
- fix: Build this package on Windows for native namespace admission. No output was written.

## KELD-PACK-002

- crate: keld-pack
- message: Package metadata or its Windows namespace is invalid
- fix: Supply a complete regular-file/directory tree with canonical Windows names and leave the update policy file to the producer. No output was written.

## KELD-PACK-003

- crate: keld-pack
- message: A package source does not match its declared byte count
- fix: Discard partial output and rebuild from sources with correct lengths.

## KELD-PACK-004

- crate: keld-pack
- message: Package source, sink, or compression processing failed
- fix: Discard partial output, repair the source or sink, and rebuild the package.

## KELD-PACK-005

- crate: keld-pack
- message: Expected-app-identity payload bytes or fields are not canonical
- fix: Correct the app id (1-255 bytes), channel (1-16) or target (1-64) in the packaging configuration, with no control characters, and rebuild the image (`keld-host.exe` or `keld-updater-helper.exe`); never hand-edit the embedded bytes.

## KELD-PACK-006

- crate: keld-pack
- message: The executable image is not an admissible Windows x64 PE32+ executable
- fix: Use the unmodified prebuilt `keld-host.exe` or `keld-updater-helper.exe` of this Keld release; reinstall the signed package if an installed image is damaged.

## KELD-PACK-007

- crate: keld-pack
- message: The executable image carries no `.keldeai` expected-identity container
- fix: Reinstall the trusted signed package if this is an installed image. For a new image, the packaging integration must use `keld-pack` to embed the expected identity into the unsigned prebuilt `keld-host.exe` or `keld-updater-helper.exe` before signing. `keld build` packages only local macOS arm64 apps and cannot embed this container.

## KELD-PACK-008

- crate: keld-pack
- message: The executable image already carries a `.keldeai` expected-identity container, or more than one
- fix: Embed exactly once into the unmodified prebuilt `keld-host.exe` or `keld-updater-helper.exe`; never re-run embedding on its output.

## KELD-PACK-009

- crate: keld-pack
- message: The executable image is signed or has bytes after its last section
- fix: Embed into the unsigned prebuilt `keld-host.exe` or `keld-updater-helper.exe` before signing; never embed into a signed image or after appending data.

## KELD-PACK-010

- crate: keld-pack
- message: The executable image has no header room for the expected-identity container
- fix: Use a Keld-released prebuilt `keld-host.exe` or `keld-updater-helper.exe`; an image without header room is a Keld build defect to report.

## KELD-PACK-011

- crate: keld-pack
- message: The expected-identity container is not canonical
- fix: The image's identity container is damaged or was produced by another tool. Reinstall a trusted signed package or correct the Windows packaging integration's `keld-pack` embedding step before signing a new image. The local macOS build command does not implement this Windows producer or authenticate Windows installations. If the `keld-pack` writer reports a read-back self-check failure, discard its output and report a Keld build defect instead.

## KELD-PACK-012

- crate: keld-pack
- message: Reading the identity container of the verified executable (`keld-host.exe` or `keld-updater-helper.exe`) failed
- fix: Make sure its volume is readable and relaunch, and reinstall the signed package if the failure persists.

## KELD-PACK-013

- crate: keld-pack
- message: The local macOS bundle metadata is malformed or outside the closed schema
- fix: Rebuild with the supported macOS packager using valid literal application metadata and the exact qualified Bun digest. Remove duplicate, unknown or wrongly typed authoring fields; do not manually alter the sealed Info.plist.

## KELD-PACK-014

- crate: keld-pack
- message: Local macOS package construction or verification failed at the named phase
- fix: Correct the named missing, changed, escaping or incompatible input, executable mode, native signature or disk-image error, then build into a new output directory. Preserve the previous artifact and any reported cleanup failure. Do not use quarantine removal, deep signing or permission overrides as a remedy.

## KELD-HELPER-001

- crate: keld-updater-helper
- message: keld-updater-helper.exe was not started on Windows with exactly one accepted argument
- fix: It runs only on Windows and takes exactly one argument: keld-host.exe passes the activation rendezvous `\\.\pipe\keld-attempt-<64 lowercase hex>`, and keld-host.exe or an administrator passes `--recovery-role`. The argument conveys no authority, and the helper refuses before any open or write.

## KELD-HELPER-002

- crate: keld-updater-helper
- message: The updater helper could not verify its own image through the KEL-135 Authenticode verifier, so it could not anchor itself
- fix: Run only the signed keld-updater-helper.exe from its installation's protected version tree; repair or reinstall through the trusted installer if it is damaged.

## KELD-HELPER-003

- crate: keld-updater-helper
- message: The updater helper's activation role is not available in this release; it refused after anchoring itself, before the writer lease and any write
- fix: Nothing changed; keep running the current version. Activation through the updater helper ships with a later release.

## KELD-HELPER-004

- crate: keld-updater-helper
- message: The updater helper's recovery-only role is disabled in this release (RecoveryDisabled); it refused after anchoring itself, before the writer lease and any write
- fix: No supported resolution exists other than administrator action; any activation journal, the pointers and the versions are preserved, and no ordinary process repairs them.

## KELD-AUTH-002

- crate: keld-native
- module: auth
- message: The provider names no key in the closed v0 provider-profile table; AC14(a) is the only pre-Allow auth refusal.
- fix: Correct the quoted/escaped unknown provider key to one of the closed valid profile keys named by the auth diagnostic.
- status: Implemented T3 macOS provider-resolution source; route qualification remains bound to its recorded predicates, not established by this registry entry. Other OS-broker paths remain targets.


## KELD-AUTH-003

- crate: keld-native
- module: auth
- message: Exact-literal redirect mode is selected with a dynamic port before any socket attempt.
- fix: Configure the one registered fixed redirect port; bind-0 is not a fallback. If a socket was attempted and bind failed, use KELD-AUTH-004 instead.
- status: Implemented T3 macOS redirect-plan validation source; qualification is limited to recorded predicates, not every profile/mode. Other OS-broker paths remain targets.


## KELD-AUTH-010

- crate: keld-native
- module: auth
- message: The child-supplied login_hint exceeds its byte bound or contains a control character.
- fix: Correct only the named length or character-class constraint; never include the offending login_hint value in the diagnostic.
- status: Implemented T3 macOS post-Allow login-hint validation source; qualification is limited to recorded ordering and privacy predicates. Other OS-broker paths remain targets.


## KELD-AUTH-011

- crate: keld-native
- module: auth
- message: Loopback/scheme callback parsing or correlation failed, including malformed or ambiguous input and unknown/mismatched state. An IdP rejection of the authorization-code/verifier exchange is KELD-AUTH-013.
- fix: Discard the callback and restart the flow; never echo the received state.
- status: T3 macOS implements host-side callback parsing and state correlation. This entry does not establish other scheme/broker behavior or IdP PKCE validation.


## KELD-AUTH-012

- crate: keld-native
- module: auth
- message: The IdP returned an OAuth callback error such as access_denied, invalid_scope or interaction_required.
- fix: Treat the sanitized provider error code as the IdP decision, not Keld policy. Bound provider text to 256 bytes with truncation marked, strip controls and quote it in a delimited position after Keld’s code; never parse it to select a Keld code path.
- status: Implemented T3 macOS correlated provider-callback error and D18(a) sanitation source; qualification is predicate-specific. Other OS-broker paths remain targets.


## KELD-AUTH-013

- crate: keld-native
- module: auth
- message: Authorization-code-to-token exchange failed, or the IdP refused the scope set requested by auth.token.
- fix: Name transport failure versus IdP rejection and start only a new user-initiated operation; no automatic retry occurs. Sanitize any provider text under D18(a): bounded 256-byte quoted text, controls stripped and truncation marked, after Keld’s own code.
- status: Implemented T3 macOS transport and token-reply source; this registry entry proves neither complete exchange behavior nor T3 flow acceptance. Other OS-broker paths remain targets.


## KELD-AUTH-016

- crate: keld-native
- module: auth
- message: Authentication failed during local entropy, encoding, processing-bound, clock or internal-state processing; no existing AUTH001–015 condition applies.
- fix: Start a new user-initiated auth.begin. If the failure persists, report the static Keld diagnostic. Keep message/fix resource-free and constant; do not include credentials, account ids, issuer/request values, provider text or raw OS errors.
- status: T3 local-source contract; runtime evidence is predicate-specific and exact-source-bound. Never use for unresolved/stale account or AC13(d).


## KELD-AUTH-017

- crate: keld-native
- module: auth
- message: macOS reported a missing or invalid presentation context through the AS completion callback after the authentication attempt started.
- fix: Ensure the Keld window remains available and start a new user-initiated sign-in. Do not retry automatically, switch to loopback, or expose raw OS error text.
- status: T4 terminal callback classification; source and route-specific macOS acceptance remain bound to the current PR evidence.

## KELD-AUTH-004

- crate: keld-native
- module: auth
- message: Rung-3 loopback listener bind or system-browser launch failed.
- fix: For a bind failure, free the configured port or correct its registration; for a browser-launch failure, configure a working default browser. Name which operation failed.
- status: Implemented T3 macOS loopback-bind and system-browser-launch failure source; qualification is limited to recorded predicates. Other OS-broker paths remain targets.

## KELD-AUTH-006

- crate: keld-native
- module: auth
- message: Entra device-compliance Conditional Access requires a broker that this macOS host does not integrate.
- fix: Use a broker-capable managed-device application with Intune Company Portal / Enterprise SSO. ASWebAuthenticationSession or external-browser fallback cannot satisfy this supplied policy class.
- status: Implemented T4 private supplied-class refusal after Guard Allow. Public v0 requests remain unclassified; this entry makes no runtime classifier, managed-device or broker-compliance outcome claim.

## KELD-AUTH-007

- crate: keld-native
- module: auth
- message: The user cancelled the broker or external-user-agent dialog (canceledLogin class); the failure is non-terminal.
- fix: Retry only when initiated by the user. A defect-neutral default-browser hint is permitted; do not assert an Apple defect or retry automatically.
- status: Implemented T3 macOS owning-flow cancellation source; qualification is limited to recorded predicates and does not establish external-dialog cancellation. Other OS-broker paths remain targets.

## KELD-AUTH-008

- crate: keld-native
- module: auth
- message: The authorization step did not complete within the host bound.
- fix: Start a new user-initiated auth.begin; never retry automatically.
- status: Implemented T3 macOS authorization/launch deadline source; qualification is limited to recorded absolute-bound predicates. Other OS-broker paths remain targets.

## KELD-AUTH-009

- crate: keld-native
- module: auth
- message: Terminal invalid_grant refresh failure evicts the session and ends its liveness.
- fix: Sign in again through auth.begin; the host holds no durable credential.
- status: Implemented T3 macOS exact terminal-refresh classification and current-session eviction source; qualification is predicate-specific, not proof of every IdP outcome. Other OS-broker paths remain targets.

## KELD-AUTH-015

- crate: keld-native
- module: auth
- message: The resolved provider profile has no clientId, or its present asRedirect is invalid for the selected client/profile; both are refused only after Guard Allow.
- fix: Add the missing clientId or correct the invalid asRedirect registration under the named profile in the keld.config.ts auth section, then rebuild the boot descriptor. Name only the profile/configuration location, without account or session detail.
- status: Implemented T3 missing-client and T4 invalid-present-AS-binding refusal sources on macOS. Qualification is limited to recorded admission, denial-equality and registration predicates. Other OS-broker paths remain targets.
