# Test layout and migration

Load when you move, split or reorganize tests. [`testing.md`](testing.md) owns correctness.

## Layout

- A test shows its action and its expected result. Do not hide them in a helper.
- A fixture builds inputs and resources. An observer reports real facts. Neither decides
  what is correct.
- The code that creates a process, handle or file also cleans it up. Check the product's
  cleanup before the test harness cleans up.
- Keep a helper next to its test. Share it only when a second platform needs the same
  behavior.
- Split a file when it has two responsibilities, not because it is long.

## Extraction and discovery

Do not mix a move with a behavior change.

1. List the tests with `cargo nextest list` before the move, on the native OS.
2. Move one group. Keep the assertions, limits and fixture bytes. Keep the names of the test
   binaries.
3. Search for each old name in scripts, CI filters and `--exact` calls. Update them.
4. List the tests again and compare. A filter that matches zero tests can still exit zero.
5. Run the moved tests.
