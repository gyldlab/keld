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

## Exact W6 new staged provider and independent test-only verification

W6 has produced a canonical fresh a3f70d52 stage, separate from the
old 26ce93e4 B2 source and packaged providers:

    E:\k8-w6-pack-requalification-20261124\fresh-drawio31-a3f70d52a2ae\node_modules

Selection receipt:

    E:\k8-w6-pack-requalification-20261124\W6-NEW-A3F70D52-REQUALIFICATION-SELECTION-RECEIPT.json

Its classification is W6_A3F70D52_INDEPENDENT_PACK_STAGE_GRAPH_DATA_FOR_W3_W1_REVIEW_NOT_AUTHORITY.
It explicitly says independent_framework_grant=false and marks
compiled_core_match=false for the changed Electron package. This is
not a production Host/CLI approval or full original draw.io acceptance.

The separate W4 Python implementation
tools/gh1184_b2_new_provider_verify.py independently hashes the exact
stage package/lock/graph/config files, canonical vendor tarballs and
all three installed provider trees, comparing against FIXED public
selected-input digests. It does not rewrite W6 stage or approve
production. New selected test-only tree pins are:

- electron: 7b53619f4b2ca4ded3cb0fdf83fb1da66b390e7c347596a5c446cca375100ca8
- api: b978938157ce21de17a869446a0c643e819b4fdb63d04135aae9fd4a5a44a60b
- kipc: eb8e17c8f7283fe3309526499d95f6997feb44b452f98ee17dd9945f2cae8bd6

The old B2/production pins remain in their original fixtures.
The public SDK selected tuple is used ONLY through the separate
KELD_TEST_WINDOWS_CORE_REQUEST_PUBLIC_SDK=1 acceptance selector.

## Physical native controller proof and remaining gate

The new public SDK test-only source is staged under the existing
retained graph with the separately selected provider tuple and normal
BOOT8/Guard/Runtime admission. Its controller sends ROUTE_PUBLIC_WINDOW
to the actual Bun role, not manual raw Host Create/LoadUrl. It requires:

1. Actual public constructor -> one Created WindowRef and absence of
   any missing-preload side effect.
2. Local invalid URL refusal, real Host wrong-source refusal, and no
   premature completion from a forged did-finish-load EventEmitter.
3. Real WebView2 native original committed Source/epoch/registration,
   current authenticated role and exact correlated Loaded before the
   public Promise is reported complete.
4. The unchanged rendererReq/mainResp original page callback, stale
   foreign-view/document negatives, typed ungranted reply, WM_CLOSE
   dirty veto, one actual EventReleased, all owners joining and
   no remaining child processes.

Execution is explicitly test-only. The selected W6 stage and checked
module SHAs do not convey a production distribution grant. Prime/W1/W3
still own production Host/CLI qualification and ordinary draw.io app
workflows; no installer/signing or policy change belongs to this lane.
KELD-CORE-037 remains the ordinary unqualified startup refusal.

## Focused no-UI checks on K10 Ramani

    cargo test -p keld-core --features native-renderer-acceptance --lib public_role -- --nocapture --test-threads=1
    bun tools/gh1184_b2_public_sdk_source_check.mjs

These tests are preparatory. Their PASS must never be described as
public SDK native acceptance.
