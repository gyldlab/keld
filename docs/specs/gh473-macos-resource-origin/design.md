# GH473 design and boundaries

Part of: [index](index.md)
Owns: Native design and integration limits

## 4. Design

### 4.1 Ownership and first-principles boundaries

| Owner | Input → output; independent failure |
|---|---|
| GH499/source-admission owner | Explicitly admitted source closure → retained source object; a path/hash supplied by the page is not package authentication |
| GH473 resource owner | Source object + bounded path + native view/load context → response bytes; delivery cannot create an IPC principal |
| KEL-102/GH552 shared policy owner | Single verified manifest snapshot + Host-bound window selection → resolved immutable window policy; no second decoder or borrowed AppProcess grants |
| GH542 native owner | Actual native load/commit/lifetime → pending load context and current committed document stamp; no GH473 navigation counter |
| GH484/GH467 | Approved page/preload method exposure; app-world last hop alone does not authenticate earlier page intent |
| GH540/GH552/Core | Canonical bounded request + current native/role stamp + exact grant → final Bun handoff; resource success grants nothing |

The Host owns root handles and immutable policy. File reads remain Host work, not Bun code execution. The native UI executor serializes document state and response
delivery. Resource work owns its file descriptors/buffers until completion or quiescence. WebKit owns rendering and its content-process crash domain. A Bun
crash is not a WebView document replacement. These facts remain identical when the interim Wry call site is later replaced by direct native bindings.

### 4.2 Proposed origin and application migration

Register the Host-owned application resource scheme on the exact
`WKWebViewConfiguration` **before constructing its WKWebView**, then navigate
that view. Registration merely before first navigation is insufficient: the initializer copies the configuration, and later mutations do not configure the
already-created view. Keep the handler retained through native task retirement. Use a separately minted unguessable authority for each admitted
WebView document/load scope. The exact scheme spelling must reconcile with GH471's proposed host-owned scheme table before approval; no live table is claimed.
Do not copy the probe's `keld-mvp` spelling into a second registry. GH471's general Bun `protocol.handle` producer and Zettlr matrix remain next-milestone work: this
MVP needs only one owned fixed built-in resource-scheme reservation.

The descriptor binds the source snapshot, Host/WebView lifetime, native load context, admitted main entry and original query. The authority is a locator, not
a credential, and is never sufficient to authorize another receiving WebView. Never compare generic custom `URL.origin == "null"` strings as authority.

GH499 makes one disclosed semantic adaptation with three narrow changes: keep physical `codeDir`/`codeUrl` for file behavior; load the Host-admitted resource
entry with original query; validate the actual sender against that entry plus native document eligibility. Renderer HTML, mxUtils, ElectronApp and preload
bytes stay unchanged. Do not call the full adapted desktop app unmodified.

Initial scope is an explicitly disposable local editor document. It makes no persistent-storage continuity promise across replacement or launch. Preserve
the existing KEL-135 dev store choice; do not silently replace the production
profile policy. Importer/exporter windows, restored documents and persistent
origin migration require separate scoped approval; they are not faked as working.

### 4.3 Backend-neutral typed input, not a new framework

The following names describe proposed private integration types, not APIs that
already exist or authority to create parallel implementations:

```rust
struct AdmittedAppResources {
    source: RetainedVerifiedCodeRoot,
    entry: HostAdmittedResourceEntry,
    policy: ResolvedWindowPolicy,
    limits: ResourceLimits,
}

// GH542 owns this context, including the distinction between initial
// pending-load resource admission and a live committed IPC document.
enum ResourceDocumentContext {
    InitialLoad(NativeAttempt),
    Committed(CurrentDocumentStamp),
}
```

Resolve these names to owning existing abstractions in the implementation PR.
No general plugin interface, new crate, public backend-switch option or duplicate
state registry is needed. Wry request/responder objects remain confined to the
macOS adapter. The future direct adapter consumes the same policy/source/lifetime
contract; it does not redefine it.

### 4.4 Initial load, commit and revocation

A resource request for the initial main document necessarily precedes its native
commit. Requiring an already committed stamp for that request creates a bootstrap
deadlock. Instead consume GH542's **existing native load attempt**, which the Host
created for this exact view, entry and source. Permit only the admitted static
source closure for that attempt; it conveys no bridge credential or IPC grant.

At a qualified native main-frame commit, GH542 associates the admitted resource
object with its one checked document generation. It must atomically associate
pending resource work with that same committed document or retire it; merely
advancing the epoch must not invalidate the new document's own in-flight assets.
The exact transition is a required GH542 review point, not a second GH473 mint.

Admit reads against the captured context. Complete file work off the UI executor
through an approved bounded Host I/O owner, never touching WK objects there.
Return to the same UI executor that owns revocation; immediately before native
response delivery revalidate captured view/lifetime/context/authority, then
respond without yielding. Retire both new requests and already accepted deferred
responses when replacement/destruction wins. Do not hold a native lock across
blocking file, Bun, socket or JavaScript work.

