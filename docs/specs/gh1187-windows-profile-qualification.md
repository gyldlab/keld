# Spec: Windows explicit-profile and descendant qualification

- Status: draft
- Tracker: GH-1187
- Owner: Monish Khandelwal (0monish), with the existing Windows runtime and KEL-78 profile owners
- Updated: 2027-01-02
- Pin: 610f16b5f7d35429d2d050e525918cf2879da878

## 1. Goal & non-goals

GH-1187 is Windows program W6. Shared profile policy stays with KEL-78, GH-586 and GH-588.
This spec qualifies the actual Windows primary Bun profile and the descendants that pinned
draw.io starts. A passing explicit Legacy development run shows one verified declaration,
visible authority forfeiture, authenticated and guarded Keld calls, and observed retirement
of the process family. The spec reports Windows Job lifetime custody separately from
operating-system containment.

LPAC means less-privileged AppContainer, the existing Windows containment candidate.
A Job is the Windows object that the existing runtime uses to own process lifetime.
This spec plans qualification under existing shared policy. It approves no LPAC product
activation, no new profile state, no installed Legacy route and no new privileged code.

Non-goals:

- Change the shared profile key, the parser, the boot schema mapping, guard grants or role identities.
- Relax zero-capability LPAC, replace the supervisor, or add broad package or network capabilities.
- Claim Strict from a Job, a configured flag, a renderer sandbox or a successful HELLO.
- Hide the LPAC descendant limitation by silently replacing application effects.
- Qualify direct installed Legacy boot, macOS or Linux behavior, or every Electron application.

## 2. Spec refs

Architecture 01 owns process lifecycle and budgets. Architecture 02 owns authenticated IPC.
Architecture 03 owns the permission and containment distinctions. Architecture 06 §1 owns
the primary runtime seam. This spec changes none of them.

Governing specs:

- `docs/specs/kel78-strict-profile-sandbox.md`: profile states, Windows containment, descendant row.
- `docs/specs/kel78-explicit-legacy-profile/index.md`: the approved explicit Legacy contract.
  It is macOS-scoped; its non-goals exclude "Claiming Windows/Linux legacy support from a macOS test."
- `docs/specs/kel210-windows-lpac-primary.md`: LPAC transport and prepared-child composition.
- `docs/specs/kel75-principalized-bun-child-roles.md`: generation and supervisor authority.
- `docs/specs/kel74-compat-evidence-schema.md`: provenance and authority-specific evidence.
- `docs/specs/kel254-windows-installed-root-boot.md` item 13: direct installed Legacy is refused.

W6 owner direction is the [corrected W6 decision][D2]. It supersedes the earlier decision where they
disagree. Omission follows KEL-78 as Unverified. LPAC descendant error 5 is an observed limitation
with an unknown cause, not an intended spawn denial. Grant cleanup must survive abnormal Host death.

PR #1120 and PR #1319 closed without merge. FACT: their content landed as the approved
`kel78-explicit-legacy-profile` directory and the code cited in D-1. GH-588 and GH-587 stay open.

## 3. Acceptance criteria

### AC-1: One verified snapshot selects the Windows profile row before resources

- **Given:** an approved Windows compiler and Host pair, and each supported boot schema and profile row.
- **When:** the actual Windows no-flag primary entry reads the compiled boot and permissions.
- **Then:** one verified permissions snapshot selects the row before app children, listeners or windows exist.
  Unknown schema, duplicate or invalid profile, digest mismatch and schema/declaration mismatch are separate
  refusals. Each refusal has its owning typed diagnostic and zero resource counters.
  Unsupported profile-bearing target and mode pairs stay explicit refusals.
- **Negative control:**
  - **Single fault:** skip only the verified-manifest digest comparison.
  - **At-risk precondition:** permissions bytes differ from the compiled digest.
  - **Expected RED:** the digest-mismatch case starts a child or reports no typed refusal.

### AC-2: Omission and explicit Legacy disclosure stay distinct

