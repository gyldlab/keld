# GH-1185: File opener and containment (1/1)

Part of: [index](index.md)
Owns: Original lines 528–722; File opener and containment

## 4. Design: File opener and containment (1/1)

### 4.3 C3 — the one Windows "open a regular file beneath the admitted root" owner

Problem unchanged: page-controlled names make the Win32 name layer unsafe; three openers
exist. r1 chose a new `NtCreateFile` read-open in `keld-update` (new `unsafe`). The review
showed that `keld-update` already opens leaves beneath its retained `tree: Dir` through
cap-std with `FollowSymlinks::No` (`open_pinned_leaf`), and that cap-primitives' Windows
walk is per-component and relative (`NtCreateFile` with `RootDirectory`), not path-based.
Re-scored (0–10, confidence):

Original table columns: Option · Correctness vs page-controlled names · One owner / DRY · Boundary shape · Gate cost · Perf · Mean
- **Option:** **(g) cap-std per-component no-follow walk under the existing `tree: Dir` (generalised `open_pinned_leaf`), post-open checks, `nlink` via cap-fs-ext**
- **Correctness vs page-controlled names:** 8 (0.85): relative `NtCreateFile` per component with `FILE_OPEN_REPARSE_POINT`; intermediate junctions refused in every walk form, 3/3 with a live-junction negative control (probe `gh1185-capstd-junction-2026-10-30`); symlinks UNTESTED
- **One owner / DRY:** 9 (0.9): extends the opener `keld-update` already uses; deletes the Win32 walker; `open_pinned_leaf` becomes a call
- **Boundary shape:** 8 (0.8): `keld-wv` holds no policy; `keld-core` already depends on `keld-update`
- **Gate cost:** 9 (0.9): **no new production `unsafe`**; public API only
- **Perf:** 7 (0.7): one open per component (depth ≤ 3 in the pinned app; measured in P1)
- **Mean:** **8.2**

- **Option:** (a) r1: new `NtCreateFile` multi-component read-open in `windows_fs.rs`
- **Correctness vs page-controlled names:** 9 (0.9)
- **One owner / DRY:** 7 (0.8): a second relative opener beside cap-std's in the same crate
- **Boundary shape:** 8 (0.8)
- **Gate cost:** 6 (0.9): new `unsafe` + AGENTS sanction
- **Perf:** 8 (0.7)
- **Mean:** 7.6

- **Option:** (b) promote into `keld-guard`
- **Correctness vs page-controlled names:** 9
- **One owner / DRY:** 5
- **Boundary shape:** 5
- **Gate cost:** 4
- **Perf:** 8
- **Mean:** 6.2

- **Option:** (c) `keld-wv`-owned opener
- **Correctness vs page-controlled names:** 9
- **One owner / DRY:** 3
- **Boundary shape:** 4
- **Gate cost:** 5
- **Perf:** 8
- **Mean:** 5.8

- **Option:** (d) `keld-native` KEL-130 broker
- **Correctness vs page-controlled names:** 6 (0.7)
- **One owner / DRY:** 4
- **Boundary shape:** 4
- **Gate cost:** 6
- **Perf:** **0** (0.95): 8 MiB cap < 9,865,843 B
- **Mean:** 4.0

- **Option:** (e) extend `open_relative_file_windows`
- **Correctness vs page-controlled names:** 2
- **One owner / DRY:** 6
- **Boundary shape:** 2
- **Gate cost:** 8
- **Perf:** 7
- **Mean:** 5.0

- **Option:** (f) new crate
- **Correctness vs page-controlled names:** 9
- **One owner / DRY:** 5
- **Boundary shape:** 7
- **Gate cost:** 3
- **Perf:** 8
- **Mean:** 6.4


**Decision: (g).** Reuse before rewrite holds. The named requirement (g) had to prove, the
intermediate-junction refusal, is now probe evidence (`gh1185-capstd-junction-2026-10-30`:
cells C1–C5 refused, negative control N1 reads the out-of-root sentinel through the same
junction with `std::fs`, 3/3 identical); it stays an AC-3 regression cell. **The
per-component walk is normative**: each directory step is `open_dir_nofollow`, the leaf is a
single-component `open_with(.., FollowSymlinks::No)`, and after every step the handle's
attributes are read back. A multi-component `open_with` is **not** used: cap-primitives'
manual resolver would follow a relative in-root symlink at an intermediate component
(cap-primitives 4.0.3 `manually/open.rs` lines 369–382 only stops on the last component), which would serve alias
spellings and give one object two identities for W1/#1192. For symlinks the refusal is a
source fact, not a device fact: with following off and no `FILE_FLAG_OPEN_REPARSE_POINT`,
cap-primitives returns `OpenUncheckedError::Symlink` for any name-surrogate reparse point
(`open_unchecked.rs:162-190`, `metadata.file_type().is_symlink()`); the directory- and
file-symlink cells remain device cells (creation needs privilege) and the probe's
`sym-fetch` row was object-not-found, not a refusal. The mixed-case cell is also re-run
under (g): the probe's opener passed `OBJ_CASE_INSENSITIVE` explicitly, cap-primitives sets
it only under `FILE_FLAG_POSIX_SEMANTICS` (`create_file_at_w.rs:148-149`) and otherwise
relies on the kernel default (`ObCaseInsensitive`). Concretely:

