# Codex milestone workflow

[PLAN.md](../../PLAN.md) is the live task plan and handoff.
The main agent owns updates to it.
Its statuses are `TEMPLATE`, `ACTIVE`, `BLOCKED`, `COMPLETE`, and `CANCELLED`.

## Start or resume

1. Read the root and applicable nested [AGENTS.md](../../AGENTS.md), the full plan, the [README](../../README.md), and the documents that own the changed contracts.
2. Check the branch or worktree, Git status, and relevant history.
   Identify unrelated changes and preserve them.
3. Resume an `ACTIVE` or `BLOCKED` plan that belongs to the task.
   Recheck a blocker before marking the task `ACTIVE`.
   Preserve an unrelated live plan and resolve the conflict with the user before replacing that plan.
4. Verify affected paths, settings, and commands against the checkout.
   Run the smallest useful baseline when practical, using the [validation workflow](codex-validation-workflow.md).
5. Start from `TEMPLATE`, `COMPLETE`, or `CANCELLED` by recording the new task and setting `ACTIVE`.
   Define a milestone with an observable result before editing.
   A small task can use one milestone.

## Work and record evidence

- Keep the task ID, status, branch or worktree, dates, and last verified revision or baseline current.
  Distinguish the base revision from working-tree changes included in a check.
- For each milestone, record scope, affected owners, acceptance criteria, verification, expected and actual results, and recovery when relevant.
- Update the plan at milestone boundaries, on material discoveries or scope changes, after verification, before long or risky work, and at handoff.
  Record concise evidence and the next concrete action or blocker.
- For a failed check, record the command, actionable error, affected criterion, and whether the cause is task-related, pre-existing, environmental, or unknown.
  Resolve task-related failures and record the next safe action for unrelated blockers.
- Verify current state before retrying.
  Limit recovery and rollbacks to task-owned changes.

## Complete and hand off

1. Verify the acceptance criteria and review the diff, documentation freshness, and applicable test evidence.
2. Record changed owners, verified behavior, check results, gaps, and working-tree state.
3. Mark the task `COMPLETE` once the criteria are met, `BLOCKED` when a concrete blocker prevents a required criterion, or `CANCELLED` when the task is cancelled.
   Record the next action for outstanding work.
4. Keep live task state local unless the user asks to include it in a commit.
