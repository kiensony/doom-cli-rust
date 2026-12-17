//! Five-row lettering, sized to survive terminal downsampling.

use super::{View, W};

impl View {
    pub(super) fn text(&mut self, x: i32, y: i32, label: &str, scale: i32, ink: u8) {
        for (i, byte) in label.bytes().enumerate() {
            let left = x + i as i32 * scale * 4;
            let columns = if matches!(byte, b'M' | b'N' | b'W') {
                5
            } else {
                3
            };
            let offset = |col| col * scale * 3 / columns;
            for (row, bits) in glyph(byte).into_iter().enumerate() {
                for col in 0..columns {
                    if bits & (1 << (columns - col - 1)) != 0 {
                        self.rect(
                            left + offset(col),
                            y + row as i32 * scale,
                            offset(col + 1) - offset(col),
                            scale,
                            ink,
                        );
                    }
                }
            }
        }
    }

    pub(super) fn center_text(&mut self, y: i32, label: &str, scale: i32, ink: u8) {
        let width = (label.len() as i32 * 4 - 1) * scale;
        self.text((W as i32 - width) / 2, y, label, scale, ink);
    }
}

fn glyph(c: u8) -> [u8; 5] {
    match c {
        b'A' => [2, 5, 7, 5, 5],
        b'B' => [6, 5, 6, 5, 6],
        b'C' => [7, 4, 4, 4, 7],
        b'D' => [6, 5, 5, 5, 6],
        b'E' => [7, 4, 6, 4, 7],
        b'F' => [7, 4, 6, 4, 4],
        b'G' => [7, 4, 5, 5, 7],
        b'H' => [5, 5, 7, 5, 5],
        b'I' => [7, 2, 2, 2, 7],
        b'J' => [7, 1, 1, 5, 7],
        b'K' => [5, 5, 6, 5, 5],
        b'L' => [4, 4, 4, 4, 7],
        b'M' => [17, 27, 21, 17, 17],
        b'N' => [17, 25, 21, 19, 17],
        b'O' => [7, 5, 5, 5, 7],
        b'P' => [7, 5, 7, 4, 4],
        b'Q' => [7, 5, 5, 7, 1],
        b'R' => [6, 5, 6, 5, 5],
        b'S' => [7, 4, 7, 1, 7],
        b'T' => [7, 2, 2, 2, 2],
        b'U' => [5, 5, 5, 5, 7],
        b'V' => [5, 5, 5, 5, 2],
        b'W' => [17, 17, 21, 27, 17],
        b'X' => [5, 5, 2, 5, 5],
        b'Y' => [5, 5, 2, 2, 2],
        b'Z' => [7, 1, 2, 4, 7],
        b'0' => [7, 5, 5, 5, 7],
        b'1' => [2, 6, 2, 2, 7],
        b'2' => [7, 1, 7, 4, 7],
        b'3' => [7, 1, 3, 1, 7],
        b'4' => [5, 5, 7, 1, 1],
        b'5' => [7, 4, 7, 1, 7],
        b'6' => [7, 4, 7, 5, 7],
        b'7' => [7, 1, 2, 2, 2],
        b'8' => [7, 5, 7, 5, 7],
        b'9' => [7, 5, 7, 1, 7],
        b'/' => [1, 1, 2, 4, 4],
        b'-' => [0, 0, 7, 0, 0],
        b'+' => [0, 2, 7, 2, 0],
        b'>' => [4, 2, 1, 2, 4],
        _ => [0; 5],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lettering_keeps_the_diagonals_of_m_n_w_apart() {
        let mut view = View::default();
        view.text(0, 0, "MNW", 4, 15);
        for x in [0, 16, 32] {
            let row = &view.pixels[8 * W + x..8 * W + x + 12];
            assert_eq!(
                row.split(|&ink| ink == 0).filter(|r| !r.is_empty()).count(),
                3
            );
        }
    }
}
