# Spec: Public lifecycle and shipped-binary exit contracts

- Status: draft
- Tracker: GH-1103
- Owner: @0monish (exact contract approval pending)
- Updated: 2027-01-02
- Pin: 46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef

Related tracking: #517.
Publication: future implementation draft; documentation only. A merge approves no code.

## 1. Goal & non-goals

Create one source-backed public/internal lifecycle census and per-shipped-binary exit table, with explicit consumers,
ordering, terminal triggers and real process-status tests. Preserve current wire bytes and process ownership while exposing
unknown guarantees as owned findings.

No app.exit implementation, renderer deadline design, CLI environment-exit decision, replacement lifecycle runtime, new event
taxonomy or tooling selection. GH1100 owns the overall catalog, GH1101/1102 the adjacent error/wire rules and GH1104 tooling.

## 2. Spec refs

- [Owning issue GH-1103](https://github.com/gyldlab/keld/issues/1103); current public owner decisions remain authoritative.
- [Overall contract census owner](https://github.com/gyldlab/keld/issues/1100).
- [CLI exit-3 and drift owner](https://github.com/gyldlab/keld/issues/1034).
- [Existing audit input and limitations](https://github.com/gyldlab/keld/issues/1103#issuecomment-6408158087).
- [Lifecycle payload source](https://github.com/gyldlab/keld/blob/46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef/crates/keld-ipc/src/lifecycle.rs).
- [Current TypeScript app consumer](https://github.com/gyldlab/keld/blob/46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef/packages/@keld/api/src/app.ts).
- [Supervisor events/outcomes and capture](https://github.com/gyldlab/keld/blob/46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef/crates/keld-runtime/src/lib.rs).
- [Named-role event owner](https://github.com/gyldlab/keld/blob/46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef/crates/keld-runtime/src/role.rs).
- [Core app-session consumer](https://github.com/gyldlab/keld/blob/46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef/crates/keld-core/src/app_session.rs).
- [CLI exit sites](https://github.com/gyldlab/keld/blob/46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef/crates/keld-cli/src/main.rs).
- [Host exit sites](https://github.com/gyldlab/keld/blob/46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef/crates/keld-host/src/main.rs).
- [Updater-helper exit owner](https://github.com/gyldlab/keld/blob/46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef/crates/keld-updater-helper/src/main.rs).
- [Host role-launcher entry](https://github.com/gyldlab/keld/blob/46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef/crates/keld-host/src/bin/keld-role-launcher.rs).
- [Runtime strict-launcher entry](https://github.com/gyldlab/keld/blob/46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef/crates/keld-runtime/src/bin/keld-linux-strict-launcher.rs).
- Guard probe entry: `crates/keld-guard/src/bin/keld-strict-probe.rs:13-20`.
- Host-authorized exit, draft: `docs/specs/gh523-host-authorized-app-exit.md:127-138`.
- Handwritten TypeScript lifecycle bytes: `packages/@keld/kipc/src/transport.ts:4046-4052`.

Verified source baseline (FACT, at the Pin): SupervisorEvent and SupervisorOutcome warn that Stopped is not proof of clean
child exit (`crates/keld-runtime/src/lib.rs:531-539`, `:609-612`); CrashLedger must be consulted. RoleEvent exposes generation and revocation causes, while OS PID is diagnostic.
wait_for_outcome has no internal deadline and still says it always terminates (`:1172-1174`); a healthy long-lived
child and sufficiently spaced restarts falsify that sentence. The event path uses an unbounded mpsc::channel (`:1043`),
distinct from bounded crash history. Two launcher sources and one probe source must be classified against shipped package
contents rather than assuming every src/bin file is delivered. The Windows capture reader returns on a read error without
reporting it (`:2523`).

The proposed contract below is future work. This publication changes no runtime boundary and grants no implementation or
predecessor approval.

## 3. Acceptance criteria

Where a negative control lists alternatives, run one fault per trial.

### AC-1: Assign one accountable owner per lifecycle row

- **Given:** The pinned source and every discovered lifecycle family.
- **When:** The census is built.
- **Then:** Each row names exactly one owner, its identifier, real producers/consumers, public/internal status, ordering, terminal trigger and version rule.
- **Negative control:**
  - **Single fault:** Omit RoleEvent, a TypeScript consumer or an internal state leaked to an external consumer; the independent source/consumer inventory must differ.
  - **At-risk precondition:** Compare the catalog to the independent source and actual consumer inventories.
  - **Expected RED:** A missing or misclassified row fails the inventory comparison.

### AC-2: Preserve literal Rust and TypeScript bytes

- **Given:** LifecycleEvent/Request/Response.
- **When:** Rust and TypeScript contract fixtures run.
- **Then:** Exact literal bytes remain unchanged and all current consumers decode the same values.
- **Negative control:**
  - **Single fault:** Change one discriminant/order or a handwritten Quit byte while leaving the other side unchanged.
  - **At-risk precondition:** Run both existing fixtures against the same lifecycle values.
  - **Expected RED:** The dispatch-byte or cross-language decode assertion fails.

### AC-3: Scope cleanup bounds to a real terminal trigger

- **Given:** A healthy long-lived supervisor.
- **When:** It is awaited without a stop/failure trigger.
- **Then:** The census makes no bounded session-termination promise; after an owned terminal trigger, only the independently qualified cleanup bound may be claimed.
- **Negative control:**
  - **Single fault:** Kill healthy work or add an arbitrary lifetime timeout to make an unconditional always-terminates sentence pass.
  - **At-risk precondition:** Run the healthy no-trigger case and the separately stopped case.
  - **Expected RED:** A false unconditional termination or cleanup claim fails.

### AC-4: Keep the exact stop cause and crash history

- **Given:** Stopped after a prior crash, shutdown acceptance or denied successor.
- **When:** Classified.
- **Then:** Its exact cause/crash ledger is preserved and it is not relabeled as a clean child exit.
- **Negative control:**
  - **Single fault:** Map every Stopped to clean exit zero; the crash-then-stop fixture must fail.
  - **At-risk precondition:** Stage a prior crash before the stopped observation.
  - **Expected RED:** A clean-exit label or missing cause/ledger fails.

### AC-5: Use actual wait status for every shipped exit

- **Given:** The selected shipped artifact set.
- **When:** Every executable's exit sites are reconciled.
- **Then:** Every reachable emitted value has an exact meaning/owner and an actual process wait-status test, including default returns and helper/launcher paths.
- **Negative control:**
  - **Single fault:** Inspect only integer literals in CLI main or treat Error text as proof of the process exit status.
  - **At-risk precondition:** Reconcile the selected shipped executable inventory with its exit sites and actual process tests.
  - **Expected RED:** Missing shipped coverage or error-text-only evidence fails the census.

### AC-6: Keep the exit-3 decision unresolved

- **Given:** GH1034 has not approved the CLI environment-exit choice.
- **When:** The table is published.
- **Then:** The current observed/source behavior and unresolved target remain separate, without inventing exit 3 as shipping.
- **Negative control:**
  - **Single fault:** Copy architecture's promised exit 3 into the current table despite no executed producer receipt.
  - **At-risk precondition:** GH1034 has not approved an environment-exit rule and there is no matching producer receipt.
  - **Expected RED:** An asserted shipping exit 3 fails the current-source/evidence check.

### AC-7: Classify backlog separately from the crash ledger

- **Given:** A retained supervisor with an undrained event consumer.
- **When:** Backlog behavior is examined.
- **Then:** Event buffering is measured/classified separately from the bounded CrashLedger and any missing bound has an owner.
- **Negative control:**
  - **Single fault:** Use fixed crash-history size as proof that lifecycle-event queue memory is bounded, or add a blocking channel that deadlocks shutdown.
  - **At-risk precondition:** Keep the event consumer undrained and check the actual queue separately during shutdown.
  - **Expected RED:** The missing queue proof or failed shutdown contradicts the claimed bound.

### AC-8: Keep capture observation failures distinct

- **Given:** Child exit, capture completion, read failure or capture-worker panic.
- **When:** Outcomes are classified.
- **Then:** Normal EOF, unexpected observation failure and cleanup failure remain distinct where proven; unqualified Windows fault behavior stays explicitly open.
- **Negative control:**
  - **Single fault:** Convert a swallowed read/join error into a success claim solely because an existing inherited-writer test passes.
  - **At-risk precondition:** Observe read/join failure separately from normal EOF and the inherited-writer success case.
  - **Expected RED:** A success label on failure or fabricated Windows qualification fails.

### AC-9: Classify by actual shipped consumers

- **Given:** A new internal enum or debug-only fixture exit.
- **When:** Discovered.
- **Then:** Its shipping/public classification follows actual consumers and cfg/package boundaries rather than its public Rust visibility or filename.
- **Negative control:**
  - **Single fault:** Promote every pub enum to wire API or score a debug-only failure code as a shipped user contract.
  - **At-risk precondition:** Include a debug-only fixture or an internal public-Rust enum with no shipped public consumers.
  - **Expected RED:** A public shipping claim without a matching consumer or artifact fails.

### AC-10: Reconcile the catalog against the exact revision

- **Given:** The final catalog and table.
- **When:** A fresh reviewer reruns the documented census on the exact revision.
- **Then:** All rows and unknowns reconcile with actual source and dependencies without a duplicate per-code or per-channel registry.
- **Negative control:**
  - **Single fault:** Copy current registry/channel rows into this document or accept a source census from a different head.
  - **At-risk precondition:** Run the independent source-to-row and delivered-artifact census for the reviewed revision.
  - **Expected RED:** A duplicate registry or revision mismatch fails parity.

## 4. Design

### 4.1 One census, linked owners

GH1100's contract catalog/glossary is the destination or parent index. This slice supplies lifecycle/event and binary-exit
rows by links to their canonical definitions. A public Rust item, internal channel event, wire payload and user-facing CLI
status are different surfaces. Promotion to a stable public contract is an explicit owner decision. Do not create a parallel
code registry or allocation authority.

### 4.2 Required row shape

Each lifecycle row records source symbol/immutable revision, producer, actual consumer paths, lifecycle identity, ordering
edges, public or internal scope, terminal versus intermediate kind, required trigger, delivered/dropped/consumed semantics,
resource-retirement evidence and version owner. Each binary row records delivered artifact identity, invocation arm/cfg, exit
value or signal, meaning, source site, process-status test and current versus proposed status. The executable inventory
includes default return and exec-replaced child behavior, not only process::exit calls.

### 4.3 Baseline family inventory

Start with kipc LifecycleEvent/Request/Response and Host-to-app projection; SupervisorEvent/Outcome and durable CrashLedger;
RoleEvent/RevocationCause and generation state; Core app-session phase state; WorkerLink exported STATE consumers; and
shipped keld, keld-host, updater helper and role launchers. The runtime's strict launcher and the `keld-strict-probe`
binary are discovered candidates. Build and package sources must resolve whether they ship. This list is a search seed, not a closed
universe.

### 4.4 Terminal claims are conditional

Distinguish healthy entity lifetime, a request's deadline, acceptance of a stop trigger, terminal result delivery and
physical cleanup. A healthy supervisor may run indefinitely; a sliding crash window is not a finite lifetime restart count.
wait_for_outcome waits for a terminal outcome and does not promise an unsolicited terminal. Every asserted bound must name
its trigger, cancellation/cleanup owner and independent evidence; hung requests remain GH1097, not an excuse to terminate
healthy sessions.

### 4.5 Events, history and failure visibility

The current channel and CrashLedger have different storage/consumer semantics. Enumerate all production and test drain paths
before proposing coalescing or limits. A blocking send can hold the producer/teardown hostage; it cannot be selected merely
to make memory finite. Windows capture currently has different join/read-failure visibility from Unix; qualify EOF, failure
and panic separately and preserve the existing native failure issue instead of calling all paths tested.

### 4.6 Process status and exit ownership

GH1034 owns environment-exit 3 and the overloaded CLI diagnostic decision; consume its exact approved result. GH523 owns
app.exit propagation; its draft decision `#523 D-2` is not yet approved. A supervisor reason, a serialized error, an updater-helper refusal and the CLI's final OS exit status
are separate facts. Test success/failure/reserved verb/delegated-host failure on the real binary and wait status. Record
signal behavior per OS without manufacturing a portable signal number or assuming the updater parent's process code equals
the helper's.

### 4.7 Reproducible census and migration

T-1 runs rg over process::exit, ExitCode, main return types, Lifecycle variants, Supervisor/Role events, emitted state values
and all constructors/matches; trace aliases and cfg branches rather than treating grep as a full call graph. Pair that with
Cargo binary targets and actual delivered package contents. The catalog links the existing byte tests and source definitions.
Correct misleading comments in a later approved source/documentation slice without changing bytes or crash ownership. No
authority is transferred from an earlier approved subsection.

## 5. Boundaries

Future work belongs in the GH1100 catalog's lifecycle/exit sections, exact misleading source comments and behavior-preserving
tests under their owning crates. Do not change lifecycle discriminants, Quit bytes, process identity, restart policy, GH1034
choice or app.exit implementation.

This publication changes only `docs/specs/gh1103-lifecycle-exit-contracts.md` and related grouped-PR/issue handoffs. Shared
architecture, policy, generated contracts, implementations and other owners' documents are not edited.

## 6. Tasks

Ordered, each independently reviewable.

### T-1: Freeze the package, source and catalog inventory

- **Blocked by:** none
- [ ] Freeze the exact source/package inventory and GH1100 catalog home; enumerate actual event producers/consumers, binary entrypoints and source exit sites, preserving unknown public/internal decisions.

### T-2: Cover literal bytes and actual process exits

- **Blocked by:** T-1
- [ ] Build literal-byte and actual-process-status coverage for existing behavior, then publish the per-binary table with GH1034/GH523 decisions explicitly pending where unresolved.

### T-3: Classify conditional guarantees and capture outcomes

- **Blocked by:** T-2
- [ ] Classify conditional terminal guarantees, event-consumer obligations and capture-failure observations using independent subprocess controls; track every unproved bound on its current owner.

### T-4: Review exact source-to-row parity and hand off

- **Blocked by:** T-3
- [ ] Review complete source-to-row parity and correct misleading comments/docs without semantic change; hand the linked contract census to GH1104 for tooling evaluation.

## 7. Test plan & evidence

Run a reproducible future census such as rg -n 'process::exit|ExitCode::|fn main|-> ExitCode|-> Result' crates, followed by
symbol/call-site and Cargo/package review; record the exact command output and source revision. AC-1 and AC-9/10 compare independent
consumer and delivered-artifact inventories. AC-2 uses existing literal byte fixtures. AC-3 and AC-4/7/8 use subprocess
lifetime/stop/capture barriers and raw exit receipts; no fixed sleeps or mock-only native claims. AC-5 and AC-6 wait for real binary
status on every shipping OS arm. The census commands and all process tests are planned, not executed in this GitHub-only
drafting session.

Each acceptance criterion has its own observable and negative control above. Documentation verification covers all ten
sections, source-versus-proposal wording, file limits and exact GitHub readback. GitHub CI belongs to the exact published
head. Native/runtime/conformance/OS outcomes remain unrun until the implementing owner executes them; green documentation
checks do not prove those outcomes.

The user restricted this session to GitHub. Local `just ci`, hooks and machine session-closeout were not run. Official
immutable upstream GitHub sources are used where relevant; Context7 was not used under that source restriction. No
external-machine or native receipt is fabricated.

## 8. Review gates triggered

Public API review for any newly promised stable exit/event contract. Wire, unsafe, permission and dependency changes are none
in the behavior-preserving census; changing their owned semantics requires a separate approved amendment.

Draft publication is not exact-content approval. Pending predecessor approvals and native qualification remain separate
gates.

## 9. Perf impact

Catalog and tests only. No queue or process implementation is selected. Any future queue-bound proposal must measure retained
events and shutdown behavior independently of bounded crash history.

## 10. Open questions, blockers & unknowns

### Q-1: Catalog home and public status

GH1100 must approve the single catalog/glossary home and public/internal decisions; this draft does not choose new public
promises.

### Q-2: Exit-3 and propagation decisions

Consume GH1034's exit-3 decision and GH523's propagation contract without settling them here.

### Q-3: Shipped versus diagnostic artifacts

Resolve delivered versus diagnostic role-launcher artifacts and identify all actual process-status tests.

### Q-4: Bounds, drain and Windows fault evidence

Qualify terminal-after-trigger bounds, event-drain obligations and Windows capture fault visibility; source comments and
existing success paths do not establish those facts.

Independent review must cover the final published revision. Every remaining owner/native gate stays explicit; this document
is not a completed feature.

