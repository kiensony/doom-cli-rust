# Rust toolchain and setup

## Toolchain and design

| Area | Choice | Reason |
| --- | --- | --- |
| Language | Stable Rust, edition 2024 | Use the stable compiler and standard tooling |
| Package | One Cargo package named `doom-cli-rust` | Share the library between the frontend, game, examples and test engine |
| First platform | Linux with a UTF-8 ANSI terminal | Exercise the POSIX input and output behavior of the [original frontend](CODEBASE.md) |
| Core | Standard library, synchronous loop | Keep frame, input and timing behavior deterministic |
| Output | Reusable `Vec<u8>` and `std::io::Write` | Compare exact bytes in tests and write buffered frames to locked stdout |
| Time and input | `Instant`, `Duration` and `VecDeque` | Separate elapsed time and event ordering from system calls |
| Quality checks | Cargo tests, rustfmt and Clippy | Run the same checks for every function |

The core uses the standard library. The Linux terminal backend uses `rustix`
for safe termios access and byte reads. Immediate reads use `VMIN=0` and
`VTIME=0`, so file flags stay unchanged. Tests use `rustix-openpty` to check
that the terminal regains its original settings, including a custom echo mode.
`signal-hook` signals the live loop to shut down on SIGINT, SIGTERM and
SIGHUP. Raw Ctrl+C is handled directly as a byte.

## Check your workstation

Run these commands from the repository root.

```sh
rustc --version
cargo --version
cargo fmt --version
cargo clippy --version
git --version
```

If Rust is missing, install it with [rustup](https://rustup.rs/). For a
rustup-managed toolchain, install missing components with
`rustup component add rustfmt clippy`.

## Initialize the package once

This repository is already initialized. Use the [build commands](README.md#build-and-check)
for an existing checkout. The steps below document how to reproduce the
scaffold in an empty directory without `Cargo.toml` or `src/`.

```sh
cargo init --lib --name doom-cli-rust --edition 2024 --vcs none .
```

Replace Cargo’s generated sample function and test in `src/lib.rs` with this
module description.

```rust
//! Terminal rendering and input for doom-cli-rust.
```

Add `/target/` to the root `.gitignore`. Preserve any existing entries. Generate
and track `Cargo.lock` because the package ships a command-line application.

```sh
cargo generate-lockfile
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

Zero tests are expected only for this empty library. Update the status in
[README.md](README.md) and [HANDOFF.md](HANDOFF.md), then save the scaffold
separately using the [local commit guide](HOW_TO_IMPLEMENT_FUNCTION.md#save-the-cargo-scaffold-once).
Use `cargo run -- …` only after adding a binary target.

## Engine integration

The [engine interface](CODEBASE.md#engine-interface) accepts an in-process Rust
implementation or a standalone DCR1 process over pipes. The frontend uses
`rustix` polling for bounded pipe operations. [Relay Zero](CODEBASE.md#relay-zero)
uses a fixed-step simulation and a software raycaster written with the Rust
standard library. The station, graphics and palette are defined in source.
No extra build tools or game files are needed.

For interactive play, run `cargo run --release --locked -- --play`.
To exercise the standalone game process with the same renderer, run
the following commands from the repository root.

```sh
cargo build --release --locked --bins
target/release/doom-cli-rust --engine target/release/game-engine --frames 1
```

## Measure a frame

Run `cargo run --release --locked --example measure` from the repository root.
The [measurement example](examples/measure.rs) warms the renderer and reports
the median duration of five 100-frame batches at 80 columns. It measures
sampling and encoding in memory. It excludes terminal writes and the engine
process. The input and timestamps are fixed so byte counts are comparable
between runs. Timing varies by machine and system load.

At baseline `f45018a`, adjacent cells repeated the same ANSI colors. Keeping
the active foreground and background until each row reset produced these
results on the development host. Times are microseconds per frame.

| Workload | Bytes before | Bytes after | Time before | Time after |
| --- | ---: | ---: | ---: | ---: |
| Bars, half, true color | 74,145 | 14,421 | 572.8 | 199.2 |
| Bars, sextant, true color | 39,015 | 6,974 | 533.6 | 340.3 |
| Detail, sextant, true color | 83,292 | 83,292 | 828.7 | 788.5 |
| Detail, sextant, 8-bit | 52,549 | 52,549 | 724.2 | 688.5 |

Decoded glyphs and colors matched the baseline across 18 valid mode pairs,
four widths, two noise settings and four timestamps each. Repeated colors
give the clearest savings. Timings are observations from one run.

The live session also remembers the last displayed frame. With the 80-column
half-block chart held still for 300 ms on a local pseudoterminal, skipping
identical frames reduced terminal traffic after the first frame from 144,640
bytes to zero. The standalone engine still exchanges data over local pipes.

### Filter and noise tradeoffs

On a 4 × 4 black-and-white checkerboard reduced to 2 × 2, nearest sampling
picked four black pixels. The box filter produced four gray pixels with RGB
channels of 128. It keeps fine patterns visible as an average color. On the
80-column detail pattern in true-color sextant mode, the same run measured
864 µs and 83,292 bytes per frame for nearest, versus 2,441 µs and 86,148
bytes for box. Nearest remains the default. Try `--filter box` if thin lines
disappear when downscaling.

For the first frame of `cargo run --locked -- -color dark --noise-strength 20`,
45 of 2,080 glyphs changed relative to strength 0. At strength 95, the
monochrome default, 820 changed. At 100, 943 changed. A lower strength
reduces visible grain. Use 0 to keep a static image stable across ticks.
