# GH-451 Q-7/Q-8: actual AppKit deferred owner evidence

Status: measured replacement platform prerequisite, not approval or KELD product acceptance. Date: 2026-12-11.
Parent review contract: #1432 `73628bc24d608e6f2783b7d0996d13de2d925e67`.
Historical isolated source tree (not retrievable): `7ce8cc6062b47a34d35188decbb8517f932275cb`.
Related product branch: #1581 `e92f873ef871befede793acac58dab37791a2f14`.

## Historical observations (not independently retrievable)

The original report below is preserved for audit history. Its isolated tree was not retrievable. A scoped search did not recover the five listed artifacts. Do not use those hashes as verified qualification evidence. The replacement below supplies fresh observations and stable source and receipt paths.

- FACT: macOS 26.7.3 (25G342), arm64. Tao 0.35.3 and Wry 0.56.1, existing locked dependency graph. No dependency or trust-store change.
- FACT: One disposable, local ad-hoc signed app contains a real Tao window and Wry webview. A separate AppKit main-run-loop owner retains actual fixture document and worker custody.
- FACT: The native selector defers the request. Real service executes in AppKit modal mode. A clean document decision releases the window and joins the actual worker before the native reply.
- FACT: Two final V2 child runs passed. The separate V1 run remains failed. Clean: external native request exit 0, child kernel wait status 0. Veto/retry: first external native request returns cancellation -128. The same process and native window survive. The fixture document owner completes a real local file save. No human or KELD application veto was tested. A distinct second native request returns success, with child kernel wait status 0.
- FACT: Both runs had zero termination signals from the runner. The actual worker file sync and join precede the affirmative reply. The accepted reply API returned before Tao LoopDestroyed and natural process exit in both V2 runs. The exact willTerminate callback timing was not separately measured. The ordinary Tao run_return cleanup is not used as acceptance evidence.
- FACT: The first fixture iteration reached native acceptance and natural exit but failed its own incorrect expectation that the reply API could not return. The corrected fixture retains that failed run. It requires independent native acceptance, actual cleanup and zero kernel exit, not return-value inference.

## Primary documentation

