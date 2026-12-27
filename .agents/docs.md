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

- Use a diagram for steps with branches, message order or states. Use text or a table for
  everything else.
- Use `flowchart` for decisions, `sequenceDiagram` for messages, `stateDiagram-v2` for
  states and `erDiagram` for data.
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
`just mermaid-render-check`. The last one needs Docker and uses a pinned renderer. Look at
the picture one time: a valid diagram can still show a wrong relation. Write the result in
the PR. If the renderer cannot run, say so. Do not commit the pictures.
