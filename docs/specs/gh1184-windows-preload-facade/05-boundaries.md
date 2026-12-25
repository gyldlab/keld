# GH-1184 implementation boundaries

Part of: [index](index.md)
Owns: Section 5 implementation scope and exclusions

## 5. Boundaries


- Implement in: `crates/keld-wv/src/webview2/` (identity, epoch, W1's bookkeeping inside W3's navigation handlers, script
  registration; one owner for the `GuardInstalled` mint); `crates/keld-wv/src/engine.rs`;
  `crates/keld-core/src/app_session.rs` (**the** forwarder, shared with #1191 T-4, and the
  final admission fence on `PrimaryRouterHandle`, shared with W3 §4.7; all
  `dispatch_privileged` calls live here); `packages/@keld/electron` (facade + Windows
  transport + `BrowserWindow`'s creation-site capture and its `site` in `Create`); `crates/keld-ipc/src/window.rs` +
  `tests/fixtures/window-v0.tsv` and `packages/@keld/api/src/window-codec.ts` (the `site`
  field only); `crates/keld-cli` (`migrate`, and the Windows hop in `tests/channel_table_scan.rs`); `crates/keld-guard` URL helpers and the path rule only (`url_scheme_is`,
  `https_tuple_origin`, `preload_rel`; W3 owns the parser, the component equality and the navigation
  entrypoint); `docs/architecture/
  03,04,05` (T-0 deviations); `keld-compat` conformance/scoreboard entries (T-1).
- Must not touch: `crates/keld-guard` grammar/evaluator (#1191/#541); `crates/keld-ipc`
  framing; the KIPC channel table (#508); macOS `wkwebview/*`; workspace `Cargo.toml`, except the `url` pin §8's dependency gate admits;
  `keld.config.ts` schema (GH-497's closed map holds its keys; W1 adds none, and `w` lives in
  `keld.permissions.jsonc`).
