//! Encode sampled pixels into terminal cells without accessing a terminal.

use std::io::Write;

use crate::frame::Rgb;

/// A glyph with an optional foreground and a solid background.
#[derive(Debug, Clone, Copy)]
pub struct Cell {
    glyph: char,
    foreground: Option<Rgb>,
    background: Rgb,
}

impl Cell {
    /// Place a foreground pixel above a background pixel.
    pub fn half(upper: Rgb, lower: Rgb) -> Self {
        Self {
            glyph: '▀',
            foreground: Some(upper),
            background: lower,
        }
    }

    /// Append ANSI true-color attributes followed by one UTF-8 glyph.
    pub fn encode(self, output: &mut Vec<u8>) {
        if let Some(Rgb(r, g, b)) = self.foreground {
            write!(output, "\x1b[38;2;{r};{g};{b}m")
                .expect("writing to a Vec cannot return an I/O error");
        }
        let Rgb(r, g, b) = self.background;
        write!(output, "\x1b[48;2;{r};{g};{b}m{}", self.glyph)
            .expect("writing to a Vec cannot return an I/O error");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn half_block_sets_upper_foreground_and_lower_background() {
        let mut bytes = Vec::new();
        Cell::half(Rgb(255, 0, 0), Rgb(0, 0, 255)).encode(&mut bytes);
        assert_eq!(bytes, "\x1b[38;2;255;0;0m\x1b[48;2;0;0;255m▀".as_bytes());
    }
}
