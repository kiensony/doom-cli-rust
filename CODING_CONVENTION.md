# Rust coding conventions

## Names and interfaces

- Use rustfmt defaults. Name modules, functions and variables in `snake_case`,
  types and variants in `UpperCamelCase`, and constants in `SCREAMING_SNAKE_CASE`.
- Keep each function responsible for one behavior. Prefer private items and
  expose only the interface needed by callers. Document public units, failure
  cases and non-obvious rounding rules with `///`.
- Distinguish terminal `columns` and `rows` from sample `width` and `height`.
  Represent modes with enums such as `Charset::Half`. Use `Duration` for time
  and explicit suffixes such as `delay_ms` at integer boundaries.

## Frame and input data

- Borrow frame indices as a byte slice and palette entries as typed RGB values.
  Check dimensions, stride and slice length before indexing. Keep palette
  conversion in one place so platform byte order cannot swap red and blue.
- Use `usize` for indexing. Check products for dimensions, sample counts and
  allocation sizes. Widen color components before summing them. Document
  rounding when it changes the displayed cell.
- Keep decoder state across reads. Pass elapsed times into repeat detection.
  Test with fixed timestamps so a slow machine cannot change the result.
- Let an owned session hold mutable buffers and input state. Reuse capacity
  between frames. Keep terminal reads and writes out of pure calculations.

## Errors and cleanup

- Represent expected failures with `Result` and meaningful variants. Propagate
  I/O errors with `?`. Reserve `unwrap()` and `expect()` for tests or documented
  invariants. Reject bad arguments before touching terminal settings.
- Keep frame bytes on stdout and diagnostics on stderr. Write complete buffers
  with `write_all` and handle flush failures. Strip terminal control characters
  from external titles.
- Save original terminal modes and file flags before modifying them. Restore
  settings, cursor visibility, colors and synchronized output on exit. Provide
  explicit cleanup plus a best-effort `Drop` fallback. Route interrupts back to
  the main loop so cleanup can run even on Ctrl+C.
- Prefer safe Rust. Isolate any required foreign calls behind a safe interface.
  For each unsafe operation, explain the pointer validity, lifetime and aliasing
  guarantees in a nearby `// SAFETY:` comment.

## Tests and review

Place unit tests in a module next to the behavior. Put public end-to-end
checks in `tests/`. Use names that state the expected outcome, such as
`frame_size_rounds_down_to_complete_rows`.

| Change | Evidence to include |
| --- | --- |
| Layout or sampling | Known dimensions, a rounding boundary and invalid input |
| Palette or glyph encoding | A small synthetic frame and exact RGB, UTF-8 or ANSI bytes |
| Input | Split escape sequence, lone Escape, repeated press and release timing |
| Terminal session | Normal exit, failed write and interrupted cleanup |

Run the [per-function checks](HOW_TO_IMPLEMENT_FUNCTION.md#verify-the-function)
and review the diff before making the local commit. State any manual checks
that still need a real terminal.
