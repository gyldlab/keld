# Endpoint codec qualification

Part of: [index](index.md)
Owns: sections 5, 6, 7, 9 and 10

## 5. Boundaries

- Implement in: the codec, its tests in `packages/@keld/kipc/src`, and the generated preload bundle.
- Must not touch: Rust decoding of values, kipc frames and channels, guard policy, a second codec.

## 6. Tasks

### T-1: Approve this contract

- **Blocked by:** none

The owner reviews the exact content, decides Q-1 and records the approval. This closes B-1.

### T-2: Close the test gaps

- **Blocked by:** none

Add a committed test for each gap in section 7. Show that each negative control turns RED.

### T-3: Run the vectors in the preload bundle

- **Blocked by:** none

Run the §4.3 vectors against the generated bundle in the existing bundle test. This closes B-3.

### T-4: Record native acceptance

- **Blocked by:** none

The GH-464 owner records the native results and changes the conformance entries. This closes B-4.

## 7. Test plan & evidence

Test files are in `packages/@keld/kipc/src`, unless the table names a different package.

| Criterion | Committed test | Gap |
|---|---|---|
| AC-1 | `preload-runtime-generated.test.ts` in `packages/@keld/electron/src` | The vectors do not run in the bundle (B-3) |
| AC-2 | `endpoint-contract-boundaries.test.ts`, `endpoint-prototype-regressions.test.ts` | none |
| AC-3 | `endpoint-value-codec-hostile.test.ts`, `endpoint-native-labels.test.ts`, `endpoint-hostile-input.test.ts` | Unproxied `Promise`, primitive BigInt, `URL`, `URLSearchParams`, `Blob`, `SharedArrayBuffer` |
| AC-4 | `endpoint-hostile-input.test.ts`, `endpoint-value-codec-hostile.test.ts` | Cycle, shared object, sparse array, non-finite number, enumerable accessor, Error field checks, unproxied `Date` lookalike |
| AC-5 | `endpoint-contract-boundaries.test.ts`, `endpoint-prototype-regressions.test.ts`, `endpoint-hostile-input.test.ts` | none |
| AC-6 | `endpoint-contract-boundaries.test.ts`, `endpoint-value-codec-hostile.test.ts` | The three visits of an Error, the exact array key limits |
| AC-7 | none | All. E-1 checked it one time |
| AC-8 | `preload-runtime.test.ts` in `packages/@keld/electron/src` | none |

The tests use no ports, sleeps or native windows.

### E-1: Behavior probe

- **Run:** a temporary Bun script called the codec for each row in §4.3 to §4.6.
- **n:** one run for each input.
- **Environment:** macOS arm64, Bun 1.5.0, the codec at the `Pin`.
- **Limits:** the script is not committed. It ran in Bun and not in WebKit.

### E-2: Mutation check of the vectors

- **Run:** nine single faults in a copy of the codec, each against `endpoint-contract-boundaries.test.ts`.
- **n:** nine faults. All turned RED, and the unchanged copy passed.
- **Environment:** macOS arm64, Bun 1.5.0.
- **Limits:** the faults cover number sign, `Date` byte order, key order, Error stack, depth, nodes and tag `0a`.

### E-3: Vectors in the preload bundle

- **Run:** a temporary script ran 14 §4.3 vectors in the generated bundle, in a Bun `node:vm` context.
- **n:** one run. All bytes matched.
- **Environment:** macOS arm64, Bun 1.5.0.
- **Limits:** the script is not committed. A `node:vm` context is not WebKit.

## 9. Perf impact

None. This change edits the spec and one test. GH-545 owns the cost of large messages.

## 10. Open questions, blockers & unknowns

### Q-1: Does the owner accept the contract as it is on `main`?

This includes the tags, the limits, the error codes and the known limits in §4.6.
Recommendation: accept the bytes and the limits.
Track a typed refusal for the silent `{}` results as a code change under GH-544.

### B-1: Exact-content approval

- **Status:** open
- **Owner:** the GH-544 owner, with a public API and wire protocol review
- **Impact:** the status of this spec stays `draft`, although the code is on `main`.
- **Check:** an approval comment that names the exact commit.

### B-2: Memory bound for key enumeration

- **Status:** open
- **Owner:** the GH-544 owner
- **Impact:** Keld must not claim a memory limit for the encoder when an object has very many keys.
- **Check:** complete U-1, then accept the result or add a stricter input rule.

### B-3: Vectors in the preload bundle

- **Status:** open
- **Owner:** the GH-544 owner
- **Impact:** the GH-544 criterion for vectors in both endpoint builds stays open.
- **Check:** T-3 passes in hosted CI.

### B-4: Native acceptance

- **Status:** open
- **Owner:** the GH-464 owner
- **Impact:** these tests do not permit a change to a conformance entry.
- **Check:** a native run that GH-464 accepts.

### B-5: Architecture 02 names a different codec

- **Status:** open
- **Owner:** GH-540, in [PR #1122](https://github.com/gyldlab/keld/pull/1122)
- **Impact:** architecture 02 §5 describes a `postcard` value type with `Map`, `Set` and binary values for `invoke`.
- **Check:** PR #1122 or its successor aligns §5 with this codec.

### U-1: Engine memory in `Reflect.ownKeys`

UNKNOWN: how much memory the engine uses for the key list of a large object.
Check: encode objects with 1,000, 100,000 and 1,000,000 own keys, each in a new process.
Record the peak memory of each process in Bun and in a WebKit page. Compare it with a run that does not encode.
