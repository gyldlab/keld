# Spec: macOS application-resource origin, bounded delivery and early CSP (GH473)

Status: draft
Tracker: GH-473
Owner: GYLDLAB / @0monish
Updated: 2026-10-25
Pin: de768dee8c3a9ba512ee862fe1c409a41fac5a1f

Linear: GH-473 (GitHub tracker under #517; KEL-79 reference)

**Disposition: proposed, do not merge or implement.** This document makes the
existing resource decision reviewable. It does not approve changing GH473's literal `file://` acceptance criterion or GH499's application main. The user's
2026-10-25 direction confirms native platform bindings as the destination and
parks the general Wry replacement/performance program; it is not silently interpreted as approval of an application-origin or permission-model change.

## 1. Goal & non-goals

Reach the first genuine draw.io renderer request through a bounded macOS resource path: original renderer/assets/preload bytes, actual language-resource XHR 2xx,
original initialization, original `requestSync('isFullscreen')`, and ultimately the existing canonical Host/Guard/Bun route. The proposed resource-origin change
must be honest, separately approved, and limited to an explicitly admitted local Legacy application. Strict behavior and the existing native security boundaries
do not weaken.

**Native destination:** `keld-wv` owns its platform contract. On macOS the engine is
Apple WKWebView, currently constructed through Wry and ultimately through direct
`objc2` bindings. Wry is an interim adapter, not a browser engine or an authority
owner. This slice may reuse its HTTP response conversion only behind a qualified bounded native request-entry gate (§4.5); the public Wry request
callback alone is not that gate. It must not leak Wry request/responder types into the manifest, app facade, canonical IPC, source identity, or navigation-generation contract. General backend removal
and same-engine performance comparison are explicitly parked in
[GH1193](https://github.com/gyldlab/keld/issues/1193) and
[GH1194](https://github.com/gyldlab/keld/issues/1194), not predecessors of this MVP.

Non-goals: a Wry fork, WebKit fork/private preferences, broad file access, a loopback server, XHR status shims, renderer/preload rewrites, fake sender URLs,
new IPC transport, a second manifest parser or document-generation mint, unapproved edits to other owners' branches, persistent-origin migration,
arbitrary remote/subframe resource authority, service workers, media Range support, or complete-app/edit/save/Electron-parity claims from a standalone probe.

## Parts

| Part | Owns | Load when |
|---|---|---|
| [Contract](contract.md) | References and acceptance | Reviewing required behavior |
| [Design](design.md) | Design and boundaries | Reviewing ownership and migration |
| [Delivery](delivery.md) | Tasks, evidence, performance, and open decisions | Planning or reviewing delivery |

## Current blockers

- B-1

## 8. Review gates triggered

**Public API and permission model:** required for this proposed resource origin,
policy and ownership contract. **Unsafe:** required for future new native calls
or walker extraction, not present in this prose diff. **Dependency addition:**
none proposed; reuse pinned Wry/objc2. **Wire protocol:** none proposed; any later
change is a separate GH540 gate. Approval applies to exact reviewed content;
other draft specs or passing documentation checks are not implementation approval.
