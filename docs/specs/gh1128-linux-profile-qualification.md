# Spec: Linux explicit-profile qualification

- Status: draft
- Tracker: GH-1128
- Owner: Monish Khandelwal (0monish); Linux runtime and shared profile owners keep their scope
- Updated: 2026-12-31
- Pin: 9ad098959dd9c3c22a873b9de3b0af2e51772305

## 1. Goal & non-goals

Shared execution authority stays with KEL-78, GH-586 and GH-588.
This spec qualifies a Linux primary Bun role against the approved shared explicit-profile contract.
An explicit Legacy run must disclose its ambient authority, keep authenticated Keld calls,
and complete the existing supervised lifecycle. An omitted declaration stays Unverified.
A Strict admission failure never selects an ambient fallback.

This is a platform qualification plan, not a second profile policy or an implementation approval.
The result is a version-bound Linux admission, behavior and cleanup record.
A metadata label, a successful Bun import or a macOS receipt cannot supply that record.

Non-goals:

- Change the profile key, boot schema ownership, permission vocabulary or KEL-78 state table.
- Replace the existing Linux strict launcher, supervisor, app-link or guard.
- Weaken default containment, add a privileged launcher, or widen host grants.
- Claim support for every Linux distribution, architecture, installed package or Electron app.
- Take over GH-939 implementation or macOS and Windows claims, or publish a compatibility percentage.

## 2. Spec refs

- Architecture 01 §2 and §5: process ownership and performance budgets.
- Architecture 02: authenticated app-link. Architecture 03: permission and containment boundaries.
- Architecture 06 §1: supervised runtime and platform launch ownership.
- `docs/specs/kel78-strict-profile-sandbox.md`: profile states, the strict Linux mechanism and proof catalog.
- `docs/specs/kel78-explicit-legacy-profile/index.md`: the approved explicit-profile contract.
  Its qualified scope is the macOS primary only. Its state, parser, disclosure and receipt rules are dependencies.
- `docs/specs/kel74-compat-evidence-schema.md`: evidence provenance and separate authority labels.
- `docs/specs/kel75-principalized-bun-child-roles.md`: generation and supervision ownership.

PR #1120 and PR #1319 closed without merge. FACT: their content landed as the approved
`kel78-explicit-legacy-profile` directory and the code in D-1. GH-588 owns shared implementation.
GH-587 owns trusted product receipt collection. Both stay open.

## 3. Acceptance criteria

### AC-1: One verified selection before resources

- **Given:** a supported Linux compiler and Host pair, and each approved schema and profile row.
- **When:** the actual compiled input is admitted.
- **Then:** the shared row is selected from the same digest-verified permissions bytes before application resources.
  Unknown schema, duplicate profile, invalid profile value, digest mismatch and schema/declaration mismatch are separate cases.
  Each produces the owning typed refusal and zero app-child, listener and window creations.
  A profile-bearing unsupported mode is refused.
- **Negative control:**
  - **Single fault:** skip only the digest comparison.
  - **At-risk precondition:** the permissions bytes differ from the compiled digest.
  - **Expected RED:** the digest-mismatch case admits the input.

### AC-2: Omission keeps the default strict recipe

- **Given:** fresh valid profile-free input.
- **When:** the Linux primary starts.
- **Then:** its effective profile is Unverified and the existing strict launch recipe stays in use.
  Host observations and actual denied outside-path and network probes separate recipe use from its label.
  Removing Legacy from a fresh input does not keep a Legacy selection.
- **Negative control:**
  - **Single fault:** remove only the strict route from the omission path.
  - **At-risk precondition:** the report still says Unverified.
  - **Expected RED:** the outside-path or network probe succeeds.

### AC-3: Explicit Legacy is an observed run

- **Given:** approved Linux Legacy admission and disposable owner-readable data outside the strict role root.
- **When:** the real primary runs.
- **Then:** the canonical forfeiture is emitted before application execution.
  The retained Host result identifies Legacy, and the owned direct-file operation succeeds.
  An ungranted Keld privileged call is denied before its handler runs. Ordinary OS permissions still apply.
- **Negative control:**
  - **Single fault:** bypass only guard dispatch for the ungranted call.
  - **At-risk precondition:** the call is authenticated and names a real privileged handler.
  - **Expected RED:** the independent forbidden-handler counter increments.

### AC-4: Strict fails closed

