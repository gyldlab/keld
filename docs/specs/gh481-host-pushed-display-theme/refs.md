# References and current-source facts

Part of: [index](index.md)
Owns: section 2

[GitHub #481](https://github.com/gyldlab/keld/issues/481) is the tracker of record under #517.
KEL-102 is a Linear reference.

## 2. Spec refs

- `docs/architecture/03-security.md` §2, `docs/architecture/04-electron-compat.md`
  §3–4 and `docs/architecture/05-webview-and-native.md` §3: app principal,
  host-owned UI handles, platform-native facts and provenance.
- **Approved** `docs/specs/gh531-window-registry-close-state-machine.md`,
  especially §4.d `MirrorSource<Fact>`/`attachMirror`, the *single* authenticated
  window subscription (#531 AC-20) and retained window/generation/replay contract.
  Source of truth: `@keld/api` mirror is host-pushed, not a native-provider copy
  in Electron facade. The spec explicitly already says F06-T5 reuses it.
- **Approved technical design** in [GH446 draft PR #657](https://github.com/gyldlab/keld/pull/657),
  exact approval/evidence on [GH445](https://github.com/gyldlab/keld/issues/445#issuecomment-6371519139):
  raw Host Ready alone is insufficient; public `app.whenReady()/isReady()` and
  `ready` wait for **accepted** window Subscribe, full replay and the correlated
  `Subscribed` REPLY. Its source implementation is still **unmerged**. A fake
  ready-before-subscription is an independent negative control.
- `docs/specs/gh527-worker-owned-blocking-call-transport.md` §4.6: one
  `setStateApplier` per channel; host facts before blocking REPLY apply before Bun
  synchronous continuation, but user listeners run after that continuation.
- [GH449 active window registry/consumer stack](https://github.com/gyldlab/keld/issues/449),
  including [draft #1153](https://github.com/gyldlab/keld/pull/1153). **Historical baseline at the spec pin:** no compatible display/theme facade.
  Later [GH558 owner reconciliation](https://github.com/gyldlab/keld/issues/558#issuecomment-8220340305) records the existing display and dark-color getters.
  Same-machine physical macOS Electron 44.4.5 parity and GH481 acceptance remain unqualified.
- Pinned upstream Electron **v44.4.5** tag commit
  [`694f45852a0f1726cd23bfd379854de489cccb65`](https://github.com/electron/electron/tree/694f45852a0f1726cd23bfd379854de489cccb65),
  exact [`docs/api/screen.md`](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/docs/api/screen.md),
  [`docs/api/native-theme.md`](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/docs/api/native-theme.md)
  and [`docs/api/structures/display.md`](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/docs/api/structures/display.md).
- FACT: [GH477 PR #1156](https://github.com/gyldlab/keld/pull/1156) merged at
  [`de768dee`](https://github.com/gyldlab/keld/commit/de768dee8c3a9ba512ee862fe1c409a41fac5a1f).
  The [macOS corpus at the spec pin](https://github.com/gyldlab/keld/blob/ec29b7ce2b155a8c98f96036cbb9c54488b5c302/crates/keld-compat/fixtures/native-corpus/corpus.json#L178-L245)
  marks four GH481 cells **expected-fail**: `getPrimaryDisplay()`,
  `getAllDisplays()`, `Display.workArea` in DIP and `nativeTheme.shouldUseDarkColors`.
  These cells do not prove native acceptance. GH-566 remains the sole corpus manifest/parser/runner owner.

**Spec relationship:** This draft proposes extending the **same** GH-531 window
EVENT vocabulary with *one new global desktop fact*; GH531 currently lists
per-window event discriminants 0–6 and limits those to their owner generation.
The [GH531 owner decision](https://github.com/gyldlab/keld/issues/481#issuecomment-6959317402)
selects tag 7 and snapshot-before-replay ordering. The later
[GH446 decision](https://github.com/gyldlab/keld/issues/446#issuecomment-6962777320)
sets the deadlines and assigns replay timeouts to GH527. The
[GH446 clarification](https://github.com/gyldlab/keld/issues/446#issuecomment-7022543681)
distinguishes replay expiry from HELLO rejection. These records do not authorize production changes.
GH481 approval and independent GH531 review and approval of the exact amendment remain required.