Wry's task UUID/stopped-task checks remain necessary, but are not document
authority. A cancelled task releases reservations only after its retained read
or callback is quiescent. Already delivered bytes cannot be recalled. `no-store`
does not prove back/forward-cache revocation; the initial scope refuses restoration
until native acceptance exists. Bun-only recovery leaves the native resource
context intact while existing IPC owners retire role-bound work.

### 4.5 Root confinement, source authenticity and resource bounds

Consume the existing source-admission path and retained root. Reuse or extract
the reviewed descriptor-relative walker only with its owner; do not call
`FsBroker` under a fictitious AppProcess identity or add renderer filesystem grants.
Existing safe in-root link semantics must be preserved if promised; escaping
links, mount boundaries and aliases fail under the owning walker. Never reopen
an unchecked path after validation. Open leaf objects nonblocking before checking
regular-file type so a FIFO cannot block before rejection.

Parse delivered URL components once. Match exact scheme/authority/method and
reject unsupported credentials/ports, malformed escapes, encoded separators,
NUL, backslash, double-decoding ambiguity and escaping components. Browser URL
normalization may remove source-text dot segments before the handler; acceptance
must prove final path confinement rather than claim observation of original text.
Keep entry query semantics separate from filesystem lookup; no query selects a
different root, principal, policy or arbitrary file.

**Native ingress precedes the application callback.** In pinned Wry 0.56.1,
`start_task` copies `HTTPBody` into a vector or drains `HTTPBodyStream`
before invoking its public custom-protocol callback; it also converts the
URL and headers first. Rejecting POST or checking a body budget inside that
callback is therefore too late to bound this work. This is a source-level
adapter limitation, not a demonstrated production exploit.

For this static-resource slice, the single native request-entry owner must
reject every method except GET, and reject any body or body stream without
copying or draining it. Before converting native URL/header values into
Host-owned strings, validate bounded native lengths and header counts, then
reserve the total permitted conversion/request footprint. Enforce individual
and aggregate URL/header byte limits, active/queued request limits and checked
size arithmetic before copying or enqueueing. Reject oversized GET metadata
by the same early gate. Do not log attacker-controlled request contents.
The budget covers Keld/adapter-owned work and copies; it does not claim to
bound WebKit's internal request construction or renderer heap.

The resource implementation must name **one** gated native entry in
`keld-wv` and demonstrate that no eager Wry body/metadata conversion bypasses
it. The unmodified public callback is not a qualified implementation.
If its existing native seam cannot put this gate before conversion, the
owner must select and separately review the smallest native handler/adapter
change before enabling the scheme, preserving one scheme owner, one native
task/cancellation registry and GH542's document authority. A response-only
wrapper or downstream quota does not close R13. No fork, general Wry
replacement or second resource loader is authorized by this draft; the
broader #1193/#1194 programs remain parked.

Limits are a reviewed Host input: native URL/header bytes and counts,
request conversion/retention, maximum asset bytes, total retained bytes,
in-flight reads, queued requests, path/components and cancellation retention.
All reservations count until actually released. The existing probe's 16 MiB
single-file cap is **test evidence, not a production budget**. Before approval,
the implementation owner must census the pinned required source closure and
record concrete limits and the existing Host worker/queue used; no unbounded
worker per request or hidden retired queue is allowed. Synchronous OS read
cancellation is cooperative; no unsupported hard I/O deadline is promised.

A retained directory handle proves confinement, not immutable package bytes.
The admitted resource must remain tied to the authenticated/verified source
snapshot through the owner's same-object/byte-verification contract. Local
unpinned directory content or test SHA256 values alone do not authenticate a
production package or prove hostile same-UID containment in Legacy.

### 4.6 Response and CSP policy

Return actual status 200 and correct MIME/length for an admitted complete regular
asset. Use `Cache-Control: no-store`; no redirects, dynamic execution or general
network proxy. Fail closed with bounded diagnostics and zero forbidden content.
An error response may expose a fixed generic error body, never outside-file bytes.

The main response receives CSP **before parsing**. Wry 0.56.1's native
HTTP-response conversion may be reused only after §4.5's pre-conversion
native ingress gate is qualified. A focused direct WKURLSchemeHandler in the
same resource owner is an alternative if the existing seam cannot supply that
gate; its exact native/unsafe/cancellation change needs independent review.
Do not insert a late meta policy or modify XHR status in JavaScript.

