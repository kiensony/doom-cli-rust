# Rust port checklist

**Complete** — All 39 items are checked off, including the optional experiments.
See [Run on Linux](README.md#run-on-linux)
for commands and the [handoff](HANDOFF.md) for verification details.

For each new function, add a failing test, implement the behavior, run the
[checks](HOW_TO_IMPLEMENT_FUNCTION.md#verify-the-function)
and review the diff. Check the box with the change and make
[one local commit per finished function](HOW_TO_IMPLEMENT_FUNCTION.md#commit-just-this-function).

## 1. Set up the project

- [x] Map the original frontend to [Rust modules](CODEBASE.md) and document differences between the C code and its README.
- [x] Verify the development workflow in a temporary repository and commit the seven guides locally (`420c1c2`).
- [x] Initialize `doom-cli-rust` with Cargo, remove the sample code, ignore `/target/` and generate `Cargo.lock`. Confirm the empty library passes formatting, Clippy and tests.
- [x] Update the README with the build status and verification commands.
- [x] [Save the scaffold](HOW_TO_IMPLEMENT_FUNCTION.md#save-the-cargo-scaffold-once) in its own local commit, including `Cargo.lock`.

## 2. Render a frame in memory

- [x] Implement [`layout::frame_size`](HOW_TO_IMPLEMENT_FUNCTION.md#define-the-function). Test all four charsets at 80 columns, 81-column rounding, widths below 3 and overflow.
- [x] Validate an indexed frame. Accept 320 × 200 indices with a 256-entry palette and reject a short buffer before reading any pixels.
- [x] Implement nearest-neighbor sampling. Scale a 4 × 4 test grid to 2 × 2 and verify row-major source indices `[0, 2, 8, 10]`.
- [x] Resolve palette indices to RGB. Change one palette entry between frames and verify only the corresponding pixels change.
- [x] Encode a true-color half block. Verify a red upper sample and blue lower sample produce red foreground, blue background and `▀`.
- [x] Assemble complete rows into a reusable byte buffer. Test row resets, line endings and a second frame shorter than the first.

**Milestone check** — An 80-column half-block frame produces 26 image rows of
80 cells each. Verify output bytes in memory without opening a terminal.

## 3. Display a synthetic frame

- [x] Parse the [display options](CODEBASE.md#compatibility-decisions). Cover defaults, missing values, invalid combinations and preserved engine arguments.
- [x] Choose a terminal backend and document it in [TECHSTACK.md](TECHSTACK.md). Verify nonblocking reads and restoration of the original settings.
- [x] Implement session cleanup. Confirm colors, cursor visibility, echo and input mode recover on normal exit, write failure and Ctrl+C.
- [x] Write buffered frames to stdout. Test short writes with a fake writer and keep diagnostics on stderr.
- [x] Add a runnable synthetic color-bar example. Document its command and verify the pattern and shell recovery in a real terminal.

## 4. Expand rendering coverage

- [x] Add space mode. Check one background color per cell.
- [x] Add quadrant mode. Test all 16 binary masks with a fixed pair of colors.
- [x] Add sextant mode. Test all 64 masks, including blank and full cells.
- [x] Add 8-bit color conversion. Verify grayscale, channel extremes and palette boundaries.
- [x] Add 4-bit color conversion. Exercise VGA colors, dark grays and bright backgrounds.
- [x] Add 3-bit color conversion. Check the eight base colors and perceptual boundaries.
- [x] Add light and dark modes for sextants. Verify opposite contrast and absence of ANSI color codes.
- [x] Add deterministic noise tests using fixed timestamps. Verify disabling noise and the default 24-bit path leave colors unchanged.

## 5. Handle input and timing

- [x] Decode ordinary input bytes. Verify the special action and uppercase ASCII events for `z` arrive in order.
- [x] Decode arrow keys across split reads. Test a lone Escape and an incomplete sequence with a controlled clock.
- [x] Track per-key repeat timing. Replay a quick tap and a held key without real sleeps.
- [x] Synthesize key releases. Check that each released key produces one release event and an idle poll produces none.
- [x] Drain events in order while rendering. Choose and test a queue overflow policy so keys cannot stay pressed indefinitely.

## 6. Connect and verify the frontend

- [x] Decide how the engine supplies frames, palette updates and timing, and how it receives key events. Record ownership and error handling in [CODEBASE.md](CODEBASE.md).
- [x] Exercise the interface with a fake engine that changes palettes, receives input and exits cleanly.
- [x] Connect a standalone test engine with synthetic data. Verify startup, frame updates, input and shutdown without game files.
- [x] Parse single-frame, interactive and external engine modes and a frame count.
- [x] Run the frontend from the CLI and verify the live path in a pseudoterminal.
- [x] Test a local terminal and an SSH session. Record supported modes, font requirements and known limitations in [README.md](README.md).
- [x] Publish the verified build, run and troubleshooting commands in the [README](README.md) and refresh [HANDOFF.md](HANDOFF.md).

## Optional improvements

- [x] Add automated formatting, lint and test checks for changes.
- [x] Measure frame time and bytes per frame on a repeatable synthetic workload before optimizing output.
- [x] Evaluate box filtering and configurable noise strength as extensions. See the [tradeoffs](TECHSTACK.md#filter-and-noise-tradeoffs) and [Rust flags](README.md#display-options).
