//! Color calculations for terminal palettes.

use crate::frame::Rgb;

impl Rgb {
    /// Integer luma on a 0..=65025 scale, keeping precision for grouping.
    pub(crate) fn luma(self) -> u32 {
        let Self(r, g, b) = self;
        54 * u32::from(r) + 183 * u32::from(g) + 18 * u32::from(b)
    }

    // Preserve the frontend's relative weights of 5, 7 and 4 for RGB error.
    fn distance(self, other: Self) -> u32 {
        let Rgb(r, g, b) = self;
        let Rgb(x, y, z) = other;
        25 * u32::from(r.abs_diff(x)).pow(2)
            + 49 * u32::from(g.abs_diff(y)).pow(2)
            + 16 * u32::from(b.abs_diff(z)).pow(2)
    }

    /// Nearest xterm color among the 216 cube entries and 24 gray levels.
    pub(crate) fn ansi256(self) -> u8 {
        let Rgb(r, g, b) = self;
        let channel = |v: u8| match v {
            0..=47 => (0, 0),
            48..=114 => (1, 95),
            115..=154 => (2, 135),
            155..=194 => (3, 175),
            195..=234 => (4, 215),
            _ => (5, 255),
        };
        let (ri, cr) = channel(r);
        let (gi, cg) = channel(g);
        let (bi, cb) = channel(b);

        // Project onto the gray axis in the same metric. Levels are 8+10*i.
        let weighted = 25 * u32::from(r) + 49 * u32::from(g) + 16 * u32::from(b);
        let step = ((weighted.saturating_sub(8 * 90) + 450) / 900).min(23) as u8;
        let gray = 8 + 10 * step;
        if self.distance(Rgb(gray, gray, gray)) < self.distance(Rgb(cr, cg, cb)) {
            232 + step
        } else {
            16 + ri * 36 + gi * 6 + bi
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ansi256_matches_cube_and_gray_ramp_endpoints() {
        for (color, index) in [
            (Rgb(0, 0, 0), 16),
            (Rgb(255, 255, 255), 231),
            (Rgb(255, 0, 0), 196),
            (Rgb(0, 255, 0), 46),
            (Rgb(0, 0, 255), 21),
            (Rgb(95, 135, 215), 68),
            (Rgb(8, 8, 8), 232),
            (Rgb(128, 128, 128), 244),
            (Rgb(238, 238, 238), 255),
            (Rgb(47, 0, 255), 21),
            (Rgb(48, 0, 255), 57),
        ] {
            assert_eq!(color.ansi256(), index, "{color:?}");
        }
    }
}
