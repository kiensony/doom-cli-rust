# Handoff · 2026-12-17 21:21 ICT

This is a setup snapshot. Recheck the branch, working tree and commit history
before acting on it.

```sh
git status --short --branch
git diff --cached --stat
git log -3 --oneline
```

## Current state

- The initial guides landed in `420c1c2`. The setup commit on `main` adds
  the [project checklist](TODO.md), Cargo scaffold and guide updates.
  Keep local `.agents/skills/` out of project commits.
- `doom-cli-rust` is a Rust 2024 library with an empty [crate root](src/lib.rs),
  a generated lockfile and no dependencies. There is no executable yet.
- Debug and release builds, rustfmt, Clippy with warnings denied, Cargo tests
  and documentation generation passed. The empty library has zero tests.
  The earlier five layout tests ran only in a temporary repository.

## Next session

1. Check that the [scaffold commit](HOW_TO_IMPLEMENT_FUNCTION.md#save-the-cargo-scaffold-once)
   is separate from the first function.
2. Implement [`layout::frame_size`](HOW_TO_IMPLEMENT_FUNCTION.md#define-the-function).
   Verify the four sample grids, rounding, too-small widths and overflow.
   Run the [full checks](HOW_TO_IMPLEMENT_FUNCTION.md#verify-the-function)
   and give the user the exact paths and local commit command.
3. Continue with frame validation, sampling and palette lookup in the
   [rendering checklist](TODO.md#2-render-a-frame-in-memory).

The terminal library and engine integration are still open decisions. Neither
is needed for the first function.

## Suggested skills

Use `test-driven-development` for the first function, `domain-cli` for command
and terminal behavior, and `verification-before-completion` before reporting
results. The repository guides stand on their own if local skills are absent.

## Update at the next handoff

Replace the snapshot with the time, branch, last verified commit, outstanding
edits, checks and results, blockers and next function. Label unstaged work
explicitly. Keep detailed implementation notes in [CODEBASE.md](CODEBASE.md).
