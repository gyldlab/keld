# Revision-5 split-run reconciliation, companion v2 (read only)

The immutable revision-5 packet is unchanged. This companion reconciles the
two partial modes, UnsignedHost and SignedOnly, after the genuine approved
physical executions and independently authenticated signing custody. It is
not an execution harness, signer, owner-grant verifier, Windows trust
validator, or full T2/T3 acceptance decision. This tracked v2 corrects the
independent review's five false-pass findings. The original companion v1 and private failure-first evidence remain
retained separately.

Pins:
- reconcile.py: c69dcdf98f5798b7b3936402be8b66fc3bda283cee69dd2c122779e5e30bc1bb
- test_reconcile.py: 1ec05d466cd9d2dcd413392e807f49e10029b0bfff7ae3029c81c54fad315d13
- historical private controls.log: 039daad0f43a3d0b814bbe26f0c02d69d50440cdf603f35708ad190d343d0402
- historical private controls-v1-red.log: 6f2b5cc1431fd9da6e686f2a7dedcf5d00f86f5e5bde0553ab62af57c6af99a3
- adjacent reviewed verify_bundle.py: 6dd6ee19dfdc764e95b999d0be49f50c42b9e779b54ab13e5259daae80510a22
- earlier exact structural verifier binary: 1ef8c6ba692f45692eee84ecb7f7f26640a94573f603a45a14f7b75c9c961e10
- unchanged v1 reconcile.py: eefce7604a0af8068f9d65ee40593122f9d55bc901825439ccb6378fd3d4288d
- unchanged v1 test_reconcile.py: 07e54e84743bd5fcb6edb74c0fe1317bc3a13deb24b19b47ee663f08d87bb003
- unchanged v5 accept.ps1: db88dd687a2851f98f015dee1d7a23e45b7bf33f95bf7ec292cee1400e24f3f4
- unchanged v5 source inventory: 5f5dfb3ae93645013ee58286b81385973e0d597f0d94dbf8987d39470d9f6520

1. Perform only actually authorized physical revision-5 operations. Preserve
   all raw evidence, original owner reservation, actual installed files,
   source, build and signer construction history, and the previous Prepare
   and genuine custody bundle. Separate modes may have distinct approved
   reservations; both must be the independently admitted same RAMANI device
   and ordinary account. Do not reuse a prior scratch or replay a receipt.
2. Transfer exact selected raw bytes into fresh private directories
   <bundle>/UnsignedHost and <bundle>/SignedOnly. Each has run/, outer/ and
   reservation.json. Preserve original Windows path strings in JSON. The
   run/ subset contains result.json, environment.json, source-before.tsv,
   source-after.tsv, native-ownership.json, 85s-owner.json and the artifact
   JSONs for the mode's host-hooks, hook-host-image, hook-role-launcher,
   held-helper, tool-git, tool-cargo, tool-rustc and tool-bun. Both modes
   require unsigned-hook-image.json and unsigned-held-helper.json with the
   exact recorded NotSigned status, scope and artifact digest.
   SignedOnly additionally has artifact-core.json,
   artifact-installer.json, artifact-original-unsigned.json,
   artifact-original-embedded.json, artifact-signed-carrier.json and
   carrier-input.json. outer/ holds the actual work-run result.json,
   stdout.log and stderr.log. Keep the original full run and all build
   admission, raw files, toolchain, ownership and custody evidence separately.
3. Include each required original numbered command stem's four files:
   -start.json, .json, .stdout.log, .stderr.log. Preserve actual numbered
   names; do not renumber. Both modes start with 001-rustc-version,
   002-cargo-version, 003-bun-version, 004-rustc-sysroot. Required build
   labels: build-host-hooks and build-held-helper in both modes; build-core
   and build-installer in SignedOnly. Include list-<label> and <label> for each selected exact
   case from HOST/HOOK in reconcile.py, plus signed-identity in SignedOnly.
   UnsignedHost is two staged Host cells, two hook cases and one retired
   image negative control. SignedOnly is six installed Host cells plus
   the separate signed identity fixture. UnsignedHost has 16 commands:
   the four version probes, Host build, three hook/control list/test pairs,
   held-helper build, then two Host list/test pairs. SignedOnly has 22:
   four version probes, core/installer/Host/helper builds, then identity
   and six Host list/test pairs. Require the actual contiguous sequence and
   corresponding outer START/EXIT order. The original complete evidence
   must still be retained.
