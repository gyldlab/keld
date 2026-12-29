# Testing playbook

Load for tests, bug fixes, compatibility, fuzzing, process boundaries and platform
behavior.

## Failure-first proof

- For a bug, make a test that fails on the old code and passes with the fix. If you cannot,
  state why.
- A test must fail when its behavior is deleted or returns a constant. If it does not,
  improve it or delete it.
- Compare with an independent result: exact bytes, an error code, an exit status, an OS
  effect or upstream behavior. Do not copy the production algorithm into the test.
- Break the guarded line one time. Confirm that the new test fails at its own assertion, not
  at an earlier error. Then restore the line.
- For each input that you refuse, also test a similar valid input that passes.

## Cases and test shape

- Test the limits that apply: zero, maximum, maximum plus one, split input, malformed input
  and shutdown.
- Wait for a condition, not for time. A timeout only stops a hung test.
- Bind port `0`. Use a temporary directory for each test. Clean up each process, handle and
  file.
- Run a crash or hostile-shutdown test in a child process. Check its output, its exit
  status, the cleanup and the next successful run.
- Prove platform behavior on the real OS. A mock proves only state logic. If you did not run
  an OS, report it as not verified.
- Prove an app-level criterion with the installed app and its real callers. An open window or
  a ready signal is not enough.
- Keep the input of each fuzz failure. Add a fast test with that input.

| Surface | Default proof |
|---|---|
| State, parser, codec, policy | Unit test with exact values, limits and typed errors |
| Files, sockets, IPC, CLI | Integration test with real resources |
| Electron compatibility | Conformance test against the documented upstream behavior |
| Crash, restart, lifetime | Child-process test |
| Hostile input | `cargo-fuzz` target and a small regression test |
| Webview or OS binding | State test and a real-OS smoke test |

## Cross-runtime migration cases

When code moves between Rust and JS, or replaces another runtime:

- Test each real caller and callback, not only the import.
- Compare absent, null, empty, zero and false. Compare encoding, errors and event order.
- Test cancellation before the work starts, during the work and after the commit.
  A rejected call does not prove that the work stopped.
- Check that handles are released one time and that a later call still works.

## CI tiers

A PR runs the tests of the changed packages and of the packages that depend on them.
[`ci.md`](ci.md) owns routing.

## YAGNI

Do not add `proptest`, Loom, Miri or a sanitizer before a real defect needs it. The number
of tests and the coverage percentage prove nothing.
