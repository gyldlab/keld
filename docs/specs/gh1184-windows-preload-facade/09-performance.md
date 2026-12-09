# GH-1184 performance impact

Part of: [index](index.md)
Owns: Section 9 performance impact

## 9. Perf impact


- First paint (arch 01 §5): KEL-65 reported a 96–109 ms UI-thread wait for wry's synchronous
  `AddScriptToExecuteOnDocumentCreated` ([E-6 in the test plan](07-test-plan.md#e-6-historical-windows-ui-thread-wait-during-wry-bridge-injection)).
  The asynchronous form's critical-path cost is UNKNOWN. T-2 MUST measure it with the KEL-64 beacon before merge (>5 % → waiver).
- Per message: the bounded envelope parse allocates, and so does the per-call Source parse
  (`https_tuple_origin` through `url`, or `file_url_root_relative`'s component vector) — both
  in `keld-wv`'s identity steps, before and outside keld-guard's evaluator, whose Allow path
  stays zero-allocation (#1191 AC-6). That per-message allocation on the engine event loop
  needs its own entry in the allocation exception requested by W3 #1311 B-10, or an allocation-free parse.
  That blocker names only W3's allocations (`docs/specs/gh1185-windows-file-origin.md:1866-1871@1db534826ea9e4d71c7b78ac798a80bcc0b31acc`). T-2 measures it and
  does not merge without one of the two. Report envelope parse / Source parse / decide /
  forward as separate samples.
- Per message at step 3a (r15; r17): one `u32` comparison against the watermark on the STA, with no allocation.
- Per message at the fence (r13): one short shared guard on the STA at capture and, on Core, one
  before Guard and one at admission, so an STA G-change can briefly contend with a writer admission. No allocation is
  added on the warmed path, the guard is held across no I/O, and T-2 reports capture and fence
  hold times as separate samples. Hot-path rules (no async, no steady-state allocation) apply.
- `mainDigest` is computed by `keld migrate` and the release recompute only: no boot, first-paint
  or per-message cost, and none is claimed for the release build until T-5 measures it.
- Per window, at `Create`: two `keld_guard::preload_rel` calls (the site's file and the row's preload), one SHA-256 of
  the site's main file and one preload read, cold, with no per-message cost; T-2 measures the main-file hash.
- Per navigation: nonce mint + one `bound` post in reply to `bind` (at most two in total, §10 B-9). The draft expects negligible cost. Measurement is still required.
