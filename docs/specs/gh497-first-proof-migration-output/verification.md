# GH-497 tasks and verification

Part of: [index](index.md)
Owns: Implementation tasks and source, hosted, and native evidence gates.

## 6. Tasks

### T-1: Publish the specification and architecture errata

- **Blocked by:** none

T0 in the original draft. Publish this draft spec + same-PR architecture errata; validate structural, doc/generator and negative-control checks; obtain recorded exact-content approval under the repository-owner delegation and independent review. **STOP before implementation.**

### T-2: Implement read-only analysis and reporting

- **Blocked by:** T-1

T1 in the original draft. Future X02-T8 writer implements read-only analysis/report with independent zero-write and invalid-input tests. No unsupported keys are written.

### T-3: Implement the guarded write path

- **Blocked by:** T-1, T-2

T2 in the original draft. Future X02-T8 write path implements exact owned outputs only after #452/#453/#491/#502/#541/#588 schema/permission admission gates, separate Legacy consent, rollback receipt and conflict tests. Declaration writes do not complete installed/launch qualification. The external admission
gates remain in B-1.

### T-4: Qualify the pinned draw.io output

- **Blocked by:** T-1

T3 in the original draft. #499 consumes the approved contract to author and qualify pinned draw.io output, including M15/M16 graph/configuration evidence, #593's M18 launch prerequisite and M17 actual layout/transport delivery; #589 independently runs the real Mac app/OS gates. The qualification prerequisites
remain in B-1.

## 7. Test plan & evidence

- M01–M03
  - **Independent oracle and planned negative control:** Temporary real directory byte/file census before/after default analysis; mutate to write unapproved file, suppress explicit-forfeit consent, or leave a failed partial write
- M04–M06
  - **Independent oracle and planned negative control:** Exact config/guard-reader validation; replace one owner cell with parent KEL-78, move root `profile`, inject `KELD_APP_LINK` role env or output unimplemented #453 key
- M07
  - **Independent oracle and planned negative control:** Real pinned-source comment-aware main-registration/method census plus the owning facade/dispatch contract and separate Host window/generation source. Active `handle('danger')` plus only observed `send('danger')` yields zero grants; matching active
    `on('safe')` plus `send('safe')` retains only the narrowly authorized literal. A union-by-channel mutation must fail. Unsupported invoking facades yield no invoke-derived grant; inactive registration, `el:*` and lost Host identity are independent negatives
- M08
  - **Independent oracle and planned negative control:** Dialog-only use or Legacy selection yields no inferred filesystem scope and no filesystem edit. Pre-existing independently approved literal scopes remain unchanged; the existing Guard/FS owner's allowed exact-path and outside-path denial controls remain
    separate. New scope edits are explicitly out of scope/manual work. Inferring picker paths or replacing the output restriction with a blanket Legacy FS ban must fail the docs boundary control
- M09–M10
  - **Independent oracle and planned negative control:** Reversible manifest/scripts diff and owned-write census; reintroduce `electron .`, generated bunfig/TS/JS alias, `keld.build.ts`, an unowned inherited-config edit or omit a not-generated reason; stale install/lock cannot produce a qualification claim
- M11–M14
  - **Independent oracle and planned negative control:** CLI/JSON structured report comparison; inject `compat score: 91%`, uncommitted corpus ID, omitted discarded `setFeedURL` or fabricated error/finding fields
- M11 read-only wording
  - **Independent oracle and planned negative control:** Verify independently that no files change and that the same proposed change reads as planned in text and JSON. Relabel that proposal as written in both reports. The check must fail even when the reports agree and the project remains unchanged.
- M15
  - **Independent oracle and planned negative control:** Actual approved SDK/lock/installed artifacts with real app/dependency importers; missing alias, root substitution and nested foreign target are separate negatives. Inspect genuine Electron as data only; authored app/foreign sentinels must remain absent
    on refusal. Change a bound file/configuration after admission or before a new generation and require refusal; rejection after import is RED
- M16
  - **Independent oracle and planned negative control:** Actual nested stage and runtime conditions; positive all-five-name identity, then independent root jsconfig, inherited tsconfig, `electron/*` and broader redirecting wildcard negatives. A clean nonce directory with a conflicting ancestor must fail.
    Remove the literal root mapping while retaining inherited redirection; qualification must still fail without broadening writes
