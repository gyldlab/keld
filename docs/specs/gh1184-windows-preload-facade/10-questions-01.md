# GH-1184 questions Q-1 through Q-6

Part of: [index](index.md)
Owns: Section 10 open questions Q-1 through Q-6

## 10. Open questions, blockers & unknowns: Questions Q-1 to Q-6

### Q-1: (wire, #540) — RESOLVED

by the #540 wire owner (0monish), [#1307 comment 6532691875](https://github.com/gyldlab/keld/pull/1307#issuecomment-6532691875).
   (a) Carriage: unchanged CompatV2 over WebView2 WebMessage strings, top-level event and
   `TryGetWebMessageAsString` only (§4.4, AC-26). (b) Order: `bound` answers a verified
   `bind`; the one-time push at `ContentLoading` with a liveness-only `bind` is rejected; an
   early `bind` gets zero buffered work, zero nonce and zero authority (§4.3, §4.4, AC-29).
   (c) The `document` nonce is page-readable on route D: a freshness/correlation tag, not a
   secret or authentication; #540 §4.2's "stays private to native/isolated world" is
   forfeited for route D only (§2, §4.2, AC-30). (d) `send_records: 1`, the 4,096-byte ceiling
   and one DATA record per direction across the role stay; the same-document second send is
   a dropped call (divergence 11); a second window on the same role is refused by the
   Host/role ledger (AC-27); T-6 carries the send-capacity qualification gate. No new kind,
   v1 fallback, second decoder or second credit ledger. The decision approves no W1 draft text
   and claims no native Windows acceptance. **Still blocking W1 T-2–T-4** (not merge-approved
   until all pass): the bind→bound order implemented (T-2); real-Windows AC-26 and AC-27 GREEN;
   the #540 wire vectors (§7) and the CompatV2 `decode_wv_link` integration reviewed; B-1's
   separate KEL-142 §5.1 security amendment approved; and every other W1 blocker (B-2–B-10, Q-2, Q-14, Q-17, Q-18,
   Q-12 and the per-task dependencies in §6). Staging reading (spec author, r11): the list is
   cumulative per task, not a requirement that T-2 wait for T-4. Each task merges when the items
   it owns pass: T-2 needs the bind→bound order with AC-26 and AC-29 GREEN on real Windows; T-3
   needs T-2 and the CompatV2 integration review; T-4 needs AC-27 and AC-30 GREEN. §10 Q-17's staging
   question overrides this for T-2 and T-3 until it is answered. No task enables
   a route-D grant before its own cells pass (§6). Recorded for the #540 owner to correct on
   #1307 if a stricter order was meant. Check: each item recorded on #1307.

### Q-2: (manifest, #541/#1191; window identity, r17) — OPEN; blocks T2a, T-2's other key gates and T-5, and T-0 needs the record (§6).

