//! Incremental terminal input translated into DoomGeneric key events.

use std::time::Duration;

/// A DoomGeneric key code. Ordinary keys use uppercase ASCII.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Key(pub u8);

impl Key {
    pub const FIRE: Self = Self(0xa3);
    pub const USE: Self = Self(0xa2);
    pub const STRAFE: Self = Self(0xb8);
    pub const ENTER: Self = Self(13);
    pub const ESCAPE: Self = Self(27);
    pub const LEFT: Self = Self(0xac);
    pub const UP: Self = Self(0xad);
    pub const RIGHT: Self = Self(0xae);
    pub const DOWN: Self = Self(0xaf);

    /// Map a non-escape input byte to its action first and text second.
    /// A raw carriage return represents the same key as a cooked newline.
    pub fn ordinary(byte: u8) -> impl Iterator<Item = Self> {
        let ascii = if byte == b'\r' {
            b'\n'
        } else {
            byte.to_ascii_uppercase()
        };
        let action = match ascii {
            b'Z' => Some(Self::FIRE),
            b'X' => Some(Self::STRAFE),
            b' ' => Some(Self::USE),
            b'\n' => Some(Self::ENTER),
            b'+' => Some(Self(b'=')),
            _ => None,
        };
        action
            .into_iter()
            .chain(ascii.is_ascii().then_some(Self(ascii)))
    }
}

/// Incremental decoder for ordinary keys and terminal escape sequences.
#[derive(Default)]
pub struct Decoder {
    state: Escape,
}

#[derive(Default)]
enum Escape {
    #[default]
    Idle,
    Started(Duration),
    Csi(Duration),
}

impl Decoder {
    /// Supply the time since session start, including on empty polls. Wait
    /// up to 30 ms between escape bytes, then discard an unfinished CSI.
    pub fn feed(&mut self, bytes: &[u8], now: Duration, mut emit: impl FnMut(Key)) {
        let expired = |at| now.saturating_sub(at) >= Duration::from_millis(30);
        match self.state {
            Escape::Started(at) if expired(at) => {
                self.state = Escape::Idle;
                emit(Key::ESCAPE);
            }
            Escape::Csi(at) if expired(at) => self.state = Escape::Idle,
            _ => {}
        }
        for &byte in bytes {
            match std::mem::take(&mut self.state) {
                Escape::Started(_) if byte == b'[' => {
                    self.state = Escape::Csi(now);
                    continue;
                }
                Escape::Started(_) => emit(Key::ESCAPE),
                Escape::Csi(_) if byte != 27 => {
                    match byte {
                        b'A' => emit(Key::UP),
                        b'B' => emit(Key::DOWN),
                        b'C' => emit(Key::RIGHT),
                        b'D' => emit(Key::LEFT),
                        0x20..=0x3f => self.state = Escape::Csi(now),
                        _ => {}
                    }
                    continue;
                }
                _ => {}
            }
            if byte == 27 {
                self.state = Escape::Started(now);
            } else {
                Key::ordinary(byte).for_each(&mut emit);
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordinary_actions_precede_text_without_duplicate_codes() {
        for (byte, expected) in [
            (b'z', vec![Key::FIRE, Key(b'Z')]),
            (b'X', vec![Key::STRAFE, Key(b'X')]),
            (b' ', vec![Key::USE, Key(b' ')]),
            (b'\r', vec![Key::ENTER, Key(b'\n')]),
            (b'\n', vec![Key::ENTER, Key(b'\n')]),
            (b'+', vec![Key(b'='), Key(b'+')]),
            (b'-', vec![Key(b'-')]),
            (b'=', vec![Key(b'=')]),
            (b'y', vec![Key(b'Y')]),
            (b'5', vec![Key(b'5')]),
            (0xff, vec![]),
        ] {
            assert_eq!(Key::ordinary(byte).collect::<Vec<_>>(), expected);
        }
    }

    fn decode(chunks: &[(u64, &[u8])]) -> Vec<Key> {
        let mut decoder = Decoder::default();
        let mut keys = Vec::new();
        for &(ms, bytes) in chunks {
            decoder.feed(bytes, Duration::from_millis(ms), |key| keys.push(key));
        }
        keys
    }

    #[test]
    fn decoder_handles_split_arrows_and_numeric_parameters() {
        assert_eq!(
            decode(&[
                (0, b"\x1b"),
                (5, b"["),
                (10, b"A\x1b[1;"),
                (14, b"5B\x1b[C\x1b[Dq")
            ]),
            [Key::UP, Key::DOWN, Key::RIGHT, Key::LEFT, Key(b'Q')]
        );
    }

    #[test]
    fn decoder_defers_lone_escape_and_reprocesses_non_csi_bytes() {
        assert!(decode(&[(0, b"\x1b"), (29, b"")]).is_empty());
        assert_eq!(decode(&[(0, b"\x1b"), (30, b""), (31, b"")]), [Key::ESCAPE]);
        assert_eq!(decode(&[(0, b"\x1by")]), [Key::ESCAPE, Key(b'Y')]);
        assert_eq!(
            decode(&[(0, b"\x1b"), (35, b"[A")]),
            [Key::ESCAPE, Key(b'['), Key(b'A')]
        );
    }

    #[test]
    fn decoder_discards_stale_or_unknown_control_sequences() {
        assert_eq!(
            decode(&[(0, b"\x1b[1"), (31, b"A\x1b[3~b")]),
            [Key(b'A'), Key(b'B')]
        );
        assert_eq!(decode(&[(0, b"\x1b[\x1b[B")]), [Key::DOWN]);
    }
}
