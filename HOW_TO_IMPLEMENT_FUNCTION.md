# Implement one function and commit it locally

**One finished function gets one local commit.** Include its tests, required
types and module declarations. Finish the commit before starting the next
independent function. You run the Git commands. Nothing here pushes to GitHub.

Run each block from the repository root. Stop on a failed check. Review the
staged files before each commit because `git commit` includes the entire index.

The guides, Cargo setup and first layout function are already committed.
The setup commands and `frame_size` example describe the initial work. For a
new function, [define its behavior](#define-the-function) and substitute its
paths and test names throughout. Keep existing modules intact.

## Save the guides once

```sh
git status --short --branch
git diff --cached --name-only
```

Start with an empty staging area. If the second command lists unrelated work,
keep it intact and finish that work separately. The following paths leave the
local `.agents/` skills out of the documentation commit.

```sh
git add -- README.md AGENTS.md CODEBASE.md TECHSTACK.md CODING_CONVENTION.md HANDOFF.md HOW_TO_IMPLEMENT_FUNCTION.md
git diff --cached --check
git diff --cached --stat
git diff --cached
```

After confirming that only the seven guides are staged, save them locally.

```sh
git commit -m "docs: plan the Rust terminal port and local workflow"
git show --stat --oneline HEAD
```

## Save the Cargo scaffold once

The [package setup](TECHSTACK.md#initialize-the-package-once) is complete.
Check the [build commands](README.md#build-and-check) and review the changes
before saving the scaffold. Include the project checklist with the guides that
link to it. Leave local skills outside the commit.

```sh
git status --short
git diff --cached --name-only
git add -- Cargo.toml Cargo.lock .gitignore src/lib.rs
git add -- README.md CODEBASE.md TECHSTACK.md HOW_TO_IMPLEMENT_FUNCTION.md HANDOFF.md TODO.md
git diff --cached --check
git diff --cached
```

If the diff contains only the package setup, commit it.

```sh
git commit -m "chore: initialize the Rust library"
git status --short
```

## Define the function

For every function, check `git status --short`, `git diff` and
`git diff --cached` first. Identify the input, expected output, failure cases
and reference behavior. The first example is `layout::frame_size`, based on the
[sample grid](CODEBASE.md#frame-path).

Add `pub mod layout;` to `src/lib.rs`. In `src/layout.rs`, define the following
types and signature. Use `todo!()` temporarily so the first test compiles.

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Charset { Space, Half, Quadrant, Sextant }

#[derive(Debug, PartialEq, Eq)]
pub struct FrameSize {
    pub width: usize,
    pub height: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub enum LayoutError { NoRows, Overflow }

pub fn frame_size(columns: usize, charset: Charset) -> Result<FrameSize, LayoutError> {
    todo!()
}
```

## Write a failing test

Append this test to `src/layout.rs`. At 80 columns, only 26 complete rows fit.
A sextant cell takes two horizontal samples and three vertical samples.

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_size_rounds_down_to_complete_rows() {
        assert_eq!(
            frame_size(80, Charset::Sextant),
            Ok(FrameSize { width: 160, height: 78 })
        );
    }
}
```

Run `cargo test --locked --lib frame_size`. Confirm the test runs and fails at
the placeholder. A compile error or zero selected tests means the test setup
still needs work.

## Implement the behavior

Replace `todo!()` with the calculation. Divide columns by three before scaling
by the cell dimensions. Reject zero complete rows with `LayoutError::NoRows`.
Use checked multiplication for both dimensions and the total sample count.
Return `LayoutError::Overflow` on any overflow. Keep allocation outside this
function.

Add tests for all four [80-column cases](CODEBASE.md#frame-path), 81 columns
in sextant mode (162 × 81), widths 0 through 2, and `usize::MAX`. Include a
case where dimensions fit but the sample count overflows, such as
`usize::MAX` in space mode. Prefix each test name with `frame_size_` so the
focused command selects it.

## Verify the function

Run `git -c core.hooksPath=.githooks hook run pre-commit` for the combined
checks. The [local hook](.githooks/pre-commit) runs formatting, Clippy, all
targets and doc tests against the working tree. It also checks staged
whitespace. With mixed edits, review the staged diff separately. To run
the checks automatically on a single commit, use
`git -c core.hooksPath=.githooks commit -m "your message"`. This leaves
your usual hook configuration unchanged.

For future functions, replace `frame_size` with the relevant test filter. Check
the focused test count. Format only changes you intend to keep and inspect the
diff for unrelated formatting.

```sh
cargo test --locked --lib frame_size
cargo fmt --all
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
git diff --check
git status --short
```

If this ends a session, refresh [HANDOFF.md](HANDOFF.md) with the result and
next function. Record any deliberate compatibility change in [CODEBASE.md](CODEBASE.md).

## Commit just this function

Use the exact paths you changed. For the example, both Rust files belong to
the function. Use `git add -p -- src/lib.rs` in place of staging the entire
tracked file if it also contains unrelated edits. Stage relevant documentation
hunks separately with `git add -p -- TODO.md HANDOFF.md CODEBASE.md` if needed.

```sh
git add -- src/lib.rs src/layout.rs
git diff --cached --check
git diff --cached --stat
git diff --cached
```

Check that the staged diff contains the implementation and tests, with no
placeholder, build output, unrelated edits or game data. If you staged a wrong
path after the initial commit, `git restore --staged -- path/to/file` keeps
your working copy. Use it only for paths you staged yourself.

```sh
git commit -m "feat(layout): compute sample dimensions for each charset"
git show --stat --oneline HEAD
git status --short
```

Confirm the commit contains just that function’s changes. Unrelated work may
still appear in status. Repeat from [Define the function](#define-the-function)
with a new commit message, for example `fix(input): preserve partial arrow sequences`.
