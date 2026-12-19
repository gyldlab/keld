# Outstanding review disposition

Part of: [index](index.md)
Owns: Open authority and product decisions

## 9. Perf impact

None. This draft changes the review documentation only.

## 10. Open questions, blockers & unknowns

### B-1: Current independent evidence and decisions

- **Status:** open
- **Owner:** Keld maintainers and designated independent security and product reviewers
- **Impact:** Current integration and release approval remain unestablished.
- **Check:** Record the final immutable diff, review decisions and required checks.

### Historical independent approval and product gates


1. **Private security incident owner:** Independently assess the historical GHSA-46g3-v38r-mw9x / ancestral
  Gitleaks classification and any necessary credential revocation/remediation privately under `SECURITY.md`. This
  document deliberately contains no credential value or incident finding and never waives scanner or changes
  history. A normal passing exact-head Gitleaks scan remains mandatory.
2. **Trusted-base maintainers:** Decide the implementation of revocation-aware, immutable base/head and
  complete-file-census approval for each of the 16 historical CI authority paths. The historical file-count
  rejection is not a statement of the current limit. Apply the current trusted-base requirements unchanged.
  A feature PR may not authenticate its own protected edits. Record the decision and evidence on the owning
  trust/security tracker, then verify it against each stage's actual refs.
3. **Independent `@gyldlab/keld-maintainers` reviewers:** Review the 40 changed CODEOWNERS paths, their tests and
  source consumers in the exact final stages. Root Cargo, Guard and IPC need the repository-designated single
  writer. Check unsafe, public API, permission model, dependency addition and wire protocol gates with named
  independent evidence; a draft or CODEOWNERS request is not an approval.
4. **Windows regression-file owner:** Commit or explicitly transfer the strict migration of `packages/@keld/api/src/runtime-preload.test.ts`, preserving Init/ACK, both subscriptions, Ready, one authenticated link, error/refusal/tamper assertions and existing deadlines. Preserve the owner's other uncommitted files; passing a different test does not close this one.
5. **Original graph/source owners:** Publish immutable qualified Host/Bun/provider/app/policy inputs from
  #499/#502/#553/#452/#570. The [single-graph
  amendment](https://github.com/gyldlab/keld/blob/e0c0c8db863098f63aa6f6d4e6f80bd2a0b083b9/docs/specs/macos-original-single-graph-amendment.md)
  is **not approved** for changed `import.meta.main`, `Bun.main` and `process.argv[1]` semantics by a passing
  bootstrap fixture.
6. **Native signed-app owner and independent reviewer:** Qualify actual relocated signed `.app`/DMG, original
  pristine draw.io Open/Edit/Save XML readback, Cancel/Discard/Quit/reopen, lifecycle/descendant cleanup and
  signed/generated-source tamper refusals. Only actual native acceptance plus full current-head
  Rust/Bun/Gitleaks/provenance/VeriSentry/aggregate CI, review and author/merger gates can close product readiness.