- **Given:** an explicit Strict request.
- **When:** a required primitive or proof is missing, stale, mismatched or incomplete, at initial launch and for a successor.
- **Then:** the owning `KELD-GUARD` error names the fault and repair.
  No application instruction runs, and the request stays Strict.
- **Negative control:**
  - **Single fault:** inject only a Direct retry after the refused preparation.
  - **At-risk precondition:** strict preparation fails after admission starts.
  - **Expected RED:** the independent app-entry witness or spawned-process census records execution.

### AC-5: Recovery keeps one policy snapshot

- **Given:** a bound generation G1 and a permissions file edited on disk after capture.
- **When:** the G1 Bun process crashes and the supervisor permits G2.
- **Then:** G2 uses the original session request and permissions digest, with a fresh generation, link and token.
  G1 credentials are refused against G2. A valid G2 request works.
  A new profile takes effect only after full session retirement and fresh capture.
- **Negative control:**
  - **Single fault:** reread only the profile on recovery.
  - **At-risk precondition:** the on-disk profile differs from the captured profile.
  - **Expected RED:** the frozen-request assertion fails for G2.

### AC-6: Inputs and inherited objects are accounted for

- **Given:** the exact approved launch recipe.
- **When:** initial and recovered children run.
- **Then:** independent descriptor and environment observations match the declared categories and retained objects.
  Legacy keeps existing handle hygiene and gains no extra host descriptor.
  Strict proves its allowlist separately. A label or an environment dump proves neither.
- **Negative control:**
  - **Single fault:** inherit one host-only sentinel descriptor into the child.
  - **At-risk precondition:** the child starts through the approved recipe.
  - **Expected RED:** the descriptor census finds the sentinel and the row fails.

### AC-7: Termination and revocation are independent

- **Given:** a running Linux primary and an owned, enrolled descendant.
- **When:** accepted Quit, cancellation, Bun crash, CLI loss or Host death runs as a separate subprocess case.
- **Then:** the named owner retires the generation, process handles reach exited state, links are unusable, and a fresh launch works.
  Terminal shutdown admits no successor. Crash recovery follows the existing policy.
  If the chosen Legacy route lacks a proved Host-death mechanism, that cell blocks qualification (B-3).
- **Negative control:**
  - **Single fault:** omit only descendant enrollment and cleanup.
  - **At-risk precondition:** the descendant is still running when retirement starts.
  - **Expected RED:** the independent survivor census finds the descendant alive.

### AC-8: Evidence has trusted provenance

- **Given:** the trusted GH-587 collector and an actual Linux run.
- **When:** a KEL-74 product record is assembled.
- **Then:** runtime, artifact, OS, role generation, permissions digest, requested and effective profile, and witnesses agree.
  A receipt-shaped line printed by Bun, a macOS receipt or a G1 receipt relabelled G2 is rejected.
  Until that collector exists, local records stay mechanism evidence.
- **Negative control:**
  - **Single fault:** remove only the trusted-origin check.
  - **At-risk precondition:** the app child prints a well-formed receipt line.
  - **Expected RED:** the forged-output case is accepted.

### AC-9: Partial support is explicit

- **Given:** an unsupported architecture, an installed route or an unimplemented schema and mode pair.
- **When:** a profile-bearing launch is requested.
- **Then:** it refuses before resources with the existing actionable category.
  No declaration stripping, renderer manufacture, version-range acceptance or platform fallback occurs.
  A qualified x86_64 dev run passes no other platform cell.
- **Negative control:**
  - **Single fault:** drop only the declaration while staging non-macOS input.
  - **At-risk precondition:** the input declares a profile on Linux.
  - **Expected RED:** the launch starts as Unverified instead of refusing.

## 4. Design

### D-1: Current source facts

| Label | Fact and source |
|---|---|
| FACT | The boot reader parses schemas 1 to 4 (`crates/keld-core/src/app_session/boot_contract.rs:151`). |
| FACT | Linux and Windows primaries refuse any declared profile with `KELD-CORE-034` (`crates/keld-core/src/app_session/profile_preflight.rs:86`). |
| FACT | Linux direct startup calls `linux_strict_primary_config` (`crates/keld-core/src/app_session.rs:4157`). |
| FACT | The proved runtime recipe is Ubuntu/Debian x86_64. Other architectures are refused (`crates/keld-core/src/app_session.rs:4587`). |
| FACT | Strict preparation uses `RoleConfig::linux_strict` with `LinuxStrictProfile` (`crates/keld-runtime/src/role.rs:718`). |
| FACT | The strict launcher uses Bubblewrap with a seccomp policy and reports its Landlock layer before the target runs (`crates/keld-runtime/src/linux_strict.rs:6`, `:45`). |
| FACT | Guard admission allows Unverified and Legacy, and Strict checks its proof catalog (`crates/keld-guard/src/admit.rs:549`). |

