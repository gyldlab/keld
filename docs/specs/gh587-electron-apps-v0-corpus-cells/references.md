# References

Part of: [index](index.md)

Owns: section 2.

## 2. Spec refs

Binding owners, consumed without reinterpretation:

- `docs/architecture/04-electron-compat.md` sections 4 and 6: product/showcase distinction and measurement harness. Section 6 now places product manifests in committed fixtures and lists no CI command that does not exist.
- `docs/specs/kel74-compat-evidence-schema.md` and `crates/keld-compat/src/evidence.rs`: closed `OperationKind` (`install`, `activation`, `primary_workflow`, `full_feature`), `EvidenceRecord`, `AuthorityProfile` and `score()`. Preserve the KEL-74 schema `keld.compat.evidence/v1`.
- `docs/specs/gh532-first-proof-evidence-rules.md` (**X01-T3 authority-label owner**): exact committed `manifest_bytes` digest, accepted Electron pin, documentation snapshots, red/unknown cells, one authority mapping and honest scoring. This spec must not weaken its seventeen acceptance criteria.
- `docs/specs/gh566-corpus-manifest-owner.md`: single v1 manifest parser, code-owned target registry, platform-specific admission, `FailSplit` and fail-closed product records. `ProductReceipt` is still a minimal `{ state, cells }` view (`crates/keld-compat/tests/support/corpus_runs.rs:114-121@30e640cfe5234cd9ff434abbcce7ab09e0ff6f85`).
  A repeated cell is refused since #1147 (`crates/keld-compat/tests/support/corpus_runs.rs:166-173@30e640cfe5234cd9ff434abbcce7ab09e0ff6f85`).
  `validate_committed_runs` refuses nonempty product runs with `ProductRecordsNeedReceipt` until the real X02-T5 reader exists (`crates/keld-compat/tests/support/corpus_runs.rs:364-373@30e640cfe5234cd9ff434abbcce7ab09e0ff6f85`).
- Approved R1 KEL-78 profile contract (**X03-T5 Legacy state**, to be consumed rather than redefined): [KEL-78 explicit legacy profile](../kel78-explicit-legacy-profile/index.md). The request versus effective state and role-generation distinction is authoritative there.
  `main` admits the declared profile and prints a diagnostic. That diagnostic is not a product receipt (`crates/keld-core/src/app_session.rs:3029-3031@30e640cfe5234cd9ff434abbcce7ab09e0ff6f85`). No Host-origin receipt producer exists on `main`.
  R1 §4.9 records the **planned** draw.io two-source closure: desktop commit `2edf9fb97eff9bd94bdda33abfe1ee9e7f7bb55e` and webapp commit `24b76c2cbd55d88e354042e8d329a2e4708972bc`, with the scoped async unsaved-dialog edit. This is a pinned source plan, not an executed test or evidence receipt.
- [GH-499](https://github.com/gyldlab/keld/issues/499) owns the draw.io source and patch contract. [GH-500](../gh500-drawio-product-corpus-partitions.md) owns the physical partitions.
- GH #587 tracker / X02-T5 and its [consumer handoff](https://github.com/gyldlab/keld/issues/587#issuecomment-6375045920); GH #500 / #589 and X02-T4/T6 own the later producer/corpus execution, KEL-141 the distribution artifact, and #446 the facade first window.
- `docs/engineering/compat-scoreboard.md`: product id/denominator honesty. The production `DOCUMENTED_COMMITTED_PRODUCT_CORPORA` registry in `crates/keld-compat/src/evidence/scoring.rs` is currently empty; this specification does not add an id.

**Source reconciliation:** one `keld.compat.corpus/v1` manifest has exactly one top-level `kind`, and each record's `operation.kind` must equal that single value (`corpus_manifest.rs` + `corpus_runs.rs`). This is incompatible with putting `install`, `activation` and `primary_workflow` records into one physical v1 manifest. `electron-apps-v0` therefore names a **logical first-proof corpus
family**, not a magical mixed-kind v1 parser input. Its physical, independently scored partitions are specified in section 4.2.