- **Given:** fresh valid profile-free input, and separately an approved explicit Legacy dev input.
- **When:** the Windows primary starts each input in a fresh session.
- **Then:** the profile-free input follows the existing Windows launch and reports Unverified.
  The Legacy input shows the canonical forfeit line before app execution.
  The retained Host state identifies the same declared Legacy request.
- **Negative control:**
  - **Single fault:** suppress only the Windows Legacy disclosure write.
  - **At-risk precondition:** the input declares Legacy and the disclosure sink is open.
  - **Expected RED:** the explicit Legacy case observes no forfeit line before app execution.

### AC-3: Authentication and authorization survive Legacy

- **Given:** the real primary generation under explicit Legacy.
- **When:** the intended peer, a wrong-token peer and a stale-generation peer send requests.
- **Then:** only the intended peer binds. A valid ungranted privileged request is denied before its handler.
  A valid granted control succeeds after each refusal. Guard denial is not an OS sandbox.
- **Negative control:**
  - **Single fault:** bypass only guard dispatch for the ungranted request.
  - **At-risk precondition:** HELLO succeeds and the request names a real privileged handler.
  - **Expected RED:** the independent forbidden-handler counter increments.

### AC-4: Recovery freezes the captured profile and policy

- **Given:** a bound generation G1, a captured request, and an on-disk policy change after capture.
- **When:** Bun crashes and the supervisor permits G2.
- **Then:** G2 uses the original request and permissions digest, with a fresh principal, link and token.
  Old credentials cannot address G2. No G1 record qualifies G2.
  A profile or grant change needs full session retirement and a new capture.
- **Negative control:**
  - **Single fault:** reread only the profile selection on recovery.
  - **At-risk precondition:** the on-disk profile differs from the captured profile.
  - **Expected RED:** G2 reports the new profile instead of the captured profile.

### AC-5: Real application descendants produce their effects

- **Given:** the pinned draw.io draft and backup flows under explicit Legacy, and a frozen font setup.
- **When:** the flows request hidden-file effects, and the font case enumerates fonts.
- **Then:** the observed descendant image is System32 `attrib.exe` in the correct process family.
  An independent read shows the hidden attribute on the resulting file.
  The font case observes the PowerShell image and returned font data.
  A successful save or an empty font list is not proof, because source treats these failures as best effort.
- **Negative control:**
  - **Single fault:** replace only child creation with a successful no-op.
  - **At-risk precondition:** the save path still completes and the UI reports success.
  - **Expected RED:** the image observation and the hidden-attribute readback fail.

### AC-6: Generation retirement reaps the enrolled family while Host lives

- **Given:** the actual primary plus a blocking child and grandchild started after the family-membership witness.
- **When:** success, cancel, Bun crash and accepted Quit run as separate cases with Host alive.
- **Then:** the runtime custodian retires that generation's Job family and revokes its links.
  Retained process handles show exited state. A new legitimate generation or launch succeeds.
  Terminal shutdown admits no successor. Crash recovery follows the existing supervisor policy.
- **Negative control:**
  - **Single fault:** skip only the generation-family Job enrollment of the spawned primary.
  - **At-risk precondition:** Host stays alive, so the Host death Job cannot reap the family.
  - **Expected RED:** the independent survivor census finds the grandchild alive after retirement.

### AC-7: Host death or CLI loss reaps every Host descendant

- **Given:** the same family as AC-6, and a census that records family and non-family descendants.
- **When:** Host is killed, and separately the CLI parent is lost.
- **Then:** every descendant exits through the Host death Job. A fresh legitimate launch succeeds.
  An exit code of zero alone is not a cleanup oracle.
- **Negative control:**
  - **Single fault:** skip only the Host self-assignment to its death Job.
  - **At-risk precondition:** the generation Job handles close with Host, so the census must separate the causes.
  - **Expected RED:** a census process started before generation enrollment survives Host death.

### AC-8: Strict cannot fall back or borrow a custody pass

- **Given:** an explicit Strict request on Windows.
- **When:** containment preparation, strict proof or LPAC transport admission fails.
- **Then:** application execution is not released. No ordinary Command or Legacy retry occurs.
  A Strict pass also needs the full KEL-78 OS-containment catalog, observed LPAC behavior and the exact handle allowlist.
  Job cleanup or a configured opt-out never satisfies the catalog.