Existing strict mechanisms are implementation facts. They do not set a new declared Strict
product verdict. WebView storage profiles are unrelated to this Bun security profile.

### D-2: Decision atoms and independent oracles

| Atom and owner | Boundary | Failure and direct oracle |
|---|---|---|
| Policy capture, shared compiler and core | Captured bytes and schema to frozen request | Pre-resource counters |
| Identity, role generation owner | Role attempt to fresh principal | Host generation binding |
| Authentication, IPC bootstrap | Fresh link and token to accepted stream | Actual rejection plus healthy peer |
| Authorization, guard | Authenticated request to handler | Independent handler counter |
| OS authority, Linux runtime | Approved recipe to process capabilities | OS, file and socket oracle |
| Lifecycle, supervisor and custodian | Owned family to reaped generation | Survivor census, stale-link refusal |
| Provenance, GH-587 and KEL-74 | Admission and behavior to scoped record | Forged-record rejection |

A file-operation pass does not prove authentication. A guard denial does not prove OS containment.
Process death does not prove revocation. A startup label proves none of these atoms.

### D-3: Reuse and selected scope

Reuse the one compiler and parser, the core policy snapshot, `RoleConfig`, `RolePreparer`,
`PreparedCommand`, the primary supervisor and `LinuxStrictProfile`.
Do not create a Linux parser, a parallel restart loop, a profile-specific broker or a new crate.
The existing strict launch is the baseline.

The shared explicit-profile owner must extend supported target admission deliberately.
Until Linux support is approved and implemented, Linux keeps the `KELD-CORE-034` refusal (D-1).
A qualification fixture uses the public production entry and actual caller chain.
It must not wrap a bare Bun process in a test-only Legacy label.

For Legacy, reuse the shared uncontained admission rule only after the owner names the actual Linux launch path.
Do not manufacture strict artifact or proof identities. Never call the uncontained path after Strict admission fails.

### D-4: Runtime seam and capture

Before: the Linux direct primary uses a fixed strict recipe and refuses declared profiles.
After the gated work: the shared verified request selects an approved Linux route.
The same supervisor and generation owner run it.

Core owns the session policy. Runtime owns process preparation and native custody.
IPC owns endpoint authentication. Guard owns authorization and strict proof admission.
The crash domain stays the primary Bun child. The application cannot mint a generation or self-authorize.

Strict keeps explicit runtime-file mounts, the fixed `/app` working directory, a cleared environment,
the namespace, mount and seccomp boundary, and the observed Landlock state.
A kernel without Landlock is not the same as a setup or enforcement failure.

Legacy forfeits Keld's direct filesystem, network and syscall confinement guarantee.
It grants no root privilege. Freeze the working directory, environment categories, executable,
code inputs and inherited objects in the launch recipe. Exclude credentials from published evidence.

The Bubblewrap parent-death mechanism does not protect a route that does not run Bubblewrap.
If no existing mechanism meets the enrolled-family requirement, stop that slice (B-3).
Do not add a guardian, namespace or supervisor by analogy.

### D-5: Types, channels and migration

Anchors, not a proposed second interface: `RoleConfig::linux_strict`, `LinuxStrictProfile::command`
and `keld_guard::admit`. A changed signature belongs to the shared owner.
Manifest changes: none. Boot schemas 3 and 4 stay the shared compatibility barrier.
kipc wire changes: none. No new runtime API or receipt format.

Migration unit: compiler bytes, verified core policy, initial and recovered primary, the Linux caller,
Host disclosure and the trusted evidence consumer move together. No temporary dual parser.
The Electron facade stays permanent.

## 5. Boundaries

- Implement in: `crates/keld-cli/src/boot.rs`, `crates/keld-core/src/app_session/boot_contract.rs`,
  `crates/keld-core/src/app_session/profile_preflight.rs`, `crates/keld-core/src/app_session.rs`,
  `crates/keld-runtime/src/role.rs`, `crates/keld-runtime/src/lib.rs`, `crates/keld-runtime/src/linux_strict.rs`,
  and the existing Linux Host, runtime and evidence tests.