- M17
  - **Independent oracle and planned negative control:** Real pinned draw.io entry/layout with required relative modules, preload and webapp assets; remove one sibling/asset and require failure. Observe actual SDK import/preload transport identity and early capture; a distinct copy with equal bytes must fail
    the canonical transport/Source qualification
- B10.1 source-field mapping
  - **Independent oracle and planned negative control:** Two explicit table rows identify `windows.<w>.preload` and `web` source, **no live reader**, owning issue, independent consumer IDs, **NOT WRITTEN**, and separately **BLOCKED** M17 delivery. Removing a row, inventing `keld.config.ts.web` , promoting
    either to WRITTEN or confusing `windows.web.csp` with a web asset is RED; this docs check is not a live M17 pass
- B10.2 dynamic window identity
  - **Independent oracle and planned negative control:** On a real read-only analyzer, a literal window key remains a static finding; a function/computed key with a file-marker or child-launch side effect is **UNRESOLVED / NOT WRITTEN**, includes source file:line, and causes zero marker, child or file
    effects. A fallback key, executing the function or writing a synthetic `windows` map is RED. Until X02-T8 implements the analyzer, the mechanical docs control only enforces this required oracle
- B10.3 computed IPC
  - **Independent oracle and planned negative control:** In a real future scanner, `send('danger')` + only active `handle('danger')` gives zero grants; `send('safe')` + active `on('safe')` is at most an `el:safe` proposal awaiting real Host identity. A computed sender/registration is **UNENUMERABLE** with
    caller/registration file:line and zero grants. Promoting an expression to literal, granting `el:*` , global union, unsupported invoke or dropping Host admission is RED; docs-only mechanical assertions do not establish a runtime parser pass
- B10.4 separate M17 delivery
  - **Independent oracle and planned negative control:** Inspect the pinned webapp gitlink, exact unchanged preload bytes, entry-relative main siblings and actual staged Host resource-entry path. Remove the preload or web asset independently; each absence is RED at real delivery, and a second copied transport
    instance is RED for canonical capture. Source/doc presence alone is not a product or Host PASS
- M18
  - **Independent oracle and planned negative control:** Exercise the actual role-launch command and restart in the owner's isolated launcher conformance harness, both ordinary and with approved declared environment. Use an authored disposable install-cache sentinel; remove only the no-auto-install guard and
    require its observer to fail. The harness must isolate this atom so M15 cannot mask the mutation; it is not an admitted app/product fixture and never evaluates genuine Electron. Separately retain M15's before-launch identity refusal
- T0 docs gates
  - **Independent oracle and planned negative control:** Required section and mapping-field census; grep architecture samples/rows for stale percentage/score, `just llms-test`, `just llms-check`, `just hygiene`, final CI router/docs checks

Tests that need native Mac/Host or a live CLI must remain **planned/unrun**, not PASS from this docs-only PR. Every test above has a one-fault falsifier, and no unchanged app fixture or synthetic log is admitted as product proof.

## 9. Perf impact

None measured or claimed by this documentation-only change. Future analyzer and write path must record actual project-size work, time, file/IO allocation and baseline; no static compatibility counts imply runtime performance.

## 10. Open questions, blockers & unknowns

No open contract decision remains in this approved scope; exact984 approval and its historical baseline are recorded above. The implementation blockers below remain separate and unchanged.

### B-1: Implementation ownership and qualification

- **Status:** open
- **Owner:** the source, Host, and native qualification owners named below
- **Impact:** T-3 and T-4 cannot claim their affected outputs or product acceptance.
- **Check:** verify the named owner evidence and fail-closed controls before admitting each affected path.

**Implementation blockers rather than discretionary new keys:** #452 role-env grammar/session admission, #453 single-instance schema, #491 updater adapter, #502 single package entry, #499 installed graph/effective-configuration qualification, #593 launch enforcement/no-runtime-auto-install, actual CLI/package
delivery and canonical transport/Source qualification, #541/#552 grants and #542 real document generation, #588 effective Legacy admission, and #589's authentic original-app Mac receipt. Current #446/#449 facade source is available; complete app/OS acceptance still needs its own evidence. The spec can be
approved without fabricating these implementations, but T2/T3 must fail closed until the respective owners produce and verify them.
