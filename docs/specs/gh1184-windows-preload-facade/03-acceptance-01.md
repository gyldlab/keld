# GH-1184 acceptance criteria group 1

Part of: [index](index.md)
Owns: Section 3 standing conditions and AC-1 through AC-3

## 3. Acceptance criteria: source rows 1 to 3

### Standing conditions for every acceptance criterion

Each negative control changes exactly one rule; a row that lists several runs them as
independent single-fault mutants, each in its own process. "Zero effects" = independent
counters on the app-link writer, the Bun handler and the Host audit log read 0.

Six standing conditions apply to every row (r10 sweep; (4) r15; (5) and (6) r17). (1) T-2's bridge is floor-only (§6):
in T-2 every call a row calls granted is the KEL-142 floor `invoke` on Echo channel `1`,
"reaches Bun" means one Echo handler entry, and the `el:` forms of the same cells run from
T-3/T-4 on. (2) W3 cancels every page-initiated top-level `file:` navigation at +0 until its #1311 Q-27
passes (#1311 B-19, #1311 `1db53482` §4.6 rule 2) and admits a Host `file:` attempt only in its
header-proven mode (#1311 Q-22 (a), #1311 B-18): a `file:` document in these rows is loaded by a Host
attempt (the application's `loadURL`) unless the row says otherwise, and a cell that needs a
page-initiated `file:` commit reads blocked, never pass, until W3 #1311 Q-27. (3) Every Host test hook
named here (a replayed message, a stamped post, a reply latch's release signal, a held Host
post (`bound` or `event`), a suppressed `route-state`, a held queued admission, a process termination, W3's #1311 AC-31 budget barrier) is a debug-only `profile-test-hooks` fixture (`keld-wv` `Cargo.toml` features;
`crates/keld-wv/src/lib.rs:12-13` refuses that feature in release builds; `keld-core` forwards it, its
`crates/keld-core/Cargo.toml:13`), the class W2 #1280 D-16 uses; no new hook
class. (4) A raw post's sequence number is above its form's watermark unless the row says otherwise:
a reused or lower one stops at §4.4 step 3a, before the rule the row tests. (5) A Host post counter counts
handoffs to `PostWebMessageAsString`, never deliveries. Microsoft: "The message is delivered asynchronously. If a
navigation occurs before the message is posted to the page, the message is discarded" (`PostWebMessageAsJson`,
which `PostWebMessageAsString` "behaves in exactly the same manner as", [`ICoreWebView2` at
1.0.4191.47](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2?view=webview2-1.0.4191.47), retrieved 2026-10-31),
so a successful post is not proof that a page listener ran: every "receives", "sees" or "gets" observable is
counted by the AC-26 recorder or the page's raw listener. (6) Until §10 Q-2's owners record §4.8's identity
proposal, every view binds no entry (§4.8 **Window identity**): a device cell that needs a non-empty
`windows.<w>` entry bound to a view (an `el:` grant, a preload digest, a navigation allowlist) reads blocked on
§10 Q-2, never pass, and its pure-Rust half runs over a stub binding; cells on the floor `invoke` and on
zero-grant refusals run.

Original flat-source table header (published L271; retained L271):

`| ID | Given / when | Pass observable | Negative control (one fault → RED) |`

### AC-1: First-inline floor
- **Given:** A compat window.
- **When:** The window navigates to the qualified application entry.
- **Then:** The first inline page script observes `window.keld.invoke` and the preload's exposed keys, frozen, in the top document (T-2 checks `window.keld.invoke`; the exposed keys need T-4's wrapper and are checked there). The first-inline controls for equivalent spellings (`index%2Ehtml`, `INDEX.HTML`, a non-ASCII case variant), a non-entry
  in-root page, a missing in-root file and an in-root junction (AC-25 (f)/(h)) and a remote document are AC-25.
- **Negative control:**
  - **Single fault:**
    - Install the facade from `DOMContentLoaded` via `ExecuteScript` instead of the document-created registration
  - **At-risk precondition:**
    - A compat window navigates to the qualified application entry. The first inline script checks the facade.
  - **Expected RED:**
    - The first inline script sees nothing.

Whether awaiting the registration completion before `Navigate` is necessary is UNKNOWN, §10 Q-5; it is not an AC.

### AC-2: Bridge is not a boundary (r16: the `bind` half T-2, `send` T-3, `consumed` T-4)
- **Given:** A hostile page. The held-post hook holds `bound` until the first inline script has finished poisoning, so the bridge's parse runs on the poisoned page.
- **When:** The page poisons `JSON.parse`, `JSON.stringify`, `Object.prototype.toJSON`, `Array.prototype`, `Map.prototype`, `chrome.webview.postMessage`, redefines the exposed key (once T-4's facade exists), then calls granted and ungranted channels, each raw `send` posted after the previous one's `send-result`, so #540's one `send` record
  never refuses it first. From T-4 a Bun fixture's `Deliver` on `a` reaches a preload listener after the poison.
- **Then:** Host admits or refuses exactly as for a clean page; the page gains no channel it lacked. The poison does not stop the bridge (§4.3 Intrinsics): its `bind` is answered, `bound` sets its epoch and a floor `invoke` then resolves; from T-4 the `event` reaches the listener once and the bridge's `consumed` releases the record once.
- **Negative control:**
  - **Single fault:**
    - Remove the Host literal-grant step, keep the bridge
    - Parse in `wire.inbound` through the global `JSON.parse`.
    - Build `consumed` through the global `JSON.stringify`.
    - Read listeners through the page-reachable `Map.prototype.get`.
  - **At-risk precondition:**
    - The source AC-2 Given/When conditions exercise granted and ungranted channels.
    - The source AC-2 Given conditions hold `bound` until the page finishes poisoning the relevant intrinsics.
    - The source AC-2 Given/When conditions deliver an event after the poison and require one `consumed` release.
    - The source AC-2 Given/When conditions deliver an event to a preload listener after the poison.
  - **Expected RED:**
    - Ungranted channel reaches Bun (tracker negative control (c), AC-22).
    - `bound` is never accepted, the epoch stays null and the floor `invoke` rejects not-ready.
    - The Host refuses the envelope and the release counter stays 0.
    - The listener never runs and the bridge reports `no-listener`.

### AC-3: Top-level event only
- **Given:** An iframe whose `src` is **the verified application entry URL itself** (the same URL, inside the package root) receives the current nonce from the top document's page script by `window.postMessage`.
- **When:** The iframe posts a well-formed v2 `invoke` on Echo channel `1` through its **own** `chrome.webview`.
- **Then:** Every per-call rule except the event rule is satisfied; it arrives only on `ICoreWebView2Frame2::WebMessageReceived`, which this slice does not register; zero effects. A control: the top document posts the same envelope and it is admitted.
- **Negative control:**
  - **Single fault:**
    - Register the admission handler on `Frame2` too
  - **At-risk precondition:**
    - The source AC-3 Given/When conditions hold. Every per-call rule except the event rule is satisfied.
  - **Expected RED:**
    - The iframe post reaches the Echo handler (only the event rule stood between it and the effect).

Reading `top` directly is INFERRED to throw `SecurityError` between `file:` documents, whose origins Chromium is INFERRED to make opaque; the receipt records it.
