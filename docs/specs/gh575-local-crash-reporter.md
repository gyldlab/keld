# Spec: Local-only crashReporter compatibility state

- Status: draft
- Tracker: GH-575
- Owner: @0monish (approval pending)
- Updated: 2027-01-02
- Pin: 46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef

Linear: GH-575 (#517)

## 1. Goal & non-goals

Provide the requested crashReporter data methods while making uploads and minidumps explicitly unavailable and preventing every
option from initiating network activity.

Non-goals: Actual crash capture, upload, minidumps, utility/renderer crashReporter and system crash-handler replacement are
excluded. This is a parked future facade.

## 2. Spec refs

- [Owning issue GH-575](https://github.com/gyldlab/keld/issues/575) and its latest public owner decisions.
- [Architecture 05](https://github.com/gyldlab/keld/blob/46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef/docs/architecture/05-webview-and-native.md): native ownership, engine boundary and capability separation.
- [Current exports](https://github.com/gyldlab/keld/blob/46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef/packages/@keld/electron/src/index.ts).
- [Structured errors](https://github.com/gyldlab/keld/blob/46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef/docs/architecture/07-agent-experience.md).
- [Electron crashReporter source](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/lib/browser/api/crash-reporter.ts).
- [Electron crashReporter docs](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/docs/api/crash-reporter.md).
- [Native crash keys](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/shell/common/crash_keys.cc) and [native start](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/shell/browser/api/electron_api_crash_reporter.cc), retrieved 2027-01-02.

Verified baseline (FACT): the main facade does not export crashReporter. The renderer preload exposes it as unavailable. The
pinned TypeScript source confirms start's submitURL validation. The pinned docs give 127 and 20320 bytes as the value limit.
The pinned native source sets `kMaxCrashKeyValueSize = 20320` and ignores keys of 40 bytes or more with a warning. It keeps
`globalExtra` (which holds `_productName` and `_version`) apart from the keys that getParameters returns. A second native start
returns without changing state. No Electron oracle has been run.

All proposed API, schema, ownership and permission changes below are future contracts. This documentation PR changes no runtime
boundary and approves none of those changes.

## 3. Acceptance criteria

Run alternative negative faults independently.

### AC-1: Required upload-intent URL

- **Given:** start({}) with default upload intent
- **When:** called
- **Then:** it throws Error with message submitURL must be specified when uploadToServer is true.
- **Negative control:**
  - **Single fault:** Treat missing submitURL as a successful start.
  - **At-risk precondition:** The upload option defaults to true and the caller supplies no
    submitURL.
  - **Expected RED:** The call succeeds or omits the required synchronous error.

### AC-2: No external or native effects

- **Given:** uploadToServer true and any submitURL
- **When:** any facade method is called
- **Then:** no DNS, socket, HTTP request, file upload or native crash handler is started.
- **Negative control:**
  - **Single fault:** Add a reachable fetch/socket/native upload path.
  - **At-risk precondition:** A valid submitURL reaches the local-only facade while independent
    effects are counted.
  - **Expected RED:** A prohibited external or native effect is observed.

### AC-3: Independent parameter snapshots

- **Given:** getParameters before start and after extra add/remove
- **When:** read
- **Then:** it returns a safe state snapshot without a pre-start exception or a mutable alias to
  internal state.
- **Negative control:**
  - **Single fault:** Return the internal map so caller mutation changes future reads.
  - **At-risk precondition:** The caller mutates a returned snapshot and then reads the local
    state again.
  - **Expected RED:** The later read reflects mutation of the earlier returned object.

### AC-4: UTF-8 key limits

- **Given:** 39-byte and 40-byte UTF-8 keys under the approved oracle
- **When:** added
- **Then:** the former is admitted and the latter ignored with one process warning.
- **Negative control:**
  - **Single fault:** Count UTF-16 code units or admit the 40-byte boundary.
  - **At-risk precondition:** Use the qualified 39-byte and 40-byte boundary keys. The rejecting
    40-byte key has fewer than 40 UTF-16 code units.
  - **Expected RED:** The independent byte-boundary observation disagrees with the admitted keys.

### AC-5: No reports without delivery

- **Given:** no upload implementation
- **When:** reports are queried
- **Then:** getLastCrashReport is null and getUploadedReports is empty regardless of stored upload
  intent.
- **Negative control:**
  - **Single fault:** Invent a local report or report stored upload intent as successful delivery.
  - **At-risk precondition:** No crash-report delivery has executed.
  - **Expected RED:** A report value implies a delivery or local report that was never observed.

### AC-6: Keep global values out of parameters

- **Given:** start with `extra`, `globalExtra`, `productName` and `companyName`
- **When:** getParameters is called
- **Then:** it returns the `extra` and later added keys only, as the pinned native source does.
- **Negative control:**
  - **Single fault:** Merge `globalExtra` or the product and version defaults into the returned map.
  - **At-risk precondition:** start receives a `globalExtra` key that `extra` does not have.
  - **Expected RED:** getParameters returns that key, `_productName` or `_version`.

## 4. Design

### 4.1 Pure-data owner

One process-local facade stores approved parameters and upload intent. submitURL is inert data. getUploadToServer reflects stored
API intent only with an explicit never-upload diagnostic; it is not a consent gate to a hidden sender. Returned parameter/report
objects are copies.

### 4.2 Bounded inputs

Apply the oracle-approved UTF-8 key/value limits before state mutation. Propose 64 entries and 64 KiB aggregate parameter storage
as a declared safety divergence, counting every stored parameter. Overflow is a typed failure and leaves
the old state intact. No disk persistence or secret-bearing diagnostic dump.

### 4.3 Source rules and oracle

Follow the pinned native source: truncate values at 20320 bytes, and change nothing on a second start (the submitURL check
still runs). The docs say setUploadToServer has no effect before start. Before exact acceptance is enabled, record an Electron
oracle run for 127/128/20320/20321-byte values, repeated start and pre-start setUploadToServer.

### 4.4 Migration and trust

Reuse the canonical error/warning facilities. Host policy, network authority and crash-capture ownership do
not change. Code/data options and prototypes must not become host commands. This pure-data scope can be reviewed independently of
any future user decision about off-device crash reporting.

### 4.5 Evidence and implementation admission

Use the cited immutable source and re-read live owner claims before implementation. A public issue receipt is reported evidence,
not a test run performed by this drafting session. Reuse current owners and generated contracts; approval of this draft must not
silently approve an upstream draft dependency. Keep each unavailable native or policy prerequisite visible.

## 5. Boundaries

Future changes stay in one Electron crashReporter facade and its exports/tests. No networking dependency, native crash handler,
filesystem artifact or telemetry pipeline.

## 6. Tasks

### T-1: Pin the evidence and owner decisions

- **Blocked by:** none

- [ ] Record the exact pinned oracle receipts and approve aggregate bounds; add pending/never rows.


### T-2: Implement the bounded contract

- **Blocked by:** T-1

- [ ] Implement local state and faithful validation/return shapes with no-egress and caller-mutation controls.


### T-3: Qualify the documented outcomes

- **Blocked by:** T-2

- [ ] Run pre-start/repeated-start/multibyte/boundary tests and independently instrument process/network/native effects; leave
upload permanently unavailable in this scope.

## 7. Test plan & evidence

Every AC has a distinct observable and negative mutation in section 3. Map the resulting tests and evidence rows to GH-575;
preserve pending-fail/unknown status until the actual implementing commit passes the relevant fixture.

Capture network/native/file side-effect counters independently of facade internals. Key limits need multibyte strings whose byte
length differs from JS string length. Native Electron observations are required only for the disputed compatibility rows, not
presumed from this draft.

Runtime, native and original-app tests are planned, not executed. A documentation-only CI run does not prove platform behavior.

## 8. Review gates triggered

Public API and shared error owners. Any future upload proposal requires a separate explicit contract and user decision.

Status remains draft. Implementation admission requires the exact owning decisions in section 10 and approval of this contract.
Merging this draft is not that approval.

## 9. Perf impact

Bound retained local parameters; no background work, native capture or network path. No performance claim.

No numerical product performance claim is made without a reproducible pinned workload, environment and receipt.

## 10. Open questions, blockers & unknowns

The following decisions block implementation.

1. Confirm the source-derived value, repeated-start and pre-start rules with a pinned oracle run.
2. Approve 64-entry/64-KiB aggregate divergence and the dropping of global values.
3. Preserve parked scheduling and the explicit no-upload/no-minidump contract.

Independent review must refute or fix concrete findings on the published revision. Remaining platform qualification is an
acceptance gap, not evidence of a completed feature.
