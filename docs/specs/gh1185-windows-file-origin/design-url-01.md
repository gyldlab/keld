# GH-1185: URL parsing and document correlation (1/1)

Part of: [index](index.md)
Owns: Original lines 723–940; URL parsing and document correlation

## 4. Design: URL parsing and document correlation (1/1)

### 4.4 URL → root-relative components, the refusal contract, and document correlation

**One parser, one owner (decision 1).** In `keld-guard`:

```rust
pub struct AdmittedRootUrl { drive: u8, components: Vec<String> } // validate_fs_component per component; spelled from the handle's final long path
pub struct RootRelativeComponents(Vec<String>);                    // 1..=N; each validate_windows_package_component + NFC
pub enum FileUrlRefusal { NotFileScheme, Authority, NoDrive, DevicePrefix, ForbiddenEscape,
                          DecodedSeparator, DotSegment, OutsideRoot, Component(String), TooLong,
                          ShellLink }
pub enum RootSpelling { Exact, CaseVariant }                       // r17: lock 2, Case identity below
pub struct ParsedFileUrl { pub components: RootRelativeComponents, pub raw_query: Option<String>,
                           pub root_spelling: RootSpelling }
pub fn file_url_root_relative(url: &str, root: &AdmittedRootUrl) -> Result<ParsedFileUrl, FileUrlRefusal>;
```

It is pure except for the two already-sanctioned NLS calls relocated from
`validate_windows_package_paths` (R7, R8 NFC); R1–R6 and R9 are tested on every OS, R7/R8
goldens run on Windows. The root's own spelling is **Host-admitted**, never page-controlled:
it is derived once from the retained handle's final long path (`GetFinalPathNameByHandle`
`FILE_NAME_NORMALIZED`, as the existing `normalized_guid_path` in `windows_fs.rs:151` does)
and spelled as Bun's `__dirname` spells it, so a project under `C:\Users\John Doe\` or a
`RUNNER~1` profile boots.

**Case identity: two independent locks (r17, review 4429132878; A24, AC-30).** NTFS case
sensitivity is per directory, and the directory that decides a name is that name's parent:
Microsoft: "you can assign an attribute flag to make a directory case sensitive" (Learn
`wsl/case-sensitivity`, git `7b28cc1e`), and new directories "will inherit the case sensitivity
from its parent directory" (same page, which also warns that directories created by Windows
applications are not case sensitive and keeps a WSL 1 exception; the 2018 blog says "not
inherited"; AC-30's fixture reads the flag either way). So, on Microsoft's text and unmeasured on any device here (E16 below), the app root can be case-insensitive while a parent is
case-sensitive and holds `MyApp` beside `myapp`. R7 compares ignoring case, the cap-std walk
stays beneath the pinned `MyApp`, and Chromium reopens the raw spelling, which on that parent
names the sibling. Whether Chromium actually opens it is unmeasured; AC-30 records it either way.

