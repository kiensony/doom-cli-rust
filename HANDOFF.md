# Handoff · 2026-12-17 22:15 ICT

This snapshot covers local branch `main` through implementation commit
`f5e52a4`. Check the current state before starting new work.

```sh
git status --short --branch
git diff --cached --stat
git log -3 --oneline
```

## Current state

All 39 items in the [checklist](TODO.md) are complete. The Rust frontend
runs a synthetic chart in-process or launches the standalone test engine.
The [README](README.md#run-on-linux) has launch commands and controls.
The repository contains no game engine or game data.

The commits are local. Nothing was pushed. The existing `.agents/` directory
is untracked and contains local skills. Keep it separate from project commits.
The [pre-commit checks](HOW_TO_IMPLEMENT_FUNCTION.md#verify-the-function)
are opt-in. No Git hook configuration change is required.

## Verification

- Formatting, Clippy with warnings denied, doc tests and rustdoc passed.
  All 84 tests passed in debug and release builds. A clean export
  also built and passed the tests offline using cached dependencies.
- The demo and standalone engine emitted identical bytes for 108 display
  configurations, four frames each. All 36 incompatible configurations
  failed before emitting any frame. See [rendering measurements](TECHSTACK.md#measure-a-frame).
- Local terminal and isolated OpenSSH sessions exercised input, palette
  changes and shell recovery. Pseudoterminal checks covered resize, Ctrl+C,
  SIGINT, SIGHUP, SIGTERM and child failure. The SSH test used a private
  local server over standard I/O. Remote latency and client fonts remain
  environment dependent.

## Next session

No checklist tasks or blockers remain. For a future frame source, start
with the [engine interface](CODEBASE.md#engine-interface). A separate
executable must speak DCR1. Keep the synthetic engine as the test fixture
and compare its output with the [CLI tests](tests/cli.rs). Follow the
[local commit guide](HOW_TO_IMPLEMENT_FUNCTION.md) for each new function.

## Suggested skills

Use `test-driven-development` for behavior changes, `domain-cli` for the
terminal interface and `verification-before-completion` for the final checks.
The project builds without local skills.
