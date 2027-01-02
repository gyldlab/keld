# Spec: Windows explicit profile and process-descendant custody

- Status: draft
- Tracker: GH-1187
- Owner: Monish Khandelwal (@0monish), with the KEL-78 profile owner and the Windows runtime owner
- Updated: 2027-01-02
- Pin: 30e640cfe5234cd9ff434abbcce7ab09e0ff6f85

## 1. Goal & non-goals

GH-1187 is workstream W6 of the Windows program GH-1182. The Windows primary Bun role must
consume the one shared profile request. Explicit Legacy must start with a visible forfeit.
Explicit Strict must start contained or refuse before launch. An omitted profile must report
Unverified. Each generation must carry a Host-owned profile record. The real draw.io
descendants must stay in Job custody and retire cleanly.

Terms:

- LPAC: less-privileged AppContainer, the existing Windows containment candidate.
- Job: the Windows object that owns process lifetime. Job custody is not containment.
- Generation: one supervised attempt of the primary Bun role. G1 is the first, G2 its successor.
- Profile record: the Host-owned statement of requested and effective profile for one generation.
  The spec calls it a receipt only after GH-587 collects it (B-4).

Non-goals:

- A second parser, schema, profile key or Windows-only permission policy.
- Relaxed LPAC, an ordinary AppContainer substitute, or new LPAC capabilities.
- A new supervisor, role identity or guard grant.
- A Strict claim from a Job, a flag, a renderer sandbox or a successful HELLO.
- Direct installed Legacy boot. KEL-254 item 13 refuses it.
- macOS or Linux behavior, other Electron apps, or brokered draw.io effects for Strict.

## 2. Spec refs

Architecture 01 owns process lifecycle and budgets. Architecture 02 owns authenticated IPC.
Architecture 03 owns permission and containment. This spec changes none of them.

| Spec | What this spec consumes |
|---|---|
| `docs/specs/kel78-strict-profile-sandbox.md` | Profile states (`:175`), Windows descendant row (`:235`) |
| `docs/specs/kel78-explicit-legacy-profile/index.md` | The approved Legacy contract. It excludes "Claiming Windows/Linux legacy support from a macOS test." (`:25`) |
| `docs/specs/kel210-windows-lpac-primary.md` | LPAC transport and prepared-child composition |
| `docs/specs/kel75-principalized-bun-child-roles.md` | Generation and supervisor authority |
| `docs/specs/kel74-compat-evidence-schema.md` | Evidence provenance and labels |
| `docs/specs/kel254-windows-installed-root-boot.md` | Item 13 (`:225`) refuses installed Legacy |

Owner direction, newest first. A later item wins where they disagree.

- [D3] 2026-11-11: the repository owner selected explicit Legacy for the Windows development MVP.
- [D2] 2026-10-29: corrected W6 decision. Omission follows KEL-78 as Unverified. LPAC error 5 is
  an observed OS limitation with an unknown cause. Grant cleanup must survive Host death.
- [D1] 2026-10-28: native feasibility probe on Windows 11 26300 and Bun 1.4.4.

Related work:

- PR #1527 (KEL-210 T1) and PR #1499 (generation process families) are open. Neither is on main at the pin.
- FACT: PR #1120 and PR #1319 closed without merge. The `kel78-explicit-legacy-profile` directory on main is approved.
- FACT: an unmerged integration tree passed one fixture for Windows Legacy recovery on 2026-11-18. [D4]
  Main still refuses every declared profile (D-1), so this result does not qualify main.

## 3. Acceptance criteria

### AC-1: One verified snapshot selects the profile before resources

- **Given:** a matching Windows compiler and Host, and each boot schema 1 to 4.
- **When:** the Windows no-flag primary reads the compiled boot and permissions.
- **Then:** the shared parser selects the profile before any child, listener or window exists.
  Schema 1 and 2 carry no profile. Schema 3 and 4 carry an explicit Strict or Legacy.
  Unknown schema, invalid profile, digest mismatch and schema-declaration mismatch are distinct typed refusals.
  Each refusal leaves zero resource counters. Unsupported target and mode pairs stay explicit refusals.
