# TIA exact Core leaf advisory (proposal)

This directory is a review-only package. The YAML is stored as `tia-advisory-core-leaf.yml.proposal` outside `.github/workflows`, so it is not registered or dispatchable in public KELD. Existing required CI, the router and result-reuse policy are unchanged. The subject lock is an inert fixture.

Do not register or dispatch this template in public KELD. Before a future trial, independently verify an approved private execution and receipt destination, the exact isolated one-file witness and its provider preview. Review any separately proposed guarded changes against the exact landed tree through the normal protected process. Do not repin from a witness receipt.

## Disabled proposal: approval design

The proposed binding uses one JSON string with `pr`, `base`, `head`, `preview`, `tree`, `preimage`, and `postimage` from the current provider preview and checked Git objects. An enabled lock committed to main would move the required base. The design refuses reruns and requires a new independently reviewed subject if the ref changes.

The design requires a protected environment with named independent reviewers, self-approval and administrator bypass disabled, and main-only scope. A reviewer other than the requester or PR author must verify the exact subject and bind approval to its digest. Provider approval records must match the exact environment, attempt, reviewer and subject before provisioning. This is a proposed design, not an operational approval or private execution path.

The proposed workflow accepts only the exact approved one-file subject lock and a native GitHub-hosted main-branch advisory invocation. It obtains public source anonymously, with no job token permissions, persistent credentials, artifact upload, checkout of other PR content, or write actions. After independent dispatch approval, the Ubuntu job installs KELD’s standard signed-index GTK/WebKitGTK package set into the ephemeral runner and verifies the required development libraries before comparing results. A base/head/preview/tree or inventory drift, unavailable dependency, or an inconsistent evidence snapshot refuses instead of claiming parity.

Each runner uses two fresh full package invocations and three fresh narrow target invocations for three comparisons. The two CLI targets share the full CLI receipt: six full and nine narrow invocations total across the matrix. Full runs precede narrow runs; shared build warmth can favor the narrow side, so any timing is descriptive, not a cache-matched savings claim. Raw comparisons use stock tools within each runner. The proposal validates an allowlisted summary of candidate identities, counts and digests. That validation does not provide a disclosure boundary for the native execution or make a public job private. A summary is advisory observation only, not independent replay.

**Evidence boundary:** Do not upload raw receipts, compiler inputs, JUnit, archives, diagnostic logs, filesystem paths or environment data to public KELD. Independent replay needs original matched artifacts from both scopes on all three platforms in an approved private destination. None is verified here. There is no hosted T3 proof, reuse authority or measured T4 saving. Keep required CI unchanged and T4 disabled.

Fixture verification without native runs: `cd docs/engineering/tia-advisory-review && python3 -B -m unittest -q test_review.py`.
