# Spec: GH-1404 integration review and evidence sequence

- Status: draft
- Tracker: GH-1404
- Owner: @0monish
- Updated: 2026-12-15
- Pin: acd4f3e5ec31245a0225459bdd293b951d0438b3

## 1. Goal & non-goals

Review the integration of GH-1404 against its current main-based diff.
This draft does not change product behavior or CI policy. It does not authorize a merge.

Tracking: [GH-1404](https://github.com/gyldlab/keld/issues/1404).
Original implementation: [draft PR #1447](https://github.com/gyldlab/keld/pull/1447).
Source candidate: [draft PR #1469](https://github.com/gyldlab/keld/pull/1469).
Full-history CI evidence: [draft PR #1472](https://github.com/gyldlab/keld/pull/1472).
Companion [single-graph amendment](gh1404-proposed-original-entry-amendment.md)
is also **not approved for signed release**.

This is a sequencing and decision document, **not** a CI policy update,
authorization to merge, or exception to provenance, Gitleaks, CODEOWNERS,
native signing or historical credential handling.

## 2. Spec refs

- [Proposed original-entry amendment](gh1404-proposed-original-entry-amendment.md).
- [Maintainer responsibilities](../../MAINTAINERS.md).
- [CI guidance](../../.agents/ci.md).
- [Spec standard](../../.agents/specs.md).

## 3. Acceptance criteria

### AC-1: Review evidence matches the candidate

- **Given:** A candidate and its actual base and head.
- **When:** Reviewers assess the integration evidence.
- **Then:** The record identifies exact revisions, coverage, checks and missing evidence.
- **Negative control:**
  - **Single fault:** Substitute the November census for the current diff.
  - **At-risk precondition:** The head has changed since the census.
  - **Expected RED:** The exact-head review refuses the stale evidence.

### AC-2: Preserve independent decisions

- **Given:** A candidate with outstanding owner decisions or required checks.
- **When:** Reviewers assess readiness.
- **Then:** The readiness record identifies the outstanding decisions. The draft grants no exception.
- **Negative control:**
  - **Single fault:** Treat a review request as an approval.
  - **At-risk precondition:** Independent approval is outstanding.
  - **Expected RED:** The readiness record remains incomplete.

## 4. Design

No boundary change. The following material records the original November proposal.
Its counts, workflow descriptions and proposed sequence are historical, not current policy.

### Historical baseline and failures


The original #1447 remains a draft and its history is preserved. Its
historical ancestor `69ce0730` includes a generic-api-key match in a test
source. Neither the current source location nor a test filename proves that
the value is not a real credential. The value MUST NOT be disclosed in an
issue comment, copied into an allowlist or removed by rewriting shared
history to obtain a green check. The authorized security owner MUST
privately determine whether rotation/revocation or another independently
approved remediation is required.

On source branch `72648e94`, [hosted Windows run
42832632882](https://github.com/gyldlab/keld/actions/runs/42832632882)
passed 257 Bun/API tests and failed one. The supported Pack-time generated
static literal single-graph bootstrap passes real Host HELLO,
RuntimeProcessInit ACK, both subscriptions, Ready, exactly one authenticated
link and clean exit. The remaining case is the **owner-controlled**
`packages/@keld/api/src/runtime-preload.test.ts` positive that still
uses Bun 1.4.4 Windows' unsupported CLI `--preload` + main dual-phase
cache; it times out at `KELD-IPC-006`. The equivalent independently owned
test is already migrated with all lifecycle assertions preserved; the
original controlled file remains dirty in another worktree.

The full-history main-based #1472 includes 451 changed paths against main.
The existing trusted CI provenance workflow (`.github/workflows/ci-provenance.yml`)
refuses PRs with 300 or more changed files because GitHub's immutable
compare result may truncate file enumeration. It also unconditionally
refuses protected CI authority inputs, regardless of PR size. VeriSentry
correctly publishes a blocking failure when provenance admission fails.
The main-based full-history CI also correctly reports the historical
Gitleaks finding and the old Windows test failure. These are **distinct**
failures; retrying the same head cannot resolve them.

### Historical authority census


A read-only enumeration of #1472 relative to main, at head `03545b27`,
found **451 changed files: 16 protected CI/configuration authority inputs
and 435 other paths**. The protected list under the current trusted-base
policy is:

- `.github/workflows/ci.yml`
- Root `Cargo.toml`
- `crates/keld-cli/Cargo.toml`
- `crates/keld-core/Cargo.toml`
- `crates/keld-native/Cargo.toml`
- `crates/keld-pack/Cargo.toml`
- `crates/keld-wv/Cargo.toml`
- `packages/@keld/api/package.json`
- `packages/@keld/electron-updater/fixtures/package.json`
- `packages/@keld/electron-updater/package.json`
- `packages/@keld/electron/package.json`
- `packages/@keld/kipc/package.json`
- `packages/@keld/kipc/scripts/echo-codegen.ts`
- `tools/ci_workflow_security.test.ts`
- `tools/ci_workflow_security.ts`
- `tools/test_ci_local.py`

Changing these files in an ordinary feature PR still fails trusted
provenance after the changed-file count falls below 300. A feature PR
MUST NOT edit, skip, relax or impersonate that policy to approve itself.
Only the authorized trusted-base maintainers can design and approve a
revocation-aware policy update, or another explicitly trusted staged
integration path, **before** protected-input changes enter main.

### Historical proposed sequence


Each stage MUST be independently reviewable, under the then-current
provenance limit, and must pass all required checks against its own
current main-based head. A maintainer's explicit merge of one stage into
main (when authorized) is a prerequisite for retargeting the next stage.
Do not cherry-pick, squash or drop the historical finding merely to evade
Gitleaks; keep the original source/commit provenance available for review.
The exact dependency graph and source census MUST be checked when each
stage is assembled; 435 non-authority files cannot safely be split using
filename count alone.

1. **Independent design and acceptance contract** — a main-based docs-only
   draft containing this plan and the unapproved signed-original
   single-graph amendment. This stage includes no compiled code or
   protected CI input. It requests independent security, packaging,
   original-app and CODEOWNERS decisions. A green CI check proves only the
   safety of the docs-only diff, not the implementation.
2. **Historical security adjudication** — the security owner privately
   inspects the ancestor's 32-character test literal, verifies legitimacy,
   and records a nonsecret decision. If it was real, rotate/revoke and
   follow the organization's incident and repository-history policy. A
   revised source integration plan must not claim Gitleaks green without an
   actual passing scanner on the submitted head.
3. **Trusted CI authority rollout** — maintainers review a **separate**
   trusted-base change that can authorize protected input mutations,
   verifying exact immutable base/head, complete file enumeration,
   up-to-date CODEOWNERS approval/revocation and publisher identity.
   Until such a review is approved, the 16 authority paths MUST remain
   blocked from untrusted feature PRs. No feature branch may self-approve.
4. **Foundational platform and package changes** — integrate only
   coherent, buildable and independently tested Core/KIPC/API/SDK slices,
   with any protected manifests handled by the *approved* authority
   mechanism. Verify core boot/graph, fixed-source registry and provider
   ABI before consumers depend on them. Review new package exports and
   security wrappers with their actual release tarballs.
5. **Host/Guardian and signed-original source** — after the foundation
   is merged, integrate the app-root bootstrap, deterministic Pack-time
   literal, independent installed no-follow byte comparison and Host
   original-entry selection. Preserve non-graph/dev direct-entry
   behavior and the original generated-launch-facts preload.
   Independently qualify changed `import.meta.main`, `Bun.main`
   and `process.argv[1]` semantics; never spoof them with globals.
6. **Test migration and final CI closure** — the current test owner
   commits or explicitly transfers the old `runtime-preload.test.ts`
   Windows migration, retaining real Init/ACK, Window/Compat
   subscriptions, Ready, one link, strict timeout, tamper and refusal
   assertions and the portable tar extraction correction. CI must
   actually run both the migrated legacy acceptance and other supported
   cross-platform controls; no skip or deadline inflation is acceptable.
   Keep signed-original product acceptance separate and mandatory.
7. **Signed installed release validation** — an exclusively authorized
   native owner tests the real pristine original app and signed,
   copied/re-located bundle and DMG. Verify Open/Edit/Save with XML
   readback, Cancel/Discard/dirty close/reopen, Quit, no orphaned
   sessions and all eight generated-source removal/tamper refusals.
   Only a final independently approved main-based PR with passing
   Gitleaks, provenance, CODEOWNERS, Rust, Bun, and aggregate
   `CI required` can be called merge-ready.

## 5. Boundaries

This PR changes only the two draft review documents. It does not change source,
CI policy, permissions, owner assignments, branch protection or release status.
The accountable maintainer remains responsible for the review process.

## 6. Tasks

### T-1: Reconcile the immutable review record

- **Blocked by:** none

Record the actual candidate revisions and separate historical evidence from current results.

### T-2: Obtain independent decisions

- **Blocked by:** T-1

Apply the existing review process to the exact final diff. Do not infer approval from test results.
B-1 remains open until reviewers record all accountable decisions and the required final-head checks.

## 7. Test plan & evidence

Check AC-1 against the actual base and head. Check AC-2 against recorded reviews and checks.

### Current reconciliation checkpoint (2026-12-15)


The numbered sections below preserve the original proposal and its November
observations. They do not describe current approval, branch protection, or
current-head CI status. Reassess their assumptions against the actual base and
head before selecting any integration sequence.

- Current main: `acd4f3e5ec31245a0225459bdd293b951d0438b3`.
- Published #1472 head: `b7de8dacb6ca3b72c7ee0caf2f27fdb18eed3846`.
- Local reconciliation candidate: `f9d253b366a9991e789af1792dfd712d5ddf8da7`,
  with the two preceding commits as parents. All five merge conflicts are
  reconciled; formatting, locked workspace compilation and warning-denied
  Clippy pass. Full native qualification remains separate.
- The candidate changes 478 paths relative to current main. The historical
  451-path allocation below is not the current coverage census.
- Integrated child #1510 at `d4a2a297aed0f8585ae903078048f4b535138324`
  passed 2,264 native tests and 1,099 TypeScript tests. Bounded installed-app
  observations are recorded on #1510; they do not establish the separate
  application-level Send settlement or qualify #1472 for signed release.
- Current independent maintainer and security decisions remain outstanding.
  A review request, local test pass, or historical receipt is not approval.
  Confirm the actual required checks and owner coverage on the final immutable
  diff; this proposal grants no exception and changes no CI policy.

### Published reconciliation checkpoint (2026-12-15)

The preceding local checkpoint is historical. Current published staging
[#1472](https://github.com/gyldlab/keld/pull/1472) is
`906e05cabea57c4e3c8cd6f33bad66f083151e64`, compared with main
`acd4f3e5ec31245a0225459bdd293b951d0438b3`. The complete 481-path census is
recorded in [#1483](https://github.com/gyldlab/keld/pull/1483) at
`dd29c041341aec957fcb0109a61bef6ac3e5a7fe`; the previous 451-path inventory
remains historical evidence.

The corrected document pins passed all 131 specification contract tests
without a validator or baseline change. The Windows test-fixture correction
retains the child-process deadline and refusal assertions; hosted Windows
and Ubuntu TypeScript checks passed, as did CODEOWNERS/template checks.
See the [staging qualification record](https://github.com/gyldlab/keld/pull/1472#issuecomment-7716913730).

The integrated product branch now includes #1507
`61db5235f5f96836f04ef938cc73a21029871d74` and #1510
`981503ca5dc08e6dab99c1bf21f52e8b335c5d8a`. Their latest delta changes only
standalone dependency lockfiles. The signed local development artifacts
and native observations retain their actual build revision
`61b953ae28eb49950ef95ff12e620287b8bd8c50`. They are not new signed artifacts
at the lock-only head. The prior IPC timeout and unqualified application
Send settlement remain open.

These are evidence updates only. No independent owner decision, protected
admission, final merge authorization, or production signing is established.
The actual final required checks and review decisions remain authoritative.

### Current staging checks and source-diff checkpoint (2026-12-15)

The current published staging head is
[`fd48cb38e7a4cc4de77ca591f901180084a8947c`](https://github.com/gyldlab/keld/commit/fd48cb38e7a4cc4de77ca591f901180084a8947c).
The previous `906e05cabe` qualification checkpoint is historical and remains
attributed to its original revision. The historical path census is
[recorded by #1483](https://github.com/gyldlab/keld/pull/1483)
at `dd29c041341aec957fcb0109a61bef6ac3e5a7fe` for `906e05cabe`.
The follow-up annotation for the current `fd48cb38` head was published
at [`768b16ef15e29577919478e17c0d0c9f1873f8c8`](https://github.com/gyldlab/keld/commit/768b16ef15e29577919478e17c0d0c9f1873f8c8).

The staging change since `906e05cabe` is confined to three Core test
files. Focused dialog-custody and publication tests passed 17/17 and
warning-denied Clippy passed. The new CodeQL result
[reports zero new alerts](https://github.com/gyldlab/keld/runs/152117110168).
Hosted Windows and Ubuntu Rust tests, both platform TypeScript suites, and
CODEOWNERS/templates passed. These results do **not** authorize treating
the previous 33 historical test-fixture annotations as approved security
dispositions, and do not establish signed-release or application-level Send
acceptance. Provenance and VeriSentry are still blocked. The independent
maintainer/security and original-app review requests remain open.

### Historical review and evidence obligations


For each stage, record the exact source commit SHA, parent/merge ancestry,
changed-file count, changed protected inputs, CI run IDs, failed job links,
original Mac executable identity and explicit missing coverage. Keep
the original #1447 branch and other owners' five uncommitted files
unchanged unless an independently recorded ownership transfer authorizes
one exact file. Do not mutate signed .app/DMG artifacts or native GUI state
without the native owner's approval.

The current staged draft #1472 intentionally preserves complete history
and remains **blocked, not ready to merge**. The Gitleaks failure belongs
to historical evidence. The current published head fd48cb38 has a passing
Gitleaks check, but the historical security disposition remains open.
Provenance and VeriSentry still fail. A narrower source-only bootstrap
test does not establish approval.

## 8. Review gates triggered

Independent maintainer, security and original-app review remain required for the relevant implementation.
This draft does not authorize adoption or a policy change.

## 9. Perf impact

None. This is a review document.

## 10. Open questions, blockers & unknowns

### B-1: Independent decisions remain outstanding

- **Status:** open
- **Owner:** Keld maintainers and designated security and product reviewers
- **Impact:** No final integration or release approval is established.
- **Check:** Record each accountable decision and the exact final-head required checks.

### Historical decisions requested


- **Security owner:** classify the historical test token privately and
  prescribe compliant credential and repository-history handling.
- **Trusted-base maintainers:** approve a revocation-safe protected-input
  path and dependency-ordered, fully enumerable main-based merge sequence.
- **Windows regression file owner:** commit the strict supported-startup
  migration or explicitly transfer just that path; preserve their four
  other dirty files and pending portable tar correction.
- **Signed-original product and CODEOWNERS reviewers:** explicitly accept
  or reject changed main/argv semantics after actual pristine draw.io,
  signed bundle, DMG and tamper acceptance evidence.

Until these recorded decisions and exact-head green checks exist, no
assistant or contributor should call the original PR or its integrated
source **release-ready**.