- **Negative control:**
  - **Single fault:** skip only the verified-manifest digest comparison.
  - **At-risk precondition:** the descriptor digest differs from the permissions bytes.
  - **Expected RED:** the corrupt-digest case starts a child or returns no typed refusal.

### AC-2: Omission and explicit Legacy stay distinct

- **Given:** a valid profile-free input, and separately a valid explicit Legacy dev input.
- **When:** the Windows primary starts each input in a fresh session.
- **Then:** the profile-free input starts with the existing launch and reports Unverified.
  It shows no forfeit line and no zero-authority claim.
  The Legacy input writes the canonical forfeit line before app code runs.
  The line is the one canonical constant. Windows adds no second disclosure text (Q-1).
- **Negative control:**
  - **Single fault:** suppress only the Windows Legacy disclosure write.
  - **At-risk precondition:** the input declares Legacy and the disclosure sink is open.
  - **Expected RED:** the app-entry witness fires with no forfeit line before it.

### AC-3: Host and renderer protections survive Legacy

- **Given:** the real primary generation under explicit Legacy.
- **When:** the intended peer, a wrong-token peer and a stale-generation peer send requests.
- **Then:** only the intended peer binds.
  The guard denies a valid ungranted privileged request before its handler.
  A granted control request succeeds after each refusal. A guard denial is not an OS sandbox.
- **Negative control:**
  - **Single fault:** bypass only guard dispatch for the ungranted request.
  - **At-risk precondition:** HELLO succeeds and the request names a real privileged handler.
  - **Expected RED:** the independent forbidden-handler counter increments.

### AC-4: Each generation has its own profile record

- **Given:** a bound G1 with a captured request, and an on-disk policy change after capture.
- **When:** Bun crashes and the supervisor starts G2.
- **Then:** G2 uses the captured request and permissions digest with a fresh principal, link and token.
  The Host writes one profile record per generation, bound to its generation and digest.
  A G1 record presented for G2 is rejected. Old credentials cannot address G2.
- **Negative control:**
  - **Single fault:** drop only the generation field from the record comparison.
  - **At-risk precondition:** G1 and G2 have the same profile and digest.
  - **Expected RED:** the replayed G1 record is accepted as G2.

### AC-5: Real draw.io descendants produce their effects

- **Given:** pinned draw.io under explicit Legacy, and a frozen font setup.
- **When:** the draft and backup flows save, and the font flow enumerates fonts.
- **Then:** the observed image is System32 `attrib.exe` in the generation Job.
  An independent read shows the hidden attribute on the target file.
  When the font flow runs, the observed image is System32 PowerShell and fonts return.
  A successful save or an empty font list is not proof, because the app only logs or hides child errors.
- **Negative control:**
  - **Single fault:** replace only child creation with a successful no-op.
  - **At-risk precondition:** the save path still completes and the UI reports success.
  - **Expected RED:** the image observation and the hidden-attribute read fail.

### AC-6: Generation retirement reaps the family while Host lives

- **Given:** the primary plus a blocking child and grandchild, started after the membership witness.
- **When:** success, cancel, Bun crash and accepted Quit run as separate cases. The census runs before Host exits.
- **Then:** the custodian retires the generation Job family and revokes its links.
  Retained process handles show exited state. A new generation or launch succeeds.
  Quit admits no successor. Crash recovery follows the supervisor policy.
- **Negative control:**
  - **Single fault:** skip only the generation Job enrollment of the spawned primary.
  - **At-risk precondition:** Host stays alive, so the Host death Job cannot reap the family.
  - **Expected RED:** the survivor census finds the grandchild alive after retirement.

### AC-7: Host death or CLI loss reaps every descendant

- **Given:** the AC-6 family, and a census of family and non-family descendants.
- **When:** the test kills a Host that no CLI attempt Job encloses. Separately, it ends the CLI of a `keld dev` run.
- **Then:** after Host death, every descendant exits through the Host death Job.
  After CLI loss, Host closes in order or the cleanup sentinel reaps the attempt Job (D-2).
  No descendant remains in either case. A fresh launch succeeds.
  An exit code alone is not a cleanup oracle (U-2).
