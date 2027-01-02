# Spec: Host-sourced renderer process facts for Zettlr

- Status: draft
- Tracker: GH-571
- Owner: @0monish (exact contract approval pending)
- Updated: 2027-01-02
- Pin: 46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef

Related tracking: #517.
Publication: future implementation draft; documentation only. A merge approves no code.

## 1. Goal & non-goals

Run the selected unmodified Zettlr bundled preload with truthful platform, version, architecture, uptime and system-version
values supplied through the existing Host/session-facts and preload owners. Real preload and page consumers must observe the
same approved facts.

No renderer environment allow-list, new bundler, sendSync, dropped-file paths, arbitrary Node globals, dynamic contextBridge
approval, or whole-Zettlr feature claim. Original preload execution and page publication are separate acceptance layers.

## 2. Spec refs

- [Owning issue GH-571](https://github.com/gyldlab/keld/issues/571); current public owner decisions remain authoritative.
- [GH452 app-facts spec, since removed from main](https://github.com/gyldlab/keld/blob/c2dd2ff53767adf20dc0e91d276310095fe31acf/docs/specs/gh452-app-session-facts.md).
- [GH570 main-role mapping draft, unmerged](https://github.com/gyldlab/keld/blob/9b6b4b495d1e8d060cc8a189ade9cc87c23edd0e/docs/specs/gh570-main-role-process-facts.md).
- [GH484 macOS preload draft, unmerged](https://github.com/gyldlab/keld/blob/0ad15d8df9897620bcad9c923b9b3f6aa224a982/docs/specs/gh484-macos-app-preload.md).
- Preload conformance baseline: `crates/keld-compat/fixtures/renderer-preload-corpus/corpus.json`.
- Current Host launch facts: `crates/keld-core/src/app_session/launch_facts.rs`.
- Current main-role facts: `packages/@keld/electron/src/process-facts.ts`.
- Current preload runtime: `packages/@keld/electron/src/preload-runtime.ts`.
- [Native bridge owner](https://github.com/gyldlab/keld/blob/46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef/docs/specs/kel142-macos-renderer-bridge-api/index.md).
- [Actual Zettlr preload](https://github.com/Zettlr/Zettlr/blob/04128af42b58f7fea3f39f7b1efd597f5021f48a/source/common/modules/preload/index.ts).
- [Actual Forge preload entries](https://github.com/Zettlr/Zettlr/blob/04128af42b58f7fea3f39f7b1efd597f5021f48a/forge.config.js).
- [Pinned Electron process API](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/docs/api/process.md).

Verified source baseline: Zettlr's pinned preload copies platform/version/versions/arch, exports uptime as a function that
calls process.uptime(), and calls process.getSystemVersion() immediately while building the exported object. Its page
getSystemVersion property is therefore a string, not the original method. It also copies env and argv. Forge points
multiple window entries at the shared preload source. That configuration proves source selection, not a verified emitted
bundle. GH570 scopes main-role identity; GH452's partially approved facts do not automatically approve these additional
fields.

FACT, at the Pin:

- The preload facts are only `argv` and `versions` (`packages/@keld/electron/src/types/preload-runtime.ts:1-4`).
- The preload `process` object adds `type`, `sandboxed`, `contextIsolated` and an empty `env`
  (`packages/@keld/electron/src/preload-runtime.ts:923-929`). It has no platform, version, arch, uptime or
  getSystemVersion.
- `exposeInMainWorld` admits only `process` and a four-method `electron` object (`:851-869`). Zettlr first exposes `ipc`,
  so this runtime refuses it before `process`. Its `process` shape would also be refused.
- The preload conformance baseline has no process-fact cell.

The proposed contract below is future work. This publication changes no runtime boundary and grants no implementation or
predecessor approval.

## 3. Acceptance criteria

Where a negative control lists alternatives, run one fault per trial.

### AC-1: Match the independently supplied Host facts

- **Given:** Two independently supplied Host fact fixtures.
- **When:** The actual admitted bundled preload runs.
- **Then:** Platform/version/arch equal the corresponding approved Host payload values and change when that payload changes.
- **Negative control:**
  - **Single fault:** Hardcode any renderer-side value; the fixture with a different Host value must fail the exact equality oracle.
  - **At-risk precondition:** Use two distinct Host fact payloads with the actual bundled preload.
  - **Expected RED:** A hardcoded renderer value fails the exact equality assertion on the differing fixture.

### AC-2: Return the system version synchronously

- **Given:** An admitted window's document-start initialization.
- **When:** The original preload evaluates its process exposure.
- **Then:** GetSystemVersion() returns a qualified non-empty string synchronously and the page's exported value matches that string.
- **Negative control:**
  - **Single fault:** Remove the method, return a Promise, or replace the preload with a manually constructed process object; each must fail the original-call observation.
  - **At-risk precondition:** Observe the original preload's document-start method call and exported page value.
  - **Expected RED:** A missing, asynchronous or synthetic-only result fails the original-call observation.

### AC-3: Use the approved elapsed clock and epoch

- **Given:** The actual exported uptime function.
- **When:** Called at two Host-observed elapsed instants.
- **Then:** It returns finite nonnegative seconds under the approved epoch/clock mapping without a synchronous cross-process wait.
- **Negative control:**
  - **Single fault:** Return a frozen initial uptime or reset its epoch after an unrelated Bun restart; the independently bracketed elapsed-time check must fail.
  - **At-risk precondition:** Bracket two calls by the independent Host monotonic observer and use the unrelated Bun-restart control.
  - **Expected RED:** The frozen or incorrectly reset result fails the elapsed-time bracket check.

### AC-4: Keep the environment empty in both realms

- **Given:** Process.env in the preload and its copied page object.
- **When:** Inspected.
- **Then:** Both have zero own keys and no KELD_* value is reachable.
- **Negative control:**
  - **Single fault:** Copy the Bun environment or add one of the five deferred Zettlr env names without its trigger and approval.
  - **At-risk precondition:** Inspect own keys in both the actual preload object and the copied page object.
  - **Expected RED:** An added KELD_* value or other own key fails the empty-environment assertion.

### AC-5: Use the emitted artifact for import diagnostics

- **Given:** The selected emitted bundle and its source map/build receipt.
- **When:** Import diagnostics run.
- **Then:** Erased type-only imports produce no runtime unsupported-import diagnostic; unresolved runtime imports remain typed refusals.
- **Negative control:**
  - **Single fault:** Scan the TypeScript source instead of the emitted artifact and diagnose an erased type import.
  - **At-risk precondition:** Use the selected bundle with an erased type-only import and a separate unresolved runtime import.
  - **Expected RED:** Diagnosing the erased import, or failing to refuse the runtime import, fails the distinction.

### AC-6: Refuse missing or malformed facts before publication

- **Given:** A missing, malformed or unsupported required Host fact.
- **When:** Initializing the preload.
- **Then:** Initialization fails with the shared typed diagnostic before falsely publishing a complete process surface.
- **Negative control:**
  - **Single fault:** Fill missing version/systemVersion with host executable metadata, userAgent parsing, an empty string or a guessed constant.
  - **At-risk precondition:** Withhold or invalidate a required Host fact in the initialization fixture.
  - **Expected RED:** A guessed or empty substitute fails the typed-refusal/no-publication assertion.

### AC-7: Keep current-document routing and authority separate

- **Given:** Navigation, destruction or another window.
- **When:** A previously exposed method is used.
- **Then:** Current-document routing and teardown follow the existing bridge owner; stale functions cannot gain new Host authority.
- **Negative control:**
  - **Single fault:** Reuse the old window/document's authenticated fact channel without adding an operation. In a separate trial, attach a new Host operation to the public page wrapper.
  - **At-risk precondition:** Observe the existing bridge owner after navigation or destruction and in the other-window case. Check the routed document/channel separately from the permitted operations.
  - **Expected RED:** Use of a retired route or delivery to the wrong document fails even if authority is unchanged. The wrapper trial fails if it gains a new Host operation, even if routing is correct.

### AC-8: Record each real engine observation separately

- **Given:** A supported engine lane.
- **When:** Conformance is published.
- **Then:** The actual bundled preload, original callable registration, page publication and these five values each have separate recorded results.
- **Negative control:**
  - **Single fault:** Mark all process rows PASS from a synthetic app-world object or a static page wrapper while original preload execution is suppressed.
  - **At-risk precondition:** Observe actual bundled preload and original callable registration separately from the page wrapper.
  - **Expected RED:** A wrapper-only success cannot satisfy the missing original-preload evidence.

## 4. Design

### 4.1 Fact provenance and ownership

The existing Host launch-facts owner supplies the fact transport (GH452); GH570 owns Bun/main mapping. GH484 and each
engine's preload owner install the app-world process object. Add missing field definitions through those owners, not through a GH571-only payload or mirrored
constants. Keep platform, architecture, runtime version and OS version distinct. In particular process.version is not the app
version or ELECTRON_VERSION_SHIM; its selected runtime meaning must be frozen with GH570.

### 4.2 Capture and synchronous shape

Capture stable platform/architecture/version/system-version facts before admitting this window's preload. Validate and freeze
an own-data snapshot before executing the original bundle. getSystemVersion reads that snapshot synchronously. Nothing awaits
a Host request on the first-inline path. The public page object is built by the real preload through its approved publication
owner; this spec does not broaden the draw.io-only fixed method shape to Zettlr.

### 4.3 Uptime is a clock contract

Proposed mapping: the existing Host/window owner records the renderer/document uptime epoch and a monotonic base before
preload, then exposes elapsed seconds through its qualified engine clock. The method must advance and never use wall-clock
jumps. A new document has the owner-approved reset semantics; replacing the Bun main does not silently change a surviving
renderer's epoch. Cross-process monotonic clocks must not be subtracted without a qualified mapping. Exact epoch, suspend
behavior and Electron divergence remain T-1 approval gates.

### 4.4 Wrapper and bundle reuse

Reuse the approved function-wrapper arguments, module map, isolated app world and document eligibility rule. Run Zettlr's own
emitted preload bytes without rewriting its call sites. Resolve the bundler's actual emitted path, hash, source and lock
before execution; a shared source entry is not proof every window's bundle is identical. Reject missing runtime modules
through the existing diagnostics owner. No Keld build/migrate implementation is introduced by this slice.

### 4.5 Empty environment and trust

The existing empty environment contract remains. PANDOC_VERSION, QUARTO_VERSION, GIT_VERSION, ZETTLR_IS_TRAY_SUPPORTED and
ZETTLR_TRAY_ERROR remain deferred until a committed reader cell triggers a separately approved allow-list. Page copies cannot
mutate the original facts. A process fact, raw page message or function name is not a principal, token or permission.

### 4.6 Lifetime, failure and platform qualification

Initialization is all-or-fail for this five-field tranche; failure never publishes plausible partial success. Existing native
document identities own revocation and callback lifetime. macOS is the first real lane; WebKitGTK and Windows require their
own approved isolated-preload/publication routes and native receipts. An old GH484/GH570 draft or partially approved GH452
slice is not implicitly approved by this document.

## 5. Boundaries

Future changes belong to the current Host fact schema/mapping, existing engine preload installer and GH567 conformance rows
after joint owner approval. No new global process shim, public wire decoder, environment grant, page native endpoint or
unrelated Zettlr compatibility surface.

This publication changes only `docs/specs/gh571-renderer-process-facts.md` and related grouped-PR/issue handoffs. Shared
architecture, policy, generated contracts, implementations and other owners' documents are not edited.

## 6. Tasks

Ordered, each independently reviewable.

### T-1: Freeze fact provenance and the approved clock contract

- **Blocked by:** none
- [ ] Freeze field-by-field Host provenance, process.version meaning, uptime epoch/clock and exact predecessor revisions; amend only the owning facts/preload contracts and add pending conformance rows.

### T-2: Capture stable facts and verify the original bundle

- **Blocked by:** T-1
- [ ] Implement stable fact capture and typed missing/malformed refusal through that existing transport; exercise two different Host snapshots with the real unmodified bundle.

### T-3: Integrate synchronous version and advancing uptime

- **Blocked by:** T-2
- [ ] Implement and qualify the synchronous system-version method and advancing uptime function, then verify real original page publication through the existing approved bridge route.

### T-4: Qualify emitted artifacts and each claimed engine

- **Blocked by:** T-3
- [ ] Run emitted-bundle import diagnostics and per-engine native/conformance evidence, keeping env empty and unsupported lanes explicit.

## 7. Test plan & evidence

AC-1 and AC-6 are exact independent Host-payload comparisons. AC-2 and AC-8 observe both actual original preload execution and the page's
exported string/method identity; suppressing preload must fail even if a static wrapper is visible. AC-3 brackets calls with
an external Host monotonic observer and approved tolerance, not fixed sleeps or a copied clock formula. AC-4 checks both
realms. AC-5 uses the emitted artifact. AC-7 uses native navigation/destruction barriers and checks the route separately from added authority.
Use an explicit call and completion beacon rather than treating navigation completion as proof of preload success.

In a separate isolated uptime fixture, take an initial sample, then jump only
the supplied wall clock in the same epoch while the monotonic reference
advances normally. Choose a jump that puts a wall-clock-derived result outside
the full monotonic bracket with the approved tolerance. Uptime must remain
within that bracket; the wall-clock-derived case must fail. Do not change the
host system clock.

Each acceptance criterion has its own observable and negative control above. Documentation verification covers all ten
sections, source-versus-proposal wording, file limits and exact GitHub readback. GitHub CI belongs to the exact published
head. Native/runtime/conformance/OS outcomes remain unrun until the implementing owner executes them; green documentation
checks do not prove those outcomes.

The user restricted this session to GitHub. Local `just ci`, hooks and machine session-closeout were not run. Official
immutable upstream GitHub sources are used where relevant; Context7 was not used under that source restriction. No
external-machine or native receipt is fabricated.

## 8. Review gates triggered

Public API, fact-schema/wire ownership if extended, and native preload/security review for any new publication route. No new
dependency is proposed. Existing unsafe allowances are not expanded by this draft.

Draft publication is not exact-content approval. Pending predecessor approvals and native qualification remain separate
gates.

## 9. Perf impact

Stable facts are captured once per admitted document and remain bounded by the existing launch-fact budget. Uptime has no
per-call IPC or background sampler. No startup-speed claim or measured timing result is made.

## 10. Open questions, blockers & unknowns

### Q-1: Host facts and exact version semantics

The Host launch-facts and GH570 owners must approve missing platform/version/arch fields, exact version meaning and their transport without
expanding previous partial approvals.

### Q-2: Clock and suspension qualification

Approve and qualify the renderer uptime epoch, clock mapping and suspension semantics on each claimed engine; do not
invent an Electron-compatible clock.

### Q-3: Preload registration and publication

GH484/GH467 and platform owners must approve actual Zettlr preload registration/page publication beyond the current
draw.io subset. Zettlr's other
exposures, `ipc`, `config` and `getPathForFile`, have their own owners and must also be admitted.

### Q-4: Emitted bundle and real engine evidence

Obtain the selected emitted bundle and immutable build receipt, then run its original callers on a real engine;
configuration alone is insufficient.

Independent review must cover the final published revision. Every remaining owner/native gate stays explicit; this document
is not a completed feature.

