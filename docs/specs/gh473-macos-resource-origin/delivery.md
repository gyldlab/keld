# GH473 delivery and evidence

Part of: [index](index.md)
Owns: Tasks, validation plan, performance and owner decisions

## 6. Tasks

### T-1: Obtain exact owner decisions

- **Blocked by:** none

exact architecture/security approval of this origin/root/CSP contract;
resolve §10 with the existing owners and amend GH473/GH499 acceptance explicitly.

### T-2: Deliver the guarded resource slice

- **Blocked by:** T-1

one separately claimed resource slice consumes verified source/policy
and GH542 load/document contexts, installs the guarded native response path,
and passes original-renderer, pre-callback native-ingress and independent
resource controls. The native request-entry gate must precede Wry's eager
body/URL/header conversion; a response-only integration cannot satisfy T-2.

### T-3: Exercise the original bridge request

- **Blocked by:** T-2

existing preload/IPC owners compose the real original request through
final Guard, Bun and same-document reply; run revoked/foreign no-effect controls
and the separately pinned GH470 Electron oracle.

No full Wry removal, cross-platform port, benchmark campaign or feature expansion
is added to these tasks. Future tickets must not block T-1 through T-3 merely by existing.

## 7. Test plan & evidence

R01/R03: profile/source admission tests plus real native committed URL and the
unchanged original sender predicate as a counterexample. R02: actual unchanged
pinned renderer, authentic XHR status/body hash/caller stack and original preload
send; controls deny the resource and remove the HTTP status independently.
R04/R05: real temporary nonsecret marker files and per-request-type native
delivery counters, healthy same-view counterweights and one-site physical
mutations. R06/R07: two windows, verified-policy variation, early CSP observation,
actual parser effects and a wasm compile witness. R08–R11: actual native
load/commit/cancel/destroy/recovery events with held response completion, exact
reservation accounting and healthy follow-up. R12: actual Keld/Guard/Bun product
run with an independent final-effect observer, not test-stub traffic.
R13: exercise the actual native scheme-task entry, not only the application's
public callback. Independently instrument adapter-owned body reads, URL/header
copies, reservations and queue retention before that callback. Cover GET
without body, unsupported methods with a large body and with a body stream,
oversized URL/header metadata, each approved max/max+1 and aggregate limit,
cancellation and a healthy follow-up GET. Reject unsupported body-bearing
requests without reading their bodies. Mutate only the gate placement to
after Wry's eager conversion; the pre-callback work oracle must fail. These
native tests remain planned/unrun; documentation edits do not qualify R13.

Reuse retained probe receipts without rewriting them. The earlier boundary
verifier failure from a late CSP listener stays preserved; corrected observation
is not permission to loosen the oracle. No sleeps synchronize tests. Deadlines
are failure bounds, not assertions that blocked OS work was cancelled.

## 9. Perf impact

No measured performance claim. Both adapter routes use Apple's WebKit. Native
bindings give integration ownership, not an automatic rendering speedup. Resource
buffering, queue delay, copies and cancellation retention require bounded product
accounting; comparative Wry-versus-direct performance work is parked until after
the real draw.io Host/Bun milestone and matched security/functional conformance.

## 10. Open questions, blockers & unknowns

### B-1: Record the required owner decisions

- **Status:** open
- **Owner:** The GH473 decision owners listed below.
- **Impact:** The draft remains unapproved. Do not merge or implement it.
- **Check:** Record the exact disposition of each decision below.

1. **GH473/GH499 + architecture/security owner:** approve or reject the single
   disclosed custom-origin migration and the disposable initial-document scope.
   Native-destination direction alone does not settle this compatibility change.
2. **GH471 + GH473:** reconcile the fixed host scheme registration and admitted
   entry descriptor with the existing scheme table; do not create a second owner.
3. **KEL-102/GH552/GH594 shared policy owner + GH473:** approve the exact selector-to-
   resolved-CSP representation and offline candidate, without silently changing
   `default` or borrowing app-process network policy.
4. **GH542 + GH473:** approve the initial native-attempt-to-committed-document
   association for in-flight resource responses; preserve its one checked mint
   and do not invent precommit IPC authority.
5. **Source-admission/filesystem/Host worker owners + GH473:** name the concrete
   verified-byte source, retained walker, bounded I/O executor and corpus-derived
   resource limits, including pre-copy URL/header and aggregate native-ingress
   budgets. Test pins and an arbitrary mutable directory are insufficient.
6. **GH473 native adapter/security owner:** select the exact pre-conversion
   request-entry gate and review its native/unsafe/task-lifetime seam. The public
   Wry callback cannot be selected unchanged as bounded intake. Record actual
   native R13 controls before claiming the adapter qualified; no broader backend
   replacement is a prerequisite.

These are bounded owner decisions, not reasons to repeat the whole investigation.
This draft stays unapproved until they have exact recorded dispositions. The
first observable product completion remains R02 **and** R12, not this document.

### Current-documentation receipt