- **Negative control:**
  - **Single fault:** skip only the Host self-assignment to its death Job.
  - **At-risk precondition:** no attempt Job encloses the Host, and a descendant started before generation enrollment.
  - **Expected RED:** that descendant survives Host death.

### AC-8: Strict never falls back

- **Given:** an explicit Strict request on Windows.
- **When:** containment preparation, Strict proof or LPAC transport admission fails.
- **Then:** app code does not run. No ordinary `Command` start and no Legacy retry occur.
  The typed refusal names the failed step.
  A Strict pass needs the full KEL-78 OS-containment catalog, observed LPAC behavior and the exact handle allowlist.
  Job cleanup or a configured opt-out never satisfies it.
- **Negative control:**
  - **Single fault:** add only a Legacy retry after the Strict refusal.
  - **At-risk precondition:** Strict preparation fails after admission starts.
  - **Expected RED:** the app-entry witness fires, or the record reports Legacy.

### AC-9: LPAC grant cleanup survives Host loss

- **Given:** a future LPAC launch path with a durable grant record.
- **When:** the test kills Host before cleanup, then starts a new Host.
- **Then:** the startup sweep revokes grants of retired generations and keeps unrelated entries.
  Descriptors across the recorded subtree show zero entries for retired SIDs. A new launch succeeds.
  No Windows LPAC launch path passes without this record and sweep.
- **Negative control:**
  - **Single fault:** delete only the startup sweep.
  - **At-risk precondition:** Host death prevents `Drop` from running.
  - **Expected RED:** the descriptor read finds a retired SID after restart.

### AC-10: Product evidence comes from the Host

- **Given:** the GH-587 trusted collector and an actual W6 run.
- **When:** the collector assembles product evidence.
- **Then:** runtime, app and OS identities, mode, generation, digest, requested and effective profile agree.
  The collector rejects a Bun-printed record, a stale-generation record and a macOS record.
  It rejects a Job-only record labelled Strict. Dev Legacy evidence cannot qualify installed boot.
- **Negative control:**
  - **Single fault:** remove only the trusted-origin check.
  - **At-risk precondition:** the app child prints a well-formed record line.
  - **Expected RED:** the forged-output case is accepted.

### AC-11: Recovery does not reread the profile

- **Given:** a bound G1, and an on-disk profile change after capture.
- **When:** Bun crashes and the supervisor starts G2.
- **Then:** G2 reports the captured profile.
  A profile or grant change needs full session retirement and a new capture.
- **Negative control:**
  - **Single fault:** reread only the profile selection on recovery.
  - **At-risk precondition:** the on-disk profile differs from the captured profile.
  - **Expected RED:** G2 reports the new profile.

## 4. Design

### D-1: Verified starting point at the pin

| Label | Fact and source |
|---|---|
| FACT | One reader parses schemas 1 to 4 (`crates/keld-core/src/app_session/boot_contract.rs:118`, `:156`, `:173`). Other schemas refuse (`:192`). |
| FACT | Schema is a function of facade and profile presence (`crates/keld-core/src/app_session/boot_contract.rs:82`). Preflight refuses a mismatch (`crates/keld-core/src/app_session/profile_preflight.rs:61`). |
| FACT | Windows and Linux primaries refuse any declared profile with `KELD-CORE-034` (`crates/keld-core/src/app_session/profile_preflight.rs:86`). Profile-free input reports Unverified (`:94`). |
| FACT | Admission and the forfeit disclosure run only on macOS (`crates/keld-core/src/app_session/profile_preflight.rs:101`, `:106`). |
| FACT | The forfeit text has one owner (`crates/keld-guard/src/manifest_profile.rs:9`). `admit_uncontained` passes Unverified and Legacy and refuses Strict (`crates/keld-guard/src/admit.rs:569`, `:580`). |
| FACT | Prepared commands are `Direct` or Linux-only `LinuxStrict` (`crates/keld-runtime/src/lib.rs:696`). On Windows, role preparation reaches `Command::new` (`crates/keld-runtime/src/role.rs:1015`). |
| FACT | Host installs its death Job before app startup (`crates/keld-host/src/main.rs:91`). |
| FACT | Job creation sets kill-on-close only and refuses breakaway flags (`crates/keld-runtime/src/windows_job.rs:2502`, `:2519`). |
| FACT | Core creates one family owner for the Windows primary (`crates/keld-core/src/app_session.rs:4213`). Enrollment assigns the spawned child after spawn (`crates/keld-runtime/src/windows_job/primary_families.rs:134`, `:147`). |
| FACT | LPAC is not on the primary route. Its `Drop` deletes the profile and ignores the result (`crates/keld-runtime/src/windows_lpac.rs:485`, `:490`). `grant_path` has no revocation (`:275`). |
| FACT | `keld dev` creates an outer attempt Job and assigns the Host to it (`crates/keld-cli/src/dev.rs:395`, `:467`). A cleanup sentinel keeps a second handle and reaps the family after CLI loss (`crates/keld-host/src/main.rs:296`, `:314`). |
| FACT | No profile record or receipt type exists. The forfeit constant says "this is not a receipt" (`crates/keld-guard/src/manifest_profile.rs:8`). |
| FACT | [D1] observed Job custody of all descendants, LPAC error 5 for every descendant, and grant ACEs left after `Drop`. It is not a current-head run. |

