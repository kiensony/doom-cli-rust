# Codebase and porting map

The Cargo library starts in [`src/lib.rs`](src/lib.rs). The
[standalone example](examples/color_bars.rs) shows how to render a borrowed
indexed frame. [`Frontend`](src/engine.rs) connects the renderer to timed
input and the engine interface.

## C reference

Use [ludocode/doom-cli at `018e1ed`][source] as the comparison point. All C
paths below are relative to its `doomgeneric/` directory. The
[CLI build][make] sets `DOOM_CLI` and a 320 × 200 source resolution.

| C entry point | Rust module | Responsibility |
| --- | --- | --- |
| [`parse_cli_options`][options] and [`M_CheckParmWithArgs`][args] | `src/cli.rs` | Parse display flags and retain engine arguments such as `-iwad` |
| [`DG_Init`][init] | `src/layout.rs` | Convert character columns and charset to sample dimensions |
| [`I_FinishUpdate`, `I_SetPalette`][video] and [`DG_DrawFrame`][frame] | `src/frame.rs` | Borrow indices and palette, scale and resolve RGB values |
| [`color_8bit`, `output_colors`][color] and [`init_noise`][noise] | `src/color.rs`, `src/render.rs` | Quantize color and apply optional noise |
| [`draw_space`, `draw_half`, `draw_quadrant`, `draw_sextant`][draw] | `src/render.rs` | Select glyphs, foreground and background, then encode rows |
| [`setup_io`][options], [`DG_SetWindowTitle`][loop] | `src/terminal.rs` | Own terminal modes, cursor state, writes and cleanup |
| [`doomcli_read_input`, `simulate_release_events`][input] and [`DG_GetKey`][loop] | `src/input.rs` | Decode bytes incrementally and queue ordered press/release events |
| [`doomgeneric_Create`][create], [`doomgeneric_Tick` and platform callbacks][api] | `src/main.rs`, `src/engine.rs` | Connect the frontend to an engine and provide time, frame and input callbacks |

## Frame path

The CLI build skips allocation of the generic `DG_ScreenBuffer`. It reads
`I_VideoBuffer` directly, with one palette index per pixel and 256 current
palette entries. A palette change can alter the visible frame even when all
indices stay the same.

1. Compute the **sample grid** before allocating space. For a positive column
   count, the number of complete terminal rows is `columns / 3` rounded down.
   Multiply columns and rows by the cell dimensions below.
2. By default, select the source at `x * 320 / width` and
   `y * 200 / height` using integer division. Look up the current RGB color.
   With `--filter box`, average RGB values weighted by the area of each
   source pixel covered by the sample. Round each channel to the nearest byte.
3. Group samples into terminal cells. A half block uses the upper sample as
   foreground and the lower one as background. Larger groups use a brightness
   split to choose two colors and a glyph.
4. Encode UTF-8 and ANSI bytes in a reusable buffer, emitting only color
   changes within each row. Reset attributes at the end of colored rows.
   Monochrome frames contain only glyphs and line endings.
5. In live mode compare the bytes with the last successful write. Skip a
   duplicate and redraw after a change or screen clear. Input and engine
   ticks continue. Finite output with `--frames` includes repeated frames.

| `-charset` | Samples per cell | Sample grid at 80 columns | Image cells |
| --- | --- | --- | --- |
| `space` | 1 × 1 | 80 × 26 | 80 × 26 |
| `half` | 1 × 2 | 80 × 52 | 80 × 26 |
| `quadrant` | 2 × 2 | 160 × 52 | 80 × 26 |
| `sextant` | 2 × 3 | 160 × 78 | 80 × 26 |

## Input path

Bytes may arrive across reads. Preserve partial escape sequences, distinguish
a lone Escape from an arrow key and translate ordinary keys. For example,
`z` produces a special action and an uppercase ASCII event. Retain per-key
timing to infer releases from missing repeats. The [engine input loop][events]
drains one queued event per successful call. Keep input polling responsive
during rendering, since the [CLI hook][hook] also runs between rows.

The Rust decoder keeps Escape pending for 30 ms across polls. It accepts
both normal cursor keys (CSI, ESC followed by a left bracket) and application
cursor keys (SS3, ESC followed by O). It emits a lone Escape at timeout and
discards a truncated control sequence. Raw carriage returns follow the
newline mapping.

Each held key has its own repeat estimate. The first press allows 500 ms
before repeat, the first repeat allows 100 ms and later gaps update a
smoothed period. All release deadlines include 20 ms of tolerance. This
replaces the C backend’s shared measurement history and keeps tests independent
of scheduler timing.

The queue holds 64 transitions. Every new press reserves room for its future
release. If two slots are unavailable the queue ignores the incoming press.
Repeats of held keys still refresh their timers. The consumer removes events
in arrival order.

Interactive `--play` calls [`Frontend::use_game_controls`](src/engine.rs).
On a classic terminal the decoder caps each tap at 90 ms for fine aiming.
X gets the normal initial delay while the first arrow starts repeating.
It stays active while Left or Right repeats. A and D provide direct strafing
when a terminal only repeats the last key pressed.