- **Negative control:**
  - **Single fault:** inject only an ordinary Command retry after the Strict refusal.
  - **At-risk precondition:** Strict preparation fails after admission starts.
  - **Expected RED:** the independent app-entry witness records application execution.

### AC-9: LPAC grant cleanup survives Host loss

- **Given:** future approved production LPAC integration with a durable grant record.
- **When:** Host is killed before cleanup, then a new Host starts.
- **Then:** the startup sweep revokes retired per-generation grants and keeps unrelated ACL entries.
  Security descriptors across the recorded granted subtree show zero entries for retired SIDs.
  A new launch succeeds. No Windows LPAC product activation passes without this record and sweep.
- **Negative control:**
  - **Single fault:** delete only the startup sweep.
  - **At-risk precondition:** Host death prevents `Drop` from running.
  - **Expected RED:** the descriptor readback finds a retired SID entry after restart.

### AC-10: Trusted, scoped product evidence

- **Given:** the GH-587 trusted collector and an actual W6 run.
- **When:** the collector assembles product evidence.
- **Then:** exact runtime, app and OS identities, mode, role generation, captured permissions,
  requested and effective profile, and each behavior witness agree.
  A Bun-printed receipt-shaped line, a stale-generation record, a macOS result or a Job-only record labelled Strict is rejected.
  Dev Legacy evidence cannot qualify direct installed boot.
- **Negative control:**
  - **Single fault:** remove only trusted-origin validation.
  - **At-risk precondition:** the app child prints a well-formed receipt line.
  - **Expected RED:** the forged-output case is accepted.

## 4. Design

### D-1: Verified starting point

| Label | Fact and source |
|---|---|
| FACT | The boot reader parses schemas 1 to 4 (`crates/keld-core/src/app_session/boot_contract.rs:156`, `:193`). |
| FACT | Windows and Linux primaries refuse any declared profile with `KELD-CORE-034` (`crates/keld-core/src/app_session/profile_preflight.rs:86`). |
| FACT | Profile disclosure and the forfeit line are macOS-only (`crates/keld-core/src/app_session/profile_preflight.rs:105`). |
| FACT | The forfeit text has one owner (`crates/keld-guard/src/manifest_profile.rs:9`). Uncontained admission refuses Strict (`crates/keld-guard/src/admit.rs:569`). |
| FACT | Prepared commands are `Direct` or Linux-only `LinuxStrict` (`crates/keld-runtime/src/lib.rs:696`). |
| FACT | Host installs its death Job before app startup (`crates/keld-host/src/main.rs:91`). |
| FACT | Job creation sets and reads back exactly kill-on-close with no breakaway (`crates/keld-runtime/src/windows_job.rs:2502`, `:2519`). |
| FACT | Core creates one session family owner for the Windows primary (`crates/keld-core/src/app_session.rs:4213`). |
| FACT | Family enrollment assigns the spawned `Child` after spawn and before `Spawned` (`crates/keld-runtime/src/windows_job/primary_families.rs:26`, `:147`). |
| FACT | LPAC is not on the primary route. Its profile `Drop` deletes the registration and frees the SID. No durable grant ledger exists (`crates/keld-runtime/src/windows_lpac.rs:485`). |
| FACT | Historical W6 probe on Windows 11 and Bun 1.4.4 reported custody, LPAC spawn error 5 and leftover grants. It is not a current-head run. [D1] |
| FACT | Pinned draw.io draft and backup saving spawns System32 `attrib.exe`. Font enumeration can run PowerShell and maps errors to an empty result. [A1] |

The application source is `jgraph/drawio-desktop@2edf9fb97eff9bd94bdda33abfe1ee9e7f7bb55e`.
Its webapp baseline from W6 is `24b76c2cbd55d88e354042e8d329a2e4708972bc`.
A different source or runtime is a separate arm. WebView persistent-profile selection is unrelated.

### D-2: Windows Job semantics used by the oracles

