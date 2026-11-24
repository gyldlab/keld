# GH1184 B2 — public original BrowserWindow API fixture preparation

STATUS: SOURCE-ONLY PREPARATION / NEW PACKED PROVIDER GATE OPEN.

The previous test-only packed original request PASS is commit
26ce93e4a45214da4cb3dc3575de6448f4c8d53d. Its independently
qualified old electron, @keld/api and @keld/kipc provider tree
fingerprints MUST NOT be changed or relabeled.

The separate SDK source commit a3f70d52a2ae7f199106f4b4a6d59513bc8abc51
implements the public new BrowserWindow with webPreferences.preload and
additionalArguments (selected CreateWithPreload), and win.loadURL(url)
which settles only on the Host's correlated native Loaded. Its Electron
tests passed independently in W6's source lane; this alone does not
qualify newly packed JavaScript.

## Test-only role transformer

graph_contract/tests/public_original_request.rs starts with the
existing packed W6 original-request role. It refuses if the original
ROUTE_WINDOW control source is absent or duplicated. Only that
out-of-band fixture driver is changed: its actual Bun application now
uses BrowserWindow constructor and loadURL, never invokeWindow
directly, and responds to ROUTE_PUBLIC_WINDOW. The unchanged original
page/preload still executes request -> rendererReq -> Bun ipcMain ->
mainResp -> page callback. The role explicitly checks:

- Missing preload rejects locally with zero created Host Windows.
- Wrong selected file: document rejects with typed Host error without
  changing the current document generation.
- loadURL empty string rejects locally without navigating.
- A forged public did-finish-load event cannot fulfill the Promise.
- The valid selected URL fulfills only after actual correlated Loaded.
- Existing foreign-document/foreign-view, malformed reply, ungranted
  topic, WM_CLOSE dirty veto, terminal/release and cleanup logic remain.

tools/gh1184_b2_public_sdk_source_check.mjs parses the exact Rust
TypeScript-handler literal using Bun's transpiler and confirms an
invalid-syntax mutant fails. This is NOT an execution of new packed SDK
or the real original WebView2 window.

## Required next owner action and engineering seam

W6's inspected frozen-stage-provider-fingerprint.json has kind
W6_UNPACKED_PROVIDER_MEASUREMENT_NOT_APPROVAL, while its
frozen-archive-lock-receipt.json has kind
W6_EXISTING_FROZEN_PACKED_LOCK_CONSISTENCY_NOT_AUTHORITY.
Neither authorizes a new a3f70d52 packed-provider qualification.
The newer W6 PRIME-a3f70d52-PACK-SCOPE.json authorizes only canonical
PACK preparation; independent W3 stage review, compiled Core provider
selection and new Host/CLI image qualification are expressly NOT CLAIMED.
W6-K10-SDK-REQUALIFICATION-HANDOFF.txt confirms no new tarball, stage,
installed provider root or exact reviewed new tree digests have been
produced yet. This fixture therefore cannot enter physical public mode.

Before physical new-public-SDK mode, the accountable W6 provider owner
must independently publish and review:
1. Exact new packed node_modules root and canonical producer, source
   commit, package/lock/archive provenance and immutable NEW three-tree
   fingerprints (including new Electron implementation).
2. Approved Host/BOOT8 graph/provider distribution authority, separate
   from the old B2 test fixture. Do not derive expected hashes from
   the runtime's own observed tree.
3. Connect this transformed role under a DISTINCT public SDK selector
   and ROUTE_PUBLIC_WINDOW native controller branch. The controller must
   check actual Created WindowRef, committed current native Source and
   Runtime role, correlated Loaded, and all five b2_public_* reports.
4. Physical wrong-URL/no-effect or early-settlement RED mutation and
   restored positive result, native EventReleased, terminal cleanup and
   no-descendant census.

DO NOT activate this candidate using old SHA pins or the measured
unreviewed W6 fingerprint. W1 exclusive foreground-UI handoff is also
required. No installer/signing, protected Guard/permission, wire or
production runtime change is included. KELD-CORE-037 remains.
The old 26ce93e4 physical PASS stays separate and unchanged.

## Focused no-UI checks on K10 Ramani

    cargo test -p keld-core --features native-renderer-acceptance --lib public_role -- --nocapture --test-threads=1
    bun tools/gh1184_b2_public_sdk_source_check.mjs

These tests are preparatory. Their PASS must never be described as
public SDK native acceptance.