Retrieved/checked on **2026-10-25 UTC**. This is source/provenance documentation,
not a new native run. The GH415 fixture applicability is **macOS 26.5.1,
build 25F80, arm64; Apple WebKit 21624.2.5.11.4; Swift 6.2.3**. Its exact Xcode/
SDK build was not recorded in the cited receipt; no SDK identity or exact match
between open-source WebKit and the installed Apple binary is inferred. Future
native R14/R15 receipts must include the actual SDK/Xcode and OS/WebKit versions.

| Source / immutable version where available | Exact supported claim and limit |
|---|---|
| [WebKit WKWebView.h](https://github.com/WebKit/WebKit/blob/f98a24d3a0de080403308f736a0ff589645fd097/Source/WebKit/UIProcess/API/Cocoa/WKWebView.h), commit `f98a24d3a0de080403308f736a0ff589645fd097`, initializer documentation | Construction copies configuration; changing the original configuration later does not configure that existing view. Source contract, not a fresh OS ordering test. |
| [WebKit WKWebViewConfiguration.h](https://github.com/WebKit/WebKit/blob/f98a24d3a0de080403308f736a0ff589645fd097/Source/WebKit/UIProcess/API/Cocoa/WKWebViewConfiguration.h), same commit, setURLSchemeHandler | Public handler registration is available from macOS 10.13/iOS 11.0 and refuses internally handled schemes. This is source API availability, not the missing exact installed SDK build. |
| [Apple configuration][apple-wkwebview-config] and [scheme registration][apple-wkwebview-scheme] | Current official discovery URLs. This pass could retrieve only the JavaScript shell, not their documentation bodies; substantive registration/copy claims use the pinned public headers above and the separately scoped native receipt. |
| [Wry native scheme handler](https://github.com/tauri-apps/wry/blob/14be44842747a62c4110bd982f61f6c1acd705c3/src/wkwebview/class/url_scheme_handler.rs), tag `wry-v0.56.1` → commit `14be44842747a62c4110bd982f61f6c1acd705c3` | Builds native HTTP response status/headers, but copies/drains request input before the public callback; §4.5's earlier gate is necessary. |
| [WebKit response conversion](https://github.com/WebKit/WebKit/blob/f98a24d3a0de080403308f736a0ff589645fd097/Source/WebCore/platform/network/cocoa/ResourceResponseCocoa.mm), commit `f98a24d3a0de080403308f736a0ff589645fd097` | Source-level native response/status distinction. It does not identify the installed Apple file-denial branch. |
| [WebKit custom-scheme change](https://github.com/WebKit/WebKit/commit/f2a07be9fb7478e9b44a6ed50a7b9f07b8c793b1), commit `f2a07be9fb7478e9b44a6ed50a7b9f07b8c793b1` (2026-09-04) | Same-custom-scheme no-CORS handling motivates receiving-view/authority checks; inclusion in the installed Apple binary is unknown. No installed vulnerability is claimed. |
| [CSP3 Working Draft 2026-09-16](https://www.w3.org/TR/2026/WD-CSP3-20260916/), §§6.1, 6.3, 6.4 and 6.8.3 | Fetch fallback and separate form/base/ancestor restrictions justify explicit directive mapping. A standards draft is not evidence of this Mac's implementation or R15 acceptance. |

**Enumerated GH415 receipt references:** [ADR comment 6395832965](https://github.com/gyldlab/keld/issues/415#issuecomment-6395832965)
records the environment above, native public-registration receipt SHA256
`6125906d674ef9a4a8e0c79388a2bbce3e4b428cd54ad0d9542ea2ba94b4c095`,
original positive JSON `e1f2e539a0ab3a2a132f0138de62b2df344b889f5e955d6021adaeedda48e70a`,
and Swift source `6e3459edad2271db77ba0aa833e34819d1d045a87e873fea3ead48b05838646d`.
[Independent replay comment 6396039842](https://github.com/gyldlab/keld/issues/415#issuecomment-6396039842)
binds summary `3183111d1c8fecc1a976cb548b7febeecf86a2ef2e1a2329a6819e4bbb89bd7a`,
early-observer Swift source `eb469954ed3a2bf1cbb443d89795164c1c6783309edd6d23a27a9c220bb7c18e`,
and corrected baseline JSON `119ec5c48641bc74d2f4edbb91d0bd717ce7ac0897f4fd6a7b6167970b9c1d4c`.
Comments are mutable reference locations; the listed content hashes bind the
reported artifacts, whose local bytes were not independently materialized here.
They prove only their reported standalone/synthetic scope, not Host/Bun or new
R14/R15 acceptance.

Context7 `/tauri-apps/wry` was queried on 2026-10-25 for discovery only;
development documentation is not pinned 0.56.1 authority. Installed WebKit
source/patch mapping, exact SDK build and precise internal file-denial branch
remain unknown. No private API, global access grant or universal impossibility
claim fills those gaps.

[apple-wkwebview-config]: https://developer.apple.com/documentation/webkit/wkwebviewconfiguration
[apple-wkwebview-scheme]: https://developer.apple.com/documentation/webkit/wkwebviewconfiguration/seturlschemehandler(_:forurlscheme:)
