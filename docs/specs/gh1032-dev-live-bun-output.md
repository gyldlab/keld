# Spec: Bounded live Bun output in the dev terminal
- Status: draft
- Tracker: GH-1032
- Owner: @0monish
- Updated: 2027-01-02
- Pin: 46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef

Program reference: GH-517. Exact contract approval is pending.
Publication: future implementation draft; documentation only. A merge approves no code.

## 1. Goal & non-goals

Deliver supervised Bun stdout/stderr to the keld dev terminal while the app is running, by tapping existing capture readers.
Preserve bounded retained transcripts, crash diagnostics, authenticated readiness, generation recovery and shutdown
ownership.

No file watching, restart key, log file, principal tagging, renderer/Host log multiplexing, extra capture thread/process or
macOS guardian protocol change. Runtime implementation requires exact spec approval; the owner already selected macOS stderr
mapping for this slice.

## 2. Spec refs

- [Owning issue GH-1032](https://github.com/gyldlab/keld/issues/1032); current public owner decisions remain authoritative.
- [Delegated direction and constraints](https://github.com/gyldlab/keld/issues/1032#issuecomment-6281274038).
- [Capture readers, retention and retirement](https://github.com/gyldlab/keld/blob/46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef/crates/keld-runtime/src/lib.rs).
- [Host terminal forwarding](https://github.com/gyldlab/keld/blob/46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef/crates/keld-host/src/main.rs).
- [App-session terminal path](https://github.com/gyldlab/keld/blob/46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef/crates/keld-core/src/app_session.rs).
- [Guardian supervision and acknowledgement](https://github.com/gyldlab/keld/blob/46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef/crates/keld-runtime/src/macos_guardian/supervision_runner.rs).
- [Runtime architecture](https://github.com/gyldlab/keld/blob/46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef/docs/architecture/06-runtime-and-tooling.md).
- [Runtime native boundary rules](https://github.com/gyldlab/keld/blob/46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef/crates/keld-runtime/AGENTS.md).
- [Shipping boot ownership](https://github.com/gyldlab/keld/blob/46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef/docs/specs/kel96-no-flag-host-boot.md).

Verified source baseline: Current capture readers use 4 KiB chunks and retain a 64 KiB head plus 192 KiB tail per stream,
with 64 KiB compaction slack. Both reader ownership and retirement already exist. The macOS renderer dispatcher is unrelated
to output capture. The adopted owner decision keeps guardian stdout reserved and routes both Bun streams to terminal stderr
on macOS. This drafting session did not qualify an OS terminal-write adapter.

FACT: retention constants are at `crates/keld-runtime/src/lib.rs:279-301`. The 4 KiB reads are at `:2377` and `:2495`.
FACT: on macOS, completion forwarding frames untrusted Bun text on the shared stderr. A JSON-looking line gets a
`[bun stdout] ` or `[bun stderr] ` prefix. A long line is split and each continuation gets the prefix
(`crates/keld-host/src/main.rs:425-497`). This stops app output that imitates a Host JSONL row.
FACT: completion forwarding uses blocking `write_all` (`crates/keld-host/src/main.rs:630-638`;
`crates/keld-core/src/app_session.rs:6960-7004`).

The proposed contract below is future work. This publication changes no runtime boundary and grants no implementation or
predecessor approval.

## 3. Acceptance criteria

### AC-1: Show live output before Quit

- **Given:** Shipping keld dev and a post-Ready fixture parked before Quit.
- **When:** It emits unique stdout/stderr markers.
- **Then:** Both appear at the selected terminal sink before Quit and within the issue's one-second deadline.
- **Negative control:**
  - **Single fault:** Disable only the live sink.
  - **At-risk precondition:** Use the same post-Ready fixture parked before Quit and retain the existing capture path.
  - **Expected RED:** Capture retains the markers, but pre-Quit terminal visibility fails.

### AC-2: Show the exiting generation's stderr tail

- **Given:** Same-window recovery.
- **When:** Generation one writes a unique stderr tail and exits.
- **Then:** That tail is visible before successor Ready or within one second of the first exit.
- **Negative control:**
  - **Single fault:** Forward only at final supervision outcome.
  - **At-risk precondition:** Observe same-window recovery after the first generation emits the unique stderr tail.
  - **Expected RED:** The pre-successor or exit-time observation fails.

### AC-3: Observe the selected platform stream routes

- **Given:** Linux/Windows or macOS.
- **When:** Separate stream markers are emitted.
- **Then:** Linux/Windows map stdout to stdout and stderr to stderr, while macOS maps both to stderr and emits no Bun
  bytes into guardian stdout.
- **Negative control:**
  - **Single fault:** Route one macOS Bun marker through stdout.
  - **At-risk precondition:** Run the macOS mapping arm with distinct stdout and stderr markers.
  - **Expected RED:** The independent control-channel byte reader detects the misrouted marker.

### AC-4: Keep shutdown bounded when terminal output stalls

- **Given:** An undrained or closed terminal pipe.
- **When:** The child floods output and Quit is requested.
- **Then:** The sink disables or drops promptly, capture still drains/retains under existing bounds and all existing
  shutdown tests pass unchanged.
- **Negative control:**
  - **Single fault:** Use a blocking write or final blocking drop-summary print. Exercise the alternatives separately.
  - **At-risk precondition:** Flood output in the controlled subprocess until the open terminal pipe is full. Keep it
    undrained, then request Quit.
  - **Expected RED:** The controlled subprocess fails bounded shutdown.

### AC-5: Preserve the existing retention contract

- **Given:** Output exceeding retention and compaction boundaries across generations.
- **When:** Capture is inspected.
- **Then:** The original retention constants, stderr-tail selection and elision meaning remain unchanged.
- **Negative control:**
  - **Single fault:** Change capture capacity or skip capture when terminal delivery fails. Exercise the alternatives
    separately.
  - **At-risk precondition:** Inspect capture across the existing retention and compaction boundaries, including the
    terminal-failure arm.
  - **Expected RED:** The existing retention tests fail without editing their expectations.

### AC-6: Account accurately for a partial sink write

- **Given:** A partial sink write followed by refusal.
- **When:** Bytes are accounted.
- **Then:** Delivered prefix and undelivered remainder are counted without duplicating output or treating the
  unattempted remainder as delivered.
- **Negative control:**
  - **Single fault:** Retry the whole chunk after a partial write or count requested length as completed. Exercise the
    alternatives separately.
  - **At-risk precondition:** Observe a partial sink write followed by refusal.
  - **Expected RED:** Terminal output is duplicated or counts incorrectly include the undelivered remainder.

### AC-7: Keep terminal text separate from readiness

- **Given:** Stdout text resembling a readiness marker but no authenticated HELLO.
- **When:** Startup runs.
- **Then:** It still fails with the existing startup contract.
- **Negative control:**
  - **Single fault:** Use log contents to admit Ready.
  - **At-risk precondition:** Use the existing no-HELLO fixture that emits a readiness-like marker.
  - **Expected RED:** The fixture exposes false admission instead of the existing startup failure.

### AC-8: Keep cleanup with the existing lifecycle owner

- **Given:** CLI death, Host-only death, inherited pipe writers and ordered Quit.
- **When:** The existing lifecycle owner retires the session.
- **Then:** No added thread/process survives and the native stage census returns to baseline.
- **Negative control:**
  - **Single fault:** Detach a live sink worker or wait for descendant-held EOF rather than the existing retirement
    boundary. Exercise the alternatives separately.
  - **At-risk precondition:** The existing lifecycle owner retires the session in the corresponding cleanup arm.
  - **Expected RED:** The native stage census does not return to baseline or retirement misses its existing boundary.

### AC-9: Keep live and completion output distinct

- **Given:** A healthy terminal and later session completion.
- **When:** Terminal output is reviewed.
- **Then:** Live-delivered bytes are not blindly emitted a second time; retained transcript/crash reporting remains
  separately available and any dropped-byte notice is bounded best effort.
- **Negative control:**
  - **Single fault:** Replay the complete retained transcript after already delivering every byte live, or block
    completion to force a notice into a closed pipe. Exercise the alternatives separately.
  - **At-risk precondition:** Observe the live-delivered markers or close the terminal in the respective completion
    arm.
  - **Expected RED:** Live markers occur twice or completion stops being bounded.

### AC-10: Keep the macOS source framing for live output

- **Given:** macOS, and a Bun fixture that writes JSON-looking lines and over-long lines.
- **When:** One such line, or its line separator, spans two capture chunks.
- **Then:** Each live JSON-looking line and each continuation has the same source prefix as completion forwarding.
- **Negative control:**
  - **Single fault:** Write live macOS chunks without framing. In a separate trial, reset line state at each chunk.
  - **At-risk precondition:** Start a JSON-looking line in a later chunk than the preceding separator.
  - **Expected RED:** Terminal readback contains a Bun JSON row without its source prefix.

## 4. Design

### 4.1 One capture owner, optional sink

The existing capture reader receives raw bytes, offers each chunk once to an optional sink before retention, and always runs
the existing capture/marker path regardless of sink success. The sink owns only an output handle and bounded counters, not a
second transcript. No unbounded queue, new thread, native process or per-byte allocation is permitted. Disablement cannot
poison the capture owner or authoritative lifecycle outcome.

### 4.2 Explicit stream mapping

Linux and Windows use the Host's selected inherited terminal stdout/stderr handles. The macOS guardian sends both Bun streams
to its inherited stderr; stdout remains its existing acknowledgement protocol. There is no cross-stream ordering guarantee,
only per-source observed chunk order. This adopted owner decision is not reopened by this spec.

The live macOS sink MUST apply the framing rule of `forward_untrusted_guardian_output`. One owner holds that rule for
live and completion output. The sink MUST keep fixed-size line state for each stream across chunks. A line start or a
multi-byte separator that spans two chunks MUST NOT remove the prefix. Linux and Windows keep their current raw
forwarding.

### 4.3 Nonblocking adapter is a real acceptance gate

The adapter must have a qualified finite nonblocking attempt for each supported sink kind before the live feature is enabled
there. A readiness poll followed by an ordinary blocking write is not accepted as that proof. Qualification must cover
regular files, consoles/TTYs and pipes as applicable, partial writes, interruption and closed/full outputs. Do not change a
shared inherited handle's flags or blocking behavior without proving other users remain correct. Windows inherited-handle
feasibility is explicitly unproved here; no unsupported overlapped-I/O guarantee is assumed.

### 4.4 No output wait can delay retirement

Proposed interface is a bounded try-write result: Delivered(n), Partial(n), Disabled(reason) or Dropped(n). The final naming
belongs to the runtime API owner. There is no write-all loop or flush wait in capture or shutdown. On backpressure/error
disable that stream's sink for the session, count the undelivered remainder and subsequent dropped bytes with defined
saturation, and continue retention. Counters do not allocate an error per chunk. Interruption retries, if any, have a bounded
attempt budget.

### 4.5 Completion and transcript policy

Retain the exact CapturedOutput object, crash tail and elision semantics. Proposed terminal policy avoids repeating chunks
already live-delivered; expose the existing transcript to its diagnostic consumers without unconditional end-of-session
replay. A best-effort final summary states dropped-byte counts only when a bounded output attempt is possible. The existing
blocking completion forwarding can stall on a full pipe (INFERRED; not run). Change it in the same implementation
and leave the capture tests unchanged.
Approval must freeze this presentation policy before code.

### 4.6 Clock and evidence separation

Use a controller-observed monotonic clock or a proven shared test clock to compare the fixture write and terminal-read
observation; never subtract unrelated process clocks. One second is an acceptance deadline, not an observed performance
claim. Coordinate output reads before out-of-band process censuses so test-harness pipes cannot hide a delivered marker. Raw
bytes, retention text transformations, Ready state and process cleanup are independent oracles.

### 4.7 Rejected alternatives and migration

The owner rejected a restart key, stage log file, wording-only fix and guardian-stdout multiplexing. Reuse existing capture
readers and inherited handles; if a platform cannot supply a safe nonblocking primitive under the no-new-thread constraint,
leave that lane blocked and return to the runtime owner. Do not silently relax the constraint. Update architecture 06,
architecture 07 and README through their existing owners only with implementation and actual evidence.

## 5. Boundaries

Future changes belong to existing runtime capture/sink configuration and host/guardian presentation call sites plus their
regression fixtures. Preserve the macOS source framing. Preserve restart policy, admission, grants, keeper/Job/process-group semantics, Ready and retention.
Existing unsafe allowances do not authorize new terminal operations.

This publication changes only `docs/specs/gh1032-dev-live-bun-output.md` and related grouped-PR/issue handoffs. Shared
architecture, policy, generated contracts, implementations and other owners' documents are not edited.

## 6. Tasks

Keep the listed delivery order and independent review scopes. The draft and section 10 approval gates still apply.

### T-1: Qualify and approve the bounded output adapter

- **Blocked by:** none

- [ ] Qualify one finite try-write adapter per actual OS/sink kind, freeze its bounded failure behavior and terminal-completion policy, and obtain exact-content/runtime approval; preserve unsupported lanes as blockers.

### T-2: Connect the live sink to the existing capture owner

- **Blocked by:** T-1

- [ ] Wire the optional sink into existing capture readers and terminal owners, with current-tree pre-Quit failure, full-pipe, partial-write and macOS framing controls (AC-10); keep retention tests unchanged.

### T-3: Qualify output and cleanup on each real platform

- **Blocked by:** T-2

- [ ] Run shipping dev and recovery fixtures plus unchanged lifecycle/host-death/stage-cleanup tests on each real OS, then exercise one human interval-log/Ctrl+C run per lane.

### T-4: Update the owning docs only after qualification

- **Blocked by:** T-3

- [ ] Update the owning architecture/README behavior and generated documentation only with actual implemented mapping and receipts; coordinate GH1033 prose ownership.

## 7. Test plan & evidence

AC-1 through AC-3 use real shipping keld dev, unique non-ready markers, a controller that reads both terminal pipes and explicit
park/recovery barriers. For each source, use two distinct markers observed in separate capture chunks. Compare each source's
capture order with terminal readback. Do not use terminal arrival to release the second marker. A reversed pair must fail
even when routing and counts match. Do not assert cross-source order.
AC-4 and AC-6 deliberately stop draining, close or inject partial sink completion in isolated subprocesses.
AC-5 reuses unedited retention tests at zero, exact bound, bound+1 and multi-generation cases. AC-7 preserves the no-HELLO
control. AC-8 reuses native cleanup and inherited-writer fixtures. AC-9 counts exact marker occurrences and verifies bounded
completion with the terminal closed. AC-10 forces chunk boundaries with a controlled writer. None of these native tests ran.

Each acceptance criterion has its own observable and negative control above. Documentation verification covers all ten
sections, source-versus-proposal wording, file limits and exact GitHub readback. GitHub CI belongs to the exact published
head. Native/runtime/conformance/OS outcomes remain unrun until the implementing owner executes them; green documentation
checks do not prove those outcomes.

The user restricted this session to GitHub. Local `just ci`, hooks and machine session-closeout were not run. Official
immutable upstream GitHub sources are used where relevant; Context7 was not used under that source restriction. No
external-machine or native receipt is fabricated.

## 8. Review gates triggered

Public runtime API and native-operation review. No permission, dependency or wire change is proposed; any new unsafe path
requires its existing crate/root gate rather than an implicit allowance.

Draft publication is not exact-content approval. Pending predecessor approvals and native qualification remain separate
gates.

## 9. Perf impact

Offer at most one bounded attempt per captured chunk, no second retained byte queue, and fixed counters per stream. Measure
syscall/copy cost and shutdown latency on the actual adapter before an implementation claim. Existing capture bounds remain
independent of output throughput.

## 10. Open questions, blockers & unknowns

The following questions block implementation.

1. Qualify the real nonblocking adapter for every OS/sink kind, especially Windows inherited handles, within the adopted
no-new-thread/process constraint.

2. Approve the proposed no-duplicate final transcript presentation and bounded drop-summary policy; do not weaken capture
retention or error diagnostics.

3. Freeze the exact finite write-attempt budget, counter saturation and platform error mapping under the runtime API owner.

4. Run actual shipping/native/manual evidence and coordinate GH1033 documentation updates before claiming live output
support.

5. A Bun line without a newline can still be open when the Host writes its own row. Freeze how that row starts on a new
line, or how the oracle tolerates it.

Independent review must cover the final published revision. Every remaining owner/native gate stays explicit; this document
is not a completed feature.

