# doom-cli-rust

**Original project · [ludocode/doom-cli](https://github.com/ludocode/doom-cli)**

This repository is a Rust port in progress of Ludocode’s terminal
frontend. The original C project builds on [DoomGeneric](https://github.com/ozkl/doomgeneric).

The goal is to display indexed frames in a text terminal using ANSI colors and
Unicode blocks, and turn terminal input into key presses and releases. The first
milestone is a testable renderer that works with synthetic frames.

**Status** — The Rust 2024 library and a standalone color-bar example run
without an engine or game data. For the working C version, see the
[original build and run instructions](https://github.com/ludocode/doom-cli#quick-start).

## Try a frame

Use a UTF-8 terminal with true color and at least 80 columns.

```sh
cargo run --locked --example color_bars
```

The example prints eight color bars, a reversed strip and a grayscale ramp,
then returns to the shell. It writes 26 rows of upper half blocks.

## Build and check

From the repository root, use stable Rust with rustfmt and Clippy.

```sh
cargo build --locked
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

Run `cargo test --locked --lib frame_size` to check the [sample dimensions](CODEBASE.md#frame-path)
for all four terminal character sets.

## Start here

See the [project checklist](TODO.md) for completed work, the next function
and milestones through terminal and engine integration.

1. Read the [handoff](HANDOFF.md) for the next task and its acceptance criteria.
2. Check the [toolchain and setup](TECHSTACK.md).
3. Follow the [function and local commit walkthrough](HOW_TO_IMPLEMENT_FUNCTION.md)
   to implement and commit one function at a time.

| Guide | What it covers |
| --- | --- |
| [Codebase](CODEBASE.md) | Pinned C reference, proposed Rust modules and compatibility tests |
| [Coding conventions](CODING_CONVENTION.md) | Rust style, errors, input timing and terminal cleanup |
| [Agent instructions](AGENTS.md) | How an assistant should work in this repository |

## Upstream reference

The porting notes use [revision `018e1ed`](https://github.com/ludocode/doom-cli/tree/018e1edf67a093f8ac48e57591eb934e9bc01b26).
See the [upstream license](https://github.com/ludocode/doom-cli/blob/018e1edf67a093f8ac48e57591eb934e9bc01b26/LICENSE)
and individual source notices when adapting code. Keep WADs and other game data
outside this repository.