Source: <https://learn.microsoft.com/en-us/windows/win32/procthread/job-objects>, retrieved 2026-12-31.

- FACT: "After a process is associated with a job, by default any child processes it creates using
  CreateProcess are also associated with the job."
- FACT: "(Child processes created using Win32\_Process.Create are not associated with the job.)"
- FACT: "If a nested job has the JOB\_OBJECT\_LIMIT\_KILL\_ON\_JOB\_CLOSE flag specified, closing the last
  job object handle terminates all processes associated with the job and its child jobs in the hierarchy."
- FACT: "The ability to nest jobs was added in Windows 8 and Windows Server 2012."

INFERRED: every Bun descendant is also in the Host death Job. A fault in generation enrollment
is therefore hidden in a Host-death case. AC-6 and AC-7 split the rows for that reason.
INFERRED: a descendant started before post-spawn enrollment is outside the generation Job.
AC-6 starts its grandchild after the membership witness. AC-7 counts earlier descendants as non-family.

### D-3: Decision atoms and reuse

| Atom and owner | Boundary | Independent oracle |
|---|---|---|
| Policy, shared compiler and core | Verified bytes and schema to frozen request | Typed refusal and resource counters |
| Identity, role owner | Spawn attempt to generation and principal | Retained Host binding |
| Authentication, IPC | Endpoint and token to accepted stream | Real rejection plus healthy control |
| Authorization, guard | Bound request to handler | Handler counter independent of reply |
| Containment, LPAC and guard | Native catalog to admitted Strict | Token, handle and direct-API facts |
| Generation custody, Job and supervisor | Enrolled family to retired attempt | Survivor census with Host alive |
| Host custody, Host death Job | Host loss to reaped descendants | Survivor census after Host kill |
| Grant lifetime, LPAC owner | Per-generation grants to sweep | Descriptor readback after Host kill |
| Provenance, GH-587 and KEL-74 | Trusted run to scoped record | Forged child output rejected |

A generation SID, process ID, token and Host-minted principal are different identities.
None substitutes for another. Reuse the shared profile dispatcher, the frozen session policy,
the one primary supervisor, the generation lease, the Job owners and the LPAC owner.
KEL-210 owns the prepared-child adapter for LPAC. This spec adds no competing adapter or supervisor.
Do not force an LPAC process object into `std::process::Child` or duplicate its waits.

### D-4: Custody route

Main uses the GH-1188 route: Host death Job plus a post-spawn generation family Job (D-1).
Open PR #1499 proposes suspended creation with assign-before-resume and a nested generation Job.
Qualify the route on main when the task starts. Do not claim one route from the other's fixture.
If #1499 lands after a run, rerun AC-6 and AC-7 on the new route.

### D-5: Legacy and application effect boundaries

Legacy has ordinary user authority. It grants no administrator privilege. It removes no OS access check.
Keep existing handle hygiene and grant no new privileged Host handles. A Legacy descendant that uses
WMI process creation leaves every Job (D-2). Do not promise containment of deliberate escapes.

Pinned `saveDraft` and backup-save paths do not await the `attrib.exe` exit. They log child errors.
The font path uses `execFile` with a 30-second timeout and resolves errors to an empty array. [A1]
Source sets `NoDefaultCurrentDirectoryInExePath=1` on Windows. Record the actual executable path.
`Bun.which` or a requested basename is not proof of the started image.
This spec creates no shell or executable-resolution policy.

### D-6: LPAC blockers stay

KEL-78 says "Descendants: same profile; no breakaway" (`docs/specs/kel78-strict-profile-sandbox.md:235`).
The historical probe found descendant `CreateProcessW` error 5 under zero-capability LPAC. [D1]
Failure to start descendants is not a successful descendant contract. No ordinary-AppContainer
substitution or extra capability is authorized.

Before LPAC activation, its owner must meet the corrected W6 cleanup obligations [D2]:
unique per-generation profile names, a durable grant record and startup sweep, install-time grants for
persistent shared paths, per-launch grants only on ephemeral generation objects, and descriptor readback.
A `Drop`-only solution cannot handle Host kill or abort. The `AppContainer\Mappings` registry key is a test oracle only.