### D-2: Windows Job semantics

Sources, retrieved 2027-01-01: [M1] and [M2].

- FACT [M1]: "After a process is associated with a job, by default any child processes it creates using
  CreateProcess are also associated with the job."
- FACT [M1]: "(Child processes created using Win32_Process.Create are not associated with the job.)"
- FACT [M1]: "If a nested job has the JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE flag specified, closing the last
  job object handle terminates all processes associated with the job and its child jobs in the hierarchy."
- FACT [M1]: "The ability to nest jobs was added in Windows 8 and Windows Server 2012."
- FACT [M2]: KILL_ON_JOB_CLOSE "Causes all processes associated with the job to terminate when the last
  handle to the job is closed."
- FACT [M2]: with BREAKAWAY_OK, a child created "using the CREATE_BREAKAWAY_FROM_JOB flag" is "not associated with the job."

INFERRED: every Bun descendant is also in the Host death Job. A Host-death case hides a fault in
generation enrollment. AC-6 and AC-7 split the cases for that reason.
INFERRED: under `keld dev`, every descendant is also in the CLI attempt Job. After Host death or CLI loss
the sentinel reaps that Job. It hides a missing Host death Job. AC-7 kills a Host without that outer Job.
INFERRED: a descendant started before post-spawn enrollment is outside the generation Job.
AC-6 starts its grandchild after the membership witness.

### D-3: Owners and reuse

Core owns policy capture. Runtime owns process and native leases. IPC owns endpoint access and HELLO.
Guard owns authorization and proof admission. GH-587 and KEL-74 own evidence provenance.
A generation SID, process ID, token and Host-minted principal are different identities. None replaces another.
Reuse the one primary supervisor, the generation lease, the Job owners and the LPAC owner.
KEL-210 owns the prepared-child adapter for LPAC. Do not force an LPAC process into `std::process::Child`
or duplicate its waits.

### D-4: Custody route

Main uses a Host death Job plus a post-spawn generation family Job (D-1).
PR #1499 proposes suspended creation, assign before resume and a nested generation Job.
Qualify the route that is on main when T-3 starts (U-1). Evidence from one route does not qualify the other.
If #1499 lands after a run, run AC-6 and AC-7 again.

### D-5: Legacy and application effect boundaries

Source: [A1], `jgraph/drawio-desktop@2edf9fb97eff9bd94bdda33abfe1ee9e7f7bb55e`, read 2027-01-01.

- FACT: draft save spawns `getSystem32Path('attrib.exe')` with `+h` ([A1] line 3966).
- FACT: backup save spawns the same image ([A1] line 4113). Neither awaits the exit. Both only log a child error.
- FACT: font enumeration runs System32 `powershell.exe` with a 30000 ms timeout ([A1] lines 4404 and 4413).
  An error resolves to an empty list.
