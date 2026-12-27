# External research playbook

Load when a decision depends on current facts outside this repository.

## Order of sources

1. Read local code, tests, specs and `git log`.
2. Read the official source: vendor documentation, release notes, a tagged source tree or
   a standard. Context7 helps you find it, but it is not the authority.
3. Run a small local test when the documentation is not clear.
4. If the answer is still missing and it changes a Keld decision, ask the user to run a
   research prompt. Use a prompt from Prompt Tracker (`0monish/prompt-tracker`). Do not
   write a new prompt format.

Forum posts, X, Reddit and generated research reports give leads, not facts. Verify a lead
or label it as not verified.

## Current-documentation receipt

When an external fact decides something, write one line in the PR or the issue:

```text
Fact: <claim>. Source: <official URL, version, date read>.
```

If no official source supports the claim, write `unknown` and do not build on it. A local
refactor needs no receipt.

## Private research and benchmarks

- `docs/research/` is a separate private repository. Commit inside it and run
  `just research-push`. MUST NOT stage it from the Keld root or copy its text to a public
  place.
- Comparison apps live in [`gyldlab/keld-benches`](https://github.com/gyldlab/keld-benches)
  under `{macos|windows|linux}/<framework>/`. A published number links the fixture and its
  commit.
- In a research diagram, each number and relation needs a source. Otherwise its label says
  `inference`, `proposed` or `unknown`.
