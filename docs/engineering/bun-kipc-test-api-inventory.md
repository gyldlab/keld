# Bun compatibility APIs in the KIPC test fixtures

Both files run under **Bun**, including the JavaScript they generate. The layout
runner [starts `bun`][spawn], not `node`. A `node:*` import here uses Bun's
[Node.js compatibility layer][compat]; none of these imports requires a separate
Node.js process. This inventory covers explicit module imports in two test files
only, not transitive helpers or production code. [#1087][policy] owns the policy
decision; this is the evidence for [#1088][issue].

## Test code on main

Line links pin [`acd4f3e`][main]. The last column records a recommendation, not
a change to the tests. Bun recommends [`Bun.file` and `Bun.write`][io] for
supported file I/O, but points to `node:fs` for directory operations. The
[Bun API index][apis] provides the native API names.

### `packages/@keld/kipc/test/bundle-layout.ts`

| Import | Use | Decision and constraint |
| --- | --- | --- |
| [8][bf] · `node:fs` · `mkdtempSync` | [40][dir] creates one directory per run. | **Keep.** Creating a file with `Bun.write` does not allocate a unique directory. |
| [8][bf] · `node:fs` · `existsSync` | [79][evals] treats a missing evaluation log as zero entries. | **Research** `Bun.file(path).exists()` together with the read. An extra await can change which writes are visible. |
| [8][bf] · `node:fs` · `readFileSync` | [80][evals] reads the log as UTF-8 before cleanup. | **Research** `Bun.file(path).text()`. Preserve empty-log handling and the count of nonempty lines at the same observation point. |
| [8][bf] · `node:fs` · `rmSync` | [87–90][cleanup] removes the temporary tree in `finally`. | **Keep.** Single-file deletion is not recursive, forced directory cleanup. |
| [9][bo] · `node:os` · `tmpdir` | [40][dir] supplies the platform's temporary root. | **Keep.** A fixed `/tmp` would ignore Windows paths and environment overrides. |
| [10][bp] · `node:path` · `join` | Builds [fixture paths][dir], the [runner path][spawn], [bundle outputs][outputs] and [transport path][transport]. | **Keep.** URL resolution is not a native path join; preserve platform separators and parent-directory normalization. |

### `packages/@keld/kipc/src/transport-stamp.test.ts`

| Import | Use | Decision and constraint |
| --- | --- | --- |
| [8][sf] · `node:fs` · `readFileSync` | [24–25][canonical] loads the canonical bytes at module initialization. | **Research** `Bun.file(path).arrayBuffer()`. Preserve the byte view, [UTF-8 conversion][utf8] and initialization order. An asynchronous read returning an `ArrayBuffer` is not a drop-in replacement for a `Buffer`. |
| [9][sp] · `node:path` · `join` | Resolves [the source][canonical] and [staged scripts][staged], [bundle][bundle] and [copy][copy]. | **Keep.** These are host file paths passed to local I/O, not URLs. |

## Imports inside generated JavaScript

These are also test-only Bun compatibility imports. An import scan limited to
top-level TypeScript misses the strings below.

| Generator and import | Purpose | Decision and constraint |
| --- | --- | --- |
| [bundle-layout.ts:124][worker] · `node:worker_threads` · `isMainThread` | Labels reports as main or worker. | **Research** [`Bun.isMainThread`][thread]. Verify both labels in the bundled entry and worker, not just the top-level test. |
| [bundle-layout.ts:132][append] · `node:fs` · `appendFileSync` | Adds one line per evaluation to the shared log. | **Keep.** A replacement must append without truncation and commit the line before the report. `Bun.write` alone does not express that ordering. |
| [transport-stamp.test.ts:202][remove] · `node:fs` · `rmSync` | Removes the staged file at [one][first] of [two][second] specific times. | **Keep.** `Bun.file(path).delete()` is asynchronous. Starting a deletion is not proof the file is gone when the next step begins. |
| [transport-stamp.test.ts:203][copy-path] · `node:path` · `join` | Resolves the copy relative to the generated entry's directory. | **Keep.** The generated process must address the same native file the test wrote, regardless of working directory. |

## What changed since PR #1086?

At [the PR head][pr], `bundle-layout.ts` had one extra direct dependency.
The current [Windows branch][dir] calls an imported helper instead. The helper's
own imports are outside this inventory.

| Historical test-only import | Purpose | Decision and constraint |
| --- | --- | --- |
| [bundle-layout.ts:8][bc-old] · `node:crypto` · `randomBytes` | [41][random-old] generated a 32-byte random suffix, encoded as hex, for the Windows pipe name. Bun supplied the API. | **Historical only.** [Web Crypto][web] [`getRandomValues`][random] fills a typed array; it would still need equivalent hex encoding. No migration in this file. |

The other symbols above also occur at that revision: [layout imports][bi-old],
[generated layout code][bg-old], [stamp imports][si-old] and
[generated stamp code][sg-old]. The same roles and recommendations apply.

[issue]: https://github.com/gyldlab/keld/issues/1088
[policy]: https://github.com/gyldlab/keld/issues/1087
[main]: https://github.com/gyldlab/keld/commit/acd4f3e5ec31245a0225459bdd293b951d0438b3
[pr]: https://github.com/gyldlab/keld/pull/1086
[compat]: https://bun.com/docs/runtime/nodejs-compat
[io]: https://bun.com/docs/runtime/file-io
[apis]: https://bun.com/docs/runtime/bun-apis
[thread]: https://bun.com/reference/bun/isMainThread
[web]: https://bun.com/docs/runtime/web-apis
[random]: https://developer.mozilla.org/en-US/docs/Web/API/Crypto/getRandomValues
[bf]: https://github.com/gyldlab/keld/blob/acd4f3e5ec31245a0225459bdd293b951d0438b3/packages/@keld/kipc/test/bundle-layout.ts#L8
[bo]: https://github.com/gyldlab/keld/blob/acd4f3e5ec31245a0225459bdd293b951d0438b3/packages/@keld/kipc/test/bundle-layout.ts#L9
[bp]: https://github.com/gyldlab/keld/blob/acd4f3e5ec31245a0225459bdd293b951d0438b3/packages/@keld/kipc/test/bundle-layout.ts#L10
[dir]: https://github.com/gyldlab/keld/blob/acd4f3e5ec31245a0225459bdd293b951d0438b3/packages/@keld/kipc/test/bundle-layout.ts#L40-L45
[spawn]: https://github.com/gyldlab/keld/blob/acd4f3e5ec31245a0225459bdd293b951d0438b3/packages/@keld/kipc/test/bundle-layout.ts#L60-L69
[evals]: https://github.com/gyldlab/keld/blob/acd4f3e5ec31245a0225459bdd293b951d0438b3/packages/@keld/kipc/test/bundle-layout.ts#L79-L86
[cleanup]: https://github.com/gyldlab/keld/blob/acd4f3e5ec31245a0225459bdd293b951d0438b3/packages/@keld/kipc/test/bundle-layout.ts#L87-L90
[outputs]: https://github.com/gyldlab/keld/blob/acd4f3e5ec31245a0225459bdd293b951d0438b3/packages/@keld/kipc/test/bundle-layout.ts#L105-L115
[transport]: https://github.com/gyldlab/keld/blob/acd4f3e5ec31245a0225459bdd293b951d0438b3/packages/@keld/kipc/test/bundle-layout.ts#L120-L122
[worker]: https://github.com/gyldlab/keld/blob/acd4f3e5ec31245a0225459bdd293b951d0438b3/packages/@keld/kipc/test/bundle-layout.ts#L124-L129
[append]: https://github.com/gyldlab/keld/blob/acd4f3e5ec31245a0225459bdd293b951d0438b3/packages/@keld/kipc/test/bundle-layout.ts#L132-L134
[sf]: https://github.com/gyldlab/keld/blob/acd4f3e5ec31245a0225459bdd293b951d0438b3/packages/@keld/kipc/src/transport-stamp.test.ts#L8
[sp]: https://github.com/gyldlab/keld/blob/acd4f3e5ec31245a0225459bdd293b951d0438b3/packages/@keld/kipc/src/transport-stamp.test.ts#L9
[canonical]: https://github.com/gyldlab/keld/blob/acd4f3e5ec31245a0225459bdd293b951d0438b3/packages/@keld/kipc/src/transport-stamp.test.ts#L24-L25
[utf8]: https://github.com/gyldlab/keld/blob/acd4f3e5ec31245a0225459bdd293b951d0438b3/packages/@keld/kipc/src/transport-stamp.test.ts#L41-L45
[staged]: https://github.com/gyldlab/keld/blob/acd4f3e5ec31245a0225459bdd293b951d0438b3/packages/@keld/kipc/src/transport-stamp.test.ts#L113-L118
[bundle]: https://github.com/gyldlab/keld/blob/acd4f3e5ec31245a0225459bdd293b951d0438b3/packages/@keld/kipc/src/transport-stamp.test.ts#L151-L164
[copy]: https://github.com/gyldlab/keld/blob/acd4f3e5ec31245a0225459bdd293b951d0438b3/packages/@keld/kipc/src/transport-stamp.test.ts#L194-L195
[remove]: https://github.com/gyldlab/keld/blob/acd4f3e5ec31245a0225459bdd293b951d0438b3/packages/@keld/kipc/src/transport-stamp.test.ts#L202
[copy-path]: https://github.com/gyldlab/keld/blob/acd4f3e5ec31245a0225459bdd293b951d0438b3/packages/@keld/kipc/src/transport-stamp.test.ts#L203-L205
[first]: https://github.com/gyldlab/keld/blob/acd4f3e5ec31245a0225459bdd293b951d0438b3/packages/@keld/kipc/src/transport-stamp.test.ts#L212
[second]: https://github.com/gyldlab/keld/blob/acd4f3e5ec31245a0225459bdd293b951d0438b3/packages/@keld/kipc/src/transport-stamp.test.ts#L229
[bc-old]: https://github.com/gyldlab/keld/blob/e2b3a3bb38b25eefc65087ec111d11faa41b036b/packages/@keld/kipc/test/bundle-layout.ts#L8
[random-old]: https://github.com/gyldlab/keld/blob/e2b3a3bb38b25eefc65087ec111d11faa41b036b/packages/@keld/kipc/test/bundle-layout.ts#L41
[bi-old]: https://github.com/gyldlab/keld/blob/e2b3a3bb38b25eefc65087ec111d11faa41b036b/packages/@keld/kipc/test/bundle-layout.ts#L9-L11
[bg-old]: https://github.com/gyldlab/keld/blob/e2b3a3bb38b25eefc65087ec111d11faa41b036b/packages/@keld/kipc/test/bundle-layout.ts#L100-L110
[si-old]: https://github.com/gyldlab/keld/blob/e2b3a3bb38b25eefc65087ec111d11faa41b036b/packages/@keld/kipc/src/transport-stamp.test.ts#L8-L9
[sg-old]: https://github.com/gyldlab/keld/blob/e2b3a3bb38b25eefc65087ec111d11faa41b036b/packages/@keld/kipc/src/transport-stamp.test.ts#L165-L167