The [terminal session](src/terminal.rs) also requests the
[Kitty keyboard protocol](https://sw.kovidgoyal.net/kitty/keyboard-protocol/)
inside the alternate screen. It pushes flags 11 and asks which flags are
active. When the reply enables both event types and all-key reporting,
the [decoder](src/input.rs) keeps reported presses active until release.
Literal bytes still use timers. The session pops the settings before
leaving the alternate screen. The chart and external engines retain the
original timing profile.

## Engine interface

[`Engine::tick`](src/engine.rs) receives elapsed time since startup and a
borrowed slice of pending key events. The frontend polls input between frames
and expires old presses before each tick. Events are consumed once, even on
failure. The engine owns its indices and 256-entry RGB palette. It lends an
`IndexedFrame` until rendering finishes, so a palette-only change is enough
to update the display. The renderer owns the returned terminal bytes.

An engine returns `Ok(None)` to quit. Input, output and engine errors return
to the session owner for cleanup. Tests drive this interface with explicit
elapsed times and synthetic pixels, without sleeping.

The live loop calls [`Frontend::poll_input`](src/engine.rs) between
redraws. Its iterator gives an engine the option to handle each transition
at the time the frontend reads it. The default `Engine::poll_input` leaves
all events queued for `tick`. Relay Zero consumes them immediately and can
request a clean exit by returning `false`. This separates movement timing
from the 35 Hz display schedule.

### Relay Zero

[`Game::default()`](src/game.rs) creates one independent session of the
[built-in game](README.md#controls). The CLI drives it with `--play`.
The [standalone game](src/bin/game-engine.rs) exposes the same engine over
DCR1. Neither path loads external assets or WADs.

| Module | Responsibility |
| --- | --- |
| [Game](src/game.rs) | Advance movement, consume controls, collect items, activate switches and handle menus, victory and defeat |
| [Map](src/game/map.rs) | Define the station and share wall intersections between the camera, weapons, interaction and drone sightlines |
| [Combat](src/game/combat.rs) | Resolve seven weapons, cooldowns, sentry bolts, hunter movement and damage |
| [View](src/game/view.rs) | Cast one ray per column, draw the floor and ceiling and keep the indexed frame, palette and depth buffer |
| [Actors](src/game/view/actors.rs) and [weapons](src/game/view/weapon.rs) | Draw sprites in depth order, weapon models, recoil, muzzle flashes and the reticle |
| [HUD](src/game/view/hud.rs) and [lettering](src/game/view/text.rs) | Draw status, prompts, the station map, menu and result screens |

Each poll or tick advances the previous held keys in 10 ms steps, then applies
the new events in order. A movement key pressed and released between
frames counts for one step. Catch-up is limited to two seconds after a stall.
The menu, map, help and result screens freeze the simulation. Use the
action codes `FIRE`, `STRAFE`, `USE` and `ENTER` for engine-level input.
Their extra text events from the terminal have no action. Weapon slots are
ASCII digits. A switch or door must be the first solid face within 1.35
tiles of the crosshair.

Run `cargo test --locked --lib terminal_keys_can_complete` to replay a full
run. The test supplies timed terminal bytes from spawn through both relays
and the exit, then checks restart. It never edits the level or teleports
the player.

### Standalone engine protocol

The [synthetic engine](src/bin/synthetic-engine.rs) and
[game engine](src/bin/game-engine.rs) use
[`serve`](src/engine/process.rs) to exchange binary messages over standard
input and output. Reserve stderr for diagnostics. The frontend sends one
request per tick and waits for exactly one response.

| Message | Bytes in wire order |
| --- | --- |
| Request | ASCII `DCR1`, elapsed milliseconds as a little-endian `u64`, then an event count byte from 0 to 64 |
| Each event | One [key code](src/input.rs) byte followed by 1 for press or 0 for release |
| Frame response | ASCII `F`, 256 RGB triples, then 64,000 row-major indices for a 320 × 200 frame without padding |
| Quit response | ASCII `Q`, then exit successfully |

Flush each response. EOF between requests ends the session. A truncated
message, invalid event or incompatible version is an error. This interface
is specific to the Rust frontend. A stock C executable would need an adapter.
The client starts a trusted executable directly and exchanges messages over
private pipes. It allows two seconds for the entire tick. On shutdown it
closes the pipes and gives the child 250 ms to exit before terminating it.
The CLI checks the exit status even after receiving the last requested
frame. Library callers can use `ProcessEngine::close` to check it explicitly.

## Compatibility decisions

| Area | Observed upstream behavior | Rust target and test |
| --- | --- | --- |
| Defaults | 80 columns, sextant, 24-bit color, effective noise off | An empty argument list selects these settings |
| Argument spelling | Flag names are case-insensitive, mode values are case-sensitive | Accept `-CHARSET half`, reject `-charset HALF` |
| Colors | `24bit`, `8bit`, `4bit`, `3bit`, `light`, `dark` | Reject `light` and `dark` unless using `sextant` |
| 8-bit conversion | The C implementation approximates the color cube with equal steps | Compare the xterm cube levels (0, 95, 135, 175, 215, 255) and grayscale ramp (8–238) using the original RGB error weights |
| Scaling | The [README][readme] describes filters. The [parser][options] rejects explicit `-filter` and the draw loop uses nearest sampling | Retain the default and reject `-filter`. The Rust extension `--filter` accepts `nearest` or `box` |
| Noise | The C frontend cycles texture data, with a 75 ms default interval | Generate repeatable per-sample noise from elapsed time. Keep grays neutral and bypass noise for true color. Reject `-noise-strength` and accept the Rust extension `--noise-strength` from 0 to 100 |
| Invalid input | C uses `atoi` and aborts on some bad options | Validate before touching the terminal. Require 3–1024 columns to bound memory and a positive noise interval in milliseconds |
| Forwarding | C scans a shared argument list | Use the first occurrence of each display flag. Preserve other arguments in order. After `--`, forward even display flags verbatim |
| Game controls | The [C input path][input] estimates releases | Keep inferred releases by default. Only interactive `--play` requests release reports and shortens taps |

## Where to test changes

| Behavior | Test location |
| --- | --- |
| Sampling, colors, glyphs and time-dependent input | Unit tests in each [library module](src/lib.rs) |
| Display options, fixed frame counts and diagnostics | [CLI tests](tests/cli.rs) |
| Frames, palette updates and input across processes | [Engine tests](tests/engine_process.rs) |
| Relay Zero startup, finite output and parity across engine modes | [Play tests](tests/play.rs) and [game process tests](tests/game_process.rs) |
| Raw input, resizing, failure and shell recovery | [Live terminal tests](tests/live.rs) |

The [standalone binary](src/bin/synthetic-engine.rs) and the in-process
demo use the same [synthetic chart](src/demo.rs). Run the
[full checks](HOW_TO_IMPLEMENT_FUNCTION.md#verify-the-function) after a change.

[source]: https://github.com/ludocode/doom-cli/tree/018e1edf67a093f8ac48e57591eb934e9bc01b26/doomgeneric
[make]: https://github.com/ludocode/doom-cli/blob/018e1edf67a093f8ac48e57591eb934e9bc01b26/doomgeneric/Makefile.cli
[options]: https://github.com/ludocode/doom-cli/blob/018e1edf67a093f8ac48e57591eb934e9bc01b26/doomgeneric/doomgeneric_cli.c#L1216-L1337
[args]: https://github.com/ludocode/doom-cli/blob/018e1edf67a093f8ac48e57591eb934e9bc01b26/doomgeneric/m_argv.c#L43-L56
[init]: https://github.com/ludocode/doom-cli/blob/018e1edf67a093f8ac48e57591eb934e9bc01b26/doomgeneric/doomgeneric_cli.c#L1339-L1385
[video]: https://github.com/ludocode/doom-cli/blob/018e1edf67a093f8ac48e57591eb934e9bc01b26/doomgeneric/i_video.c#L266-L368
[frame]: https://github.com/ludocode/doom-cli/blob/018e1edf67a093f8ac48e57591eb934e9bc01b26/doomgeneric/doomgeneric_cli.c#L1416-L1544
[color]: https://github.com/ludocode/doom-cli/blob/018e1edf67a093f8ac48e57591eb934e9bc01b26/doomgeneric/doomgeneric_cli.c#L439-L717
[noise]: https://github.com/ludocode/doom-cli/blob/018e1edf67a093f8ac48e57591eb934e9bc01b26/doomgeneric/doomgeneric_cli.c#L309-L360
[draw]: https://github.com/ludocode/doom-cli/blob/018e1edf67a093f8ac48e57591eb934e9bc01b26/doomgeneric/doomgeneric_cli.c#L725-L1214
[loop]: https://github.com/ludocode/doom-cli/blob/018e1edf67a093f8ac48e57591eb934e9bc01b26/doomgeneric/doomgeneric_cli.c#L1930-L1979
[input]: https://github.com/ludocode/doom-cli/blob/018e1edf67a093f8ac48e57591eb934e9bc01b26/doomgeneric/doomgeneric_cli.c#L1578-L1874
[create]: https://github.com/ludocode/doom-cli/blob/018e1edf67a093f8ac48e57591eb934e9bc01b26/doomgeneric/doomgeneric.c
[api]: https://github.com/ludocode/doom-cli/blob/018e1edf67a093f8ac48e57591eb934e9bc01b26/doomgeneric/doomgeneric.h
[events]: https://github.com/ludocode/doom-cli/blob/018e1edf67a093f8ac48e57591eb934e9bc01b26/doomgeneric/i_input.c#L279-L319
[hook]: https://github.com/ludocode/doom-cli/blob/018e1edf67a093f8ac48e57591eb934e9bc01b26/doomgeneric/doomtype.h#L100-L113
[readme]: https://github.com/ludocode/doom-cli/blob/018e1edf67a093f8ac48e57591eb934e9bc01b26/README.md#options