4. Obtain independently reviewed transfer index bytes with schema
   keld.gh1188.split-evidence/v1, runs object with exactly UnsignedHost and
   SignedOnly; each mode maps to operation and files. operation contains
   exact task, session, machine, userSid, desktopSession, reservationSha256,
   nativeTempParent. files maps exactly the selected relative names above
   to independently expected SHA256 values. Top-level custodyIndexSha256
   binds the original independent v5 custody transfer index. The index
   envelope schema is unchanged; the v2 checked inventory is larger.
   Old v1 subsets cannot pass without the actual missing raw records.
   Independently
   authenticate the device, grants, reservations, actual signer and transfer
   history; creating a hash of local candidate files does not authenticate them.
5. Verify tool pins, use the prior genuine custody bundle/index and execute:

       python3 -B reconcile.py --bundle "<split bundle>" --index "<independent split index>" --index-sha256 "<independent SHA256>" --custody-bundle "<genuine Prepare/carrier bundle>" --custody-index "<independent custody index>" --verifier "<pinned structural verifier executable>"

   The companion invokes the existing exact-byte custody verifier before
   reconciling split operations. It validates raw files and command receipts,
   exact selector/list/test, independent operation/reservation, source, tool
   and artifact pins, 60s version/discovery / 720s test wrapper, 735s reservation,
   85s production owner, signed identities and cleanup/hold markers. It
   requires the actual Rust 1.99.1 native MSVC host, Cargo 1.99.1 and Bun
   1.4.4 log strings, nonvirtual model predicate, valid WebView2 registry
   records, and matching environment tool pins. The held-helper build must
   use the same rustc executable and digest as the version/sysroot probe;
   a rustup proxy is allowed to differ from the separately pinned actual
   sysroot compiler. The held-helper output path and target are fixed by
   the packet. Carrier stages must have three distinct Windows .exe paths.
   These are receipt consistency checks, not live tool/device inspection. It
   refuses mixed/missing cases, duplicate sequence numbers, truncated/failed
   captures, contradictory terminal claims and raw substitution. Individual
   files are bounded to 32MiB and each selected subset to 256MiB. If a genuine
   run exceeds these tool bounds, retain original evidence and seek reviewed
   handling; do not truncate or repin candidate bytes.
6. SPLIT_SCRIPTED_CELLS_RECONCILED_MANUAL_GATES_PENDING is only a consistent
   receipt observation. No external authority, Authenticode verification,
   fullPhysicalAcceptance, merge authority or T3 activation is established.
   The split modes have runFull=false and are NOT a substitute for Accept's
   runtime/WV2/default-product/deadline suite. Complete applicable manual,
   full-duration 85s, mutant/fault/negative and actual PID-reuse disposition,
   independently authenticated original build/signing and physical evidence,
   and protected review/instruction-tool disposition. Refusal means stop and
   retain original inputs. No automatic rerun, merge or recovery.

Development validation: the previous 13 metadata controls are retained;
eight new causal regressions failed against v1 (controls-v1-red.log).
The initial v2 28 controls passed. A further reviewed batch rejects contradictory
terminal outcomes, invalid numeric types, nonfinite JSON, malformed rows,
extra acceptance claims, descending command timestamps and extra libtest summaries, starts or listings. All 38 split
controls and 14 custody-binder controls run against the retained exact source
inventory and packet. JSON permits a UTF-8 BOM without changing any raw-byte
pin; independently supplied SHA256 pins must be lowercase at generation.
Do not rewrite an actual receipt to make it pass:

    python3 -B .github/scripts/t2-split-evidence/test_reconcile.py \
      "<independently pinned exact-product.tsv>" \
      .github/scripts/t2-split-evidence/accept-v5.ps1.b64
    python3 -B .github/scripts/t2-split-evidence/test_verify_bundle.py

The adjacent accept-v5.ps1.b64 contains the exact previously published packet, encoded
as inert source-test data. Hosted CI decodes and pins its bytes and reads selector definitions
only; it never invokes this PowerShell script. The actual physical operator
uses the original revision-5 handoff and genuine authorization. The structural
verifier executable remains an external, independently pinned input. No
private transfer index, actual signing data, owner record, or device receipt
is tracked. The composed advisory runs these metadata controls with the
source inventory it generates from the exact original Git blobs.

No genuine device, signed image, signer, or actual receipt was created or
verified. The TEST-ONLY metadata/log shapes are not execution receipts.
The v2 implementation grants no
protected approval or mandatory product admission.
