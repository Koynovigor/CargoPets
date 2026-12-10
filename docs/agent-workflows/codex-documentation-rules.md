# Documentation and rustdoc

Apply this workflow to Markdown, rustdoc, production comments, and documented commands or contracts.

## Language and style

- Follow the [repository language rules](../../AGENTS.md#documentation-ownership).
- Keep identifiers, commands, and API names unchanged.
  Use consistent terminology and one prose sentence per physical line in Markdown and rustdoc.
- Describe verified current behavior in the present tense.
  Label planned behavior, requirements, prerequisites, and limitations where they appear.
- Link to manifests or source for versions, configuration, and assets.
  State exact limits, defaults, and compatibility behavior at the caller boundary when they are part of the contract.

## Document owners

| Owner | Content |
| --- | --- |
| [README.md](../../README.md), [README_EN.md](../../README_EN.md) | Public overview, preview, supported platforms, installation, controls, and support |
| [AGENTS.md](../../AGENTS.md) | Repository-wide constraints, documentation conventions, and required workflows |
| [Validation workflow](codex-validation-workflow.md) | Build and verification commands and evidence requirements |
| [PLAN.md](../../PLAN.md) | Current task scope, decisions, verification, blockers, and handoff |
| [Cargo.toml](../../Cargo.toml) and [Cargo.lock](../../Cargo.lock) | Package configuration and resolved dependencies |
| rustdoc and source comments | Public API contracts and implementation invariants at their declarations |

Give each durable fact one owner and link to it from other documents.
Update all affected owners alongside the implementation or contract.
If requirements or component documentation already exist for the affected behavior, update their criteria or boundaries in the same change.
Keep relevant examples, edge cases, and recovery steps reachable when moving or consolidating documentation.

## Rustdoc and comments

- Document public APIs and internal invariants that callers rely on.
  Cover relevant inputs, outputs, limits, side effects, ownership, and lifecycle.
- Include `# Errors`, `# Panics`, and `# Safety` when applicable.
  For deprecated APIs, document the replacement and migration.
- Use executable library doctests where practical.
  Use synthetic example data and `?` to propagate recoverable errors in examples.
- Use source comments for non-obvious ordering, invariants, workarounds, and safety.
  Place inherited contracts at their declaration and record meaningful deviations at the implementation.

## Review and validation

1. Read the applicable instructions, plan, and owner documents.
2. Verify changed claims against code, manifests, tests, or reproducible runs.
   Check external tool behavior against official documentation for the relevant version.
3. Check relative links and anchors, heading structure, tables, examples, and executable commands.
   Run new or changed commands when their prerequisites are available.
4. Review the diff for stale claims, contradictory owners, duplicate version pins, and private data.
   Run `git diff --check` and inspect new untracked files for whitespace and link errors.
5. Record what you verified and any blocked checks in [PLAN.md](../../PLAN.md).
