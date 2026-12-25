# GH-1184 acceptance criteria group 2

Part of: [index](index.md)
Owns: Section 3 acceptance criteria AC-4, AC-5 and AC-18

## 3. Acceptance criteria: source rows 4 to 6

### AC-4: Eligibility before epoch
- **Given:** (a) the qualified application document (the `file:` entry, loaded by a Host attempt), (b) an allowlisted-navigation remote document, (c) an error page at an allowlisted URL (`IsErrorPage == TRUE`), (d) the `about:srcdoc` error page.
- **When:** `ContentLoading` fires for each document.
- **Then:** Only (a) receives an epoch; (b)–(d) enter FailedClosed/`channels: []` with no epoch and every call from them refused.
- **Negative control:**
  - **Single fault:**
    - Skip the `IsErrorPage` check.
    - Qualify by URL-text equality instead of #1192 §4.4 resource identity.
    - Skip the `NavigationId` match.
  - **At-risk precondition:**
    - An otherwise-qualifying error-page input has a status-200 record.
    - An otherwise-qualifying same-text input has no verified identity.
    - An otherwise-qualifying input has no allowed `NavigationStarting` record for its `NavigationId`.
  - **Expected RED:**
    - An error page with a status-200 record receives an epoch.
    - A same-text input with no verified identity receives an epoch.
    - An input whose `NavigationId` no allowed `NavigationStarting` recorded receives an epoch.

Each mutant removes one term of the §4.5 mint predicate and is decided by the pure-Rust `wv2_epoch_mint_predicate` (§7), which feeds an otherwise-qualifying input. On device no cell isolates one term (rule not exercised there; the device cells are defence in depth): for a `file:` document W3's served-record credit already requires an allowed, nonce-attributed `NavigationId`,
`served.status == 200` and `!IsErrorPage` (#1311 `1db53482` §4.4), and (b)–(d) have no verified identity at all.

### AC-5: Source rule (per call)
- **Given:** A message carrying the **current, valid epoch** (stolen by a same-process script).
- **When:** The message arrives with a `Source` that (a) has a scheme other than the committed document's: `about:srcdoc` (the error page — E5 `p1-exec-b.json` 5/5: its `Source` **is** the string `about:srcdoc` and the bridge ran there), `about:blank`, `data:`, `blob:null/…` or `chrome-error://…`; (b) for an `https` application, a different tuple origin
  (`https://evil.example/…`); (c) for a `file:` application, an empty host but a path **outside** the verified package root (crafted `file:///…/outside/x.html` document that obtained the nonce); (d) for a `file:` application, a non-empty host: UNC `file://server/share/…` on
  device; `file://localhost/…` as a pure-Rust vector only (Chromium likely strips `localhost`, so it may be unreachable on device).
- **Then:** In the pure-Rust golden vectors against the one parser, each fed the current epoch on the top-level event, each case is refused by the Source rule alone; zero effects. Controls admitted: the committed document's in-root path; a mixed-case or percent-encoded spelling of an in-root path (`file:///D:/APP/INDEX.HTML`, `…/index%2Ehtml` —
  one identity class under the parser); and, for an admitted root `D:/Keld Test/Ünï/`, Chromium's canonical `file:///D:/Keld%20Test/%C3%9Cn%C3%AF/index.html`; on device each control is a document the Host loaded at that spelling, calling with its own current epoch. On device the negative cases cannot isolate the rule: a top-level document other
  than the qualified one has had the epoch revoked by its own `ContentLoading` (§4.5), so the `about:srcdoc` error page and an allowlisted remote document are refused earlier (`NoDocument`, defence in depth), and out-of-root, UNC and `about:blank` documents cannot commit under rule A″ and W3's serving; the cross-document race in which a foreign
  `Source` could carry the current epoch is §10 B-7's. These controls test the per-call rule alone; which documents get the preload and an epoch is AC-25.
- **Negative control:**
  - **Single fault:**
    - Replace `file_url_root_relative` with a comparison of serialised origins (`"null" == "null"`), keeping the `scheme == file` half
    - Replace it with a comparison of `Url::origin()` values.
    - Keep only the `scheme == file` half of the rule.
    - Compare components case-sensitively.
    - Decide membership with the arch 03 §2 byte matcher (`path_in_scope`) against the root's spelling.
  - **At-risk precondition:**
    - The source's pure-Rust cases (c) and (d) exercise the Source rule alone.
    - The source's valid `file:` controls exercise the Source rule alone.
    - The source's pure-Rust case (c) exercises the Source rule alone.
    - The source's mixed-case valid path control exercises the Source rule alone.
    - The source's percent-encoded non-ASCII valid path control exercises the Source rule alone.
  - **Expected RED:**
    - Cases (c) and (d) are admitted (the scheme half still refuses (a)).
    - Every `file:` control is refused, because `file:` origins are opaque and unique (`url` 2.5.8, the workspace's locked version: `origin.rs` L33, doc-test `lib.rs` L852–866).
    - Case (c) is admitted.
    - The mixed-case control is refused.
    - The percent-encoded non-ASCII control is refused.

Exactly one rule decides each case.

### AC-18: Host-identifiable load
- **Given:** The fixture uses `onLoss: close` and compares the string-loaded application with the same application at the verified URL.
- **When:** The application loads via `NavigateToString` instead of the verified URL (HTML navigation at `crates/keld-wv/src/webview2/mod.rs:3654@457a9c3b37f71179f167bd1f8c706c461cc4c479`).
- **Then:** `ContentLoading` reports `Source = about:blank` (source probe 3/3); the eligibility rule mints **no** epoch, and the bridge's `bind` from that document is refused with zero buffered work, zero nonce and zero authority (Host `bound`-post counter 0); every bridge call from that document is refused not-ready, and §4.5's "rule not
  satisfied" row FailedCloses it and applies `onLoss`, which this fixture sets to `close` (the window closes with a typed error; the startup deadline of §4.4 starts only when a document qualifies, so this fixture ends through `onLoss`, not that deadline). Loaded from the verified URL, the same application receives an epoch.
- **Negative control:**
  - **Single fault:**
    - Qualify an `about:blank` document because the Host "knows" it just loaded the app string
  - **At-risk precondition:**
    - The string-loaded document reports `Source = about:blank`; its bridge issues `bind`.
  - **Expected RED:**
    - The string-loaded document's `bind` is answered with a `bound` (Host `bound`-post counter 1).

Why it matters: an attacker-reached `about:blank` (E5 trigger a control, measured with the veto off) would be indistinguishable from it; rule A″ cancels that navigation on this fixture, so it is not the observable.