```rust
// crates/keld-update/src/windows_baseline.rs (pub, Windows-only; no new unsafe)
pub struct OpenedRegularFile { pub file: cap_std::fs::File, pub size: u64, pub nlink: u64, pub chain: DirChain }
/// Owns the directory handles the walk opened beneath `root` (root excluded), in walk order.
/// Private field and no accessor: its only operation is drop, which closes them (r12).
pub struct DirChain(Vec<cap_std::fs::Dir>);
pub enum OpenRefusal { Absent, Reparse, NotRegular, CaseSensitive, Other(io::Error) } // → 404 / 403 / 403 / 403 / 403
/// r17: one directory's case identity (§4.4): the volume attribute, then the flag read. Safe wrapper
/// over the one new read in windows_fs.rs; admission and the walk share it.
pub enum DirCase { Insensitive, Sensitive }
pub fn directory_case(directory: &std::fs::File) -> io::Result<DirCase>;
/// Walks `components` beneath `root` ONE COMPONENT AT A TIME: every directory step is
/// `open_dir_nofollow(component)`, the leaf is a single-component
/// `open_with(component, read, share, FollowSymlinks::No)`; after each step the handle's
/// metadata must show neither FILE_ATTRIBUTE_REPARSE_POINT (any tag) nor, for the leaf, a
/// directory, and every directory step must read `DirCase::Insensitive` (a failed read refuses,
/// `Other`). Never a multi-component `open_with` (cap-std would follow an intermediate
/// relative symlink). A leaf junction surfaces as AccessDenied (probe C6, raw 5), a symlink as
/// cap-std's Symlink error or raw 681 `ERROR_STOPPED_ON_SYMLINK` (E9); both map to `Reparse` → 403.
/// `share` is `Pinned` (FILE_SHARE_READ; the existing open_pinned_leaf contract) or
/// `Served` (READ | WRITE | DELETE: never blocks in-place rewrites or leaf renames; the root
/// itself is pinned, A20) for Host-served responses; pass-through verification opens the
/// leaf `Pinned` (READ only) and keeps that very handle as the hold (A23). `chain` is the
/// walk's own directory handles; a caller that needs no hold drops it.
pub fn open_regular_beneath(root: &Dir, components: &keld_guard::RootRelativeComponents, share: Share)
    -> Result<OpenedRegularFile, OpenRefusal>;
impl ActivePackageSelection { pub fn tree(&self) -> &Dir { &self.tree } } // lends; no reopen
```

- `open_pinned_leaf(parent, leaf)` becomes `open_regular_beneath(parent,
  &RootRelativeComponents::single(leaf), Share::Pinned)`. Its direct callers (`locate.rs:311`,
  `locate.rs:375`, `windows_baseline.rs:606` inside `open_machine_file`, itself called from
  `helper.rs:207`, `load.rs:481`, `load.rs:1075`, `crates/keld-update/src/windows_baseline/load/version_contents.rs:58`,
  `windows_baseline.rs:668`) compile against it unchanged in behaviour (one PR, AC-4).
  "Exactly one opener" is scoped to **app-code-root opens**; KEL-130's broker remains the
  opener for retained-filesystem grants (`$RESOURCES` and the like) and is not touched.
- **Reparse policy**: any reparse attribute at any component refuses — the rule
  `keld-native` applies to an acquired handle (`ensure_acquired_not_reparse`,
  `fs.rs:1331-1349`; its `unsupported_reparse` at `:1352-1357` is the narrower
  non-symlink form) and the effect `OBJ_DONT_REPARSE` has. Stated consequence: an app root
  under a OneDrive/Files-On-Demand tree, a deduplicated or WOF-compressed path is refused
  at boot (dev stage) or by KEL-254's own checks (installed); a cloud tag that appears
  **mid-session** (Known Folder Move dehydrating a dev stage) turns later requests into
  `403` — `keld dev` admission therefore refuses a stage inside a sync root and prints the
  component (§10 Q6).
