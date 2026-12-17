# doom-cli-rust

**Original project · [ludocode/doom-cli](https://github.com/ludocode/doom-cli)**

This Rust port of Ludocode’s terminal frontend turns indexed pixels into
ANSI colors and Unicode blocks. It translates terminal input into key presses
and releases. The original C project builds on [DoomGeneric](https://github.com/ozkl/doomgeneric).

**Relay Zero** is an original first-person shooter built into the Rust
frontend. It includes one station, seven drones, two relay switches and a
locked exit. The game runs entirely from this checkout. For the upstream
game, see the [original C build instructions](https://github.com/ludocode/doom-cli#quick-start).

## Run on Linux

Use stable Rust and a UTF-8 terminal. For a clear view, start with at least
80 columns and 26 rows.

```sh
cargo run --release --locked -- --play
```

![Relay Zero at 80 columns, with a sentry ahead, energy cells on the left and a medkit on the right](docs/relay-zero.png)

Press **M** to locate the two gold switches. Get close, face each one and
press **Space**. Both turn green when activated. Head to the arrow on the
east wall and press **Space** to escape. You can leave drones alive.

The first sentry is in your sights. Two shots from your starting Pulse
will take it down. Orange sentries fire bolts you can dodge. Violet hunters
chase you. Walk over a medkit to recover up to 40 health or a cell pack to
gain up to 24 cells. Drones wait until you move, turn, shoot or use something.

### Controls

| Key | Action |
| --- | --- |
| ↑ / ↓ | Move forward / backward. W / S also work |
| ← / → | Turn left / right |
| **X** + ← / → | Strafe left / right while facing forward. A / D also work |
| **Z** | Fire the selected weapon. Hold to keep firing |
| **Space** | Open a striped door, activate a relay or use the exit |
| **Enter** | Open the pause menu or activate the highlighted option. Use ↑ / ↓ to select |
| **1–7** | Equip a weapon |
| **M** / **H** | Pause and show the map / controls. Press again to resume |
| **Escape** | Close a menu or overlay. During play, exit to the shell |
| **Q** or **Ctrl+C** | Quit from any screen |

After victory or defeat, press **Enter** to restart. If your terminal
repeats only one key at a time, press **X** before the arrow or use **A**
and **D**. The game also accepts [explicit key releases](CODEBASE.md#input-path)
from terminals that support them.

### Weapons

| Slot | Weapon | Effect | Cells per shot |
| --- | --- | --- | ---: |
| 1 | Blade | Close-range sweep | 0 |
| 2 | Pulse | Single aimed shot, available from the start | 0 |
| 3 | Split | Five shots in a spread | 3 |
| 4 | Auto | Rapid fire | 1 |
| 5 | Rail | Pierces aligned drones | 5 |
| 6 | Nova | Explodes on impact | 6 |
| 7 | Storm | Hits a wide cone in front of you | 12 |

All seven slots are available immediately. Return to **2** if you run out
of cells. For missing block characters, try
`cargo run --release --locked -- --play -charset half`. For a single frame
without a terminal, append `--frames 1` to the play command.

### Try the color-bar demo

```sh
cargo run --locked -- --live -charset half
```

Press **Left** or **Right** to rotate the colors and **Space** to toggle
automatic cycling. **Q**, **Escape** or **Ctrl+C** returns to the shell.
The image shrinks to fit the terminal and grows back up to the requested width.
If the window is narrower than three columns the image disappears until you
widen it. The controls stay active.

To print one frame and exit, run `cargo run --locked`. The [library example](examples/color_bars.rs)
prints 80 columns and 26 rows of true-color half blocks.

```sh
cargo run --locked --example color_bars
```

### Run an engine in a separate process

```sh
cargo build --locked --bins
target/debug/doom-cli-rust --engine target/debug/synthetic-engine -charset half
```

The second command launches the bundled test process and uses the color-bar
controls. To test Relay Zero over the same pipe protocol, substitute
`target/debug/game-engine` for `target/debug/synthetic-engine`. For interactive
gameplay use `--play` to enable the game’s keyboard handling.

Only run trusted programs with `--engine`. A custom engine must
implement the [DCR1 protocol](CODEBASE.md#standalone-engine-protocol).
Arguments following `--` pass straight through to that executable.

For a quick check without an interactive terminal, this prints two complete
frames. Expect 52 lines at the default width.

```sh
target/debug/doom-cli-rust --engine target/debug/synthetic-engine -charset half --frames 2 | wc -l
```

## Display options

| Option | Supported settings | Default |
| --- | --- | --- |
| `-columns N` | 3 through 1024, with one image row per three columns | 80 |
| `-charset MODE` | `sextant`, `quadrant`, `half`, `space` | `sextant` |
| `-color MODE` | `24bit`, `8bit`, `4bit`, `3bit`, `light`, `dark` | `24bit` |
| `-noise MODE` | `on` or `off` | On except in true color |
| `-noise-speed MS` | Positive interval between dither patterns | 75 ms |
| `--filter MODE` | `nearest` or `box` to average colors over each sample area | `nearest` |
| `--noise-strength N` | Dither amplitude from 0 through 100 percent | 2 for 8-bit, 20 for 4-bit, 30 for 3-bit, 95 for monochrome |
| `--frames N` | Print a fixed number of frames without reading the terminal | One for the demo, interactive for `--play`, `--live` and `--engine` |

`--filter` and `--noise-strength` are Rust extensions. Use two leading
dashes for both. Strength 0 disables dithering. True color and `-noise off`
always skip it.

### Troubleshooting

- **Missing glyphs or uneven rows** — Sextants need a font with the Unicode
  block sextants and single-cell character widths. Try `-charset quadrant`,
  then `-charset half` or `-charset space`.
- **Incorrect colors** — Try `-color 8bit -noise off`. For monochrome
  output choose `-charset sextant -color dark` or `-color light` to match
  the background.
- **Redirected output** — Use `--frames 2` to capture two frames without
  switching screens. Interactive sessions require a TTY on input and output.
- **SSH** — Allocate a terminal with `ssh -t`. For a slower connection start
  with `-columns 48 -charset space -color 3bit -noise off`. Local TTY and
  isolated OpenSSH tests covered input, frame changes and terminal restoration.
  Network latency and font rendering still depend on the client.
- **Input delay** — On terminals that provide only key presses, a tap may
  pause briefly before the keyboard starts repeating. See the
  [timing rules](CODEBASE.md#input-path).
- **Engine errors** — Start with the bundled test engine. A custom program
  must reply within two seconds per tick and send diagnostics to stderr.
  Plain text on stdout breaks the frame protocol.

## Build and check

From the repository root, use stable Rust with rustfmt and Clippy.

```sh
cargo build --locked
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --all-targets
cargo test --locked --doc
```

Run `cargo test --locked --lib frame_size` to check the [sample dimensions](CODEBASE.md#frame-path)
for all four terminal character sets.
Run `git -c core.hooksPath=.githooks hook run pre-commit` for the full
[local checks](HOW_TO_IMPLEMENT_FUNCTION.md#verify-the-function).

## Start here

See the [project checklist](TODO.md) for completed work and the
[measurements](TECHSTACK.md#measure-a-frame) for rendering costs.

1. Read the [handoff](HANDOFF.md) for the verified state and remaining limits.
2. Check the [toolchain and setup](TECHSTACK.md).
3. Follow the [function and local commit walkthrough](HOW_TO_IMPLEMENT_FUNCTION.md)
   to implement and commit one function at a time.

| Guide | What it covers |
| --- | --- |
| [Codebase](CODEBASE.md) | Pinned C reference, Rust modules and compatibility tests |
| [Coding conventions](CODING_CONVENTION.md) | Rust style, errors, input timing and terminal cleanup |
| [Agent instructions](AGENTS.md) | How an assistant should work in this repository |

## Upstream reference

The porting notes use [revision `018e1ed`](https://github.com/ludocode/doom-cli/tree/018e1edf67a093f8ac48e57591eb934e9bc01b26).
See the [upstream license](https://github.com/ludocode/doom-cli/blob/018e1edf67a093f8ac48e57591eb934e9bc01b26/LICENSE)
and individual source notices when adapting code. Keep third-party game
data, including WADs, outside this repository.