Keys `windows.<w>.web.navigation` (`allow`, `onLoss`),
   `windows.<w>.preload.digest`, `windows.<w>.preload.verdict` (`digest`, `mainDigest`, `classifier`, `reachableSinks`, `flags`)
   and `windows.<w>.preload.attestation` (`digest`, `mainDigest`, `sites`, `acknowledgedBy`); non-`file:`
   `allow` entries as vetted URL scopes and the `file:` allow forms of rule A″ (W3 #1311 B-12); all
   under #541's manifest ownership. *r17, window identity:* [#1307 comment 6546139287](https://github.com/gyldlab/keld/pull/1307#issuecomment-6546139287), decision 1, rejects r16's `title` selector, so r16's
   questions about it are withdrawn and §4.8 **Window identity** carries W1's proposal, the creation site. It asks:
   of the #541/#1191 owners, the grammar and reader of `windows.<w>.sites[]` (each row: the site's root-relative
   file, line and column, and that file's per-file SHA-256) inside #541's 64 KiB manifest, and whether a creation
   site recorded there is the binding the approved amendment requires ("The host binds a configured window key to
   a WebView at creation from trusted configuration" and "A renderer cannot supply, rename, or select it", #1123
   `docs/specs/gh541-channel-grants-navigation.md:124@5728020446f3c48679bacfbfeb80f8076b44e67f`;
   `docs/specs/gh541-channel-grants-navigation.md:122@d7d6c62ff987b7342198790d7f595aa77fe6855a`); and whether an entry name
   may hold any text, since AC-1 sets no key grammar. Of GH-531 (F02-T4): the `site` field (§8). Of W3: rule 2's
   "no URL, title or page input selects it" (#1311 `17bc89fb` `docs/specs/gh1185-windows-file-origin.md:1551@17bc89fb1b43c32ec401f78e23c7a7c269f5b3ad`) needs
   no rewording, because a creation site is none of those, and T-4's "`WindowRequest::Create` window key" (`:2230`)
   becomes the bound row. Of GH-497: the re-map rule (§10 B-10). Of KEL-19: the per-file digest's census (§10 Q-15).
   Parked here: §4.8's option (a), a Keld-only `keldWindow` literal with a (key, preload) pair check, as the explicit
   opt-in for bundled mains and for applications willing to edit their source; it needs a `webPreferences` path on
   `Create` and so criterion 40's review. Source impact: until these owners record the proposal, T2a cannot merge, every
   route-D site is UNRESOLVED with zero grants, and device cells that need a bound entry read blocked (§3
   condition 6); T-0's text and T-1 can proceed. *First action:* each owner records its part on #1307. Source check:
   those records, then AC-13's and AC-14's identity cells GREEN. Decide before T2a.

### Q-3: RESOLVED (2026-10-29): `process.contextIsolated` is `false` on Windows route D.

Electron reports the frame's `context_isolation` preference
   (`v45.1.0` [Electron v45.1.0 renderer client source](https://github.com/electron/electron/blob/v45.1.0/shell/renderer/renderer_client_base.cc#L236-L237), also bound for sandboxed
   preloads at [Electron v45.1.0 sandboxed renderer source](https://github.com/electron/electron/blob/v45.1.0/shell/renderer/electron_sandboxed_renderer_client.cc#L53)), and its
   `exposeInMainWorld` throws "contextBridge API can only be used when contextIsolation is
   enabled" when that preference is false for a window realm
   ([Electron v44.2.0 context bridge source](https://github.com/electron/electron/blob/v44.2.0/shell/renderer/api/electron_api_context_bridge.cc#L1145-L1169); at `v44.2.0` the same
   guard is [Electron v44.2.0 context-bridge source](https://github.com/electron/electron/blob/v44.2.0/lib/renderer/api/context-bridge.ts#L3-L11)). Route D has no isolation, so the r2
   recommendation (`true`) would report isolation it lacks and mislead an application that
   exposes a privileged API only when isolated. The facade reports `false` and keeps
   `exposeInMainWorld` working: accepted divergence 6 (§4.2), AC-23. Applications that fall
   back to `window.x = api` when not isolated behave the same in one realm, and `keld
   migrate` constant-folds the value so it grants only the branch actually taken (AC-23(b)).
   #1155 (`process` subset) and #1154 record it in T-1.

### Q-4: folded into B-2

(the tracker text is B-2's quoted text).

### Q-5: (ordering) UNKNOWN:

whether awaiting registration completion before `Navigate` is
   necessary on 156. Probe: 20 runs each way with the AC-1 fixture; recorded in the T-2 receipt;
   keep the await regardless.

### Q-6: (`file://` Source) — resolved to FACT by the source probes v1 and v2 (3/3 each, 156.0.4314.50):

`Source` is the full file URL including path and **follows the history
   URL** (`pushState`, `replaceState`, hash), each change preceded by
   `SourceChanged(IsNewDocument=false)`; an entry query appears in `Source`; a message posted
   immediately after `pushState` may still carry the pre-push `Source`. Decision applied:
   identity at commit by verified resource (W3's served record); per-call `Source` = scheme
   plus tuple origin (`https`) or the one parser's in-root check (`file:`) (§4.4, §4.5, AC-16,
   AC-20). Still UNKNOWN for the T-2 receipt: `IsErrorPage` for a missing
   file. Safety of the path as identity is B-6 (KEL-102), not a Source question.