**One policy source:** the verified manifest selects `windows.<key>.web.csp`.
Preserve the existing selector grammar until its owner approves an amendment.
The shared policy owner resolves it once to a typed immutable policy; GH473 only
renders that policy for the admitted resource identity. There is no second raw
header field, fallback draw.io string, runtime `app.net` projection or page-selected
policy. GH473 must coordinate this extension with KEL-102/GH552 and GH594; the
channel-only draft does not implement it, and GH594's proposed camera/microphone
vocabulary otherwise conflicts with `csp`. The narrow shared-schema decision must
accept a valid CSP selector as policy metadata while still rejecting unknown
capability `web.hid` and malformed/unknown selectors. Neither the whole GH594
media implementation nor a second parser is needed to resolve this distinction.

For the offline first-request scope, propose an effective policy that permits
only admitted local scripts/connects/images/media/fonts, necessary data images/
fonts and inline styles, plus `wasm-unsafe-eval`; no remote origins, inline
scripts, object, frame or form destinations. This is a candidate resolved policy,
not a global redefinition of `default`. The generator/shared owner must approve
its representation.

**Exact candidate header mapping (proposed, not a new native receipt).** Let
`RESOURCE_ORIGIN` be the validated serialized scheme/authority of this admitted
document, rendered from typed Host policy without page input, wildcards, a
scheme-wide source, or a `'self'` substitution. It is a placeholder below, never
literal header text. The one policy renderer emits:

```text
default-src 'none'; script-src RESOURCE_ORIGIN 'wasm-unsafe-eval'; connect-src RESOURCE_ORIGIN; img-src RESOURCE_ORIGIN data:; media-src RESOURCE_ORIGIN; font-src RESOURCE_ORIGIN data:; style-src RESOURCE_ORIGIN 'unsafe-inline'; object-src 'none'; frame-src 'none'; child-src 'none'; worker-src 'none'; form-action 'none'; base-uri 'none'; frame-ancestors 'none'
```

Absent fetch destinations remain denied by `default-src 'none'`; explicitly deny
objects and frames as above, and emit the independent `form-action`,
`base-uri` and `frame-ancestors` directives rather than assuming default-src
covers navigation or embedding. No inline script, JS `unsafe-eval`, remote
origin, worker or service-worker permission is introduced. The inline-style,
data-image/font and wasm allowances remain scoped candidates, not new globals.

R15 must check actual serialized directives and physical object/frame/form
delivery/effects with an early violation observer, paired admitted-resource
controls, and isolated mutations that do not rely on a second native/CSP gate
to hide a missing directive. Header structure alone is insufficient. These
strengthened exact-header and R14/R15 controls have **not** been run; the prior
candidate-policy hashes below qualify only the policy bytes used in those
receipts, not this newly specified mapping.

A bounded direct WKWebView test on 2026-10-25 changed only
the copied harness's response-policy constant: two native runs passed the
unchanged original-caller/XHR oracle under local-only sources. A control changing
only `script-src` to `'none'` stopped original app scripts while the original
preload observer stayed alive. Positive JSON SHA256:
`cbe9cfc6cd359fe143cbec57326e56000f601c21238473bcee7bfef9090a2258`;
summary SHA256:
`8a7b678b06edf35f8a208758a3d4e276c22b0d7ea7edd177c56e624f43742d74`.
This establishes candidate-effective-policy bootstrap feasibility only. It does
not qualify the absent manifest path, general network/OS confinement, the wasm
operation, literal-file identity or actual Keld Host/Bun. Original page meta
policy intersects the response policy and cannot widen it.

Distinct custom hosts do not replace native authority matching. The upstream
WebKit same-custom-scheme no-CORS exception is a reason to qualify native
script/image/fetch delivery, not proof that the installed engine is vulnerable.
Keep foreign frames/popups outside this first scope; WKURLSchemeTask alone is
not privileged IPC caller attestation.

### 4.7 Failure, migration and wire impact

Source/policy/admission failures refuse initial loading with existing typed
WebView/Guard error owners and useful fix guidance. Native task cancellation or
document retirement never triggers a hidden retry, fallback origin or automatic
request replay. Preserve the distinction between not-sent and already-dispatched
outcome uncertainty in the IPC owners.

No wire change or new KIPC channel is proposed. No public configuration key is
invented here. Runtime implementation affects the resource/lifetime/public API
and permission boundaries and requires exact review even though this draft only
adds prose. Persistent data migration is out of scope and is not implicit consent.

## 5. Boundaries

This draft changes only files under `docs/specs/gh473-macos-resource-origin/`. No product
source, workspace dependency, generated manifest, existing spec, PR1171/1181,
other worktree, or canonical IPC file is edited.

After approval, the smallest resource implementation belongs in
`crates/keld-wv/src/{engine.rs,media.rs,wkwebview/mod.rs}` and one focused macOS
resource module, with the guarded builder's media-permission witness preserved.
GH542 alone owns `wkwebview/macos_bridge.rs` lifecycle integration. KEL-102/GH552
own shared manifest parsing and policy selection. The existing filesystem owner
reviews any walker extraction/nonblocking-open change. GH499 owns its main
adaptation; GH484/GH467 own the callable bridge. No source ownership is acquired
by naming these future paths.
