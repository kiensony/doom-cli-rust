# Handoff · 2026-12-17 21:17 ICT

This is a setup snapshot. Recheck the branch, working tree and commit history
before acting on it.

```sh
git status --short --branch
git diff --cached --stat
git log -3 --oneline
```

Before the first commit, `git log` reports that the branch has no commits yet.

## Current state

- The project is on `main`. Seven Markdown files describe the planned Rust port
  of [ludocode/doom-cli](https://github.com/ludocode/doom-cli). The user wants
  to review and commit them locally. Leave them unstaged.
- The existing `.agents/skills/` directory is separate from this documentation
  change. No Cargo manifest, Rust source, engine or game data is present.
- The [source map](CODEBASE.md) records the upstream revision and known
  discrepancies with its README. No project build or gameplay test has run.
- The setup and commit walkthrough was exercised in a temporary Git repository.
  A sample implementation passed five layout tests, rustfmt and Clippy there.
  The implementation and example commits exist only in that scratch repository.

## Next session

1. Check whether the user has [saved the guides](HOW_TO_IMPLEMENT_FUNCTION.md#save-the-guides-once).
   Keep the setup and function commits separate.
2. [Initialize the library](TECHSTACK.md#initialize-the-package-once), check
   the empty package and refresh the README status.
3. Implement [`layout::frame_size`](HOW_TO_IMPLEMENT_FUNCTION.md#define-the-function).
   Verify the four sample grids, rounding, too-small widths and overflow.
   Run the [full checks](HOW_TO_IMPLEMENT_FUNCTION.md#verify-the-function)
   and give the user the exact paths and local commit command.
4. After layout, test nearest-neighbor sampling with a synthetic indexed frame
   and a palette that changes between calls.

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