- Apple, [TerminateReply.terminateLater](https://developer.apple.com/documentation/appkit/nsapplication/terminatereply/terminatelater), retrieved 2026-12-11: `NSModalPanelRunLoopMode` is the documented deferred termination mode.
- Apple, [reply(toApplicationShouldTerminate:)](https://developer.apple.com/documentation/appkit/nsapplication/reply%28toapplicationshouldterminate%3A%29), retrieved 2026-12-11: the app supplies its actual termination decision to the deferred request.
- Apple, [terminate(_:)](https://developer.apple.com/documentation/appkit/nsapplication/terminate%28_%3A%29), retrieved 2026-12-11: normal main-function cleanup is not a reliable native termination tail.
- Published Tao 0.35.3 crate archive, SHA-256 `d1c93047acf68669466a34690ac58cca7010bd1b201e1ec86f1fd0a75d3dd4a9`. Matches current Cargo.lock. The five relevant installed macOS files match the archive. `app_state.rs` owns callback locks and loop exit. `event_loop.rs` owns NSApp.run/run_return. `app_delegate.rs` owns willTerminate. A separate main owner can complete a deferred request without changing this dependency in the isolated proof.
- Context7 discovery used `/tauri-apps/tao` version 0.35.3 on 2026-12-11. The exact published archive and official Apple docs, not the discovery index, establish these facts.

## Historical evidence anchors (not retrievable)

| Item | SHA-256 |
|---|---|
| Final example source | `1d9b149598aeebed9383e45594e39b2fea4b8b6ce5787db1ad40e9932c316d3c` |
| Signed fixture executable | `e520f539005b95eacadea6ce85aa3eab39af9c36fa8a8a55a1618b9b8b62dee6` |
| V2 runner | `df9fa0a4b17f416e643e9570be53667de5d21675ced1fbdadd07fe274ce09997` |
| Clean result | `88c1b50bff32c2fa0c66afa93159722c1d92dbfbab226d05e2e8ecb68197d6a8` |
| Veto/retry result | `36326f6f67b2f43d94eeca3dc4c707ee166ee917d72d4275b42a6c90250d9cbc` |

## Replacement experiment (retrievable)

- FACT: A fresh isolated fixture passed on macOS 26.7.3 (25G342), arm64. It used the locked Tao 0.35.3 and Wry 0.56.1 release libraries from GH-1472 `a696a41285f8f9dc106c949996daefc14344e3c2`.
- FACT: The [fixture](evidence/gh451-native-owner-20261211/fixture.rs), [AppKit test adapter](evidence/gh451-native-owner-20261211/fixture.m), [external observer](evidence/gh451-native-owner-20261211/sender.m) and [original runner](https://github.com/gyldlab/keld/blob/946559417d183921e86258dd19d48f26eb9167b2/docs/engineering/evidence/gh451-native-owner-20261211/run.py) are retained. Use the immutable original runner for the recorded hashes and the [corrected runner](evidence/gh451-native-owner-20261211/run.py) for new runs. The [build receipt](evidence/gh451-native-owner-20261211/build-receipt.json) pins the source, linked inputs, signed executable and receipts. The [manifest](evidence/gh451-native-owner-20261211/SHA256SUMS) verifies all published evidence bytes. See the [reproduction procedure and limitations](evidence/gh451-native-owner-20261211/README.md).
- FACT: [Clean result](evidence/gh451-native-owner-20261211/run-01/clean/result.json) and [veto/retry result](evidence/gh451-native-owner-20261211/run-01/veto/result.json) passed. The separate observer received native replies 0, -128, and 0. Its WindowServer census retained the same window after veto. Both children exited naturally with code 0. Neither run needed a runner signal.
- FACT: Both runs recorded modal service. The fixture dropped its Tao window and Wry view, saved fixed document bytes, and joined the worker before the affirmative reply. The saved file was absent after veto and before retry. This does not prove a real document save between requests, physical compositor teardown before reply, or KELD product cleanup.
- FACT: The signed bundle and observer passed strict signature verification. Both exact binaries are retained privately. The signed fixture contains local build paths, so it is not published. Reviewers can retrieve and rebuild the committed sources and verify the retained text receipts. A fresh build need not match the recorded binary hash. Each run records the fixture executable hash. The build receipt separately records the observer hash, not a per-run observer executable association. The committed text alone does not independently establish the private binary signatures or that association.
- The historical V1 failure is not recovered. The replacement used a new fixture and runner. Do not transfer historical evidence or approval to it.

## Runner correction after the recorded experiment

The original runner used Python assertions for evidence checks. Optimization could omit them. The current runner replaces those assertions with explicit failures. Its mock-only regression checks cover successful clean/veto outcomes and refusal of invalid evidence, including nonzero child exit, under normal and optimized Python. The immutable original packet remains retrievable. The build receipt, run-01 receipts, raw outputs and fixture/observer sources are unchanged. The current manifest verifies the current runner and regression file as well as the retained evidence. No new native experiment or product qualification is claimed by this correction.

## Scope and remaining decisions

INFERRED: The preferred mechanism is a retained main-thread termination owner with explicit service in the actual modal mode. Preserve Tao's existing delegate and normal loop. A dependency fork is not necessary for the demonstrated platform mechanism. Actual KELD integration may uncover an additional owner-boundary limitation.

UNKNOWN: KELD's real authenticated application decision, main presentation ownership, profile lifetime, full Core tail, and signed original/relocated package acceptance have not been integrated or proved by the fixture. The fixture has its own document policy and worker, not the KELD application or Guard. It supplies no KELD authorization, no shipping activation, no deadline selection, no new wire allocation and no product gate credit.

Q-7 still needs exact precommit/postcommit failure custody and bounds across the actual owners. Q-8 still needs joint native/lifecycle owner adoption and actual product qualification. Preserve the current refusal behavior until those conditions pass. This evidence is the requested disposable experiment for Q-8, not its closure.
