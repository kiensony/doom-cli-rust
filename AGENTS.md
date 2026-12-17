# Working on doom-cli-rust

Port the terminal frontend of [ludocode/doom-cli](https://github.com/ludocode/doom-cli)
to Rust. Keep the rendering and input logic testable with synthetic data and a
controlled clock. Keep the engine interface separate.

## Start a task

1. Read [HANDOFF.md](HANDOFF.md) and check `git status --short --branch`,
   `git diff` and `git diff --cached`. Preserve work already in the tree or index.
2. Locate the behavior in [CODEBASE.md](CODEBASE.md). Check the pinned C source
   when the upstream README and implementation disagree. Record intentional
   differences in a test and the compatibility notes.
3. Use [TECHSTACK.md](TECHSTACK.md) for setup and
   [CODING_CONVENTION.md](CODING_CONVENTION.md) for implementation. Treat the
   proposed module map as a plan. Check which files exist before editing.

## Finish one function at a time

- Define one observable result and its boundary cases. Write a focused failing
  test, implement the function, then run the focused test and the full checks
  in [HOW_TO_IMPLEMENT_FUNCTION.md](HOW_TO_IMPLEMENT_FUNCTION.md).
- Keep the function, its tests and required wiring together. Leave unrelated
  refactors, dependency changes and local skill files out of the change.
- For documentation-only work, check links, commands and consistency. Skip
  Cargo checks when there is no manifest. Report which checks actually ran.
- At a handoff, update [HANDOFF.md](HANDOFF.md) with the verified state, open
  decisions and next function. Update the README when build or run status changes.

## Local Git workflow

The user makes the commits. By default, leave edits unstaged. At each completed
function, report the changed paths, test results and suggested local
`git add -- …` and `git commit -m "…"` commands. Flag any pre-existing staged
work or mixed hunks before suggesting that the user commit.

If explicitly asked to commit, review the staged diff and make one local commit
per completed function. Preserve unrelated changes. Never push, amend or
rewrite history without an explicit request.