- FACT: the app sets `NoDefaultCurrentDirectoryInExePath` to `1` ([A1] line 196).

PowerShell runs only when the app requests fonts. AC-5 records whether it ran.
The W6 webapp baseline is `24b76c2cbd55d88e354042e8d329a2e4708972bc`. Another source or runtime is a separate arm.
Record the real executable path. `Bun.which` or a requested name does not prove which image started.
This spec creates no shell or executable-resolution policy.

Legacy has ordinary user authority. It removes no OS access check and grants no new Host handle.
A descendant created through WMI leaves every Job (D-2). Keld does not claim to contain deliberate escapes.

### D-6: LPAC blockers stay

KEL-78 requires "same profile; no breakaway" for descendants (`docs/specs/kel78-strict-profile-sandbox.md:235`).
[D1] found that no descendant starts under zero-capability LPAC. A descendant that cannot start does not meet
that row. Strict for draw.io therefore stays blocked (B-3).

Before any LPAC launch path, the LPAC owner meets the [D2] cleanup duties:

- Unique profile names per generation.
- A durable grant record and a startup sweep. `Drop` does not run when Host is killed or aborts.
- Install-time grants for shared paths. Per-launch grants only on objects of that generation.
- Descriptor read-back. The `AppContainer\Mappings` registry key is only a test oracle.

### D-7: Runtime seam, types and migration

Today the Windows primary refuses a declared profile. After T-2 the shared verified request drives the existing
Windows runtime owner. One generation and lifecycle path stays. There is no temporary permissive adapter.

Manifest, boot schema and kipc wire changes: none. Existing anchors are `WindowsProcessJob::create`,
`WindowsProcessJob::assign_child` and `WindowsLpacProfile::create`.

### D-8: Windows dev Legacy is in W6 scope

[D3] selects explicit Legacy for the Windows development MVP. W6 qualifies it on the Windows `keld dev` primary only.
Direct installed Legacy stays refused by KEL-254 item 13, and this spec proposes no KEL-254 amendment.
Strict production work stays with KEL-210 and KEL-107, under the KEL-78 contract.

### D-9: Admission flow

```mermaid
flowchart TD
  accTitle: Windows primary profile admission
  accDescr: No profile starts and reports Unverified. Legacy writes the forfeit, then starts. Strict starts contained only with complete LPAC proof, otherwise it refuses with no child.
  A[Verified boot and permissions] --> B{Declared profile}
  B -->|none| U[Start existing launch, report Unverified]
  B -->|legacy| L[Write forfeit, start, record Legacy]
  B -->|strict| S{LPAC proof complete}
  S -->|yes| C[Start contained, record Strict]
  S -->|no| R[Typed refusal, no child]
```

Decisions, agent decision under 0monish's delegated authority, 2027-01-01:

- The Windows branch calls the shared `admit_uncontained` path. It adds no parser and no Windows profile key.
- Strict refusal ends the launch. The supervisor treats it as terminal, not as a crash to recover.
- Omission keeps KEL-78 semantics. Changing it needs a KEL-78 amendment.
- The forfeit reuses the one constant. Windows writes it to the Host diagnostic sink before app entry.
  A closed sink refuses a Legacy launch, as on macOS.

### D-10: Profile record per generation

The Host writes the record after admission and before app entry. Fields: generation, Host-minted
principal, permissions digest, requested profile, effective profile, launch route. Bun output is never a source.
Recovery copies the captured request, not a reread. The record becomes product evidence only through GH-587 (B-4).

### D-11: Generation lifetime

| State \ Event | Admit ok | Strict refused | HELLO ok | Bun crash | HELLO timeout | Cancel or Quit | Host killed |
|---|---|---|---|---|---|---|---|
| Captured | Spawning | Refused, terminal | n/a | n/a | n/a | Retired | No child exists |
| Spawning | n/a | n/a | Running | Retired, G2 per policy | Retired, next step per policy | Retired, no successor | Reaped |
| Running | n/a | n/a | n/a | Retired, G2 per policy | n/a | Retired, no successor | Reaped |
| Retired | n/a | n/a | n/a | n/a | n/a | n/a | n/a |

