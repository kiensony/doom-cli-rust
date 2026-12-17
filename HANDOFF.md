# Handoff · 2026-12-18 00:21 ICT

The frontend checklist is complete through `a01dbf7` on `main`. Relay Zero
and its controls are committed through `3ec9116`. Check the local branch
and its upstream before starting new work. Leave the local `.agents/`
directory out of project commits.

```sh
git status --short --branch
git diff
git diff --cached
git log -3 --oneline
```

## Play Relay Zero

```sh
cargo run --release --locked -- --play
```

The [README](README.md#controls) lists all controls and weapons. Find both
gold relays with M and use Space on each one and the east exit. Enter opens
the menu or confirms an option. Q quits. The [game engine](CODEBASE.md#relay-zero)
also runs as a separate DCR1 process. It contains one original station,
seven drones, medkits and ammunition. No external assets are needed.

The default command still prints one synthetic frame. The live chart and
external frame sources keep the original keyboard timing. Interactive
`--play` supports explicit releases and a [timed fallback](CODEBASE.md#input-path).
On classic terminals, keyboard repeat delay can cause a brief pause after
a tap. A and D strafe when X plus an arrow is awkward.

## Verification

- All 129 tests passed in debug and release across all targets. Formatting,
  Clippy with warnings denied, doc tests and rustdoc with warnings denied passed.
  The [game tests](src/game.rs) include a complete run from raw terminal bytes
  through both switches, victory and restart.
- In-process and standalone play matched for four frames in each of 108
  display configurations. Both rejected 36 incompatible combinations.
  Two 3,001-frame standalone runs with the same randomized input and time
  stream produced identical output.
- Linux pseudoterminal checks exercised all seven slots, strafing, fire,
  the menu, help and map. Both live runs opened three doors, powered both
  relays, reached the exit and restarted with Enter. One used ordinary
  repeats and one simulated explicit keyboard reports. Q, encoded Ctrl+C,
  SIGINT, SIGHUP and SIGTERM restored the terminal. Actual font support and
  keyboard repeat vary by terminal.
- The [preview](docs/relay-zero.png) reconstructs an 80-column true-color
  frame from the terminal's sextant glyphs. It is documentation only.
- The earlier [39 frontend tasks](TODO.md) included isolated OpenSSH checks
  for the synthetic chart. The game checks above ran locally.

## Relay Zero commits

Each code commit passed the [checks](HOW_TO_IMPLEMENT_FUNCTION.md#verify-the-function)
in an isolated export of its staged files using cached dependencies.
Test counts are cumulative.

| Commit | Change | Passing tests |
| --- | --- | ---: |
| `2a1f49f` | Poll controls between frames and track key releases | 89 |
| `672fae9` | Request and restore terminal keyboard reporting | 90 |
| `80e4f2f` | Run Relay Zero through the indexed engine interface | 123 |
| `c808023` | Serve the game over DCR1 | 124 |
| `3ec9116` | Launch the game with `--play` | 129 |

## Next session

No requested feature is blocked. The next useful check on a new terminal
is to hold X and an arrow while firing, then release X and confirm the arrow
turns. Terminals without key-up reporting may require releasing the arrow
first. For a gameplay change, start with
`cargo test --locked --lib terminal_keys_can_complete` and add a focused
test beside the affected function.

Use `test-driven-development` for behavior changes, `domain-cli` for the
terminal interface and `verification-before-completion` for the final checks.
The project builds without local skills.
