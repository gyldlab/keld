# Keld Security Model — Default Deny, Generated, Auditable

Position in the field: Electron = opt-in checklist (forget one flag → RCE). Tauri =
right model (permissions/scopes/capabilities), hostile DX (hand-written JSON, wildcard
culture). Electrobun = no model. Deno Desktop = compile-time flags, no runtime
enforcement, no per-window separation. Keld's job: Tauri's rigor with zero-config feel.

## 1. Principals and trust

The three core principal classes are host, app-process role, and webview. Optional
native-addon workers, reviewed native plugins, the signed update relaunch helper and the
Machine-UAC updater helper have their own policy; they do not inherit identity or grants
from a core class.

| Principal | Trust | Authority |
|---|---|---|
| keld-host | trusted authority root | every framework-controlled privileged resource; enforces policy |
| app-process role (supervised Bun; one or more) | semi-trusted developer/extension code | only that host-minted role's grants |
| webview (host WebView id + navigation generation; origin is policy context) | untrusted | only what its capability block grants |
| native-addon worker (optional compat process) | untrusted native code | OS-sandboxed bounded profile; broker only, never host authority |
| native plugin (optional Rust, in-host) | trusted TCB code | manifest constrains registered channels; in-process code is not syscall-confined |
| update relaunch helper (optional signed process) | trusted narrow mechanism | verified staged artifact + exact install target only |
| Machine-UAC updater helper (`keld-updater-helper.exe`; `MachineUacDirect` only; target, not implemented) | trusted narrow elevated mechanism, started per attempt through explicit UAC | one installation's package/update roots through the common KEL-53 transaction, initiating-user candidate launch, and the recovery-only role; no app runtime, feed parser or persistent broker (KEL-53 criterion 17) |

Every dispatched kipc frame is associated with sender identity that the host minted;
peers never self-identify. The destination supervisor binds a principal to the accepted
link and passes it as trusted metadata beside the decoded frame—it is not a
caller-controlled wire field. Webview identity is likewise derived from the host's
engine/navigation registry. The guard (`keld-guard`) evaluates
`(principal, channel, args) → allow | deny(reason)` before any handler runs.
**Destination:** host-minted principal in every dispatch context; guard-before-handler
for every privileged call.
**v0:** `FrameHeader` is `{kind, flags, channel, corr, len}` — there is no
principal field on the wire. KEL-70 supervises the generic child but does not bind its
accepted link to a role principal. `keld-guard::evaluate` takes a `Principal` and
default-denies anything other than `AppProcess` (`KELD-GUARD006`) so `app`
scopes cannot be applied to a webview or plugin by accident. A page's message on
the Electron-compatible link needs an exact `el:` grant of its window, which
`RendererChannelQuery` checks (§3). Other page channels have no grant check. Echo dispatch does not call the guard — it is an
unprivileged demo channel (KEL-30), deliberately not routed through this.
`keld_ipc::guard_dispatch::dispatch_privileged` (KEL-69) is the sanctioned
guard-before-handler entry point for a privileged `Call`: it runs
`evaluate`, receives the first matching manifest index as an opaque
`ScopePermit`, and lends that permit to the handler closure only on `Allow`.
The callback result cannot borrow the permit; native code cannot mint a permit
or choose a grant index. This is verified
end-to-end over a real kipc session (real socket, real `HELLO` handshake,
real filesystem side effect gated on the decision). The KEL-130 library path
prepares a non-cloneable `FsBroker` from one digest-verified manifest, retains
each absolute filesystem scope anchor, and resolves bounded per-call traversal
relative to the guard-selected retained grant. It rejects unserviceable scopes,
snapshot mismatches, final exact-scope aliases, escapes, mount/volume crossings,
non-regular objects, and fixed path/content/component/link limits before exposing
bytes. The guarded app-link filesystem route is implemented (KEL-102/T3), with macOS
project-policy verification and absent-policy broker-deny fallback; incomplete non-macOS
policy producers, renderer forwarding, and full hostile/deadline/quiescence qualification
remain bounded and open.
Host-lifecycle `Quit` / `Ready` / `LastWindowClosed` (KEL-72,
`LIFECYCLE_CHANNEL`) are session control on an already-minted app-link, not
OS-authority handlers, and stay ungated like echo.

