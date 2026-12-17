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

impl Rgb {
    fn nearest_code(self, palette: &[Rgb]) -> u8 {
        let (index, _) = palette
            .iter()
            .enumerate()
            .min_by_key(|(_, color)| self.distance(**color))
            .expect("the terminal palette is never empty");
        if index < 8 {
            30 + index as u8
        } else {
            90 + (index - 8) as u8
        }
    }

    /// Return an ANSI foreground code using the VGA palette.
    pub(crate) fn ansi16(self) -> u8 {
        const VGA: [Rgb; 16] = [
            Rgb(0, 0, 0),
            Rgb(170, 0, 0),
            Rgb(0, 170, 0),
            Rgb(170, 85, 0),
            Rgb(0, 0, 170),
            Rgb(170, 0, 170),
            Rgb(0, 170, 170),
            Rgb(170, 170, 170),
            Rgb(85, 85, 85),
            Rgb(255, 85, 85),
            Rgb(85, 255, 85),
            Rgb(255, 255, 85),
            Rgb(85, 85, 255),
            Rgb(255, 85, 255),
            Rgb(85, 255, 255),
            Rgb(255, 255, 255),
        ];
        self.nearest_code(&VGA)
    }
}

impl Rgb {
    /// Base ANSI colors, with the original frontend's orange-tinted yellow.
    pub(crate) fn ansi8(self) -> u8 {
        const BASE: [Rgb; 8] = [
            Rgb(0, 0, 0),
            Rgb(255, 0, 0),
            Rgb(0, 255, 0),
            Rgb(255, 128, 0),
            Rgb(0, 0, 255),
            Rgb(255, 0, 255),
            Rgb(0, 255, 255),
            Rgb(255, 255, 255),
        ];
        self.nearest_code(&BASE)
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

    #[test]
    fn ansi16_prefers_vga_grays_and_switches_at_the_red_midpoint() {
        for (color, code) in [
            (Rgb(0, 0, 0), 30),
            (Rgb(255, 255, 255), 97),
            (Rgb(85, 85, 85), 90),
            (Rgb(170, 170, 170), 37),
            (Rgb(85, 0, 0), 30),
            (Rgb(86, 0, 0), 31),
            (Rgb(170, 85, 0), 33),
            (Rgb(255, 85, 85), 91),
            (Rgb(85, 85, 255), 94),
        ] {
            assert_eq!(color.ansi16(), code, "{color:?}");
        }
    }

    #[test]
    fn ansi8_selects_the_base_colors_with_no_bright_codes() {
        for (color, code) in [
            (Rgb(0, 0, 0), 30),
            (Rgb(127, 0, 0), 30),
            (Rgb(128, 0, 0), 31),
            (Rgb(255, 0, 0), 31),
            (Rgb(0, 255, 0), 32),
            (Rgb(255, 128, 0), 33),
            (Rgb(0, 0, 255), 34),
            (Rgb(255, 0, 255), 35),
            (Rgb(0, 255, 255), 36),
            (Rgb(255, 255, 255), 37),
            (Rgb(15, 15, 15), 30),
            (Rgb(240, 240, 240), 37),
        ] {
            assert_eq!(color.ansi8(), code, "{color:?}");
        }
    }
}