- **Lock 1, admission.** Boot admission reads every directory from the root up to and including
  the volume root. Each is opened read-attributes, no-follow, spelled from the final path. An
  ancestor that is a reparse point refuses typed: INFERRED, a final path has no junction or symlink
  left, but a cloud, dedup or WOF tag or a folder mount point can remain (§4.3's consequence).
  `directory_case` then reads the volume attributes (`GetVolumeInformationByHandleW`, already in
  `windows_fs.rs`). If the volume does not report `FILE_CASE_SENSITIVE_SEARCH` ("The file system
  supports case-sensitive file names", `FILE_FS_ATTRIBUTE_INFORMATION`, git `d7a9f896`) it is
  INFERRED to hold no names that differ only by case, so there is no flag to read. If it does, the volume could
  support the flag and `GetFileInformationByHandleEx(FileCaseSensitiveInfo)` must succeed with
  `FILE_CS_FLAG_CASE_SENSITIVE_DIR` clear (0x1, `FILE_CASE_SENSITIVE_INFORMATION`, git
  `5ea3c2eb`). A set flag or a failed read on such a volume refuses typed, naming the directory.
  Microsoft: "The case sensitivity attribute can only be set on directories within an
  NTFS-formatted file system." A non-NTFS volume that reports the bit therefore either answers
  the read or is refused; a ReFS Dev Drive's answer is UNKNOWN (no such volume on the operator
  device). Microsoft's `GetFileInformationByHandleEx` class table stops at `0x14` and omits this
  class, while the enumeration lists it; the read is therefore device evidence, not a documented
  row. E16 (not elevated, n = 1): five NTFS paths, four directories and one file, each opened with
  `FILE_READ_ATTRIBUTES` and with zero access; 10 of 10 reads returned 0, with `0x3e72eff` volume
  flags (bit 0 set). That shows the read is callable and the default on paths nobody flagged. It
  never read a 1, and its WSL-share paths were malformed (one leading backslash, error 3), so it
  does not test a UNC path. A read of a set flag is AC-30's cell.
- **Can the flag change while the root is pinned?** Microsoft: "A directory must be empty in order
  to change the case sensitivity flag attribute on that directory", and "You cannot change the
  case sensitivity setting on a directory that contains other files or directories." Every
  ancestor contains the next component, the root contains the application, and the pin (A20)
  keeps them there, so by that rule neither can change during a session. The page also says "You
  cannot disable the case sensitivity flag on a directory containing folders/files whose names
  differ on only by case", which suggests disabling may work on some non-empty directories;
  disabling cannot create a sibling and does not help the attacker. Device status **UNKNOWN**:
  Microsoft requires "elevated permissions". E16's unelevated `SetFileInformationByHandle`
  (class 23, value 1) failed with 5 on an empty directory and on a non-empty one, with the flag
  reading 0 before and after, so that 5 is **not** proof of the must-be-empty rule;
  `fsutil setCaseSensitiveInfo enable` exited 0 while printing a failure, its code truncated; WSL
  `/mnt/d` xattr get and set failed with errno 95. **E16's limits:** the flag never read back as
  1, so inheritance, a case-colliding sibling, a non-empty clear and open-handle behaviour are
  unmeasured, and so are elevated and Developer-Mode behaviour; the Windows build is not recorded;
  its SHA256SUMS were generated at packing time, so they prove the copy, not the original run.
  Every claim here that rests on a flag value of 1 stays UNKNOWN until AC-30's elevated fixture
  runs; until then Microsoft's text is its only source. Containment does not depend on the
  answer, because of lock 2.
- **Lock 2, per request (holds even if lock 1 races).** R7 decides membership only and is never
  the reason for a reopen. The parser also reports `root_spelling`: `Exact` when the URL's drive
  letter equals the admitted one ASCII-case-insensitively and every leading root component equals
  the admitted spelling in UTF-16 code units, with no NLS call; otherwise `CaseVariant`. The drive
  letter is exempt because Chromium upper-cases it before the URL exists ("Normalize Windows drive
  letters to uppercase", `url/url_canon_fileurl.cc` L77 at `chromium/chromium` tag `156.0.8078.49`, the Chromium of Electron
  v45.1.0's `DEPS`; the runtime's own build is not public, so INFERRED for 156.0.4314.50; AC-1) and
  because it is one DOS-device name (INFERRED; one local `QueryDosDeviceW` read, outside E16 and
  unpublished, returned one target for `C:` and `c:`). Pass-through requires `Exact`. A `CaseVariant` request is **Host-served** from the
  pinned handle in every context, so no reopen happens, and it never falls back to a hold (§4.5).
- **Cost.** A case variant costs ~6.1–6.5 ms per served MB (E8) where a hold would cost none, so a
  classic bundle requested with a case-variant root pays E8's serving cost and meets §4.5's
  limits. A document loaded by the
  Host carries the admitted spelling, its relative URLs inherit it and the Bun role's `__dirname`
  has it (§4.3), so ordinary applications pay nothing; only code that builds absolute URLs with
  another root case pays. Lock 1's cost is availability: a project in a case-sensitive tree
  (common for WSL-created trees) is refused with the directory named; the fix text says to clear
  the flag or move the project.


The parser returns `ParsedFileUrl`: the query is the
**raw serialized query of the WebView2-reported URI** (not decoded, not normalized), kept
only for the §4.6 allow match and attribution and compared **ordinal byte-exact** there; it
is never identity (W1 #1307 AC-20). Refusal table (first match decides; query and fragment are cut before R3 and never form
identity — W1 #1307 AC-20):

| Rule | Input | Result | Why / evidence |
| --- | --- | --- | --- |
| R1 | scheme ≠ `file` (ASCII case-insensitive) | `NotFileScheme` → not W3 | never raised by the `file:*` filter anyway (§4.5) |
| R2 | any non-empty authority | `Authority` → 403 | Chromium strips `localhost` and maps other hosts to UNC (Chromium source, `filename_util.cc`, read for the owner's D-report; no probe cell), so the `localhost` spelling is unreachable at WRR (NIT accepted) and other hosts arrive as UNC forms |
| R3 | path not of the form `/<L>:/…`; or `//?/`, `//./`, `\\` forms | `NoDrive` / `DevicePrefix` → 403 | code-decided; the probe's `url-long` cell threw in the page before WRR, so it is **not** evidence for R3 |
| R4 | `%2F`, `%5C`, `%00` before decoding; decoded bytes not valid UTF-8 | `ForbiddenEscape` → 403 | Chromium rejects the same three (Chromium source, `filename_util.cc`, D-report); one decode only; probe `url-backslash` was decided by the probe's own decode, not this rule |
| R5 | a decoded segment contains `/`, `\` or NUL | `DecodedSeparator` → 403 | separators that survived R4; `:` is **R8's alone** (single-fault NC) |
| R6 | a segment is `.` or `..`; **interior empty segments are collapsed** (`a//b` ≡ `a/b`, as Chromium keeps and Electron serves); a trailing empty segment (directory URL) → 403 | `DotSegment` → 403 / collapsed | Chromium canonicalises `%2e%2e` before WRR, so this rule is exercised by goldens, not by the probe |
| R7 | drive or leading components ≠ the admitted root's under `CompareStringOrdinal` ignore-case | `OutsideRoot` → 403 | Windows' own rule on case-insensitive directories; membership only, never the reason for a reopen (lock 2) |
| R8 | a remaining component fails `validate_windows_package_component` (`:`, `<>"\|?*`, control chars, trailing `.`/space, reserved device basenames, `~`) or NFC | `Component(name)` → 403 | the only Host rule for `:` (ADS) and `~` (8.3): NTFS resolves both at the NT layer |
| R9 | relative path > 100 bytes | `TooLong` → 403 | same bound as the package namespace owner |
| R10 | the final component's extension is `.lnk` (ordinal ignore-case, after NFC) | `ShellLink` → 403 | r7, scored in §4.5: Chromium's loader follows a shell link as a redirect (E9), the Host would serve it raw (E9/E10); one refusal in every context removes the browser-side shell-link parse and makes all consumers (W3 serving, W1 Source, in-root navigation) agree |

**Host-normalized vs Chromium-reopen differentials (r17; every spelling the Host accepts).** A
refusal ends the request, so only an accepted spelling can reach a reopen, and only on
pass-through; a Host-served response is read from the verified handle.

Original table columns: Spelling · What the Host does · Who reopens the raw URL · What closes the gap · Evidence
- **Spelling:** Root prefix, case (R7's fold, NTFS's `$UpCase` fold, Q17)
- **What the Host does:** membership only; `CaseVariant`
- **Who reopens the raw URL:** nobody
- **What closes the gap:** lock 2 Host-serves it; lock 1 refuses the fixture independently
- **Evidence:** AC-30

- **Spelling:** Drive letter, case
- **What the Host does:** R7; stays `Exact`
- **Who reopens the raw URL:** Chromium, on pass-through
- **What closes the gap:** Chromium upper-cases it; one DOS-device name; a real-letter shadow is residual 2 (§4.5)
- **Evidence:** AC-3, AC-5, AC-27

- **Spelling:** Components beneath the root, case
- **What the Host does:** no normalization: the walk opens the request's own spelling
- **Who reopens the raw URL:** Chromium, the same spelling, beneath the held chain
- **What closes the gap:** both resolvers receive identical code units; the walk refuses a case-sensitive directory, so `components_equal` names one object
- **Evidence:** AC-3, AC-30 (v), Q17

- **Spelling:** 8.3 with `~`
- **What the Host does:** R8 refuses a component; R7 refuses a short-name root
- **Who reopens the raw URL:** nobody
- **What closes the gap:** refusal
- **Evidence:** AC-5

- **Spelling:** 8.3 alias without `~`
- **What the Host does:** **accepted** by R8, which refuses only `~`. INFERRED that `SetFileShortName` can set such a name (Microsoft names only a unique, valid short name, never `~`) and that it resolves at the NT layer
- **Who reopens the raw URL:** Chromium, the same spelling
- **What closes the gap:** same object for both resolvers, so no containment differential. Residual: a second identity for one object. Planting needs `DELETE` on the file ("The file must be opened with **DELETE**", and "Prior to Windows 10, Version 1903, the **SE_RESTORE_NAME** privilege was required", git `194b2748`, so no privilege on a current
  build, INFERRED from that wording): a dev-stage same-user process, not a role on an installed tree (KEL-254)
- **Evidence:** not exercised, Q12

- **Spelling:** Trailing dot or space
- **What the Host does:** R8 refuses; R7 refuses a root spelled so
- **Who reopens the raw URL:** nobody
- **What closes the gap:** refusal
- **Evidence:** AC-5

- **Spelling:** Percent-encoding
- **What the Host does:** one decode; R4 refuses `%2F`, `%5C`, `%00`, invalid UTF-8; R5, R6
- **Who reopens the raw URL:** Chromium, one decode
- **What closes the gap:** E11 `pt` 0 differentials, 48 at-risk per context; NC (1a)
- **Evidence:** AC-3

- **Spelling:** Interior `//`
- **What the Host does:** collapsed (R6)
- **Who reopens the raw URL:** Chromium; the Win32 path layer collapses it
- **What closes the gap:** same object; corpus cells
- **Evidence:** AC-3

- **Spelling:** Unicode
- **What the Host does:** never normalized: non-NFC refused (R8); lock 2 compares code units
- **Who reopens the raw URL:** Chromium, identical code units
- **What closes the gap:** refusal or identical spelling; a fold difference at the root is lock 2's
- **Evidence:** AC-5, Q17

- **Spelling:** ADS (`:`)
- **What the Host does:** R8 refuses; R7 refuses a root spelled so
- **Who reopens the raw URL:** nobody
- **What closes the gap:** refusal
- **Evidence:** AC-5

- **Spelling:** Device names, `COM¹` included
- **What the Host does:** R8 refuses (`lib.rs:1174`)
- **Who reopens the raw URL:** nobody
- **What closes the gap:** refusal
- **Evidence:** AC-5

- **Spelling:** Query, fragment
- **What the Host does:** cut before R3; never identity
- **Who reopens the raw URL:** Chromium ignores both for the open (INFERRED, E11 corpus)
- **What closes the gap:** not part of the file name
- **Evidence:** AC-3

- **Spelling:** `.lnk`
- **What the Host does:** R10 refuses, any case
- **Who reopens the raw URL:** nobody
- **What closes the gap:** refusal; Chromium's shortcut redirect (`content/browser/loader/file_url_loader_factory.cc` L557–558 at `chromium/chromium` tag `156.0.8078.49`) never runs
- **Evidence:** AC-3

- **Spelling:** Directory
- **What the Host does:** R6 refuses a trailing `/`; the walk refuses the rest (`NotRegular`, 403)
- **Who reopens the raw URL:** nobody
- **What closes the gap:** refusal; Chromium's directory `301` (same file, L507–522), its other `file:` redirect, never runs
- **Evidence:** AC-9 (ii)

- **Spelling:** Authority, UNC, device prefix
- **What the Host does:** R2, R3 refuse
- **Who reopens the raw URL:** nobody
- **What closes the gap:** refusal
- **Evidence:** AC-3


Divergence from Electron, stated plainly: Electron serves any readable `file:`; W3 serves
only the admitted root, refuses `~` spellings and paths over 100 bytes (pre-existing package
grammar), refuses every reparse point, every `.lnk` (R10) and every case-sensitive directory,
applies the Host-served limits of §4.5, and leaves `file:` workers unconstructible (A22). T1
records these.

**Refusal and response contract (A7, A23).** For a `file:` URI the handler always decides,
and the decision depends on `ResourceContext` and on the request's `Origin` header (AC-24): a
**document** (1), a **`fetch`/XHR** (7, 8), a **CORS-mode** request (`Origin` present) or any
request with a `CaseVariant` root spelling that the parser and opener accept is answered `200` with the bytes of the verified handle and Host
headers (`Content-Type` from one `keld-wv` table — apps override it through S1;
`Content-Length` is Host-owned; the baseline CSP on documents only; no
`Access-Control-Allow-Origin` is needed, E11); any **other** request that the parser and opener
accept gets **no response** while its verification handle is held (A23), and Chromium's file
loader reads the held object (its `Content-Type` is Chromium's own extension mapping, E9);
`404` empty when the parser accepted and the opener reported absent; `403` empty for every
parser refusal and every other opener refusal, whatever the request; capacity outcomes are
`413` and `503`, empty (§4.5). No body on refusal, no
`Location`, no `Range` for Host-served responses until AC-23 settles whether media range
requests arrive under `file://`. The Host table is a second extension → type map beside
Chromium's; its drift guard is one T2 device test that compares, for every extension in the
table, the Host's `Content-Type` with the pass-through `Content-Type` of the same file (a
difference is either a recorded divergence or a bug). An extension outside the table gets **no**
`Content-Type` header, so a Host-served classic load meets what pass-through gives it where it can
(Chromium's loader maps the extension, else sniffs, same file L727–730; whether it sniffs a WRR
response is UNKNOWN), and the guard adds one unknown-extension file per kind.

**Document correlation (A8, L2).** The record is kept for **every** top-level navigation the
policy allowed, whatever its scheme, so the eval gate (A12) sees all of them:

```rust
struct PendingTopLevel { navigation: u64, uri: ParsedTarget /* file: parsed; other schemes as text */,
                         kind: NavigationKind, served: Option<ServedDocument>,
                         state: NavState /* Started | Committed */ }
struct ServedDocument { components: RootRelativeComponents, status: u16, bytes: u64 }
```

- `NavigationStarting` (top-level, allowed): push in state `Started`; at `MAX_PENDING_TOP_LEVEL`
  page-initiated records (§4.11) a page-initiated navigation is cancelled at +0 instead, so the
  record count cannot grow with a page's navigation rate. A Host attempt's event never meets this
  cap: its +1 has already happened, and `MAX_PENDING_HOST_ATTEMPTS` bounds it. A `Started` record is the
  **open-navigation record** that §4.3's hold key and §4.7 step 1's transition gate read — one
  owner state (r13e).
- WRR `ResourceContext == DOCUMENT` whose **parsed** URI equals a pending `file:` record's
  components: serve it (every admitted DOCUMENT request is served, frames included), but
  **attach** it to `n` only on navigation-specific proof (r13, 0monish 4425916757): in
  header-proven mode (§4.6 rule 1 (i)) the request's headers carry `n`'s attempt nonce
  (Q22 (b)) and `served` is `None`. URI equality, response order and file identity are never
  correlation proof.
- `ContentLoading(n)`: the record moves to `Committed`; Host-served iff `served.status == 200 && !IsErrorPage`; the identity
  reported to W1/#1192 is `(root, components)` with the bytes as currently present in the
  root (owner Q2; W1 states it at `9bc56726` L593–600, §10 B7 ii); the attach compares components with
  the exported component equality. Dropped at `NavigationCompleted(n)`.
- A frame document never attaches without that proof, **whatever its URI**: a same-URI
  `<iframe>` is a distinct document (AC-6 c, d).

**No other association exists on the supported SDK (FACT).** The WRR args expose `Request`,
`Response`, `GetDeferral` and `ResourceContext` (`ICoreWebView2WebResourceRequestedEventArgs`,
`webview2-com-sys-0.38.2/src/bindings.rs` L37870–37888) and `RequestedSourceKind` (`…Args2`,
L38050) — no frame and no navigation identity; Microsoft's reference lists the same members
(`icorewebview2webresourcerequestedeventargs`, git `38bc5e98`). `RequestedSourceKind` names the
filter source kind (document vs shared/service worker), not the frame (E9: `DOCUMENT` for every
request). No `ICoreWebView2Frame` through `ICoreWebView2Frame7` has a `WebResourceRequested`
event (L18845–20056: name, host objects, destruction, navigation and content events,
`ExecuteScript`, web messages, permissions, shared buffers, `FrameId`, screen capture,
`FrameCreated`), and `AddWebResourceRequestedFilterWithRequestSourceKinds` (`ICoreWebView2_22`,
L41563) filters by source kind only. Whether a newer SDK adds a frame-scoped request event is
UNKNOWN. **Page-initiated navigations have no proof (B19).** A page navigation carries no Host
nonce, so its DOCUMENT request cannot be told from a same-URI frame request. Until a mechanism
passes its device cells (Q27 candidates), §4.6 rule 2 treats every page-initiated `file:`
target as off-allowlist (cancel, +0): an admitted but uncreditable document would reach W1
FailedClosed and `onLoss`, which rule 5 forbids W3 to cause.

INFERRED: the top-level DOCUMENT request for `n` arrives between `NavigationStarting(n)`
and `ContentLoading(n)` on the STA; if it arrives later, `served` is still `None` at
`ContentLoading(n)` and `n` is not credited (fail-closed in either order). Probe P2 (§10 Q7)
counts DOCUMENT WRRs per pending window over 30 loads with the different-URI iframe racing an
absent top-level file and records `IsErrorPage` for the Host `404`; the association-only
mutant (d′) and the DOCUMENT-only double fault (c′) must fail. Counters are the association
audit (a `profile-test-hooks` read of `PendingTopLevel(n).served`), the page oracle and, only
where a real non-error `ContentLoading(n)` occurs, W1's epoch holder (AC-6).