- **Case-sensitive directories (r17, §4.4).** Admission reads the flag on the root and every
  ancestor (lock 1); the walk reads it at every directory step beneath the root and refuses a
  set flag (`CaseSensitive` → 403), because `components_equal` would otherwise name two objects
  as one. Cost: `directory_case`'s two reads per directory step, inside AC-20's gates and unmeasured alone.
  Option (g)'s gate score above predates this read; the read is one `unsafe` block in
  `windows_fs.rs` and changes no ranking, since option (a) would need it too.
- **`keld-core` boot** retains the admitted root as a `Dir` (dev stage: `Dir::from_std_file`
  of the handle `validate_windows_dev_stage_acl` opens — one of the two remaining opens by path,
  which AC-4's source test exempts as root admission, the other being the ancestor flag reads; installed: `active.tree()` with the
  `Arc<ActivePackageSelection>` itself stored in the `AppResourceSource` so the borrowed
  `&Dir` has an owner for the session — no `try_clone`, no new handle), migrates the four
  boot opens onto `open_regular_beneath` (`Share::Pinned` for installed trees;
  `Share::Served` for the dev stage so an in-place entry rewrite by `keld dev` is not
  blocked for the session), deletes `open_relative_file_windows`, and hands
  `AppResourceRoot { source, url: AdmittedRootUrl }` to `keld-wv`. The root URL is spelled
  from the handle's final long path, and the Bun role is launched with that same spelling
  as its project root, so `__dirname` and the Host agree under junctioned or 8.3-spelled
  ancestors (cross-volume included); a root requested through a **session-defined drive
  letter** (`QueryDosDeviceW` names a `\??\` target, as `subst` does) is **refused at
  admission** with the final path in the fix text (a `DefineDosDevice` with
  `DDD_RAW_TARGET_PATH` can evade this heuristic; UX only) — fail-early UX, since the final-path
  spelling and R7 already refuse every such URL (A21, §4.5); UNC/network roots are refused at **admission** by the `AdmittedRootUrl`
  constructor (it requires a drive letter; R3 governs request URLs) and therefore cannot be admitted
  app roots. KEL-254's "single Windows path owner" (`kel254` L187, L200, L237) keeps naming
  `keld-core` boot as the policy owner; the mechanism is `keld-update`'s.
- **Session root pin (A20).** The retained root `Dir` is shared `READ | WRITE` and
  **never `FILE_SHARE_DELETE`**, so while the application runs no principal can rename or
  delete the root (E9: the parent's rename fails `ERROR_SHARING_VIOLATION`, 0/9
  differentials; with `DELETE` shared the swap succeeds and 4/9 cells — exactly the
  pass-through script, `fetch`, XHR and image — read OUT bytes) and no ancestor can be renamed
  while a handle beneath it is open (E9 share-mode table: `ERROR_ACCESS_DENIED`). Both
  existing handles already have this share mode, so no handle is added: the dev stage's
  admission open shares `READ | WRITE` (`app_session.rs:1495-1498`) and the installed `tree`
  comes from cap-std `open_dir_nofollow`, whose `dir_options()` shares `READ | WRITE` "so that
  directories can't be renamed or deleted underneath us" (`cap-primitives-4.0.3/src/windows/
  fs/dir_utils.rs:61-72`; `load.rs:1088`, `:1103-1105`; `oflags.rs:28-36` strips `DELETE` from
  every cap-std directory open). The pin is therefore **not new relative to r5**, which
  retained the same handles; W3 makes the share mode normative (AC-26) so a refactor cannot
  widen it. `Share` (Q1) governs **leaf** opens only. **Cost:** the root cannot be renamed or deleted
  while the application runs; files and subdirectories inside it can still be rewritten in
  place. **Conflict check (source, 2026-10-30):** dev-stage cleanup deletes the stage only
  after the staged Host process object is signalled and the attempt Job reports zero
  processes (`crates/keld-host/src/main.rs:280-336` → `WindowsDevStageCleanup::
  wait_and_delete_after_family_exit`, `app_session.rs:1581-1617`, which already retries a
  transient final-directory sharing violation), so the pin is released first — no conflict;
  `keld dev --watch` does not exist (`crates/keld-cli/src/flags.rs:26`), and a future watcher MUST
  rewrite in place, never swap the stage directory; the installed tree's owner already states
  that "neither the version nor a path above it can be renamed or retired while the
  application runs from it" (`windows_baseline.rs:198-201`) — no conflict. No blocker is
  recorded; a future conflicting path is a regression AC-26 catches.
- **`keld-wv`** holds no policy:

```rust
// crates/keld-wv/src/engine.rs (public API gate; live backend: webview2)
/// Why the leaf is opened (r12). `Serve`: leaf `Share::Served`; the Host reads it and answers.
/// `Hold`: leaf `Share::Pinned`; nothing is read, and the leaf and chain are the hold (A23).
pub enum OpenIntent { Serve, Hold }
/// Opaque owner of the walk's directory handles (root excluded); its only operation is drop.
pub struct ResourceChain { /* private: Box<dyn Send> */ }
impl ResourceChain { pub fn new(chain: impl Send + 'static) -> Self; }
pub struct OpenedResource { pub file: std::fs::File, pub size: u64, pub chain: ResourceChain }
pub enum ResourceRefusal { Absent, Reparse, NotRegular, CaseSensitive, Other(io::Error) }
pub trait AppResourceSource: Send + Sync {
    fn root(&self) -> &keld_guard::AdmittedRootUrl;
    /// Moves the leaf and its chain to the caller; the source retains no per-request handle.
    fn open(&self, components: &keld_guard::RootRelativeComponents, intent: OpenIntent)
        -> Result<OpenedResource, ResourceRefusal>;
}
pub struct WebviewSpec { pub title: String, pub size: LogicalSize, pub initial: NavTarget,
                         pub app_resources: Option<Arc<dyn AppResourceSource>> }
```

**Ownership and lifecycle (r12, rpipaliya 4423642597).** `open` moves the leaf `File` and its
`ResourceChain` to the caller. The source keeps no per-request handle (it holds only the session
root, §4.3), no map and no document identity, so it needs no release operation. The one lifecycle owner is keld-wv's STA hold table. For `Hold` it
stores the whole `OpenedResource` under a generation key and drops it, chain included, when that
generation retires (below) or the webview closes (A23); the hold is thus the exact verification leaf and
directory chain. WRR carries no frame id (§4.5), and the STA order of a new document's first
subresource WRR against its `ContentLoading` is not documented (Q24: measured 0 inversions in 25,440, not guaranteed), so the key fails safe. Both
the key and §4.7 step 1's transition gate read **one owner state**, the STA's **open-navigation
record** (§4.4's `PendingTopLevel` in state `Started`: an admitted top-level cross-document
navigation between its uncancelled `NavigationStarting` and either its `ContentLoading`, which
moves it to `Committed`, or its `NavigationCompleted`, which drops it). A hold
taken while that record is empty is keyed to the current generation. A hold taken while it is
open is keyed to the **next** generation; if the navigation ends without a G-change
(`NavigationCompleted` without `ContentLoading`: fragment-only, failed or cancelled), it is
rekeyed to the current one. **Retirement (r13):** a generation's holds are released at the first
main-frame commit (`ContentLoading`) after that generation stopped being current — the turn in
which the engine actually replaces its document — or at webview close; a G-change that commits
nothing releases nothing. #1192's +1 at a Host attempt's issue (L110) is such a G-change: the G₁
document stays in the engine, and a G₁ hold taken just before the issue may not yet have been
opened by Chromium, so releasing it in the issue turn would reopen the verify → open gap (AC-26
vii). A failed or cancelled attempt (L112) commits nothing either; the surviving engine document
keeps its holds until a later commit replaces it or the webview closes. A late G₁ request is then
released one document later (safe), and a G₂ request is never released at the G₁→G₂ turn, before
Chromium opens it (AC-26 vi). For `Serve` the STA drops the
`ResourceChain` as soon as `open` returns and hands only `file` to the worker, so a served request
pins no directory beyond its read (the root stays pinned, A20); under `keld dev` (`hsa`) every
request is `Serve`, and so are a request at the 256-hold bound (the count is known before
`open`) and one with a `CaseVariant` root spelling. keld-core's implementation maps `Serve` to `Share::Served` and `Hold` to
`Share::Pinned`, and wraps keld-update's `DirChain` with `ResourceChain::new`. **Rejected:** a
source-owned map keyed by request or document (the source would need document identity and a
release call across the crate boundary, a second lifecycle owner beside the STA hold table);
returning the chain as `Vec<std::fs::File>` (it would expose handles keld-wv must never use).
AC-29 exercises both intents and the chain's retirement through this API.

Gates: **public API** (`open_regular_beneath`, `OpenedRegularFile`, `DirChain`, `OpenRefusal`,
`Share`, `DirCase`, `directory_case`, `tree()`, `WebEngine`/`WebviewSpec`, `AppResourceSource`,
`OpenIntent`, `ResourceChain`); **permission model** (session-
retained root handle; KEL-254 AC-7/KEL-254 AC-8 extension; case identity, §4.4). **unsafe:** one read in
`windows_fs.rs` (`directory_case`, §8); the opener itself adds none.
