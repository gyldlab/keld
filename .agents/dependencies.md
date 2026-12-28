# Dependency playbook

Load when you add, update or remove a Cargo crate, a Bun package or Bun.

## Before you add one

Check `std`, Bun and the existing dependencies first. State why they are not enough. A new
dependency is a review gate.

## Authoritative checks

1. Get the version from the registry:
   - Rust: `cargo info <crate> --registry crates-io`
   - Packages: `bun pm view <package> version dist-tags time repository`
   - Bun: the official release page. `bun --version` shows only your local version.
2. Read the release notes. For a major version, read the migration guide.
3. Check the license, advisories, supported targets, enabled features and our Rust version.
4. For a replacement, compare the functions that Keld calls: defaults, errors, cancellation
   and platform behavior. A successful import proves nothing.
5. Write the version, date, source links and breaking changes in the PR.

## Change discipline

- Make each version change its own PR.
- Change the manifest and the lockfile together, with Cargo or Bun.
- Test each affected target. Report each target that you did not run.
- If the update breaks something, fix it in the PR or reject the update.
