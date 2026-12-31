# External research playbook

Load when a decision or a public claim depends on a fact outside this repository.

## Order of sources

1. Read local code, tests, specs and `git log`.
2. Read the official source: vendor documentation, release notes, a tagged source tree, a
   standard or the original paper. Context7 helps you find it, but it is not the authority.
3. Check that the source covers the version and the OS that Keld uses.
4. Look for evidence against the claim: a changelog, an open upstream issue, or the source
   code. If two sources disagree, the source code at the pinned version or a local test wins.
5. Run a small local test when the documentation is not clear.
6. If the answer is still missing and it changes a Keld decision, ask the user to run a
   research prompt. Use a prompt from Prompt Tracker (`0monish/prompt-tracker`). Do not
   write a new prompt format.

Forum posts, X, Reddit, search summaries and agent reports give leads, not facts. Verify a lead
or label it as not verified.

## Current-documentation receipt

When an external fact decides something, write one line in the PR or the issue. Cite only a
source that you opened:

```text
Fact: <claim>. Source: <official URL, version, date read>.
```

If only a local test supports the claim, write `observed on <version, OS>`. If nothing supports
it, write `unknown` and do not build on it. A local refactor needs no receipt.

## Private research and benchmarks

- `docs/research/` is a separate private repository. Commit inside it and run
  `just research-push`. MUST NOT stage it from the Keld root or copy its text to a public
  place.
- Comparison apps live in [`gyldlab/keld-benches`](https://github.com/gyldlab/keld-benches)
  under `{macos|windows|linux}/<framework>/`. A published number links the fixture and its
  commit.