### D-7: Runtime seam, types and migration

Before: the Windows primary refuses a declared profile and uses `Direct` plus Host and family Jobs.
After the gated tasks: the shared verified request drives the existing Windows runtime owner.
One generation and lifecycle path stays. Evidence binds to actual execution.

Core owns policy capture. Runtime owns process and native resource leases. IPC owns endpoint access and HELLO.
Guard owns authorization and proof admission. Capture policy before resources. Recovery keeps the request.

Types: no new public type. Existing anchors are `WindowsProcessJob::create`, `WindowsProcessJob::assign_child`
and `WindowsLpacProfile::create`. Manifest changes: none. kipc wire changes: none. Boot schemas: unchanged.
Migration unit: Windows profile preflight and disclosure, initial and recovered primary, descendant callers,
resource cleanup and trusted collection. No temporary permissive adapter. The Electron facade stays permanent.

### D-8: Windows dev Legacy is in W6 scope

Agent decision under 0monish's delegated authority, 2026-12-31: W6 qualifies explicit Legacy on the
Windows `keld dev` primary only. The operator environment is an owned Windows 11 x64 machine with the pins
from T-1. This closes the earlier operator and mode question. Direct installed Legacy stays refused by
KEL-254 item 13. This spec proposes no amendment to KEL-254.

## 5. Boundaries

- Implement in: `crates/keld-core/src/app_session/profile_preflight.rs`, core primary composition,
  `crates/keld-runtime/src/windows_job.rs`, `crates/keld-runtime/src/windows_lpac.rs`, IPC pipe policy, and their tests.
- Must not touch: unsafe code in core, the shared parser and schema mapping, KEL-254 installed admission,
  the global Bun pin, the unsafe allowlist, and other live Windows or KEL-78 claims without an accepted handoff.

This PR changes only this spec. It changes no production code, native experiment, baseline, architecture or dependency.

## 6. Tasks

### T-1: Freeze the qualification input and refusal cases

Pin runtime, app and OS identities. Add AC-1 refusal cases and the AC-10 forged-record case to existing shared tests.
Exit: unsupported modes still refuse with typed diagnostics. Windows declared profiles still refuse.

- **Blocked by:** none

### T-2: Admit and disclose explicit Legacy on the Windows dev primary

Land the KEL-78 amendment for Windows dev Legacy. Replace the Windows `KELD-CORE-034` branch with `admit_uncontained`.
Extend disclosure to Windows. Run AC-1 and AC-2. Strict stays refused.

- **Blocked by:** T-1, B-1

### T-3: Qualify Legacy authentication, descendants and custody

Through the actual Windows primary and draw.io callers, run AC-3 to AC-7 with independent observations.
Include a current-directory decoy control. Exit: original passes, each single fault fails, restoration passes.

- **Blocked by:** T-2

### T-4: Complete LPAC prerequisites under their owners

KEL-210 and the LPAC owner qualify adapter, transport and abnormal-death grant cleanup. Run AC-8 and AC-9.
Resolve the descendant limitation, or keep the Strict product cell blocked.

- **Blocked by:** B-3

### T-5: Publish trusted W6 product evidence

Collect AC-10 for the exact dev Legacy run and its recovery cases. Keep Legacy and Strict records separate.
Legacy evidence does not wait for a Strict pass.

- **Blocked by:** T-3, B-4

## 7. Test plan & evidence

| Criteria | Existing test family | Independent oracle |
|---|---|---|
| AC-1, AC-2 | Shared boot and profile tests, Windows Host subprocess | Typed diagnostics, forfeit line, resource counters |
| AC-3, AC-4 | Role authentication and recovery, Host integration | Wire rejection, handler counter, frozen digest |
| AC-5 | Pinned draw.io caller under supervised Bun | Image identity, file attribute, font result |
| AC-6 | `crates/keld-runtime/tests/windows_primary_generation.rs` | Retained handles, Job readback, survivor census |
| AC-7 | `crates/keld-runtime/tests/windows_host_death_job.rs` | Family and non-family census after Host kill |
| AC-8 | `windows_lpac_boundary.rs`, `windows_lpac_app_link.rs`, strict admission | App-entry witness absent |
| AC-9 | LPAC owner native subprocess fixture | Descriptor readback after Host kill and sweep |
| AC-10 | GH-587 collector plus actual run | Origin, generation and mode binding |

