# doom-cli-rust

**Original project · [ludocode/doom-cli](https://github.com/ludocode/doom-cli)**

This repository is the starting point for a Rust port of Ludocode’s terminal
frontend. The original C project builds on [DoomGeneric](https://github.com/ozkl/doomgeneric).

The goal is to display indexed frames in a text terminal using ANSI colors and
Unicode blocks, and turn terminal input into key presses and releases. The first
milestone is a testable renderer that works with synthetic frames.

**Status** — Planning and development guides only. There is no Cargo package,
runnable binary, engine or game data here yet. For the working C version, see
the [original build and run instructions](https://github.com/ludocode/doom-cli#quick-start).

## Start here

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
