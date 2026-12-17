//! Synthetic indexed data for checking terminal color and glyph support.

use crate::frame::{Palette, Rgb, SOURCE_SIZE};

/// Eight channel checks, a reversed strip and a 16-step gray ramp.
/// The result uses the standard 320 by 200 indexed frame layout.
pub fn color_bars() -> (Vec<u8>, Palette) {
    let mut palette = [Rgb::default(); 256];
    palette[..8].copy_from_slice(&[
        Rgb(255, 255, 255),
        Rgb(255, 255, 0),
        Rgb(0, 255, 255),
        Rgb(0, 255, 0),
        Rgb(255, 0, 255),
        Rgb(255, 0, 0),
        Rgb(0, 0, 255),
        Rgb(0, 0, 0),
    ]);
    for (step, entry) in palette[8..24].iter_mut().enumerate() {
        let level = step as u8 * 17;
        *entry = Rgb(level, level, level);
    }
    let mut pixels = Vec::with_capacity(SOURCE_SIZE.width * SOURCE_SIZE.height);
    for y in 0..SOURCE_SIZE.height {
        for x in 0..SOURCE_SIZE.width {
            let band = (x / 40) as u8;
            pixels.push(match y {
                0..140 => band,
                140..164 => 7 - band,
                _ => 8 + (x / 20) as u8,
            });
        }
    }
    (pixels, palette)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::IndexedFrame;

    #[test]
    fn color_bars_show_primary_channels_and_a_gray_ramp() {
        let (pixels, palette) = color_bars();
        let frame = IndexedFrame::new(SOURCE_SIZE, 320, &pixels, &palette).unwrap();
        let color_at = |x: usize, y: usize| palette[usize::from(frame.rows().nth(y).unwrap()[x])];
        assert_eq!(color_at(0, 0), Rgb(255, 255, 255));
        assert_eq!(color_at(120, 0), Rgb(0, 255, 0));
        assert_eq!(color_at(200, 0), Rgb(255, 0, 0));
        assert_eq!(color_at(240, 0), Rgb(0, 0, 255));
        assert_eq!(color_at(319, 0), Rgb(0, 0, 0));
        assert_eq!(color_at(0, 199), Rgb(0, 0, 0));
        assert_eq!(color_at(160, 199), Rgb(136, 136, 136));
        assert_eq!(color_at(319, 199), Rgb(255, 255, 255));
    }
}