Use owned temporary files, explicit readiness signals and retained process identities. No sleep-based readiness.
Each isolated case has a 120-second kill switch. Fixtures own at most 32 processes and 4096 event records.
Overflow fails with an incomplete census. Do not kill unrelated user processes.
A Windows exit code is not a standalone cleanup or cancellation oracle.
Record the Windows build, architecture, Bun and executable digests, and the launch route for each run.

No test ran for this spec. No `E-n` exists. All criteria are unrun.

## 8. Review gates triggered

This documentation change triggers none. T-2 triggers the permission-model and public-API gates.
T-4 can trigger unsafe. Each gate needs a named independent review of the exact final diff.

## 9. Perf impact

None claimed. Native preparation, grant sweep and collection can move cold start and recovery.
Measure the architecture 01 §5 budgets after equivalent semantics land.

## 10. Open questions, blockers & unknowns

### B-1: Windows explicit Legacy admission needs an approved KEL-78 amendment

- **Status:** open
- **Owner:** KEL-78 owner; an independent permission-model reviewer other than 0monish
- **Impact:** T-2, T-3 and T-5 cannot start. Windows refuses every declared profile today (D-1).
- **Check:** an approved amendment PR adds Windows dev Legacy to the KEL-78 explicit-profile scope.

D-8 records the scope decision. Approval of the amendment stays with its reviewers.

### B-2: Windows operator and mode

- **Status:** closed
- **Owner:** 0monish
- **Impact:** none now. D-8 selects the dev mode and the operator environment.
- **Check:** T-1 records the exact Windows build, architecture and pins.

### B-3: LPAC integration and descendant limitation

- **Status:** open
- **Owner:** KEL-210 owner (GYLDLAB) and the `windows_lpac` owner
- **Impact:** T-4 and every Windows Strict product cell stay blocked.
- **Check:** a native fixture starts a descendant under the same LPAC profile, and AC-9 turns GREEN after Host kill.

### B-4: Trusted product collection

- **Status:** open
- **Owner:** GH-587 owner (0monish, assignee)
- **Impact:** T-5 cannot publish product evidence. Mechanism evidence from T-3 can proceed.
- **Check:** an approved GH-587 cell spec, plus a merged collector that rejects a Bun-printed receipt line and accepts the Host record of the same run.

FACT: no collector exists at the pin. `crates/keld-compat/src` has no receipt code, and the GH-587 spec is unapproved.
Merged #1147 added receipt rules to `crates/keld-compat/tests` only. A decision cannot replace a missing design, so B-4 stays open.

### B-5: Installed Legacy scope

- **Status:** closed
- **Owner:** KEL-254 owner
- **Impact:** none for this spec. KEL-254 item 13 refuses direct installed Legacy, and D-8 keeps it out of scope.
- **Check:** a future KEL-254 amendment, if any, gets its own spec.

### U-1: Custody route at T-3 start

PR #1499 is open with changes requested. Its route can replace the GH-1188 route (D-4).
Check: at T-3 start, read `crates/keld-runtime/src/windows_job/primary_families.rs` on main.

### U-2: Exit code after kill-on-close

UNKNOWN: the exit code that Windows assigns on kill-on-close is not stated in the Job Objects page.
Check: a native fixture records the exit code after Host kill. AC-7 does not depend on it.

[A1]: https://github.com/jgraph/drawio-desktop/blob/2edf9fb97eff9bd94bdda33abfe1ee9e7f7bb55e/src/main/electron.js
[D1]: https://github.com/gyldlab/keld/issues/1187#issuecomment-6460212928
[D2]: https://github.com/gyldlab/keld/issues/1187#issuecomment-6492238239
