//! Color calculations for terminal palettes.

use crate::frame::Rgb;

impl Rgb {
    /// Integer luma on a 0..=65025 scale, keeping precision for grouping.
    pub(crate) fn luma(self) -> u32 {
        let Self(r, g, b) = self;
        54 * u32::from(r) + 183 * u32::from(g) + 18 * u32::from(b)
    }
}
