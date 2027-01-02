# GH-1184 acceptance criteria group 3

Part of: [index](index.md)
Owns: Section 3 acceptance criteria AC-6 through AC-8

## 3. Acceptance criteria: source rows 7 to 9

### AC-6: Epoch nonce
- **Given:** Same-origin document A2 follows document A (A2 is the application's `loadURL` of the entry, a Host attempt: W3 refuses a `file:` `reload()` until its #1311 Q-22 (c) and cancels a page reload under #1311 B-19).
- **When:** The Host test hook replays a message from the previous document A after A2's `ContentLoading`; or a nonce is not byte-equal to the current one.
- **Then:** Refused; zero effects; the new document receives its own epoch only in the `bound` that answers its verified `bind` (AC-29). E5's 24/24 per variant (12 trials × 2 documents) measured the earlier push at `ContentLoading`: feasibility only, not evidence for that order. Natural late delivery is a separate gate (§10 B-7).
- **Negative control:**
  - **Single fault:**
    - Admit by `Source` + generation only
  - **At-risk precondition:**
    - The source's same-origin A→A2 fixture exercises the previous-document case after A2's `ContentLoading`.
  - **Expected RED:**
    - The same-origin A→A2 replay is admitted (tracker negative control (d), AC-22).

### AC-7: Not-ready refusal
- **Given:** The document's epoch has not arrived. The AC-26 recorder confirms each counted call preceded `bound`'s arrival; the at-risk count must be above 0.
- **When:** A page calls an exposed method (T-4) or `window.keld.invoke` (T-2).
- **Then:** Void APIs return `undefined` and emit one typed local diagnostic (#1154 §4.7's policy, renderer-local on route D, divergence 11; the bridge's typed local error never reaches the page as a throw), `invoke` rejects with the typed not-ready error, **nothing is queued or replayed**; a call after the epoch succeeds.
- **Negative control:**
  - **Single fault:**
    - Buffer and flush on epoch
  - **At-risk precondition:**
    - The at-risk count must be above 0.
  - **Expected RED:**
    - The early call produces a late Bun entry.

### AC-8: Renderer-side epoch check (**correctness guard, not a security control**)
- **Given:** Document B (e₂) has committed.
- **When:** A test hook posts a reply/event stamped with epoch e₁ through `PostWebMessageAsString`, bypassing §4.4 rule 1, which would otherwise drop it (AC-21), as the E5 variant harness did.
- **Then:** The bridge drops it (and drops anything received before its own epoch); B's facade listeners never fire. This keeps stale replies away from B's facade callbacks; it protects nothing from a hostile page, whose own raw `chrome.webview` `message` listener sees every post (AC-21 is the security control).
- **Negative control:**
  - **Single fault:**
    - Remove the bridge's stamp check
  - **At-risk precondition:**
    - The source's Given/When conditions exercise the renderer-side correctness guard after document B committed.
  - **Expected RED:**
    - The stale post is delivered to B's facade listener.
