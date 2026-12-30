# References

Part of: [index](index.md)
Owns: section 2

## 2. Spec refs: first-proof source facts
 tracking: GH-480 (parent #517; KEL-102 reference).

- `docs/architecture/03-security.md` §2 (default deny, verified policy,
  principal authority); `docs/architecture/04-electron-compat.md` §3
  (facade over shared Host app link); `docs/architecture/05-webview-and-native.md`
  §3 (guarded native module, actual UI-thread owns native handles).
- **Approved** `docs/specs/gh508-kipc-channel-table.md` §4.5: the
  projected menu table entry is `menu`, app→Host `GuardedCall` against the
  exact `app.system` `menu` literal. Its existing receive-policy table
  **does not authorize menu activation EVENTs** on that guarded channel;
  hence F06-T9 click delivery is explicitly deferred. The implementing
  owner allocates the next real id only when it lands; no speculative id.
- **Approved** `docs/specs/gh531-window-registry-close-state-machine.md`
  §4.d–4.g: host-minted WindowRef, current focused native window,
  app-link authentication and separate actual GH-450 CloseRequested/Veto
  owner. [GH-449 draft stack](https://github.com/gyldlab/keld/issues/449)
  is **unmerged**; menu cannot mint its own window id or shortcut.
- `docs/specs/gh527-worker-owned-blocking-call-transport.md`: the one
  authenticated role WorkerLink. Host writes and native completion share
  that link, no second HELLO/queue or custom framing.
- Shared `app.system` literal decision F06-D3 A and [GH-478 proposed
  dialog broker spec #1161](https://github.com/gyldlab/keld/pull/1161):
  **one** `keld-guard` resource-less system-literal evaluator owns both
  `dialog` and `menu` grants. GH478's implementation/spec is **not yet
  approved or shipped**. GH480 must reuse its accepted primitive or win a
  separately reviewed single owner; it may not introduce a second parser.
- Pinned Electron v44.4.5 tag commit
  [`694f45852a0f1726cd23bfd379854de489cccb65`](https://github.com/electron/electron/tree/694f45852a0f1726cd23bfd379854de489cccb65),
  official [`menu.md`](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/docs/api/menu.md),
  [`menu-item.md`](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/docs/api/menu-item.md)
  and [`tutorial/menus.md`](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/docs/tutorial/menus.md).
  Exact [`lib/browser/api/menu-item.ts`](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/lib/browser/api/menu-item.ts)
  lowercases role strings; the tutorial
  explicitly defines roles as case-insensitive and supplies default labels
  **and accelerators**. Pinned
  [`menu-item-roles.ts`](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/lib/browser/api/menu-item-roles.ts)
  assigns the built-in
  macOS Cmd+W/Z/C/V/H/Q equivalents, among others. A recognized role
  takes priority over its `click` callback. Source-derived
  no-focused-window fallback remains **unknown/unscored** until a
  dedicated pinned source/native witness.
- Pinned draw.io [`jgraph/drawio-desktop@2edf9fb:src/main/electron.js`](https://github.com/jgraph/drawio-desktop/blob/2edf9fb/src/main/electron.js#L1949-L2069):
  its actual Mac template has **three top-level menus**, twelve role
  items, custom-click items, separators, and `autoCheckForUpdates` with
  `type:'checkbox'`, `checked: store == null || store.get('dontCheckUpdates') !== true`
  and a non-role `click(menuItem)`. Under `disableUpdate`, three update
  items including that checkbox are removed before construction.
  The exact source spells `role:'hideothers'` in lowercase; role-only
  items supply **no explicit keyboard accelerators**.
- [GH480 real macOS AppKit probe (source, command and stdout)](https://github.com/gyldlab/keld/issues/480#issuecomment-6388101245)
  (macOS 26.5.1 arm64, Apple clang 17, SDK 26.2):
  `NSMenuItem.state` retained `NSControlStateValueOn=1` and
  `NSControlStateValueOff=0`; a no-op programmatic checkbox action
  retained its check mark. `NSMenu.autoenablesItems` defaults to
  **YES**, and `[menu update]` with an enabling validator re-enabled
  a manually disabled item; **NO** preserved explicit disabled state.
  Synthetic `NSMenu.performKeyEquivalent(Cmd+W)` returned **YES**
  on a disabled Close item with **zero target calls**, then invoked
  the target when enabled. This is native object/in-process
  dispatch evidence only, **not** real global keyboard routing,
  KELD Host guard, first responder or dirty close-veto proof.
- FACT: [GH-477 corpus #1156](https://github.com/gyldlab/keld/pull/1156) merged the four
  GH-480 **expected-fail** cells and the separate role-quit cell
  (`crates/keld-compat/fixtures/native-corpus/corpus.json:94-176@de768dee8c3a9ba512ee862fe1c409a41fac5a1f`).
  In the later GH-565 baseline, `Menu.buildFromTemplate` and
  `Menu.setApplicationMenu` throw `KELD-COMPAT-013`. The role-overrides-click
  and role-close tests still check that `MenuItem` is absent
  (`packages/@keld/electron/src/native-surface.test.ts:71-95@e50b379f12400cfcb92041ec81527d836fadaf68`).
  The role-quit cell belongs to [GH-563](https://github.com/gyldlab/keld/issues/563).
  This is historical baseline evidence; it does not describe every current
  native Quit route. Passing baseline tests do not prove native menu behavior.
- FACT (current source, main `7fd8c65e`):
  [Core menu intent](https://github.com/gyldlab/keld/blob/7fd8c65ec2fe389db0bb9b4d4a7679d088ac6060/crates/keld-core/src/app_session/menu_router.rs#L791-L799);
  [intent receipt is not terminal completion](https://github.com/gyldlab/keld/blob/7fd8c65ec2fe389db0bb9b4d4a7679d088ac6060/crates/keld-core/src/app_session/menu_router.rs#L912-L923);
  [facade lifecycle owner](https://github.com/gyldlab/keld/blob/7fd8c65ec2fe389db0bb9b4d4a7679d088ac6060/packages/@keld/electron/src/app.ts#L462-L476).
  [The GH563 source closeout](https://github.com/gyldlab/keld/issues/563#issuecomment-8164760303)
  records merged #1507/#1510/#1576 and leaves exact native menu/Cmd+Q acceptance,
  the conformance cell and #1432 review open.
  [The current corpus](https://github.com/gyldlab/keld/blob/7fd8c65ec2fe389db0bb9b4d4a7679d088ac6060/crates/keld-compat/fixtures/native-corpus/corpus.json#L161-L177)
  retains expected-fail. [The #1510 signed app receipt](https://github.com/gyldlab/keld/pull/1510#issuecomment-7719322940)
  observes dirty Quit Cancel/Discard, but not all M7 menu/keyboard pathways.

This document does **not** amend an existing approved API, channel or
window contract by itself. Final cross-owner permission and GH-450
close integration must be explicitly reviewed before the specification
can be marked approved/implemented.
