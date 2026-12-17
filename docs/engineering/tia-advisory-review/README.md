# TIA advisory review proposal

This is an inert review copy staged in KELD. It does not add or change a workflow, required check, router, or reuse policy. The `.yml.proposal` is not under `.github/workflows`, and the subject lock is disabled with all identity fields unset. There is no request here to create another repository or PR.

The proposed producer compares fresh full Core/CLI packages to the exact reviewed Core handover family and both complete CLI reader targets on Ubuntu, macOS, and Windows. It uses stock native receipt and parity tools. The current draft executable wiring intentionally excludes `gyldlab/keld`. An in-repository advisory job would require separate review and an explicit adaptation that preserves the required full-package route and guard checks. Do not rename this template into an active workflow or set a local Git object as a provider preview.

Before any approved hosted comparison, independently verify the exact one-file PR/base/source/preview tree, runner dependencies, and original provider job attempts and artifacts. Then use the comparator on all nine original receipt pairs. Fixture and planner results are not hosted execution. Neither this review copy nor eventual T3 comparison authorizes result reuse, proves T4 savings, or changes production.

For local fixture checks only:
```sh
cd docs/engineering/tia-advisory-review
python3 -B -m unittest -q test_review.py
```
