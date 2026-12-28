# Spec: local macOS application packaging: opening documents

Part of: [index](index.md)
Owns: Files opened from Finder and Dock clicks

## 4. Design: opening documents

### 4.9 Opening documents and Dock clicks

macOS hands an app the files that a user opens from Finder, and its Dock clicks, as
one-way notices. The Host forwards them on the lifecycle channel only for an installed
original app, and only to its current, authenticated role
([wire tags](../../architecture/02-ipc.md)).

- A path is a notice, not a grant. File access stays with the existing permission
  owners. Each path must be absolute, valid UTF-8 and at most 4096 bytes, with no `..`
  part, NUL or backslash. Web addresses and other schemes are refused.
- Opening several files sends one notice for each file, in order. A refused item does
  not stop the others.
- Files opened during the first start wait in the Host, at most 128 of them, until the
  app is ready and subscribed. They are reported and dropped if that first role ends.
- A file that cannot be delivered or kept, for example while a crashed app process is
  being replaced, is reported as `KELD-WV-015` and dropped. The user opens it again.
- `@keld/electron` turns the notices into `open-file` and `activate`. It announces
  `will-finish-launching` once, before `ready`, because Electron apps add their
  `open-file` listener there. It does so after a restart too. Unlike Electron, a file
  that starts the app arrives after `ready`, because no notice may reach an app process
  that the Host has not admitted. It keeps early notices until a listener exists, within
  the ring budget; further ones are reported and dropped. They never end the session.
