# Repository instructions

These instructions apply throughout CargoPets.

## Start here

- Read [README.md](README.md), [PLAN.md](PLAN.md), and any applicable nested `AGENTS.md` before editing.
- Inspect Git status and read the code, tests, and documents that define the affected behavior.
- Follow the [milestone workflow](docs/agent-workflows/codex-milestone-workflow.md) to plan work and hand it off.
- Follow the [documentation rules](docs/agent-workflows/codex-documentation-rules.md) and select checks from the [validation workflow](docs/agent-workflows/codex-validation-workflow.md).
- Preserve unrelated work and existing behavior unless the task changes the contract.

## Rust and Cargo

- Use Rust 2024 and the current stable toolchain through the commands in [README.md](README.md#проверки).
- Change the edition or adopt nightly only when explicitly requested.
- If the project adopts a minimum supported Rust version (MSRV), declare it in `package.rust-version`, document it in the README, and verify builds and tests on that version.
- Treat `Cargo.toml` as the source for package settings, dependencies, and features.
- Keep `Cargo.lock` in Git, update it through Cargo with dependency changes, and review the resulting version changes.
- Use `--locked` for routine build, test, and dependency checks.
- Add a dependency or enable a Cargo feature for a concrete need.
  Check its maintenance, license, known vulnerabilities, and toolchain compatibility.
- Keep credentials, private configuration, and personal data out of source, examples, fixtures, logs, and reports.

## Implementation and tests

- Use rustfmt and address Clippy findings.
  Scope any lint exception to the affected item and explain its rationale.
- Prefer concrete types and the narrowest visibility.
  Use enums for finite states, `Option` for absence, and borrowed inputs when the function needs no ownership.
- Use `Result` for recoverable failures.
  Propagate errors with `?` and add actionable context at the relevant boundary.
  Reserve panics, `unwrap`, and `expect` for tests and justified invariants.
- Use safe Rust by default.
  Keep required `unsafe` blocks small and explain the upheld invariants in `// SAFETY:` comments.
  Document caller obligations for public unsafe APIs.
- Cover new and changed behavior with focused tests at the nearest meaningful boundary.
  Reproduce a bug with a failing regression test when practical.
  Place unit tests in `#[cfg(test)]` modules and integration tests in `tests/`.
- Assert observable outcomes using independently derived expectations.
  Control input, time, and external services so tests run independently of order and live infrastructure.

## Documentation ownership

- Write this file, any nested `AGENTS.md`, the agent workflows, and [PLAN.md](PLAN.md) in English.
- Write project documentation, rustdoc, and production comments in technical Russian.
  Preserve identifiers, flags, and established API terms.
- Record every new lasting project constraint in this root file in the same change.
  State its scope, enforcement or verification, and any relevant rationale or exceptions.
  Revise the existing rule and its linked instructions when a constraint changes.
- Update the owner of every changed contract in the same change, including the README for setup and usage and rustdoc for public APIs.
- Keep task progress, verification results, blockers, and handoff in [PLAN.md](PLAN.md).
  Keep reusable project facts in the document that owns them.

## Validation and handoff

- The main agent owns scope, the live plan, integration, validation, and handoff.
  When delegating scans or diagnostics, keep that work read-only and verify its findings against the checkout.
- Review the final diff and report the checks that ran, their outcomes, and any remaining gaps.
- Create commits only at the user's explicit request.
  Include live task state in a commit only if the user requests it.

## References

- [Rust Style Guide](https://doc.rust-lang.org/stable/style-guide/)
- [The Cargo Book](https://doc.rust-lang.org/cargo/)
- [Clippy](https://doc.rust-lang.org/clippy/)
- [Rust API Guidelines for documentation](https://rust-lang.github.io/api-guidelines/documentation.html)