Retired means the generation Job is empty and every retained handle shows exit. KEL-75 owns the restart policy,
its bound and the HELLO timeout. A full census buffer fails the case as incomplete (§7).

## 5. Boundaries

- Implement in: `crates/keld-core/src/app_session/profile_preflight.rs`, core primary composition,
  `crates/keld-runtime/src/role.rs`, `crates/keld-runtime/src/windows_job.rs`, and their tests.
  LPAC work stays in `crates/keld-runtime/src/windows_lpac.rs` under its owner.
- Must not touch: the shared parser and schema mapping, KEL-254 installed admission, the unsafe allowlist,
  the Bun pin, or another live claim without a handoff.

## 6. Tasks

### T-1: Freeze inputs and add refusal cases

Pin runtime, app and OS identities. Add the AC-1 refusal cases to the shared boot tests.
Exit: every case refuses with its typed diagnostic. Windows declared profiles still refuse.

- **Blocked by:** none

### T-2: Admit and disclose explicit Legacy on the Windows dev primary

Replace the Windows `KELD-CORE-034` branch with `admit_uncontained` (D-9). Extend disclosure to Windows.
Run AC-1, AC-2 and AC-8. Strict stays refused.

- **Blocked by:** T-1, B-1

### T-3: Qualify Legacy protections, descendants and custody

Run AC-3, AC-5, AC-6 and AC-7 through the real Windows primary and draw.io callers.
Add a decoy executable in the current directory as a control.
Exit: the original passes, each single fault fails, and the restored code passes.

- **Blocked by:** T-6, B-2

### T-4: Complete LPAC prerequisites under their owners

KEL-210 and the LPAC owner qualify the adapter, transport and grant cleanup. Run AC-8 under LPAC and AC-9.
Resolve the descendant limitation, or keep the Strict product cell blocked.

- **Blocked by:** B-3

### T-5: Publish trusted W6 evidence

Collect AC-10 for the dev Legacy run and its recovery cases. Keep Legacy and Strict records apart.
Legacy evidence does not wait for Strict.

- **Blocked by:** T-3, B-4

### T-6: Write the per-generation profile record

Write the D-10 record from the Host for G1 and each successor. Run AC-4 and AC-11.

- **Blocked by:** T-2

## 7. Test plan & evidence

| Criteria | Test family | Independent oracle |
|---|---|---|
| AC-1, AC-2, AC-8 | Shared boot and profile tests, Windows Host subprocess | Typed diagnostic, forfeit line, resource counters, app-entry witness |
| AC-3, AC-4, AC-11 | Role authentication and recovery, Host integration | Wire rejection, handler counter, record generation and digest |
| AC-5 | Pinned draw.io caller under supervised Bun | Image path, Job membership, file attribute, font result |
| AC-6 | `crates/keld-runtime/tests/windows_primary_generation.rs` | Retained handles, Job read-back, survivor census |
| AC-7 | `crates/keld-runtime/tests/windows_host_death_job.rs` | Family and non-family census after Host kill |
| AC-8 (LPAC), AC-9 | `windows_lpac_boundary.rs`, `windows_lpac_app_link.rs`, LPAC owner fixture | Descriptor read after Host kill and sweep |
| AC-10 | GH-587 collector plus actual run | Origin, generation and mode binding |

GH-1182 W6 negative controls map to distinct observables:

| GH-1182 mutant | AC | Distinct observable |
|---|---|---|
| Remove the Legacy declaration | AC-2 | Schema 1 or 2, Unverified state, no forfeit line, record says Unverified |
| Corrupt the descriptor digest | AC-1 | Typed digest refusal, zero resource counters |
| Replay the G1 record as G2 | AC-4 | Generation mismatch refusal |
| Disable Job enrollment | AC-6 | Survivor census finds the grandchild |

Fixtures use owned temporary files, explicit readiness signals and retained process handles. No sleep.
Each case has a 120 s kill switch. A fixture owns at most 32 processes and 4096 census records.
Overflow fails the case as incomplete. Fixtures never kill unrelated processes.
Each run records Windows build, architecture, Bun and executable digests, and launch route.
No test ran for this spec. No `E-n` exists.

