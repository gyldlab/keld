# Spec: host-opaque Electron endpoint value codec v0 (GH-544)

- Status: draft
- Tracker: GH-544
- Owner: gyldlab / `@keld/kipc`
- Updated: 2027-01-02
- Pin: 18381b22abd913a7552c3f64ca5f3b55052a48e3

## 1. Goal & non-goals

One bounded TypeScript codec turns an Electron IPC value into bytes and back.
The Bun main process and the macOS preload runtime use the same source.
The Rust host forwards the bytes and does not read them.

The codec is on `main`. This spec describes the codec at the `Pin`.
The owner has not yet approved the content (B-1).

The codec carries these values:

- JSON values and `undefined`
- `Date`
- `Error`, as name, message and optional stack
- class instances, as their own enumerable data properties

Non-goals:

- grants, routing, document identity and the message envelope
- `contextBridge` callbacks
- binary values, `Map`, `Set`, `RegExp`, `MessagePort` and general structured clone
- a second codec, channel or transport

## Parts

| Part | Owns | Load when |
|---|---|---|
| [contract.md](contract.md) | Sections 2, 3, 4 | You change or review the bytes, limits or refusals |
| [delivery.md](delivery.md) | Sections 5, 6, 7, 9, 10 | You need the tests, the evidence or the open points |

## Current blockers

- B-1
- B-2
- B-3
- B-4
- B-5

## 8. Review gates triggered

- **Public API:** the accepted values and the synchronous typed refusals.
- **Wire protocol:** the private value bytes. No kipc frame, channel or version changes.
- **Permission model, `unsafe`, dependency:** none.
