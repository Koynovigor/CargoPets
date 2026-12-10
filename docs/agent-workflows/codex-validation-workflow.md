# Codex validation workflow

Select checks from the actual diff, active [PLAN.md](../../PLAN.md), and affected contracts.
Run the [Cargo commands](#cargo-commands) from the repository root.

## Cargo commands

Use stable Rust on Windows with the `rustfmt` and `clippy` components.

```powershell
cargo +stable fmt --all -- --check
cargo +stable clippy --locked --all-targets -- -D warnings
cargo +stable test --locked
cargo +stable doc --locked --no-deps --document-private-items
```

## Select the required checks

| Change | Required evidence |
| --- | --- |
| Markdown only | [Documentation review](codex-documentation-rules.md#review-and-validation) and focused verification of new or changed examples and commands |
| Rust behavior | Focused tests for the changed observable contract under the [testing policy](../testing.md), then the documented format, Clippy, and test commands |
| Public API or rustdoc | Contract and example review, `cargo +stable doc --locked --no-deps`, and library doctests when present |
| Build, toolchain, dependencies, or features | Review Cargo configuration and lockfile, build and test affected targets and supported feature combinations, then run the documented checks |
| Runtime or platform behavior | Build and exercise the changed behavior on the affected platform with representative inputs |

## Run checks in order

1. Verify the toolchain, target, prerequisites, and supported command options.
2. Finish edits and any source-writing format step before compiling or analyzing.
   Run the formatter check separately after formatting and review rewritten files.
3. Run focused tests and builds where applicable, then run remaining static checks and tests.
   Review that each new behavior test uses a meaningful boundary and an independent expected result.
   Use actual runner output to confirm executed cases, failures, and skips.
4. Run runtime scenarios separately when acceptance depends on process output, platform behavior, or integration.
   Repeat checks invalidated by later edits.

## Record evidence and recover

- Record the command, toolchain, revision or working-tree scope, relevant target and features, exit status, executed tests, and gaps.
- State the missing tool, target, or prerequisite when the environment blocks a check.
  Record which criterion is still open and continue independent verification.
- Keep compilation checks, lint, test execution, and runtime evidence distinct.
  Report only the scenarios and platforms actually exercised.
- Fix failures at the responsible source, configuration, or tool boundary.
  Preserve legitimate checks while investigating the first actionable error.
- Finish with the documentation and diff review, then update [PLAN.md](../../PLAN.md).
