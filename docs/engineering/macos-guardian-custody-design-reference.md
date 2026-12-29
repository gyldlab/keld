# Guardian custody after failed cleanup: design reference

**Unapproved proposal.** [#1719](https://github.com/gyldlab/keld/pull/1719) is a design reference, not a runtime change. The current implementation and [runtime architecture](../architecture/06-runtime-and-tooling.md) remain authoritative.

| Case | Current owner | Historical prototype |
|---|---|---|
| Rejected registration or failed Guardian kill | Exact owned `Child`; after the initial deadline, kill and blocking wait | Transfer unresolved `Child` to a process-lifetime worker |
| Constructor finds Guardian already reaped | Birth-attested group cleanup, typed failure; failed cleanup is not proof of retirement | Retain original child and enrolled birth together until cleanup |
| Ambiguous group retirement | Existing bounded, read-only absence reconciliation | Revisit outstanding custody from the background worker |

The prototype remains available at [6c66619e](https://github.com/gyldlab/keld/tree/6c66619e5f9addcada62a4796ef605538748a2a6). The [complete original delta](https://github.com/gyldlab/keld/compare/46b91848db10f81156cebe0c6c34dec90082eaba...6c66619e5f9addcada62a4796ef605538748a2a6) preserves all 36 commits, including deadline, Quit receipt, native exit, and failed-custody tests. No claim that these tests are redundant or qualified is made here.

Before implementing, reconcile with [#1568](https://github.com/gyldlab/keld/pull/1568) and [#947](https://github.com/gyldlab/keld/pull/947). Decide bounded retention, exclusive reaping, repeated signal authority, worker lifetime, and Host death. Preserve launch hand-over and original deadlines. Prove failed-kill and constructor-exit cases against current main, including outsider survival and exact child reaping. A living Host's background worker cannot guarantee custody after Host death.

No implementation or native acceptance is approved by this reference.
