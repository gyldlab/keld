# GH-451 deferred AppKit platform reproduction

This is a disposable platform fixture, not KELD runtime code or installed product acceptance. The original isolated V1/V2 evidence could not be retrieved. These files are a new reproduction, not a reconstruction of the original bytes.

## Verify the recorded run

From this directory, run `shasum -a 256 -c SHA256SUMS`. The JSON receipts include the source hashes, fixture executable hash, independently observed native responses and WindowServer window IDs, child exit codes, and runner signals. Compare each receipt with its adjacent stdout, stderr, and saved file. The clean run has one request and the veto/retry run has two. The runner targets only the signed disposable fixture with the matching bundle ID and path. No OS policy or trust setting was changed.

The recorded run-01 used the [original runner](https://github.com/gyldlab/keld/blob/946559417d183921e86258dd19d48f26eb9167b2/docs/engineering/evidence/gh451-native-owner-20261211/run.py). Its SHA-256 is `d7ca44b9c7a24a4bbf2b69b3fd3a5b92946732351f424f876102120c328d14b1`. The immutable [original packet and manifest](https://github.com/gyldlab/keld/tree/946559417d183921e86258dd19d48f26eb9167b2/docs/engineering/evidence/gh451-native-owner-20261211) preserve those exact bytes. Use the original runner blob when checking the historical `source_sha256["run.py"]` in either result and `run_source_hashes["run.py"]` in the build receipt. Do not compare those historical fields to the current runner hash. The current manifest covers the present files, including the corrected runner and its regression tests. The original build receipt and both recorded result directories remain unchanged.

The current runner uses explicit evidence checks that remain active under Python optimization. The historical runner used assertions and is not a qualified optimized-mode runner. The recorded receipts and raw outputs establish the original observations independently of this correction. Do not attribute a new native run to the historical results. Run the mock-only regression suite with `python3 -B test_run.py` and `python3 -B -O test_run.py`. Also check `PYTHONOPTIMIZE=1 python3 -B test_run.py`. These tests do not launch native processes or qualify product behavior.

## Reproduce in a new private directory

Use a permitted native arm64 macOS desktop, without altering automation permissions or other apps. The recorded OS is 26.7.3. Use Rust 1.99.1 and the locked release dependency artifacts from [GH-1472 `a696a412`](https://github.com/gyldlab/keld/commit/a696a41285f8f9dc106c949996daefc14344e3c2). The [build receipt](build-receipt.json) identifies the exact Tao and Wry archives and release libraries. A clean rebuild must use that source's Cargo.lock and the reviewed release profile. The original build reused the retained release artifacts rather than rebuilding them. The following commands reproduce the original build procedure using the corrected runner in a new private directory. Copy the four current source files and `Info.plist` there. Set `DEPS` to the absolute path of the qualified release dependency directory and `TAO_RLIB` and `WRY_RLIB` to its corresponding pinned libraries. Do not substitute a different version or use an unqualified dependency set. Verify source and archive pins before running.

```sh
mkdir -p GH451Repro.app/Contents/MacOS
cp Info.plist GH451Repro.app/Contents/Info.plist
xcrun clang -fobjc-arc -fmodules -c fixture.m -o fixture.o
rustc --edition=2024 -C panic=abort -C opt-level=1 -C lto=thin \
  -L dependency="$DEPS" --extern tao="$TAO_RLIB" --extern wry="$WRY_RLIB" \
  -C link-arg=fixture.o -l framework=AppKit fixture.rs \
  -o GH451Repro.app/Contents/MacOS/GH451Repro
xcrun clang -fobjc-arc -fmodules -framework AppKit \
  -framework ApplicationServices sender.m -o sender
plutil -lint GH451Repro.app/Contents/Info.plist
codesign --force --sign - GH451Repro.app
codesign --verify --deep --strict GH451Repro.app
codesign --verify --strict sender
python3 run.py new-run
```

Use a new output directory for every run. Stop if the OS refuses the external native request. Do not change OS privacy settings for this test. The runner's failure cleanup can signal only its own child. Such a run cannot pass. The first direct link attempt failed because Apple's linker could not consume the Rust LLVM bitcode. Thin LTO in the matching Rust compiler was the successful build route.

## Limits

The fixture uses an isolated test-only adapter. It does not implement the KELD application decision or terminal contract. The veto preserves the same process and independently observed window. The worker saves fixed bytes during the accepted cleanup, not between veto and retry. Fixture ownership release and worker join are recorded before the affirmative native reply. Physical compositor teardown before that reply and willTerminate callback timing were not measured. Neither result qualifies signed KELD packages, product custody, new authority, or the package diagnostic matrix.

The exact binaries remain in the private task evidence directory. The linked fixture contains local build paths, so it is not published. The exact signed fixture and sender hashes are recorded in the build receipt. The source, runner, raw text outputs and result receipts are committed for retrieval and independent verification. A new build can differ byte-for-byte because of toolchain, build paths and signing.
