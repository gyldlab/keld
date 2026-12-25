# GH-1184 acceptance criteria group 4

Part of: [index](index.md)
Owns: Section 3 acceptance criteria AC-9 through AC-11

## 3. Acceptance criteria: source rows 10 to 12

### AC-9: Literal grant
- **Given:** Current document, matching epoch, channel `c` without `el:c` in `windows.<w>.channels`, on a route-D window
- **When:** The window makes the channel call; separately, T-5 generates the report for that window.
- **Then:** Exactly #1191 AC-5, unchanged for route D: `DenyReason::ChannelForbidden`, code `KELD-GUARD003`, kind `channel_forbidden`, fix text "Add `el:c` to this principal's channels list in keld.permissions.jsonc." and the unchanged `CallError { code, message }`, whose bytes equal `keld-guard`'s rendering for the same channel (#1191 `4f246a75`
  `docs/specs/gh552-exact-channel-grants-guard.md:48@4f246a7501b87e15b569d60debabac18944bb15d` (AC-5) and `:140`; `keld-guard` `crates/keld-guard/src/lib.rs:392-394`, asserted at `crates/keld-guard/tests/acl.rs:562-574`, at `457a9c3b`); zero app-link writes and zero Bun entries; a granted neighbour produces one Bun entry. Separately (T-5), `keld migrate`'s report for that
  window says its grants are generated and that
  changing them means re-running `keld migrate`, not hand-editing `windows.<w>.channels` (§4.8 rule 3).
- **Negative control:**
  - **Single fault:**
    - Prefix/case-fold match
    - Put the route-D guidance (`re-run keld migrate`) into the `KELD-GUARD003` fix text.
    - Drop the regeneration line from the migrate report.
  - **At-risk precondition:**
    - The literal-match vectors in #1191 `G552-P04-literal` exercise the grant check.
    - The denied-channel fixture checks the unchanged Guard error bytes.
    - T-5 generates the report checked by the report golden.
  - **Expected RED:**
    - `el:cX`/`EL:c` admitted.
    - The `CallError` bytes differ from `keld-guard`'s.
    - The report golden lacks the regeneration line.

### AC-10: Navigation policy (rule A″)
- **Given:** For policy selection, use two windows whose `w` bind different allowlists, an `https` target on the first allowlist only, and a window whose `w` has no entry.
- **When:** Exercise each E5 trigger (a, c, d, e1, f2, i, j, k, l, m, n) to an `about:` form and to an off-allowlist `https:` URL. With an allowlist whose only `file:` form is the literal `index.html` with no query, exercise a page navigation to another in-root `file:` document and a page link to `index.html?x=1`. With an allowlist whose only `file:` form is the
  literal `p.html?mode=a`, exercise page links to `p.html?mode=A`, `p.html?` and `p.html` (empty and absent query differ). Separately exercise top-level navigations to `data:`, `blob:` and `javascript:` URIs in lower and upper case (**not yet run on device**).
- **Then:** Every page-initiated top-level `NavigationStarting` whose target is off the window's allowlist under rule A″ (for `file:`, decided on the parser's components with keld-guard's one component equality, and on the query: a parser failure, or a target that matches no `file:` allow form, is off-allowlist) has `Cancel` set at generation +0,
  and the application document and its IPC survive (E5: 5/5 veto per arm, 0/3 control, per trigger, including uppercase `ABOUT:BLANK`). On-allowlist navigations proceed (+1 only at commit); a page-initiated `file:` target is off-allowlist under W3 #1311 B-19 until W3 #1311 Q-27, so its on-allowlist cells read blocked until then. For `javascript:`, whether
  WebView2 raises `NavigationStarting` at all is UNKNOWN; if it does not, the script runs in the current document with that document's authority only, and the T-2 receipt records which. Policy selection: each window decides by its own `w`'s allowlist, and the window with no entry cancels every page-initiated target at +0 (W3 #1311 AC-8 (o) owns the value, this cell
  the selection).
- **Negative control:**
  - **Single fault:**
    - Replace the allowlist with an exact denylist `["about:blank"]`
    - Treat in-root membership as sufficient (proceed whenever `file_url_root_relative` succeeds)
    - Cut the query before page-initiated matching
    - Fold the query through the component equality
    - Select the policy by anything but the Host's `w` binding (the first entry)
  - **At-risk precondition:**
    - The E5 about-form navigation fixture exercises the allowlist decision.
    - The literal-only file allowlist fixture includes the non-entry target.
    - The entry-with-query fixture exercises query matching.
    - The query-case fixture exercises component equality and query matching.
    - The two-window fixture exercises different policy bindings.
  - **Expected RED:**
    - triggers k (`about:blank?`), m (`about:blank#keld`) and n (`about:blank#blocked`) replace the document → RED
    - the in-root non-entry navigation proceeds under that literal-only allowlist → RED
    - the entry-with-query link replaces the document → RED
    - the `p.html?mode=A` link proceeds → RED
    - the second window's off-allowlist target proceeds → RED.

The three `file:` mutants are device-level rule not exercised while W3 #1311 B-19 cancels every page-initiated `file:` target first; the same single faults run in W3's pure `guard_navigation_allow_forms` (#1311 `1db53482` §7, "Independent of B19's device-level cancel"), the entrypoint T-2 consumes; the `about:` mutant flips on device.

### AC-11: Runtime flag untouched
- **Given:** Any build
- **When:** Inspect the runtime configuration and run AC-10's about:blank control.
- **Then:** `AdditionalBrowserArguments` stays empty; no `--disable-features` naming `msWebView2CancellableAboutNavigations`; cancellable `about:` navigation is never disabled.
- **Negative control:**
  - **Single fault:**
    - Add the flag
  - **At-risk precondition:**
    - AC-10's about:blank control exercises the configured navigation behavior.
  - **Expected RED:**
    - AC-10's `about:blank` control replaces the document.