- Must not touch: architecture, policy baselines, unsafe allowlists, dependencies, global runtime pins,
  package signing, generated contracts, macOS work and active GH-939 implementation.

This PR changes only this spec. New native operations need their actual owner gate.

## 6. Tasks

### T-1: Approve the Linux composition

Reconcile KEL-78 execution ownership. Freeze one supported dev runtime recipe and its native custodian.
Extend shared conformance cases for AC-1, AC-2 and AC-9 without duplicating parser code.
Exit: exact-content approval, a named lifecycle owner and reproducible refusal cases.

- **Blocked by:** B-1, B-2

### T-2: Qualify actual admission and authority

Through the approved production entry, run AC-1 to AC-4 and AC-6.
Exit: original passes, each single fault fails, restored source passes.

- **Blocked by:** T-1, B-4

### T-3: Qualify recovery and termination

Reuse the existing subprocess fixtures for AC-5 and AC-7 with actual Bun and enrolled descendants.
Exit: no surviving enrolled family or usable retired link. Each unsupported cell stays blocked.

- **Blocked by:** T-2, B-3

### T-4: Attach trusted Linux product evidence

Consume the GH-587 collector for AC-8 and repeat the admitted workflows.
Earlier mechanism evidence does not need or imply a product pass.

- **Blocked by:** T-3, B-4

## 7. Test plan & evidence

| Criteria | Existing test owner | Independent observation |
|---|---|---|
| AC-1, AC-9 | Shared boot and parser contract, real Host refusal | Typed code, digest identity, zero resource counters |
| AC-2, AC-4 | Linux runtime boundary, Host startup subprocess | Process and mount effects, app-entry witness |
| AC-3, AC-6 | Actual Bun integration, guard contract | Owner-readable bytes, handler counter, descriptor census |
| AC-5 | Role recovery fixture plus real Host | Frozen digest, fresh identity, stale-link rejection |
| AC-7 | Linux no-flag and runtime subprocess fixtures | Retained identities, exits, revoked link, fresh launch |
| AC-8 | Corpus collector contract plus product run | Trusted-origin binding, rejected forged record |

Reuse `crates/keld-runtime/tests/linux_strict_boundary.rs` and `crates/keld-host/tests/no_flag/linux/`.
Use disposable owned paths and loopback resources. Wait for actual readiness and exit conditions.
Timeouts are kill switches, never readiness proofs. Caps: 120 seconds per process case,
32 enrolled processes and 4096 event records. A cap overflow fails with an incomplete census.

No test ran for this spec. No `E-n` exists. All criteria are unrun.

## 8. Review gates triggered

This documentation change triggers none. Public API and permission-model integration need a named
independent review of the shared final diff. Unsafe, dependency and wire gates apply only to actual changes.

## 9. Perf impact

None claimed. Policy checks and evidence collection can move cold start and recovery.
Measure the architecture 01 §5 budgets after correctness.

## 10. Open questions, blockers & unknowns

### B-1: Execution authority

- **Status:** open
- **Owner:** KEL-78 owner (GYLDLAB), with GH-586 and GH-588
- **Impact:** T-1 cannot start. The GH-1128 body has mixed tracker wording.
- **Check:** one accepted, non-conflicting owner handoff links this spec from the live execution tracker.

### B-2: Shared Linux implementation

- **Status:** open
- **Owner:** GH-588 owner
- **Impact:** T-1 to T-4 cannot run. Linux refuses declared profiles with `KELD-CORE-034` (D-1).
- **Check:** a profile-bearing Linux input reaches an approved preflight route, or refuses with a typed diagnostic.

### B-3: Linux Legacy custody

- **Status:** open
- **Owner:** Linux runtime owner
- **Impact:** T-3 qualification stops. It does not authorize a new supervisor.
- **Check:** an isolated enrolled-family Host-death case reaps the family outside Bubblewrap, and a fresh launch works.

### B-4: Native and product evidence

- **Status:** open
- **Owner:** Linux operator for T-2 and T-3; GH-587 owner for T-4
- **Impact:** all rows stay unrun. Production implementation stays gated.
- **Check:** a supported Linux environment runs T-2, and the GH-587 collector rejects forged Bun output.