**Destination (KEL-75):** every supervised child role has a distinct principal and
app-link. A role does not inherit the primary app principal merely because the same
package spawned it. `keld.config.ts` declares the bundled entry and one lifecycle owner
(`primary`, `app-bound`, or `window-bound`); `keld.permissions.jsonc` declares a
generated role capability subset or an explicitly reviewed role-specific addition.
Neither a role name, PID, token, `KELD_APP_LINK`, caller payload nor Electron facade
option can select authority. The role schema is not live; the current manifest parser
accepts and ignores unknown keys (a `roles` key is ignored like `$schema`), so it
cannot grant any authority.

## 2. The manifest: `keld.permissions.jsonc`

One file. Reviewed like a lockfile. Wildcards allowed but linted loudly.

**Explicit-profile implementation (KEL-78 / GH #586 and #588):**
root `profile` in this file is the sole strict/legacy declaration. Omission never
selects legacy; a declaration is a request, not containment evidence. The
[profile amendment](../specs/kel78-explicit-legacy-profile/index.md) owns the exact grammar,
forfeiture, verified admission, and reporting. The parser and guarded macOS primary
launch enforce the declaration against the same digest-verified permissions bytes:
renderer/profile boots use schema 3 and facade/profile boots use schema 4. Legacy
retains authenticated, guarded supervision and prints its forfeiture before entry;
the known-uncontained macOS path refuses Strict. A matching integrated compiler/host
pair is required; adding a key to an older installation is not activation. Trusted
product admission receipts, release/install qualification, other-platform profile
support and Strict OS containment remain separate acceptance gates.

**v0 parser boundary:** `parse_manifest`, disk `load_manifest`, and MCP permission
explain accept at most 64 KiB. JSONC block comments must terminate, and decoded object
keys must be unique recursively (including escaped-equivalent spellings); ambiguity is
`KELD-GUARD005`, while oversize input is `KELD-GUARD017`. KEL-102's verified
retained-handle loader must reuse this parser and byte ceiling rather than add a second
manifest decoder.

```jsonc
{
  "$schema": "https://keld.dev/schemas/permissions-1.json",
  "app": {                                 // grants for the Bun app process
    "fs":      { "read": ["$APPDATA/**", "$DOCUMENTS/MyApp/**"], "write": ["$APPDATA/**"] },
    "net":     { "connect": ["https://api.myapp.com", "wss://sync.myapp.com"] },
    "shell":   { "open": ["https://docs.myapp.com/**"], "spawn": [{ "cmd": "$RESOURCES/bin/ffmpeg", "args": "reviewed" }] },
    "system":  ["dialog", "menu"],         // only these two names work today; see below
    "secrets": ["keychain:myapp/**"],
    // T3 macOS implementation: docs/specs/keld-auth.md. Each entry is a declared
    // issuer literal from that spec's closed v0 provider-profile table — the one
    // v0 row is `entra-common`. A literal that names no tabled profile matches
    // nothing the host ever asks for and therefore always denies.
    "auth":    { "begin": ["https://login.microsoftonline.com/common"],
                 "token": ["https://login.microsoftonline.com/common"] }
  },
  "windows": {
    "main":  { "channels": ["el:save-note", "el:open-note"], "web": { "csp": "original-editor-offline" } },
    "about": { "channels": [] }
  },
  "audit": { "log": "on-deny" }            // or "all" → structured audit trail
}
```

- **`windows` is now checked (GH-1404).** Each `channels` entry is one exact `el:`
  name; wildcards are refused. `web.csp` accepts only `original-editor-offline` and
  `original-editor-offline-empty-style`, which also admits style attributes and an empty
  `<style>` element. The wildcard form and the `default` and
  `static-only` policies below are targets, not values the parser accepts. Earlier
  versions ignored this whole block, so a manifest that uses those values now stops
  with `KELD-GUARD005`. An accepted value is not yet active everywhere: `web.csp` takes
  effect only for a migrated original app installed on macOS, and `channels` only for
  the Electron-compatible page link. An ordinary renderer app gets no policy from them.
- **`app.system` holds only `"dialog"` and `"menu"` today.** Any other or repeated
  entry denies both, because a mixed list could hide a grant that does nothing.
  Clipboard, notifications, tray and global shortcuts are targets.
- **Path and URL scopes** share one vetted-pattern matcher in the host (no regex
  injection). A `/**` suffix grants the node it names plus the hierarchy below it,
  and two rules stop it handing over an **authority** the operator never named.
  *A grant must name a destination:* if stripping `/**` leaves a scheme followed
  only by separators or ASCII whitespace — `"https://**"`, `"https:/**"`,
  `"https:///**"`, `"file:///**"`, and the same spellings with a literal tab,
  newline or carriage return after the colon — the grant matches nothing.
  Those spellings are refused together because they are not interchangeable to a
  parser: `https:/host` carries no `//`, so RFC 3986 reads a path, yet WHATWG URL
  parsing — a browser, `fetch`, a webview — still reads the host out of it, and it
  strips tab/LF/CR before parsing at all. The rule takes the WHATWG ASCII
  whitespace set (space, tab, LF, FF, CR), which is wider than that and only
  ever refuses more; vertical tab is not in it, and no URL parser accepts it. *A grant must not reach past the authority it does name:* for a
  scheme-qualified destination the grant must name the authority itself, and the
  prefix then matches only at a literal `/` separator.
  So `"https://api.myapp.com/**"` covers that origin's subtree and still denies the
  longer sibling `api.myapp.com.evil.test`. **No glob grants "any host" for a
  multi-character scheme** — name the origins. `**` is the only wildcard a path or
  URL scope has; a lone `*` matches literally. (Channel grants are a separate,
  not-yet-live vocabulary — see below.)
  Residuals, stated rather than left to be discovered. **A colon starts a scheme
  only at the very start of the grant** (RFC 3986 §3.1), so
  `$APPDATA/cache/https:/**`, `/srv/backup:/**`, `/C:/**` and `\\?\C:/**` all stay
  ordinary path globs. **A bare `X:` is a drive root**, so `C:/**` covers the
  drive; that exemption stops at the colon, so `a://**` is refused like any other
  scheme glob — but `C:/**` and `a:/**` are the same *shape*, so a one-letter
  scheme's `X:/**` is a path glob — one of the two shapes the guarantee above does
  not cover, the other being the schemeless `/**` and `//**` below. The
  doubled-separator drive spellings `C://**`, `C:///**`, `C:\/**` and `C:\\/**`
  all carry separators and are therefore inert; write `C:/**`. **A relative grant
  whose first segment ends in a colon** (`cache:/**`) is read as a scheme and is
  inert. The fix is to put something before the colon: `./cache:/**` or
  `$APPDATA/cache:/**` both work, while `$CACHE:/**` does not — a `$VAR` helps
  only as a prefix, not as a replacement for the colon-bearing segment. **A schemeless reference has no
  scheme to anchor to** and is matched as a path, so `/**` and `//**` are path
  globs carrying no authority guarantee — and on Windows that is not only a URL
  concern, since `//host/share/…` is a resolvable UNC path. **The separator is
  required literally**, so a grant ending at an origin does not cover that origin
  written with a port, query or fragment (`https://api.myapp.com:443/v1`,
  `…?q=1`, `…#f`): spell the destination the way the host will send it, port
  included. **A grant that names no destination is inert rather than rejected** —
  it loads, then authorises nothing, and no deny text or `keld doctor` check says
  so yet (KEL-212). Finally, the `..` rejection below is a literal-segment check:
  a percent-encoded `%2e%2e` is *not* decoded in v0, so it is rejected only once
  URL scopes become origin-aware.
  **Destination:** `$VARS` resolved by the host, then symlink/`..` traversal
  normalized after resolution — the classic scope-bypass bugs are test fixtures.
  URL scopes additionally become origin-aware (case folding, default ports,
  percent-encoding, userinfo, IDN); until then a scope beyond the authority rule
  is a byte comparison, so spell destinations exactly as the host will send them.
  **v0:** the capability-agnostic matcher still treats `$VARS` as literals and
  rejects `..`, so permission-explain tooling preserves that literal contract.
  Privileged `fs.read` / `fs.write` dispatch additionally requires one absolute
  forward-slash spelling with no empty, `.` or `..` component; malformed request
  syntax is `KELD-GUARD002` before the retained broker can query a resource.
  `FsBroker::prepare` separately rejects variable-bearing or
  platform-inapplicable filesystem scopes as `KELD-NATIVE-008`. Symlink
  canonicalization is not performed by the string matcher: KEL-130's retained
  component walker owns link resolution after Allow. The authority rule above
  **is** live in `keld-guard` (KEL-208); no URL-valued capability is wired to it yet.
  On Windows, generic filesystem components reject Win32-forbidden punctuation and
  controls, reserved device names, and trailing dot/space while permitting valid
  tilde-bearing filesystem paths. That generic grammar applies to filesystem grants
  and requests, IPC suffix validation, and native component traversal. The first
  package cell uses the stricter guard-owned package grammar in architecture 06 §4a,
  which rejects tilde; `validate_windows_package_paths` additionally requires
  Windows NormalizationC components and ordinal case-insensitive whole-path
  uniqueness. Neither lexical rule resolves filesystem aliases.
- **Channel grants** connect to the schema layer: a channel's declared capability set
  (from `.k.ts` contracts) must be ⊆ the caller's grants.
- **Role grants (destination):** a generated role capability record must be a subset of
  the app ceiling by default. Any additional role-specific authority is a separately
  versioned, reviewable manifest change; it cannot arise from an Electron
  `utilityProcess` option or child request. This schema is not live.
- **Auth grants (T3 macOS implementation; other OS-broker paths remain targets):** `app.auth.begin` and
  `app.auth.token` scopes are both issuer-URL exact string literals, compared by byte
  equality — after `evaluate`'s own `..`-segment rejection, which runs on the resource
  before any scope is matched, so a byte-equal pair containing a `..` segment still
  denies; no v0 issuer literal contains one. The account an `auth.token` call names is a
  host-resolved runtime selector, never a scope. The literal an operator may usefully
  author is a **declared issuer literal** of a profile in the spec's host-side, closed v0
  provider-profile table (one row, `entra-common` →
  `https://login.microsoftonline.com/common`); any other literal loads and then denies at
  call time, because it matches no resource the host ever presents. An entry containing
  `**` **or any Unicode control character** (`U+0000`–`U+001F`, `U+007F`,
  `U+0080`–`U+009F`) is rejected at manifest load — a rule **narrower** than the
  authority-anchoring one above, and still required after it, because the
  control-character half is what makes the spec's reserved sentinel unauthorable.
  Grants belong under `app` only; a top-level `auth` key is ignored like any other unknown
  top-level key (§1: the parser accepts and ignores unknown keys).
  `auth.token` is the one capability whose `ERR` `message` is a constant rather than the
  denial's full `Display` (`02-ipc.md` §2), because the requested resource is the thing
  being protected — on denials, and on the host-internal invariant path where the guard
  Allows but no session resolved, so the two cannot be told apart.
  Owner: `docs/specs/keld-auth.md` (KEL-89). Shared manifest loading rejects the
  malformed `auth.begin`/`auth.token` issuer entries above. Direct public serde
  deserialization is not that load path; AC13(d) separately owns its defense.
  The T3 macOS implementation supplies the auth channel, Core admission and
  Native runtime handler. Other OS-broker paths remain targets.
- **CSP injection (destination)** by default on every webview (`default` = self + keld:// + declared
  net hosts; `static-only` = no script eval, no net). Opt-out is a named, linted grant.

## 3. Zero-config feel: the manifest is generated, not hand-written

- **Destination:** `keld dev` runs with a **dev-permissive profile + recorder**: every
  would-be denial is allowed but recorded with a stack.
  **v0:** no dev-permissive profile and no denial recorder exist in the workspace;
  `evaluate` remains default-deny for the live call sites (media, host `fs` and T3 macOS auth), and
  echo / lifecycle stay ungated as in §1.
- `keld doctor --permissions` (and `keld build`) is **planned**: diffs recorded
  usage against the manifest and prints exact JSON patches ("your app called
  fs.read('~/Library/…'): add `$APPDATA/**` or change the call"). v0 `keld doctor`
  rejects unknown flags (`KELD-CLI-044`, exit 2); `--permissions` is not live.
- **Target, not live:** `keld migrate` classifies Electron API usage and under
  explicit `--write` consent may seed only reviewed literal grants. A dialog
  requires the exact `app.system` dialog grant, **not** an inferred fs-read
  scope for paths the user may later choose. Electron IPC channels require
  active main-side literals intersected with reviewed, implemented main-bound
  operation demand by method: `send` → `on`/`once`; `invoke` → `handle`/`handleOnce`
  only if the invoking facade supports `invoke`. This method-compatible
  intersection remains separate from the actual Host-owned window/document
  identity check before dispatch (#541/#552/#542); unsupported or non-main-bound
  calls seed no grant. `el:*`, wildcard/hostless globs
  and `$VAR` fs expansion are refused. Updater use does **not** seed a
  network grant: `autoUpdater` maps to the host-owned updater (§5), because
  application permissions cannot grant update authority and application roles
  cannot write updater metadata (architecture 06). F09-T5 (#581) owns any
  future trigger capability. Static analysis cannot grant OS authority.
  The first-proof migrator does not generate or edit filesystem scopes.
  Existing separately approved scopes retain their exact semantics under Legacy,
  including authenticated scoped Guard enforcement; missing open/save scopes
  require separate application/fixture manifest-owner work under the existing
  Guard/FS owners, not inference from dialogs or Legacy selection.
- CI mode (`keld build --frozen-permissions`) fails on any manifest drift — the
  lockfile discipline, applied to authority.

## 4. Enforcement mechanics (defense in depth)

1. **Broker pattern (always on)**: the only code with OS authority is the host. The app
   process gets no direct fs/net/shell APIs from Keld — `@keld/api` calls are kipc
   calls into guarded host handlers. (Bun itself can still `fs.read` — see layer 2.)
2. **OS sandbox on the app process (progressive)**: because *authority already lives in
   the host*, Keld can clamp Bun without moving broker authority into the child. The
   exact fail-closed contract is KEL-78, not this summary:
   - macOS: separately signed App Sandbox helper remains unverified; deprecated
     `sandbox_init` and inherit-from-host are rejected;
   - Windows: the live zero-capability LPAC + reviewed ACL/handle-list mechanism is the
     authority boundary; the non-breakaway Job is descendant cleanup, not authority;
   - Linux: the live T4 mechanism uses unprivileged Bubblewrap user/mount/PID/network
     namespaces, an empty-root exact-file mount policy, zero capabilities,
     `no_new_privs`, x86_64-only Keld seccomp filters (other architectures fail
     closed), and a stacked Landlock launcher. Its real hostile fixture and
     host-death/relaunch proof are platform evidence. KEL-96 consumes the
     mechanism for the no-flag primary with exact code/runtime/socket mounts;
     other named roles remain unverified until they consume a matching profile
     and archive.
   The only compatibility fallback is an explicit Keld `legacy` profile that forfeits
   the zero-authority claim. Electron `sandbox` / `appSandbox: "off"`, package names,
   missing primitives, and failed proofs never select or auto-downgrade into legacy.
3. **Webview hardening (always on)**: CSP injection, `keld://` scheme is
   fetch-isolated per principal, remote-content windows get `channels: []` unless
   granted, navigation policy hooks (allow-list), devtools off in release unless
   `web.devtools: true`.
   **v0:** new camera and microphone requests are explicitly default-denied by
   Keld on Linux, Windows, and macOS 12+: macOS/Linux install wry
   `with_permission_handler`; Windows registers WebView2
   `add_PermissionRequested` before first navigation. The callbacks evaluate
   `web.camera` / `web.microphone` as the requesting `Principal::Webview`
   (host-minted `WebviewId`, generation `0`). Wry exposes no origin; WebView2
   exposes `Uri`, but Keld's v0 adapter currently reads only `PermissionKind`
   and deliberately evaluates resource `*` without origin filtering. Pinned
   wry does not consume the macOS callback below 12 on debug hosts, and saved
   browser permission preferences can bypass
   new-request callbacks; oldest-macOS proof and KEL-135 profile-backed
   restart/revocation evidence remain open.
   Missing identity and `AppProcess` fail closed (`KELD-GUARD007`) so `/app`
   media grants cannot apply to a remote or other webview. A minted webview
   principal is still `KELD-GUARD006` until window-level grants exist. CSP
   injection,
   `keld://` isolation, navigation allow-lists, remote-content `channels: []`,
   and `web.devtools` are not in this slice.
4. **Supply-chain destination**: the planned CLI uses a 24 h `min-release-age` for
   template dependencies, while `keld.lock` pins host/Bun/polyfill-pack versions. The
   v0 update contract selects one compiled-in ed25519 key; a TUF-style rotating root
   remains later target behavior and requires a wire/trust review.

## 5. Update security (Windows baseline and staging implemented; activation in progress)

Current code verifies signed manifests/full artifacts and the Windows canonical
archive, and extracts to observed owner-private incomplete stages. KEL-266 adds an
actual SYSTEM-only protected machine-baseline installer/loader and SYSTEM staging
cell. For `PerUserDirect`, KEL-270 T4b adds the common journaled library transaction
(current/LKG publication, commit/rollback and crash recovery). Host consumption of the
active selection has landed: without a dev lease, the Windows host boots only the
authenticated installed package that KEL-53's executable-located selection admits
(KEL-254 T3 Part B). Host candidate launch and health observation, installer
integration and machine-mode activation remain absent. The `PerUserDirect` and
`MachineUacDirect` baseline initializers have landed as library entrypoints; installer
integration and mode-aware activation remain implementation work. Architecture 06 and
KEL-53 own
the exact support cells. The following is the reviewed full-lifecycle contract; no
mode is shipped from provenance or state-model code alone.
V0 update manifests are signed with
ed25519 and verified by the host's compiled-in public key (Architecture 06 defines
"compiled-in"; on Windows direct installs it is the signed `ExpectedAppIdentity`
payload). Every release has a bounded
full package whose transport and canonical
content have separate BLAKE3 checks; optional later deltas must reconstruct that same
full-content digest. Protected installer provenance, rather than path heuristics,
decides whether the direct updater owns the installation channel and records the explicit
install mode plus its mode-specific OS protection profile. Windows direct installs
target three cells: per-user is the default and updates under the same user's authority
without UAC; machine-wide explicit UAC obtains an elevated activation lease after
verification and staging; machine-wide seamless activation is opt-in and remains disabled
until its lifecycle proof and a separately approved architecture/spec amendment select
and qualify a narrow authority. KEL-270 does not select that mechanism. These modes use
the same verification, anti-downgrade, journal, exclusive activation, candidate health,
commit/rollback and crash-recovery state machine; only write-lease acquisition varies.
The Program Files UAC profile admits the trusted elevated writer (Administrators/SYSTEM)
and ordinary-user/Keld-role read/execute. Managed installs remain owned by their
deployment mechanism and must not gain a competing Keld writer. The per-user mode does
not claim protection from arbitrary native malware running as the installing user;
hostile Keld roles remain denied write access. Legacy same-user role mode refuses direct
update. The host keeps the
semantic-version trust floor separate from `current`, an exact attempt journal and
`last-known-good`; candidate health cannot advance LKG unless its private receipt
matches the journaled attempt and artifact. The Machine-UAC authority adapter is a fixed,
dedicated, minimal signed `keld-updater-helper.exe` invoked through explicit UAC, never
an elevated application host. It authenticates its bootstrap from the admitted host,
obtains the write lease and revalidates the user's cache input before any protected
write; KEL-53 criterion 17 and its single-writer transition own the exact order.
Any optional post-exit locked-file helper is a separate, narrower
component, not used in `MachineUacDirect`, that consumes only an already-protected journal,
its host-process wait handle and inherited protected
update-root/lock handles; it inherits no endpoint and has no
feed or package parser. The machine-seamless privileged trigger remains unselected until
its authentication and lifecycle contract passes. In the admitted profile,
application roles and webviews cannot write this state. Administrators and arbitrary
same-user native malware on an already compromised host account remain outside this
boundary. On Windows machine-wide modes, ordinary-user read access to `activation.lock`
allows a local native process to hold a conflicting share-mode handle and block a later
exclusive writer open. The updater must treat that sharing conflict as busy/refusal
before protected mutation; this is an availability-only residual, not a path to write
protected state. Keld does not promise machine-wide update availability against hostile
local native users. This behavior follows the documented
[CreateFile sharing rules](https://learn.microsoft.com/windows/win32/api/fileapi/nf-fileapi-createfilew).
Architecture 06
§4a owns exact ordering, recovery and package-cell admission.

## 6. What we deliberately do NOT promise (honesty ledger)

- The app process is the developer's own code; the sandbox protects the *user* from
  supply-chain compromise of that code, not the developer from themselves.
- Webview engine CVEs are the platform's (system engines) or ours to re-ship (pinned
  engines — pinned-engine apps inherit an Electron-style update duty; `keld doctor`
  nags on stale pins).
- No DRM/anti-tamper claims. Signed updates ≠ secure boot.
