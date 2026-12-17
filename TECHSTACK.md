# Rust toolchain and setup

## Starting choices

| Area | Choice | Reason |
| --- | --- | --- |
| Language | Stable Rust, edition 2024 | Use the stable compiler and standard tooling |
| Package | One Cargo package named `doom-cli-rust` | Test logic in `src/lib.rs` before adding a thin `src/main.rs` |
| First platform | Linux with a UTF-8 ANSI terminal | Exercise the POSIX input and output behavior of the [original frontend](CODEBASE.md) |
| Core | Standard library, synchronous loop | Keep frame, input and timing behavior deterministic |
| Output | Reusable `Vec<u8>` and `std::io::Write` | Compare exact bytes in tests and write buffered frames to locked stdout |
| Time and input | `Instant`, `Duration` and `VecDeque` | Separate elapsed time and event ordering from system calls |
| Quality checks | Cargo tests, rustfmt and Clippy | Run the same checks for every function |

These are proposed choices. No dependencies have been added. Keep the initial
library independent of terminal hardware, a C toolchain and game data.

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

First save the guides using the [initial local commit](HOW_TO_IMPLEMENT_FUNCTION.md#save-the-guides-once).
Skip initialization if a manifest already exists. For a fresh checkout with
no `Cargo.toml` or `src/`, run the following.

```sh
cargo init --lib --name doom-cli-rust --edition 2024 --vcs none .
```

Replace Cargo’s generated sample function and test in `src/lib.rs` with this
module description.

```rust
//! Terminal rendering and input for doom-cli-rust.
```

Add `/target/` to the root `.gitignore`. Preserve any existing entries. Generate
and track `Cargo.lock` because the package will ship a command-line application.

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

## Decisions for later

- **Terminal access.** Evaluate a safe POSIX wrapper such as `rustix` for
  terminal settings and polling. Verify that the chosen approach can deliver
  raw bytes and restore the original settings after interruption.
- **Argument parsing.** Start with `std::env::args_os` to preserve paths and
  single-dash options. Keep arguments intended for the engine intact.
- **Engine integration.** Decide how to supply frames and receive input after
  the frontend works with fixtures. If a C adapter is chosen, isolate its ABI,
  ownership rules and build requirements. No engine is bundled here.
