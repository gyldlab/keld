# Documentation and Mermaid playbook

## Generated docs

- `tools/llms_docs.rs` owns `llms.txt` and `llms-full.txt`. Do not edit them. Run
  `just llms`, then `just llms-check`.
- When you rename or renumber a document, update every link in the same PR.

## Public technical audits

- `docs/audits/README.md` owns the registry. Published reports do not change. Add an
  erratum, or publish a new dated report.
- MUST NOT put private systems, paths or user data in a public report.
- Run `python3 docs/audits/verify.py` and `python3 docs/audits/test_verify.py`.
- Merge an audit PR without a squash or a rebase.

## Diagram selection and meaning

These rules apply to documents, issues, PRs and comments.

- Use a diagram only when it is faster to understand than a sentence or a table. Use one
  diagram for one question, with about 12 nodes or less.
- Select the type by the question of the reader. Do not use `flowchart` for everything.

| Question | Type |
|---|---|
| Which path is taken? | `flowchart` |
| Who sends what, and in which order? | `sequenceDiagram` |
| Which states exist, and what changes them? | `stateDiagram-v2` |
| How are types or modules related? | `classDiagram` |
| How are data records related? | `erDiagram` |
| Which bytes are where in a message? | `packet` |
| How does a measured value change? | `xychart` |
| What part of the total does each cause have? | `pie` |
| Which option is best on two axes? | `quadrantChart` |
| Which branch merges where? | `gitGraph` |
| Which task runs when? | `gantt` |

- Before you write a diagram, open the page of that type in the official
  [Mermaid documentation](https://mermaid.js.org/intro/). Do not write the syntax from memory.
- Start the block with the type name. Do not copy a `---` header from an example.
- Use only these types. Many others refuse `accTitle` or show no picture. For a new type, first
  change `tools/mermaid_docs.rs` and render it.
- Each number and arrow comes from evidence that the text links. Otherwise its label says
  `inference`, `proposed` or `unknown`.
- Give each diagram an `accTitle` and an `accDescr`. Put the words `current` or `target` in
  the labels when both appear. Do not use color alone.

```text
classDef current fill:#dcfce7,stroke:#15803d,color:#052e16,stroke-width:2px
classDef target fill:#dbeafe,stroke:#1d4ed8,color:#172554,stroke-width:2px
classDef showcase fill:#f3e8ff,stroke:#7e22ce,color:#3b0764,stroke-width:2px,stroke-dasharray:5 3
classDef gate fill:#fef3c7,stroke:#b45309,color:#451a03,stroke-width:2px
classDef external fill:#e2e8f0,stroke:#475569,color:#0f172a,stroke-width:2px
classDef denied fill:#fee2e2,stroke:#b91c1c,color:#450a0a,stroke-width:2px
```

## Render evidence

For a changed diagram, run `just mermaid-test`, `just mermaid-check` and
`just mermaid-render-check`. The last one needs Docker and uses a pinned renderer. To see
the picture, run `KELD_MERMAID_KEEP_OUTPUT=1 just mermaid-render-check`, open the SVG in the
folder that it prints, and delete that folder. A valid diagram can still show a wrong relation. Write the result in
the PR. If the renderer cannot run, say so. Do not commit the pictures.

These recipes read only Markdown files in the checkout. For a diagram in an issue, a PR or a
comment, put the block in a temporary `.md` file that Git does not ignore. Delete it after the
check. GitHub has its own Mermaid version: if it shows an error, use a table.
