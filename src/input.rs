//! Incremental terminal input translated into DoomGeneric key events.

/// A DoomGeneric key code. Ordinary keys use uppercase ASCII.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Key(pub u8);

impl Key {
    pub const FIRE: Self = Self(0xa3);
    pub const USE: Self = Self(0xa2);
    pub const STRAFE: Self = Self(0xb8);
    pub const ENTER: Self = Self(13);
    pub const ESCAPE: Self = Self(27);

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
}
