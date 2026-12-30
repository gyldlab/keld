# Spec: macOS webContents identity and load completion

- Status: draft
- Tracker: GH-459
- Owner: @0monish (approval pending)
- Updated: 2026-11-06
- Pin: 0eb3ce203187f35c5276a4237189c906a5220d5a

Linear: GH-459 (#517)
Publication: grouped future implementation pack; docs only, do not merge.

## 1. Goal & non-goals

Expose the existing host-minted webview identity and a correlated loadURL path whose Promise resolves after the matching
did-finish-load listeners, without weakening resource or navigation authority.

Non-goals: GH538 owns full navigation/failure vocabulary; GH462 owns result evaluation; GH543 owns message delivery. Policy,
preload worlds, new-window admission and session ownership remain separate.

## 2. Spec refs

- [Owning issue GH-459](https://github.com/gyldlab/keld/issues/459) and its latest public owner decisions.
- [Architecture 05](https://github.com/gyldlab/keld/blob/0eb3ce203187f35c5276a4237189c906a5220d5a/docs/architecture/05-webview-and-native.md): native ownership, engine boundary and capability separation.
- [Current facade and identity](https://github.com/gyldlab/keld/blob/0eb3ce203187f35c5276a4237189c906a5220d5a/packages/@keld/electron/src/browser-window.ts).
- [Engine navigation](https://github.com/gyldlab/keld/blob/0eb3ce203187f35c5276a4237189c906a5220d5a/crates/keld-wv/src/engine.rs).
- [Native implementation](https://github.com/gyldlab/keld/blob/0eb3ce203187f35c5276a4237189c906a5220d5a/crates/keld-wv/src/wkwebview/mod.rs).
- [Registry owner](https://github.com/gyldlab/keld/blob/0eb3ce203187f35c5276a4237189c906a5220d5a/crates/keld-core/src/app_session/window_registry.rs).
- [N1 wire collision and policy correction](https://github.com/gyldlab/keld/issues/459#issuecomment-6560238948).
- [Single navigation-authority dependency](https://github.com/gyldlab/keld/issues/459#issuecomment-6371834142).
- [Electron webContents contract](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/docs/api/web-contents.md).
- [Later D1 policy and package-pair adoption](https://github.com/gyldlab/keld/issues/553#issuecomment-6561790580).
- [Scoped D1 native-positive and local integration handoff](https://github.com/gyldlab/keld/issues/553#issuecomment-6563380170).

Verified baseline at `7fd8c65ec2fe389db0bb9b4d4a7679d088ac6060`: selected-original `BrowserWindow.loadURL` waits for the actual
Finished fact and WebContents exposes `getURL` and destruction. [Current facade](https://github.com/gyldlab/keld/blob/7fd8c65ec2fe389db0bb9b4d4a7679d088ac6060/packages/@keld/electron/src/browser-window.ts#L785-L805).
This does not establish WebContents.loadURL or every GH459 cell. WebEngine.navigate alone still returns admission. The earlier N1
record identified a proposed wire-tag collision and policy gap. Later D1 comments adopt
an exact scoped policy/Host-package pair and report local native positives; full independent review, mutation controls and
whole-app acceptance remain open.

All proposed API, schema, ownership and permission changes below are future contracts. This documentation PR changes no runtime
boundary and approves none of those changes.

## 3. Acceptance criteria

Run alternative negative faults independently.

### AC-1: Real webContents identity

- **Given:** two host registry windows
- **When:** their webContents.id values are read
- **Then:** they differ and each equals its own host-minted webview identity.
- **Negative control:**
  - **Single fault:** Replace host identity with a facade-local counter; assert equality against
    native readback.
  - **At-risk precondition:** Two real native identity observations differ from a local sequential
    fixture.
  - **Expected RED:** At least one exposed ID disagrees with its corresponding Host identity.

### AC-2: Finish precedes settlement

- **Given:** an admitted file load
- **When:** the matching native finish arrives
- **Then:** did-finish-load listeners run once before the associated Promise resolves.
- **Negative control:**
  - **Single fault:** Resolve on command admission or commit rather than matching finish.
  - **At-risk precondition:** Observe command admission and commit first. Withhold the matching
    finish until separately observed.
  - **Expected RED:** The Promise settles before the matching finish listener.

### AC-3: Document and hash identity

- **Given:** a cross-document commit followed by a hash change
- **When:** events arrive
- **Then:** only the commit emits did-navigate and the hash change preserves navigation identity.
- **Negative control:**
  - **Single fault:** Mint another generation or emit did-navigate on the hash change.
  - **At-risk precondition:** Record the committed document identity before issuing the
    same-document observation.
  - **Expected RED:** An extra did-navigate appears or the document identity changes.

### AC-4: Destroy ends pending work

- **Given:** destruction while a load is pending
- **When:** the host releases the webview
- **Then:** destroyed fires once, isDestroyed is true and pending work terminates once with the
  registered destroyed outcome.
- **Negative control:**
  - **Single fault:** Keep the old completion callback alive and resolve it after destruction.
  - **At-risk precondition:** The load remains pending when the existing native owner releases the
    view.
  - **Expected RED:** A released view settles new success or records more than one terminal
    outcome.

### AC-5: Ignore stale load observations

- **Given:** stale caller, old attempt or retired document completion
- **When:** it arrives
- **Then:** it cannot settle the current load or restore prior authority.
- **Negative control:**
  - **Single fault:** Match only webview ID and ignore attempt/document/role correlation.
  - **At-risk precondition:** A current load is pending while an unrelated or retired observation
    arrives from the existing owner.
  - **Expected RED:** The observation settles the wrong load or changes its eligibility.

### AC-6: Draw.io finish listener

- **Given:** the draw.io finish-listener fixture
- **When:** it sets zoomFactor=1 and awaits setVisualZoomLevelLimits(1,1)
- **Then:** it completes under explicitly recorded registration-safe divergences.
- **Negative control:**
  - **Single fault:** Remove the stub or falsely report nondefault zoom was applied.
  - **At-risk precondition:** Use the pinned draw.io finish listener and separate nondefault zoom
    observation.
  - **Expected RED:** The listener cannot finish or a nondefault engine change is claimed without
    evidence.

### AC-7: Registration-safe divergence

- **Given:** registered future-policy/new-window handlers
- **When:** a page calls window.open before that feature is qualified
- **Then:** registration succeeds but no window is created and no allow-all handler is installed.
- **Negative control:**
  - **Single fault:** Install an unconditional native new-window handler.
  - **At-risk precondition:** Use the original registration-safe, unqualified new-window case.
  - **Expected RED:** The independent window census records a new window.

### AC-8: Distinct generated requests

- **Given:** the shared CreateWithPreload and LoadUrl schema candidates
- **When:** independent vectors are decoded by Rust and TypeScript
- **Then:** both variants remain distinct and all existing vectors retain their meaning.
- **Negative control:**
  - **Single fault:** Assign both requests the same numeric tag; both decoders' discriminant
    controls must fail.
  - **At-risk precondition:** Each independent Rust and TypeScript decoder receives both approved
    request shapes.
  - **Expected RED:** The schema conflates the requests or changes an existing vector.

## 4. Design

### 4.1 Host identity and pending record

Reuse GH531's host registry and existing webview IDs. Retain at most one admitted pending load per view for this first slice; a
second concurrent call is rejected with a registered busy outcome until the broader supersession contract is approved. Correlate
authenticated role, view, current navigation identity and native attempt; never accept identity from a page payload.

### 4.2 Navigation authority

Consume GH542's one host-owned navigation state. A trusted explicit full-document load revokes before engine entry; matching
replacement commit uses that owner's checked transition. Failed/cancelled loads do not resurrect the old document lease.
Same-document preservation requires trusted classification, not URL-string similarity or a renderer claim.

### 4.3 Completion and failures

Engine command success means admission only. The selected-original path already carries [MacOriginalNavigation](https://github.com/gyldlab/keld/blob/7fd8c65ec2fe389db0bb9b4d4a7679d088ac6060/crates/keld-wv/src/engine.rs#L418-L427)
with `NativeNavigationContext` (operation and view) and actual start/commit/finish/failure observations. Reuse that existing
completion owner and correlate the matching attempt; `NavigationReady` is the initial startup milestone, not load completion.
Matching finish emits listeners, then settles that request. Engine refusal,
destruction and role/authority retirement terminalize pending state once; do not leave a Promise hanging because full
did-fail-load vocabulary is deferred. GH538 supplies complete error-event semantics without creating another completion owner.

### 4.4 Wire allocation

Preserve the N1 correction: old request tags and concurrent CreateWithPreload/LoadUrl candidates must be reconciled in one owning
schema ledger. Do not assume tag 7 or fall back to tag 6. Generated Rust/TypeScript codecs and independent literal vectors land
together. No second parser, channel or implicit navigation during create.

### 4.5 Resource and CSP gate

File containment stays with the existing resource owner. Preserve the later GH553 D1 adoption: one verified
original-editor-offline selector, H2 header, trusted Core window binding and exact Host/provider pairing for its explicit Legacy
local-demo scope. Do not reopen that adopted choice or broaden it. The public comments report native positives but do not publish
a general production approval. Reconcile the exact current source and qualified packed pair before enabling this load path;
missing/changed policy still refuses before response bytes. Unchanged assets and truthful URL/UA/query remain mandatory.

### 4.6 Compatibility surface

Keep zoom default 1 and diagnose unapplied nondefault values. setVisualZoomLevelLimits is a documented no-op Promise for the
scoped compatibility slice. before-input-event and future navigation handlers are registration-only; pasteAndMatchStyle is a typed
unsupported operation. will-attach-webview never emits while webviewTag is unsupported. The facade remains the permanent Electron
vocabulary owner.

### 4.7 Evidence and implementation admission

Use the cited immutable source and re-read live owner claims before implementation. A public issue receipt is reported evidence,
not a test run performed by this drafting session. Reuse current owners and generated contracts; approval of this draft must not
silently approve an upstream draft dependency. Keep each unavailable native or policy prerequisite visible.

## 5. Boundaries

Future implementation stays in BrowserWindow/WebContents, the existing window request/completion owner and current native
navigation adapter. Do not introduce a new WebEngine method for this first slice or assign policy by issue label.

This publication changes only `docs/specs/gh459-macos-webcontents-navigation.md` and grouped-PR/issue metadata. Shared policies,
architecture, generated schemas, code and unrelated work remain with their existing owners.

## 6. Tasks

### T-1: Pin the evidence and owner decisions

- **Blocked by:** none

- [ ] Reconcile N1's exact shared schema with the later scoped D1 policy/Host-pair adoption; record pending
identity/order/registration cells without reopening approved scoped choices.


### T-2: Implement the first bounded slice

- **Blocked by:** T-1

- [ ] Reconcile authenticated load admission and correlated completion with the existing selected-original native event seam and its shared
engine declarations. Retain one completion record and terminal failures; add no parallel completion path.


### T-3: Complete the specified behaviors

- **Blocked by:** T-2

- [ ] Add the permanent facade members and registration-safe divergences with independent decoder/identity/order controls.


### T-4: Qualify actual backend behavior

- **Blocked by:** T-3

- [ ] Run real native unchanged-original file navigation, resource/CSP negatives and destruction/stale-attempt races; update only
proved cells.

## 7. Test plan & evidence

Every AC has a distinct observable and negative mutation in section 3. Map the resulting tests and evidence rows to GH-459;
preserve pending-fail/unknown status until the actual implementing commit passes the relevant fixture.

Drive independent Rust/TypeScript literal vectors and actual host identity readback. Separate command admission, native commit and
finish. The real original-app fixture must preserve source bytes and prove guarded resource/CSP behavior; model success cannot
qualify navigation authority.

Documentation validation in this batch covers immutable reference/readback, all ten sections, independent controls,
source-versus-proposal wording and file limits. Runtime, native and original-app tests are planned, not executed. GitHub CI status
belongs to the exact published head; a documentation-only green run does not prove platform behavior.
The user restricted this session to GitHub. Local `just ci`, native execution, hooks and machine session closeout were not run.
Official upstream GitHub sources were used within that source restriction; no Context7 or external-machine evidence is claimed.

## 8. Review gates triggered

Public API, existing wire-schema owner and resource/permission owner alignment. The unresolved N1 wire/policy conditions block
implementation, not docs publication.

Status remains draft. Implementation admission requires the exact owning decisions in section 10 and approval of this contract.
Draft PR publication is not that approval.

## 9. Perf impact

One bounded pending load per view, existing transport limits and one authority owner. Measure retained records after
failure/navigation churn; no startup or paint timing claim.

No numerical product performance claim is made without a reproducible pinned workload, environment and receipt.

## 10. Open questions, blockers & unknowns

The following decisions block implementation.

1. Approve the shared request-tag ledger without collision.
2. Reconcile the current published source and packed Host/provider pair with the later D1 scoped adoption; complete remaining
independent mutation/whole-app qualification for this load path.
3. Approve initial concurrent-load refusal and terminal error registration with GH538 and the central error owner.

Independent review must refute or fix concrete findings on the published revision. Remaining platform qualification is an
acceptance gap, not evidence of a completed feature.
