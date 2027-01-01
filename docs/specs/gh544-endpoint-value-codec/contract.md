# Endpoint codec contract

Part of: [index](index.md)
Owns: sections 2, 3 and 4

## 2. Spec refs

- [GH-544](https://github.com/gyldlab/keld/issues/544) owns this codec. No other module may define one.
- [GH-545](../gh545-document-sized-messages.md) owns the byte limit and the reason for tag `0a`.
- [Architecture 04](../../architecture/04-electron-compat.md) owns what the application sees after a refusal.
- [Architecture 02](../../architecture/02-ipc.md) §5 names a different codec for `invoke` (B-5).
- [The error registry](../../engineering/keld-error-codes.md) owns the text of `KELD-COMPAT-100` to `KELD-COMPAT-102`.
- [GH-462](../gh462-completion-backed-evaluation.md) plans to use this codec for `executeJavaScript` results.

## 3. Acceptance criteria

Section 7 names the test for each criterion and each test gap.

### AC-1: Both endpoints use one source

- **Given:** the codec source and the checked-in preload bundle.
- **When:** the generator check builds the bundle again with the pinned Bun.
- **Then:** the new output equals the checked-in bundle, byte for byte.
- **Negative control:**
  - **Single fault:** edit only the checked-in bundle.
  - **At-risk precondition:** the unedited bundle passes the check.
  - **Expected RED:** the check reports a stale bundle.

### AC-2: Supported values keep their meaning

- **Given:** the values in §4.3.
- **When:** the codec encodes each value and decodes its literal bytes.
- **Then:** the bytes match the table, and the decoded value matches the input. `-0` keeps its sign.
- **Negative control:**
  - **Single fault:** add `+ 0` to the number before the write.
  - **At-risk precondition:** `-0` reaches the number writer.
  - **Expected RED:** the `-0` vector differs in its last byte.

### AC-3: Unsupported types refuse

- **Given:** each type in the first row of the §4.4 table, at the root or nested.
- **When:** the caller encodes the value.
- **Then:** the codec throws `KELD-COMPAT-100` and returns no bytes. §4.6 lists the exceptions.
- **Negative control:**
  - **Single fault:** remove the `Map` checks.
  - **At-risk precondition:** a `Map` reaches the encoder.
  - **Expected RED:** the `Map` encodes as an empty object and no error appears.

### AC-4: Malformed input refuses and no getter runs

- **Given:** each malformed input in the §4.4 table.
- **When:** the caller encodes the value.
- **Then:** the codec throws `KELD-COMPAT-101`. It does not call a getter of the value.
- **Negative control:**
  - **Single fault:** read `error.stack` and not its own descriptor.
  - **At-risk precondition:** the Error has an own `stack` getter with a counter.
  - **Expected RED:** the counter is not zero.

### AC-5: The decoder refuses hostile bytes

- **Given:** the hostile payloads in §4.3.
- **When:** the receiver decodes each payload.
- **Then:** the decoder throws the typed error in the table. No prototype changes.
- **Negative control:**
  - **Single fault:** remove the key order check.
  - **At-risk precondition:** the payload is valid except for its key order.
  - **Expected RED:** the decoder returns an object.

### AC-6: Each limit accepts its maximum and refuses one more

- **Given:** a value at each limit in §4.5, and a value one above it.
- **When:** the codec encodes and decodes both values.
- **Then:** the first value passes. The second value throws `KELD-COMPAT-102`.
- **Negative control:**
  - **Single fault:** change the node limit to 255.
  - **At-risk precondition:** the 256-visit value is inside all other limits.
  - **Expected RED:** the 256-visit value refuses.

### AC-7: Results share no memory with their input

- **Given:** an encoded value and a decoded payload.
- **When:** the caller changes the original value or bytes, or calls the codec again.
- **Then:** the earlier result does not change.
- **Negative control:**
  - **Single fault:** return a view of one output buffer that all calls share.
  - **At-risk precondition:** the caller keeps the first result and encodes a second value.
  - **Expected RED:** the first result shows the bytes of the second value.

### AC-8: An application request and its reply cross

- **Given:** a page request with a numeric `reqId` and a reply for it.
- **When:** the preload runtime sends the request and receives the reply.
- **Then:** the reply reaches the callback of that request.
- **Negative control:**
  - **Single fault:** drop `reqId` from the reply.
  - **At-risk precondition:** the request is active.
  - **Expected RED:** the runtime refuses the reply.

## 4. Design

### 4.1 Owner and callers

The owner is `packages/@keld/kipc/src/endpoint-value-codec.ts`. It exports:

- `encodeEndpointValue` and `decodeEndpointValue` for one value
- `encodeEndpointArguments` and `decodeEndpointArguments` for an IPC argument list
- `CompatCodecError`, with `kind` and `code`
- the three limits `ENDPOINT_VALUE_LIMIT`, `ENDPOINT_VALUE_DEPTH` and `ENDPOINT_VALUE_NODES`

| Caller | Use |
|---|---|
| `packages/@keld/electron/src/ipc-main.ts:143` | Decode a page message |
| `packages/@keld/electron/src/ipc-main.ts:192` | Encode `event.reply` |
| `packages/@keld/electron/src/browser-window.ts:323` | Encode `webContents.send` |
| `packages/@keld/electron/src/preload-runtime.ts:674` | Encode `ipcRenderer.send` |
| `packages/@keld/electron/src/preload-runtime.ts:1225` | Decode a message from the main process |
| `packages/@keld/electron/src/preload-runtime.ts:793` | Encode the arguments of a page callback |
| `packages/@keld/electron/src/preload-runtime.ts:483` | Decode the arguments of a page callback |

`packages/@keld/electron/scripts/preload-runtime-codegen.ts` builds the preload bundle from this source.
Do not edit the bundle.
The Rust host checks only the payload length (`crates/keld-ipc/src/compat_control.rs:186`).

The bytes carry no principal, grant, URL or document identity. A codec error is local.
It does not prove what the host did, and it does not permit a retry.

### 4.2 Bytes

One tagged value uses the full payload. The payload has no version field.
All integers are little-endian. Text is strict UTF-8 with no repair of lone surrogates.

| Tag (hex) | Content | Value |
|---|---|---|
| `00` | none | `undefined` |
| `01` | none | `null` |
| `02`, `03` | none | `false`, `true` |
| `04` | finite f64 | Number. Keeps `-0` |
| `05` | u16 byte length, text | String up to 65,535 bytes |
| `06` | u16 count, then the values | Array |
| `07` | u16 count, then for each property: u16 key length, key, value | Object |
| `08` | signed i64 milliseconds | `Date`, from -8,640,000,000,000,000 to 8,640,000,000,000,000 |
| `09` | name, message, stack marker `00` or `01`, optional stack | `Error` |
| `0a` | u32 byte length, text | String above 65,535 bytes |

- Object keys are in ascending order of their raw UTF-8 bytes, without the length prefix. Duplicates refuse.
- Tag `0a` refuses a length that tag `05` can carry. Thus each string has one form.
- A key and each text in tag `09` have a u16 length. Above 65,535 bytes they refuse with `KELD-COMPAT-102`.

**Objects.** The encoder writes own enumerable string-keyed data properties.
It ignores the prototype and non-enumerable string keys.
An own `__proto__` key refuses in both directions, also when it is not enumerable.
`constructor` and `prototype` are ordinary keys.
The decoder defines each property directly, so an inherited setter cannot run.

**Arrays.** An array must have each index from 0 to its length minus 1, as a data property.
The encoder ignores other non-enumerable string keys. An array subclass becomes a plain array.

**Dates.** The encoder reads the internal time value.
A `Date` from a different realm or with a replaced prototype still encodes as a `Date`.

**Errors.** The encoder reads only the own `name`, `message` and `stack` descriptors.
A missing name becomes `"Error"`, and a missing message becomes `""`. A missing stack stays absent.
Other properties, `cause` and the subclass do not cross.

### 4.3 Golden vectors

The bytes come from the table in §4.2. They are not copied from the encoder.

| Input | Bytes (hex) |
|---|---|
| `undefined`, `null`, `false`, `true` | `00`, `01`, `02`, `03` |
| `1` | `04 00 00 00 00 00 00 f0 3f` |
| `-0` | `04 00 00 00 00 00 00 00 80` |
| `"a"` | `05 01 00 61` |
| `[null, undefined]` | `06 02 00 01 00` |
| `{ a: 1 }`, or a class instance with own `a = 1` | `07 01 00 01 00 61 04 00 00 00 00 00 00 f0 3f` |
| `{ z: null, aa: true }` | `07 02 00 02 00 61 61 03 01 00 7a 01` |
| U+10000 key: `true`, U+E000 key: `null` | `07 02 00 03 00 ee 80 80 01 04 00 f0 90 80 80 03` |
| `new Date(0)` | `08 00 00 00 00 00 00 00 00` |
| `new Date(1)` | `08 01 00 00 00 00 00 00 00` |
| `new Date(-1)` | `08 ff ff ff ff ff ff ff ff` |
| `Error("x")` without a stack | `09 05 00 45 72 72 6f 72 01 00 78 00` |
| `Error("x")` with stack `"z"` | `09 05 00 45 72 72 6f 72 01 00 78 01 01 00 7a` |
| 65,536 characters `x` | `0a 00 00 01 00`, then 65,536 times `78` |

The `aa` and `z` keys detect a sort by length. The U+E000 and U+10000 keys detect a UTF-16 sort.

| Hostile bytes (hex) | Fault | Code |
|---|---|---|
| `ff` | Unknown tag | `KELD-COMPAT-101` |
| `04 00` | Truncated number | `KELD-COMPAT-101` |
| `00 00` | Trailing byte | `KELD-COMPAT-101` |
| `07 01 00 09 00 5f 5f 70 72 6f 74 6f 5f 5f 01` | `__proto__` key | `KELD-COMPAT-101` |
| `07 02 00 04 00 f0 90 80 80 03 03 00 ee 80 80 01` | UTF-16 key order | `KELD-COMPAT-101` |
| `07 02 00 01 00 7a 01 02 00 61 61 03` | Key order by length | `KELD-COMPAT-101` |
| `0a 01 00 00 00 61` | Short text in tag `0a` | `KELD-COMPAT-101` |
| `06 ff ff` | Count above the node limit | `KELD-COMPAT-102` |

### 4.4 Refusals

Each refusal is a synchronous `CompatCodecError`.

| Code | Kind | Inputs |
|---|---|---|
| `KELD-COMPAT-100` | `UnsupportedValue` | Function, Symbol, BigInt, boxed primitive, `Promise`, `Map`, `Set`, `WeakMap`, `WeakSet`, `RegExp`, `ArrayBuffer`, `SharedArrayBuffer`, `DataView`, typed array, `Buffer`, `URL`, `URLSearchParams`, `Blob` |
| `KELD-COMPAT-100` | `UnsupportedValue` | An object that inherits from `Date.prototype` and has no internal time value |
| `KELD-COMPAT-101` | `MalformedValue` | `NaN`, infinity, invalid `Date`, lone surrogate, cycle, or the same object two times |
| `KELD-COMPAT-101` | `MalformedValue` | Sparse array, extra enumerable array key, enumerable accessor, symbol key, own `__proto__` key |
| `KELD-COMPAT-101` | `MalformedValue` | An Error whose own name, message or stack is an accessor or not a string |
| `KELD-COMPAT-101` | `MalformedValue` | A Proxy trap that throws, a revoked Proxy, or hostile bytes |
| `KELD-COMPAT-102` | `CodecLimit` | A value above a limit in §4.5 |

Code that runs in a trap cannot supply its own codec error. The codec accepts only an error
that the same call made.

### 4.5 Limits

| Limit | Maximum | Counting rule |
|---|---|---|
| Encoded bytes | 8,388,608 | The full payload, in both directions |
| Depth | 16 | The root is level 1. A scalar leaf uses a level |
| Value nodes | 256 | Each tagged value, with the root |
| Visits | 256 | Each tagged value, each own key of an object, and three for each `Error` |
| IPC arguments | 16 | Only in the two argument functions |
| Own keys of one array | 257 | With `length`. Encoder only |
| Array key checks | 1,024 | One for each array and one for each of its own keys. Encoder only |

- In the encoder, a non-enumerable string key also uses a visit.
- The argument list is the root array, so it uses one level and one node.
- A plain value can be an array of more than 16 items.
- The host uses the same byte limit: `crates/keld-ipc/src/compat_control.rs:24`.

### 4.6 Known limits

These are facts about the code at the `Pin`. Q-1 asks the owner to accept them or to change the code.

| Input | Result |
|---|---|
| `Error`, `Promise`, `Blob`, `URL` or `URLSearchParams` with a replaced prototype | Encodes as its own enumerable data properties, usually `{}` |
| `Error` or `Promise` from a different JavaScript realm | The same. Its prototype is not the prototype that the codec knows |
| A Proxy of a native value whose prototype was replaced, such as a `Map` | The same. The Proxy hides the internal state |
| Other host objects, such as `Headers`, `FormData`, `Response`, `WeakRef` or `MessagePort` | The same. The codec does not know these types |
| `TypeError` or other Error subclass with an inherited name | The name becomes `"Error"` |

The data of such an object is lost without an error. Its hidden state never enters the bytes.

**Proxy.** A Proxy trap can run any code of the caller. The codec cannot limit the time or memory of a trap.

**Key enumeration.** `Reflect.ownKeys` returns the full key list before the codec can count it.
The codec then refuses a large list before it reads a descriptor.
UNKNOWN: the memory that the engine uses for that list. U-1 names the check.

### 4.7 Memory and lifetime

The encoder copies the value into new bytes before the caller sends them.
The decoder copies its input first, so a later change to the input has no effect.
The module keeps no value after a call. It has no persisted state and needs no migration.
