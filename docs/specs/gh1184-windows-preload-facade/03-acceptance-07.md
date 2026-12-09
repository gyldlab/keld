# GH-1184 acceptance criteria group 7

Part of: [index](index.md)
Owns: Section 3 acceptance criteria AC-20 through AC-22

## 3. Acceptance criteria: source rows 19 to 21

### AC-20: Identity is decided at commit, not per Source string
- **Given:** After `pushState` to `?route=2#frag` the page makes a granted call
- **When:** its `Source` is `file:///…/index.html?route=2#frag` (source probe v2) — and the first call posted immediately after `pushState` may still carry the pre-push `Source` (`SourceChanged` arrived after it, 3/3)
- **Then:** Both calls are admitted: the epoch binds the committed document; the per-call Source rule checks the scheme, then the tuple origin (`https`) or empty host plus in-root path through the one parser (`file:`), never query/fragment equality.
- **Negative control:**
  - **Single fault:**
    - Compare the full `Source` URL to the committed URL
  - **At-risk precondition:**
    - The post-pushState granted-call fixture exercises Source comparison without a document change.
  - **Expected RED:**
    - the post-`pushState` call is refused → → RED Source note: .

### AC-21: Host→renderer generation check (security control)
- **Given:** Document A's granted `invoke` is admitted
- **When:** the Bun handler's reply is held until B's `ContentLoading` has been processed (deterministic test gate); B's first inline script installs a raw `chrome.webview` `message` listener that counts every post
- **Then:** The Host drops the reply because the target generation moved (§4.4 Host→renderer rule): B's raw-listener counter for posts stamped e₁ reads 0 and the Host's post counter for e₁ after B's `ContentLoading` reads 0. A reply whose target is still current is delivered once.
- **Negative control:**
  - **Single fault:**
    - Remove the Host-side generation check
  - **At-risk precondition:**
    - The deterministic hold fixture exercises the Host reply-generation check after the document transition.
  - **Expected RED:**
    - B's raw listener receives A's reply (counter ≥ 1) → → RED Source note: (tracker negative control (e), AC-22). The natural race between a post and a concurrent commit is not deterministic and is probed under §10 B-7, arm H.

### AC-22: Route-D premise mutants (the tracker negative control)
- **Given:** One hostile page, five single-fault Host or `keld migrate` builds, each in its own process: (a) the classifier treats omitted arguments as pass-through
- **When:** (b) the Host ignores the preload digest; (c) the literal-grant check is removed; (d) admission uses `Source` + generation without the nonce; (e) the Host-side generation check on Host→renderer delivery is removed
- **Then:** The unmodified baseline refuses every attempt with zero effects. Each forbidden effect is counted independently of the Host's refusal log: a Bun-side handler-entry counter keyed by channel and argument list for (a)–(d), and the page's raw `message` listener counter for (e).
- **Negative control:**
  - **Single fault:**
    - (a) baseline (with `ipcMain.on('open-file')` registered): F-C is flagged, no attestation exists, W has `channels: []`; mutant: F-C passes unflagged, W is granted `el:open-file`, and the page posts a raw v2 `send` on `open-file` carrying `'<page path>'` directly
  - **At-risk precondition:**
    - The source's case (a) F-C fixture exercises the classifier premise; cases (b)–(e) use the referenced criteria below.
  - **Expected RED:**
    - an `on('open-file')` listener entry with an argument the preload never sends → → RED Source note: (b) = AC-14's mutant; (c) = AC-2's mutant (the literal-grant step removed; AC-9's prefix/case-fold mutant is a different fault and stays in AC-9); (d) = AC-6's mutant (A→A2 replay reaches Bun); (e) = AC-21's mutant. AC-3 (top-level event),
      AC-5 (Source rule) and AC-19 (grants ⊆ reachable sinks) carry the remaining premise mutants. The bridge's epoch check (AC-8) is not one of them.
