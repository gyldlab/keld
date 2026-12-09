# GH-1184 performance impact

Part of: [index](index.md)
Owns: Section 9 performance impact

## 9. Perf impact


- First paint (arch 01 §5): wry's **blocking** `AddScriptToExecuteOnDocumentCreated` cost
  96–109 ms (`docs/agents/learnings.md`, KEL-65); the asynchronous form's critical-path cost
  is UNKNOWN and MUST be measured with the KEL-64 beacon before T-2 merges (>5 % → waiver).
- Per message: the bounded envelope parse allocates, and so does the per-call Source parse
  (`https_tuple_origin` through `url`, or `file_url_root_relative`'s component vector) — both
  in `keld-wv`'s identity steps, before and outside keld-guard's evaluator, whose Allow path
  stays zero-allocation (#1191 AC-6). That per-message allocation on the engine event loop
  needs its own entry in the recorded allocation exception W3 §10 B-10 asks for (B-10 at
  #1311 `1db53482` names only W3's payloads) or an allocation-free parse; T-2 measures it and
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
- Per navigation: nonce mint + one `bound` post in reply to `bind` (at most two in total, §10 B-9); negligible, measured anyway.
