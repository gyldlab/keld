# Spec: source-qualified Electron-to-Keld bridge release recipe

- Status: draft
- Tracker: GH-583
- Owner: @0monish (approval pending)
- Updated: 2027-01-02
- Pin: 46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef

Related tracking: #517.
Publication: future implementation draft; documentation only. A merge approves no code.

## 1. Goal & non-goals

Define a future reviewable release recipe in which a final Electron release can direct its already-installed electron-updater
client to an approved Keld installation artifact. Reachability is established per installed client, target, signing identity and
installation mode. Record blocked rows and exact next evidence instead of claiming that a produced artifact reaches existing
users. Current user authorization covers this documentation; implementation and feed publication stay parked.

Non-goals: building/installing an artifact, publishing or redirecting a live feed, operating a release server, changing an existing user's
installation, implementing Keld installers, giving Keld runtime code an installer/package-manager spawn path, qualifying a
platform from a different platform's success, bypassing KEL-53/KEL-254 or public-distribution approval.

## 2. Spec refs

- [GH-583 platform decisions and parked status](https://github.com/gyldlab/keld/issues/583)
- [Compatibility architecture bridge direction](https://github.com/gyldlab/keld/blob/46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef/docs/architecture/04-electron-compat.md)
- [Current distribution/runtime and lifecycle limits](https://github.com/gyldlab/keld/blob/46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef/docs/architecture/06-runtime-and-tooling.md)
- [KEL-53 admitted activation and mode proof](https://github.com/gyldlab/keld/blob/46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef/docs/specs/kel53-full-package-activation.md)
- [Current production PerUserDirect-only transaction](https://github.com/gyldlab/keld/blob/46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef/crates/keld-update/src/lib.rs)
- [Windows installed root and launch identity](https://github.com/gyldlab/keld/blob/46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef/docs/specs/kel254-windows-installed-root-boot.md)
- Local macOS packaging: `docs/specs/gh1404-macos-local-app-packaging/index.md`
- [draw.io Windows x64 config](https://github.com/jgraph/drawio-desktop/blob/2edf9fb97eff9bd94bdda33abfe1ee9e7f7bb55e/electron-builder-win.json)
- [draw.io arm64/portable config](https://github.com/jgraph/drawio-desktop/blob/2edf9fb97eff9bd94bdda33abfe1ee9e7f7bb55e/electron-builder-win-arm64.json)
- [draw.io Linux/macOS config](https://github.com/jgraph/drawio-desktop/blob/2edf9fb97eff9bd94bdda33abfe1ee9e7f7bb55e/electron-builder-linux-mac.json)
- [electron-updater6.8.9 NSIS client](https://github.com/electron-userland/electron-builder/blob/bed3a9c421a8a05c49f36a2af5d7ae3598cb1b95/packages/electron-updater/src/NsisUpdater.ts)
- [electron-updater6.8.9 Windows signature verifier](https://github.com/electron-userland/electron-builder/blob/bed3a9c421a8a05c49f36a2af5d7ae3598cb1b95/packages/electron-updater/src/windowsExecutableCodeSignatureVerifier.ts)
- [electron-updater6.8.9 Mac client](https://github.com/electron-userland/electron-builder/blob/bed3a9c421a8a05c49f36a2af5d7ae3598cb1b95/packages/electron-updater/src/MacUpdater.ts)
- [electron-updater6.8.9 AppImage client](https://github.com/electron-userland/electron-builder/blob/bed3a9c421a8a05c49f36a2af5d7ae3598cb1b95/packages/electron-updater/src/AppImageUpdater.ts)
- [electron-updater6.8.9 Linux privileged command boundary](https://github.com/electron-userland/electron-builder/blob/bed3a9c421a8a05c49f36a2af5d7ae3598cb1b95/packages/electron-updater/src/LinuxUpdater.ts)
- [electron-updater6.8.9 Debian client](https://github.com/electron-userland/electron-builder/blob/bed3a9c421a8a05c49f36a2af5d7ae3598cb1b95/packages/electron-updater/src/DebUpdater.ts)
- [electron-updater6.8.9 RPM client](https://github.com/electron-userland/electron-builder/blob/bed3a9c421a8a05c49f36a2af5d7ae3598cb1b95/packages/electron-updater/src/RpmUpdater.ts)
- [electron-updater6.8.9 Pacman client](https://github.com/electron-userland/electron-builder/blob/bed3a9c421a8a05c49f36a2af5d7ae3598cb1b95/packages/electron-updater/src/PacmanUpdater.ts)

Verified source and limits: The pinned draw.io Windows configs request perMachine NSIS, allow a changed installation directory and list publisherName [JGraph Ltd, draw.io Ltd]; x64 also builds MSI. arm64 uses latest-arm64 and includes portable. Source config is not an inspected installed app-update.yml or published latest.yml. NsisUpdater6.8.9
checks publisherName only when present in configOnDisk and constructs --updated, optional /S, --force-run and /D arguments. It
consults downloaded isAdminRightsRequired and has explicit elevation fallback. AppImage replaces the old file; Debian/RPM/Pacman
delegate installation commands through the old client's LinuxUpdater privilege path. No installed release, live feed, Apple
designated-requirement receipt or native migration was examined in this docs-only session. The issue's MSI/portable routing
statements remain required artifact checks rather than newly verified release facts.

All proposed API, schema, ownership and permission changes below are future contracts.
This documentation PR changes no runtime boundary and approves none of those changes.

## 3. Acceptance criteria

Where a negative control lists alternatives, run one fault per trial.

### AC-1: Identify every installed client row

- **Given:** A recipe row.
- **When:** The row is marked reachable.
- **Then:** Every recipe row identifies the exact installed legacy artifact/client version, updater config/manifest,
  target/architecture, installation mode, expected old-client action, Keld artifact identity and current blocked/qualified
  verdict. Source-only rows remain blocked for release.
- **Negative control:**
  - **Single fault:** Mark a row reachable with only a package build or config file.
  - **At-risk precondition:** No installed-client or manifest receipt exists.
  - **Expected RED:** The row qualifies.

### AC-2: Block the per-machine NSIS row

- **Given:** The draw.io Windows x64 row.
- **When:** The row is qualified.
- **Then:** Windows x64 draw.io per-machine NSIS remains blocked until the exact KEL-270 T4d/MachineUacDirect lifecycle
  terminal artifact and prerequisite approval exist. PerUserDirect tests, partial helper slices and local packaging cannot
  clear that gate.
- **Negative control:**
  - **Single fault:** Accept a `PerUserDirect` receipt for the row.
  - **At-risk precondition:** The old install is per-machine.
  - **Expected RED:** The row is marked reachable.

### AC-3: Check the real publisher behavior

- **Given:** The installed `app-update.yml`.
- **When:** The artifact signature is checked.
- **Then:** For the actual installed NSIS client, inspect app-update.yml publisherName and downloaded artifact signature
  behavior. Present names require the exact accepted publisher result; missing names are recorded as a trust gap requiring
  an owner decision, not treated as equivalent verification.
- **Negative control:**
  - **Single fault:** Delete `publisherName` and still assert the same enforced check.
  - **At-risk precondition:** The old client skips verification without a name.
  - **Expected RED:** The trust row passes.

### AC-4: Honour the old client's flags

- **Given:** An old NSIS client that invokes the installer.
- **When:** The bridge installer runs.
- **Then:** The bridge installer contract honors the old client's actual --updated, /S, --force-run and /D=<dir>
  invocation when applicable. Mode, user-chosen root, relaunch identity and prompt behavior have native outcomes and
  KEL-254 binding evidence.
- **Negative control:**
  - **Single fault:** Ignore `/D`.
  - **At-risk precondition:** The old install uses a user-chosen root.
  - **Expected RED:** The root check passes.

### AC-5: Check feed metadata with installed config

- **Given:** Published `latest*.yml` and the installed config.
- **When:** The invocation is predicted.
- **Then:** Published latest*.yml and the old installed config are checked together for artifact URL/hash/size,
  architecture/channel and isAdminRightsRequired. The recipe does not infer elevate.exe usage solely from a perMachine
  source setting.
- **Negative control:**
  - **Single fault:** Substitute an arm64 artifact under x64 metadata.
  - **At-risk precondition:** An x64 client reads the feed.
  - **Expected RED:** The target oracle accepts it.

### AC-6: Give MSI and portable explicit rows

- **Given:** MSI and portable installs.
- **When:** Their routes are recorded.
- **Then:** MSI and portable rows have explicit ownership dispositions. If MSI-installed clients route to the NSIS bridge,
  choose approved MSI detection/removal or filtering; portable has no assumed updater route and stays announcement/manual
  distribution only without a new proven mechanism.
- **Negative control:**
  - **Single fault:** Declare portable auto-update from its artifact target name.
  - **At-risk precondition:** No updater configuration is verified for portable.
  - **Expected RED:** The row is not blocked.

### AC-7: Keep windows-arm64 blocked

- **Given:** The `latest-arm64` client.
- **When:** The row is qualified.
- **Then:** windows-arm64 remains blocked until Pack/KEL-53 admit that exact target and the old latest-arm64
  client/manifest path is qualified. A Windows x64 or macOS arm64 result cannot be substituted.
- **Negative control:**
  - **Single fault:** Reuse x64 updater receipts.
  - **At-risk precondition:** The target is arm64.
  - **Expected RED:** The row qualifies.

### AC-8: Require macOS trust evidence

- **Given:** The installed Squirrel.Mac client.
- **When:** The macOS row is qualified.
- **Then:** The macOS row requires the exact installed Squirrel.Mac client, zip/latest-mac.yml path,
  signing/designated-requirement acceptance and KEL-137/KEL-103 distribution artifacts. Same team/bundle ID is an
  inference until authoritative/native evidence proves the actual check.
- **Negative control:**
  - **Single fault:** Offer a matching bundle ID as the only acceptance proof.
  - **At-risk precondition:** No designated-requirement receipt exists.
  - **Expected RED:** The trust row passes.

### AC-9: Separate Linux package routes

- **Given:** AppImage and package-managed installs.
- **When:** Linux rows are recorded.
- **Then:** Linux rows distinguish AppImage replacement from old-client Debian/RPM/Pacman package-manager installation.
  Serve bridge packages only under an explicit owner decision with package/privilege/removal evidence; otherwise omit
  those rows. Snap/Flatpak receive no invented direct updater route.
- **Negative control:**
  - **Single fault:** Assign a `dpkg`, `rpm` or `pacman` invocation to a Keld component.
  - **At-risk precondition:** A package-managed row exists.
  - **Expected RED:** The authority check passes.

### AC-10: Rehearse before a live change

- **Given:** Owned fixtures and a non-production feed.
- **When:** A release is proposed.
- **Then:** A future release rehearsal proves download/verification, old-client action, interruption/failure recovery,
  correct retained user data, installed Keld launch and the supported next-update policy on owned fixtures. Release and
  rollback plans have exact owner approval before any live feed change.
- **Negative control:**
  - **Single fault:** Treat the old client's Promise success as proof of an installed Keld.
  - **At-risk precondition:** The installer can fail after the old client reports success.
  - **Expected RED:** Release qualification passes.

## 4. Design

### 4.1 Evidence row and release boundary

The bridge runs from the old installed Electron client. Its existing trust/configuration determines what it fetches and
executes. A Keld-built distribution installer may be the downloaded artifact, but no Keld application/Host updater component is
instructed to launch that installer or a privileged package manager. Once Keld runs, its own admitted update path is KEL-53 and
GH-581, not the legacy client's behavior.

Each row records: legacy app version and artifact digest; actual electron-updater artifact/version/digest; installed config
digest; platform/architecture/install mode; exact feed metadata digest and URL; intended artifact digest, signing/provenance and
native prerequisites; observed old-client process/flags; installed result; failure/rollback/user-data receipt; next-update
policy; verdict and owner. The recipe may name legacy feed URLs and installer paths as release evidence; it does not expose them
through the Keld runtime's path-free GH-581 interface.

Keep source receipt, artifact inspection and native execution separate. The five source configs show intended build settings,
while generated app-update.yml, latest*.yml and installed code are authoritative for the already-installed client. Pin and
inspect those exact bytes before qualifying any row.

### 4.2 Platform disposition matrix

| Installed client/target | Present verdict | Required owner/evidence |
| --- | --- | --- |
| Windows x64 per-machine NSIS | Blocked | T4d/MachineUacDirect terminal proof, publisher/flags/root receipts. |
| Windows MSI client | Blocked | Verify routing; select MSI removal or pre-feed filtering. |
| Windows arm64/latest-arm64 | Blocked | Exact Pack/KEL-53 target admission and legacy-client rehearsal. |
| Windows portable | Announcement/manual only | No updater-info path assumed; a new path needs separate approval. |
| macOS zip/Squirrel.Mac | Blocked | KEL-137/KEL-103, requirement/signature and native bridge receipts. |
| Linux AppImage | Blocked | Compatible artifact, replacement/failure and installed-Keld receipt. |
| Linux deb/rpm/pacman | Omitted pending decision | Bridge package ownership and old-client privilege proof. |
| Linux Snap/Flatpak | No direct path claimed | Distribution-owner alternative required. |

No row is qualified by this document. The issue records MSI carrying updater configuration but not being listed as the update
artifact, which could route an MSI install to NSIS; verify the actual installed/published bytes rather than assuming this
remains universal. Likewise, verify portable's absent update configuration before writing a public claim. Store/AppX behavior is
not inferred from the direct NSIS route.

### 4.3 Windows trust, flags and machine ownership

Natively inspect the old client's app-update.yml and signature-verification implementation. NsisUpdater returns no publisher
verification result when publisherName/config is absent; therefore 'updater verifies publisher' is conditional. The pinned
draw.io config lists two possible publishers; determine the actual generated list and accepted certificate identity rather than
copying only the config names.

The old client always adds --updated, adds /S for silent install, --force-run when requested, and /D only when installDirectory
is set. Web-installer --package-file is outside the proposed full-installer route and must be explicitly unsupported or
separately qualified. The Keld bridge artifact must preserve those invoked semantics without interpreting them as a right to
bypass protected root or consent. Inspect metadata isAdminRightsRequired; the source can select elevate.exe directly or fall
back on a launch error, so a static perMachine setting alone does not prove the actual process trace.

For draw.io perMachine, recommend keeping the row blocked until full MachineUacDirect is admitted. An owner may instead propose
a separate migration that intentionally leaves a stale machine install, but that requires an explicit new decision/cleanup plan
and does not clear this row's T4d criterion. The MSI packet must compare detection/removal versus filtering, identify
product/upgrade ownership, user-data retention and rollback, and pick one before release.

### 4.4 macOS and Linux boundaries

For macOS, obtain the actual installed client's Squirrel.Mac designated requirement and an authoritative explanation/native
verification receipt for the next artifact. Same developer team and bundle identifier are plausible ingredients, not a
sufficient verified acceptance claim in this record. The local ad-hoc macOS packaging has a distinct objective and explicitly does not qualify Developer ID/notarized public distribution. Do not substitute a DMG proof for the old updater's ZIP
route or conflate its trust check with Keld's package verification.

AppImageUpdater source unlinks/replaces the old file, preserves or changes the filename according to its own rule and may
execute the replacement with environment flags. The rehearsal must include failure between those effects, permission/read-only
cases and user-selected filenames; a download-only receipt misses the destructive transition.

DebUpdater/RpmUpdater/PacmanUpdater run package commands through LinuxUpdater's root-or-privilege-wrapper path. This is behavior
of the legacy Electron client. A bridge decision must identify package naming/conflicts, trusted artifact, prompt/cancellation,
removal and rollback. Keld code receives no permission to spawn those tools; its ongoing update policy is separate. Recommend
omitting package-managed bridge rows until their owners choose and prove a supported route.

### 4.5 Rehearsal, failure and controlled release

The eventual rehearsal uses owned isolated installations of each exact legacy artifact and an owned non-production feed. Record
the complete old-client request, artifact verification, elevation/installer process family, target root, new installed Keld
identity and whether the old process exits/relaunches. Verify user documents/settings are retained using the approved
profile/identity migration decision; never infer that identical appId alone preserves profile ownership.

Interrupt or reject at download, signature, prompt, installer replacement and first launch. Record the actually remaining
executable/version and an operational rollback instruction for that row. A generic 'retry' is unsafe when the legacy client may
already have replaced files. Confirm the next Keld update policy: supported Host-owned updater, managed distribution or
explicitly unavailable. A one-time bridge does not imply automatic updates work in Keld.

Only the release owner can approve the exact artifact/metadata digests, audience/channel selection, rollback and live
publication. This task prepares reviewable documents and evidence requirements; it does not schedule or perform that
publication.

## 5. Boundaries

The future recipe/evidence ledger belongs to GH-583 and distribution owners; build translation GH-492, installed packaging GH-1404/KEL-137/KEL-103, KEL-254 and updater KEL-53 retain their owners. No runtime code, installer, updater feed, release asset
or signing configuration is changed here. Explicit owner packets are required for perMachine alternative, MSI routing and Linux
packages. Numeric rollout limits and retention/rollback procedures are release decisions after migration proof, not invented
defaults in this draft.

## 6. Tasks

### T-1: Collect installed artifacts and decision packets

- **Blocked by:** Q-1

Collect pinned installed-client/config/feed artifacts for each row and reconcile them with the primary source paths. Keep all
rows blocked until artifacts exist; create the perMachine, MSI and Linux decision packets.

### T-2: Qualify distribution and trust prerequisites

- **Blocked by:** T-1, Q-2, Q-3, Q-4

Qualify distribution/trust prerequisites on owned fixtures: Windows T4d/root/publisher, macOS designated requirement/public
signing, target admission and package ownership. Do not clear one platform from another's proof.

### T-3: Rehearse each route

- **Blocked by:** T-2, Q-5

Rehearse each selected bridge route with actual flags, prompt/cancel, interruption and installed-Keld/user-data outcomes. Verify
the next-update policy and write target-specific rollback steps from observed states.

### T-4: Review receipts and metadata

- **Blocked by:** T-3, Q-6

Independently review source/artifact/native receipts and exact release metadata. Obtain the release owner's approval of any
future live publication; keep unsupported/omitted rows visible and do not publish from this docs batch.

## 7. Test plan & evidence

The independent oracle is the already-installed legacy client plus observed native installation state, not the new bridge
artifact's own success output. Verify actual client/package digests against the pinned source/package reference. Inspect
app-update.yml and latest*.yml separately; mutate publisher, hash, architecture, mode, /D, signature and admin-rights metadata
one at a time. Run prompt refusal, interrupted replacement and first-launch failure fixtures only within owned test
installations. Record parent/child process identity to prove whether the old client, installer or Keld component performed each
action. Validate installed Keld launch and user-data/profile behavior through their owning specs. No release or native test has run.

| AC | Test | Platform | Single-fault control |
|---|---|---|---|
| AC-1 | Check each row against its installed-client and manifest receipts. | all rows | Remove the installed-client receipt. |
| AC-2 | Check the required mode of the x64 row. | Windows x64 | Supply a `PerUserDirect` receipt. |
| AC-3 | Run the old client against signed artifacts. | Windows | Sign with a wrong publisher. |
| AC-4 | Trace the installer arguments and installed root. | Windows | Drop `/D`. |
| AC-5 | Compare feed metadata with the installed config. | Windows | Flip `isAdminRightsRequired`. |
| AC-6 | Check product ownership for MSI and portable installs. | Windows | Route an MSI install to NSIS without treatment. |
| AC-7 | Check target identity. | Windows arm64 | Reuse an x64 receipt. |
| AC-8 | Update an installed Squirrel.Mac client. | macOS | Offer an ad-hoc signed ZIP. |
| AC-9 | Trace process ownership of the package install. | Linux | Let a Keld component call `dpkg`. |
| AC-10 | Interrupt the rehearsal and read the installed state. | each admitted target | Accept the old client's success without a Keld launch. |

Every acceptance criterion has an independently observable outcome and named negative control.
Record source commit, pinned reference, exact platform/runtime and raw receipt for every claimed result.

## 8. Review gates triggered

Release/distribution and security owners must approve each qualified row, trust/mode assumptions, user-data migration and
publication plan. KEL-270 T4d, KEL-137/KEL-103, KEL-254 and current KEL-53 admission gates are prerequisites where applicable. A
parked recipe is useful review material and does not unpark implementation, authorize legacy installation replacement or
redirect an update feed. Native evidence and exact-content approval remain mandatory.

Status remains draft. Implementation requires the section 10 decisions and approval of the exact contract.
Draft publication does not approve an upstream dependency or change a parked implementation schedule.

## 9. Perf impact

Documentation has no runtime effect. A future bridge normally transfers a full package and may temporarily retain legacy/new
artifacts; measure actual download/staging/install disk use and outage/relaunch time per target. No delta or memory savings are
claimed. Retention and cleanup must respect failed/rolled-back installation states and cannot be inferred from source file size.

## 10. Open questions, blockers & unknowns

### Q-1: Rows worth qualifying

Release owner: choose which platform rows are worth qualifying after the migration proof; provide exact installed legacy
artifacts and generated updater metadata rather than source-config assumptions.

### Q-2: Per-machine installation

Machine-installation owner: supply full T4d/MachineUacDirect proof for the Windows x64 row, or propose a separately approved
alternative with explicit stale-install consequences. The existing row stays blocked.

### Q-3: MSI and publisher facts

Windows owner: resolve MSI detection/removal versus filtering and confirm actual publisherName/isAdminRightsRequired/flags
from the installed client and published metadata.

### Q-4: macOS designated requirement

macOS distribution owner: provide Apple/Squirrel primary/native designated-requirement evidence and KEL-137/KEL-103
public-distribution artifacts; matching team/bundle ID remains an inference until then.

### Q-5: Linux packages

Linux owner: select bridge-only package artifacts or omit package-manager rows; specify package identity, privilege, data
retention and rollback. No Keld runtime package-manager path is authorized.

### Q-6: Data continuity and publication

Profile/release owners: approve user-data continuity, rollback, next-update policy and exact production publication plan
after native qualification. No live feed action is included in this draft.

Platform gaps remain explicit. No unexecuted acceptance test is reported as passed.
