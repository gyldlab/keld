# GH-1184 acceptance criteria group 16

Part of: [index](index.md)
Owns: Section 3 acceptance criteria AC-17 through AC-17

## 3. Acceptance criteria: source rows 46 to 46

### AC-17: Receipt
- **Given:** A Windows acceptance claim
- **When:** Validate the native acceptance receipt against the listed evidence fields and negative-control outputs.
- **Then:** Runtime `BrowserVersionString`, OS build, head, the pinned Bun version, manifest digest, preload digest, main-code digest, per-AC effect and credit counters, the actual terminal order, each RED control's output.
- **Negative control:**
  - **Single fault:**
    - Drop the runtime string
    - . mark `WebMessageReceived` mocked
  - **At-risk precondition:**
    - The receipt validator checks the runtime BrowserVersionString.
    - The receipt validator checks native rather than mocked WebMessageReceived evidence.
  - **Expected RED:**
    - validator → RED
    - validator → RED Source note: .