## 8. Review gates triggered

This PR triggers none. T-2 triggers the permission-model gate. T-6 can trigger public API.
T-4 can trigger unsafe. Each gate needs a named independent review of the final diff.

## 9. Perf impact

None claimed. The record write and grant sweep can move cold start and recovery.
Measure against architecture 01 §5 after T-4 and T-6 land.

## 10. Open questions, blockers & unknowns

### Q-1: Does the forfeit constant disclose unmediated Bun authority?

GH-1182 W6 asks Legacy to disclose "unmediated Bun authority". The constant reads
"legacy — zero-authority claim forfeited" (`crates/keld-guard/src/manifest_profile.rs:9`).
Recommendation: keep the constant and let the B-1 amendment decide any wording change.
The KEL-78 owner decides, because the constant has one owner.

### B-1: Windows explicit Legacy needs a KEL-78 amendment

- **Status:** open
- **Owner:** KEL-78 owner (@0monish) for the text; an independent permission-model reviewer for approval
- **Impact:** T-2, T-3, T-5 and T-6 cannot start. KEL-78 Legacy is macOS-scoped (§2).
- **Check:** a merged amendment adds Windows dev Legacy to the KEL-78 explicit-profile scope.

[D3] records the owner choice. The approval of the amendment stays with its reviewers.

### B-2: Windows operator and mode

- **Status:** open
- **Owner:** Windows native lead (@amishabenramani)
- **Impact:** D-8 settles the mode. AC-5 to AC-7 still need a real Windows run. CI and other OSes do not substitute.
- **Check:** an exact-head native run records the §7 identities and each AC result.

### B-3: LPAC launch path and descendant limitation

- **Status:** open
- **Owner:** KEL-210 owner and the `windows_lpac` owner
- **Impact:** T-4 and every Windows Strict cell stay blocked. Strict for draw.io stays blocked.
- **Check:** a native fixture starts a descendant under the same LPAC profile, and AC-9 passes after Host kill.

### B-4: Trusted product collection

- **Status:** open
- **Owner:** GH-587 owner (@0monish)
- **Impact:** T-5 cannot publish product evidence. Mechanism evidence from T-3 can proceed.
- **Check:** an approved GH-587 cell spec exists, and a merged collector rejects a Bun-printed record and accepts the Host record of the same run.

FACT: no collector exists at the pin. PR #1147 added receipt rules only to `crates/keld-compat/tests`.

### B-5: Installed Legacy scope

- **Status:** closed
- **Owner:** KEL-254 owner
- **Impact:** none for this spec. D-8 keeps installed Legacy out of scope.
- **Check:** a later KEL-254 amendment gets its own spec.

### U-1: Custody route at T-3 start

UNKNOWN: whether PR #1499 lands first and replaces the D-4 route.
Check: at T-3 start, read `crates/keld-runtime/src/windows_job/primary_families.rs` on main.

### U-2: Exit code after kill-on-close

UNKNOWN: [M1] and [M2] do not state the exit code. [D1] observed 0, the same as a clean exit.
Check: a native fixture records the code after Host kill. No AC depends on it.

### U-3: Cause of the LPAC descendant denial

UNKNOWN: the OS check behind `CreateProcessW` error 5 under LPAC.
Check: a Microsoft source or a native trace that names the denying object.

[A1]: https://github.com/jgraph/drawio-desktop/blob/2edf9fb97eff9bd94bdda33abfe1ee9e7f7bb55e/src/main/electron.js
[D1]: https://github.com/gyldlab/keld/issues/1187#issuecomment-6460212928
[D2]: https://github.com/gyldlab/keld/issues/1187#issuecomment-6492238239
[D3]: https://github.com/gyldlab/keld/issues/1187#issuecomment-6796682432
[D4]: https://github.com/gyldlab/keld/issues/1187#issuecomment-6992790466
[M1]: https://learn.microsoft.com/en-us/windows/win32/procthread/job-objects
[M2]: https://learn.microsoft.com/en-us/windows/win32/api/winnt/ns-winnt-jobobject_basic_limit_information
