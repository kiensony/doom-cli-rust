//! Encode sampled pixels into terminal cells without accessing a terminal.

use std::io::Write;
use std::time::Duration;

use crate::frame::{FrameError, IndexedFrame, Rgb};
use crate::layout::{Charset, FrameSize, LayoutError, frame_size};

/// A glyph with an optional foreground and a solid background.
#[derive(Debug, Clone, Copy)]
pub struct Cell {
    glyph: char,
    foreground: Option<Rgb>,
    background: Rgb,
}

impl Cell {
    /// A background-only cell works even without Unicode block glyphs.
    pub fn space(background: Rgb) -> Self {
        Self {
            glyph: ' ',
            foreground: None,
            background,
        }
    }

    /// Place a foreground pixel above a background pixel.
    pub fn half(upper: Rgb, lower: Rgb) -> Self {
        Self {
            glyph: '▀',
            foreground: Some(upper),
            background: lower,
        }
    }

    // Select the foreground by comparing each pixel to the average luma.
    // Equal-luma cells have no bright pixels and use a solid background.
    fn grouped<const N: usize>(pixels: [Rgb; N], glyph: fn(usize) -> char) -> Self {
        let luma = pixels.map(Rgb::luma);
        let mean = luma.iter().sum::<u32>() / N as u32;
        let mut mask = 0;
        let mut groups = [[0u16; 4]; 2];
        for (i, Rgb(r, g, b)) in pixels.into_iter().enumerate() {
            let bright = usize::from(luma[i] > mean);
            mask |= bright << i;
            let [red, green, blue, count] = &mut groups[bright];
            *red += u16::from(r);
            *green += u16::from(g);
            *blue += u16::from(b);
            *count += 1;
        }
        let [background, foreground] = groups
            .map(|[r, g, b, n]| (n > 0).then(|| Rgb((r / n) as u8, (g / n) as u8, (b / n) as u8)));
        Self {
            glyph: glyph(mask),
            foreground,
            background: background.expect("at least one pixel is at or below the mean"),
        }
    }

    fn sextant(pixels: [Rgb; 6], mode: ColorMode) -> Self {
        if !mode.monochrome() {
            return Self::grouped(pixels, sextant_glyph);
        }
        let mut mask = 0;
        for (bit, pixel) in pixels.into_iter().enumerate() {
            let bright = pixel.luma() >> 8 > 127;
            if bright != (mode == ColorMode::Light) {
                mask |= 1 << bit;
            }
        }
        Self {
            glyph: sextant_glyph(mask),
            foreground: None,
            background: Rgb::default(),
        }
    }

    /// Append ANSI attributes followed by one UTF-8 glyph.
    pub fn encode(self, output: &mut Vec<u8>, mode: ColorMode) {
        self.encode_in_row(output, mode, &mut [None; 2]);
    }

    fn encode_in_row(self, output: &mut Vec<u8>, mode: ColorMode, active: &mut [Option<Rgb>; 2]) {
        for (index, color) in [self.foreground, Some(self.background)]
            .into_iter()
            .enumerate()
        {
            let Some(rgb @ Rgb(r, g, b)) = color else {
                continue;
            };
            if active[index] == color {
                continue;
            }
            active[index] = color;
            let offset = if index == 0 { 0 } else { 10 };
            let plane = 38 + offset;
            match mode {
                ColorMode::Ansi8 => write!(output, "\x1b[{}m", rgb.ansi8() + offset),
                ColorMode::Ansi16 => write!(output, "\x1b[{}m", rgb.ansi16() + offset),
                ColorMode::Ansi256 => write!(output, "\x1b[{plane};5;{}m", rgb.ansi256()),
                ColorMode::TrueColor => write!(output, "\x1b[{plane};2;{r};{g};{b}m"),
                ColorMode::Light | ColorMode::Dark => break,
            }
            .expect("writing to a Vec cannot return an I/O error");
        }
        output.extend_from_slice(self.glyph.encode_utf8(&mut [0; 4]).as_bytes());
    }
}

/// Bound temporary storage for frames requested through the CLI.
pub const MAX_COLUMNS: usize = 1024;

#[derive(Debug, PartialEq, Eq)]
pub enum RenderError {
    Layout(LayoutError),
    Frame(FrameError),
    TooWide,
    InvalidNoiseStrength,
    MonochromeNeedsSextant,
}

impl std::fmt::Display for RenderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Layout(e) => e.fmt(f),
            Self::Frame(e) => e.fmt(f),
            Self::TooWide => write!(f, "maximum frame width is {MAX_COLUMNS} columns"),
            Self::InvalidNoiseStrength => f.write_str("--noise-strength must be between 0 and 100"),
            Self::MonochromeNeedsSextant => {
                f.write_str("light and dark colors require -charset sextant")
            }
        }
    }
}

impl std::error::Error for RenderError {}

/// Owns scratch space shared across frames, even when their dimensions change.
#[derive(Default)]
pub struct Renderer {
    samples: Vec<Rgb>,
    bytes: Vec<u8>,
}

impl Renderer {
    /// Render a complete frame, resetting colors at the end of each colored row.
    /// Reject unrenderable sizes before growing the buffers.
    pub fn render(
        &mut self,
        frame: &IndexedFrame<'_>,
        options: &DisplayOptions,
    ) -> Result<&[u8], RenderError> {
        self.render_at(frame, options, Duration::ZERO)
    }

    /// Render at the given elapsed time. Replaying a timestamp reproduces
    /// the same dither pattern regardless of the previous frame rate.
    pub fn render_at(
        &mut self,
        frame: &IndexedFrame<'_>,
        options: &DisplayOptions,
        elapsed: Duration,
    ) -> Result<&[u8], RenderError> {
        let grid = options.grid()?;
        let (cell_width, cell_height) = options.charset.samples_per_cell();
        self.samples.clear();
        match options.filter {
            Filter::Nearest => self
                .samples
                .extend(frame.samples(grid).map_err(RenderError::Frame)?),
            Filter::Box => self
                .samples
                .extend(frame.box_samples(grid).map_err(RenderError::Frame)?),
        }
        if options.noise_enabled() {
            let phase = elapsed
                .as_nanos()
                .checked_div(options.noise_speed.as_nanos())
                .unwrap_or(0);
            let strength = options.noise_strength.unwrap_or(match options.color {
                ColorMode::TrueColor => 0,
                ColorMode::Ansi256 => 2,
                ColorMode::Ansi16 => 20,
                ColorMode::Ansi8 => 30,
                ColorMode::Light | ColorMode::Dark => 95,
            });
            dither(&mut self.samples, phase as u32, i16::from(strength));
        }
        self.bytes.clear();
        for rows in self.samples.chunks_exact(grid.width * cell_height) {
            let mut active = [None; 2];
            for x in (0..grid.width).step_by(cell_width) {
                let cell = match options.charset {
                    Charset::Space => Cell::space(rows[x]),
                    Charset::Half => Cell::half(rows[x], rows[x + grid.width]),
                    Charset::Quadrant => Cell::grouped(
                        [
                            rows[x],
                            rows[x + 1],
                            rows[x + grid.width],
                            rows[x + grid.width + 1],
                        ],
                        quadrant_glyph,
                    ),
                    Charset::Sextant => Cell::sextant(
                        [
                            rows[x],
                            rows[x + 1],
                            rows[x + grid.width],
                            rows[x + grid.width + 1],
                            rows[x + 2 * grid.width],
                            rows[x + 2 * grid.width + 1],
                        ],
                        options.color,
                    ),
                };
                cell.encode_in_row(&mut self.bytes, options.color, &mut active);
            }
            if !options.color.monochrome() {
                self.bytes.extend_from_slice(b"\x1b[0m");
            }
            self.bytes.push(b'\n');
        }
        Ok(&self.bytes)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorMode {
    TrueColor,
    Ansi256,
    Ansi16,
    Ansi8,
    Light,
    Dark,
}

impl ColorMode {
    fn monochrome(self) -> bool {
        matches!(self, Self::Light | Self::Dark)
    }
}

/// How to turn source pixels into the sample grid before dithering.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    Nearest,
    Box,
}

#[derive(Debug, Clone, Copy)]
pub struct DisplayOptions {
    pub columns: usize,
    pub charset: Charset,
    pub color: ColorMode,
    pub filter: Filter,
    pub noise: bool,
    /// Dither amplitude in percent, from 0 to 100. None uses the color mode default.
    pub noise_strength: Option<u8>,
    pub noise_speed: Duration,
}

impl Default for DisplayOptions {
    fn default() -> Self {
        Self {
            columns: 80,
            charset: Charset::Sextant,
            color: ColorMode::TrueColor,
            filter: Filter::Nearest,
            noise: true,
            noise_strength: None,
            noise_speed: Duration::from_millis(75),
        }
    }
}

impl DisplayOptions {
    /// True color always uses the original channels without dithering.
    pub fn noise_enabled(&self) -> bool {
        self.noise && self.color != ColorMode::TrueColor && self.noise_strength != Some(0)
    }

    /// Validate the display configuration before any terminal or allocation work.
    pub fn grid(&self) -> Result<FrameSize, RenderError> {
        if self.columns > MAX_COLUMNS {
            return Err(RenderError::TooWide);
        }
        if self.noise_strength.is_some_and(|n| n > 100) {
            return Err(RenderError::InvalidNoiseStrength);
        }
        if self.color.monochrome() && self.charset != Charset::Sextant {
            return Err(RenderError::MonochromeNeedsSextant);
        }
        frame_size(self.columns, self.charset).map_err(RenderError::Layout)
    }
}

fn quadrant_glyph(mask: usize) -> char {
    const GLYPHS: [char; 16] = [
        ' ', '▘', '▝', '▀', '▖', '▌', '▞', '▛', '▗', '▚', '▐', '▜', '▄', '▙', '▟', '█',
    ];
    GLYPHS[mask]
}

fn sextant_glyph(mask: usize) -> char {
    // The sextant range skips four masks already available as block elements.
    let index = match mask {
        0 => return ' ',
        21 => return '▌',
        42 => return '▐',
        63 => return '█',
        1..=20 => mask - 1,
        22..=41 => mask - 2,
        _ => mask - 3,
    };
    char::from_u32(0x1fb00 + index as u32).expect("six-bit sextant mask")
}

// Use one noise value for all channels so gray samples stay neutral.
fn dither(samples: &mut [Rgb], phase: u32, percent: i16) {
    let seed = phase.wrapping_mul(0x9e37_79b9);
    for (index, Rgb(r, g, b)) in samples.iter_mut().enumerate() {
        let mut hash = seed.wrapping_add(index as u32);
        hash = (hash ^ (hash >> 16)).wrapping_mul(0x7feb_352d);
        hash = (hash ^ (hash >> 15)).wrapping_mul(0x846c_a68b);
        let offset = (((hash >> 24) as i16 - 128) * percent / 100) as i8;
        for channel in [r, g, b] {
            *channel = channel.saturating_add_signed(offset);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn half(columns: usize) -> DisplayOptions {
        DisplayOptions {
            columns,
            charset: Charset::Half,
            ..DisplayOptions::default()
        }
    }

    #[test]
    fn half_block_sets_upper_foreground_and_lower_background() {
        let mut bytes = Vec::new();
        Cell::half(Rgb(255, 0, 0), Rgb(0, 0, 255)).encode(&mut bytes, ColorMode::TrueColor);
        assert_eq!(bytes, "\x1b[38;2;255;0;0m\x1b[48;2;0;0;255m▀".as_bytes());
    }

    #[test]
    fn render_frame_clears_old_bytes_and_terminates_every_row() {
        let mut palette = [Rgb::default(); 256];
        palette[1] = Rgb(255, 0, 0);
        palette[2] = Rgb(0, 0, 255);
        let frame = IndexedFrame::new(
            FrameSize {
                width: 1,
                height: 2,
            },
            1,
            &[1, 2],
            &palette,
        )
        .unwrap();
        let mut renderer = Renderer::default();
        let large = renderer.render(&frame, &half(80)).unwrap();
        let rows = std::str::from_utf8(large)
            .unwrap()
            .split_terminator('\n')
            .collect::<Vec<_>>();
        assert_eq!(rows.len(), 26);
        for row in rows {
            assert!(row.ends_with("\x1b[0m"));
            assert_eq!(row.matches('▀').count(), 80);
        }
        let small = renderer.render(&frame, &half(3)).unwrap();
        let expected = "\x1b[38;2;255;0;0m\x1b[48;2;0;0;255m▀▀▀\x1b[0m\n";
        assert_eq!(small, expected.as_bytes());
    }

    #[test]
    fn render_frame_rejects_unusable_dimensions_before_allocating() {
        let palette = [Rgb::default(); 256];
        let frame = IndexedFrame::new(
            FrameSize {
                width: 1,
                height: 1,
            },
            1,
            &[0],
            &palette,
        )
        .unwrap();
        let mut renderer = Renderer::default();
        assert_eq!(
            renderer.render(&frame, &half(2)),
            Err(RenderError::Layout(LayoutError::NoRows))
        );
        assert_eq!(
            renderer.render(&frame, &half(10_000_000)),
            Err(RenderError::TooWide)
        );
    }

    #[test]
    fn space_mode_only_sets_one_background_per_cell() {
        let mut palette = [Rgb::default(); 256];
        palette[1] = Rgb(240, 10, 30);
        let frame = IndexedFrame::new(
            FrameSize {
                width: 3,
                height: 1,
            },
            3,
            &[1, 0, 1],
            &palette,
        )
        .unwrap();
        let mut renderer = Renderer::default();
        let options = DisplayOptions {
            charset: Charset::Space,
            ..half(3)
        };
        let row = renderer.render(&frame, &options).unwrap();
        assert_eq!(
            row,
            b"\x1b[48;2;240;10;30m \x1b[48;2;0;0;0m \x1b[48;2;240;10;30m \x1b[0m\n"
        );
    }

    #[test]
    fn quadrant_masks_follow_row_major_bit_order() {
        // Code points for TL, TR, BL and BR (bit 0 through bit 3).
        let expected = [
            ' ', '▘', '▝', '▀', '▖', '▌', '▞', '▛', '▗', '▚', '▐', '▜', '▄', '▙', '▟', '█',
        ];
        for (mask, want) in expected.into_iter().enumerate() {
            assert_eq!(quadrant_glyph(mask), want, "mask {mask:04b}");
            let on = Rgb(0, 255, 0);
            let off = Rgb(0, 0, 255);
            let pixels =
                std::array::from_fn::<_, 4, _>(|bit| if mask & (1 << bit) != 0 { on } else { off });
            let cell = Cell::grouped(pixels, quadrant_glyph);
            if mask == 15 || mask == 0 {
                assert_eq!(cell.glyph, ' ');
                assert_eq!(cell.background, pixels[0]);
            } else {
                assert_eq!(cell.glyph, want);
                assert_eq!((cell.foreground, cell.background), (Some(on), off));
            }
        }
    }

    #[test]
    fn quadrant_averages_the_bright_and_dark_groups_independently() {
        let mut palette = [Rgb::default(); 256];
        palette[1] = Rgb(255, 255, 255);
        palette[2] = Rgb(205, 205, 205);
        palette[3] = Rgb(10, 20, 30);
        // White top left and gray bottom right, then solid white and black.
        let pixels = [1, 3, 1, 1, 0, 0, 0, 2, 1, 1, 0, 0];
        let frame = IndexedFrame::new(
            FrameSize {
                width: 6,
                height: 2,
            },
            6,
            &pixels,
            &palette,
        )
        .unwrap();
        let mut renderer = Renderer::default();
        let options = DisplayOptions {
            charset: Charset::Quadrant,
            ..half(3)
        };
        let row = renderer.render(&frame, &options).unwrap();
        assert_eq!(
            std::str::from_utf8(row).unwrap(),
            "\x1b[38;2;230;230;230m\x1b[48;2;5;10;15m▚\x1b[48;2;255;255;255m \x1b[48;2;0;0;0m \x1b[0m\n"
        );
    }

    #[test]
    fn sextant_masks_match_unicode_block_names() {
        // Ordered by the sextant digits in the Unicode character names.
        let expected = " 🬀🬁🬂🬃🬄🬅🬆🬇🬈🬉🬊🬋🬌🬍🬎🬏🬐🬑🬒🬓▌🬔🬕🬖🬗🬘🬙🬚🬛🬜🬝🬞🬟🬠🬡🬢🬣🬤🬥🬦🬧▐🬨🬩🬪🬫🬬🬭🬮🬯🬰🬱🬲🬳🬴🬵🬶🬷🬸🬹🬺🬻█";
        assert_eq!(expected.chars().count(), 64);
        let on = Rgb(255, 255, 0);
        let off = Rgb(0, 0, 200);
        for (mask, want) in expected.chars().enumerate() {
            assert_eq!(sextant_glyph(mask), want, "mask {mask:06b}");
            let pixels =
                std::array::from_fn::<_, 6, _>(|i| if mask & (1 << i) != 0 { on } else { off });
            let cell = Cell::grouped(pixels, sextant_glyph);
            if mask == 0 || mask == 63 {
                assert_eq!(cell.glyph, ' ');
                assert_eq!(cell.background, pixels[0]);
            } else {
                assert_eq!(cell.glyph, want);
                assert_eq!((cell.foreground, cell.background), (Some(on), off));
            }
        }
    }

    #[test]
    fn sextant_render_preserves_the_three_sample_rows() {
        let mut palette = [Rgb::default(); 256];
        palette[1] = Rgb(255, 255, 255);
        let pixels = [1, 0, 0, 1, 1, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 1];
        let frame = IndexedFrame::new(
            FrameSize {
                width: 6,
                height: 3,
            },
            6,
            &pixels,
            &palette,
        )
        .unwrap();
        let mut renderer = Renderer::default();
        let options = DisplayOptions {
            columns: 3,
            ..Default::default()
        };
        let row = renderer.render(&frame, &options).unwrap();
        let glyphs: String = std::str::from_utf8(row)
            .unwrap()
            .chars()
            .filter(|c| !c.is_ascii())
            .collect();
        assert_eq!(glyphs, "▌▐🬟");
    }

    #[test]
    fn ansi256_uses_indexed_attributes() {
        let mut palette = [Rgb::default(); 256];
        palette[1] = Rgb(255, 0, 0);
        palette[2] = Rgb(128, 128, 128);
        let frame = IndexedFrame::new(
            FrameSize {
                width: 1,
                height: 2,
            },
            1,
            &[1, 2],
            &palette,
        )
        .unwrap();
        let mut renderer = Renderer::default();
        let options = DisplayOptions {
            color: ColorMode::Ansi256,
            noise: false,
            ..half(3)
        };
        let row = renderer.render(&frame, &options).unwrap();
        let expected = "\x1b[38;5;196m\x1b[48;5;244m▀▀▀\x1b[0m\n";
        assert_eq!(std::str::from_utf8(row).unwrap(), expected);
    }

    #[test]
    fn ansi16_uses_bright_sgr_codes_for_backgrounds() {
        let mut bytes = Vec::new();
        Cell::half(Rgb(85, 85, 85), Rgb(255, 255, 255)).encode(&mut bytes, ColorMode::Ansi16);
        assert_eq!(bytes, "\x1b[90m\x1b[107m▀".as_bytes());
    }

    #[test]
    fn ansi8_base_colors_have_matching_backgrounds() {
        let mut bytes = Vec::new();
        Cell::half(Rgb(255, 0, 0), Rgb(0, 0, 255)).encode(&mut bytes, ColorMode::Ansi8);
        assert_eq!(bytes, "\x1b[31m\x1b[44m▀".as_bytes());
    }

    #[test]
    fn monochrome_contrasts_are_complements_and_emit_no_ansi() {
        let mut palette = [Rgb::default(); 256];
        palette[1] = Rgb(255, 255, 255);
        let pixels = [0, 0, 1, 0, 1, 1].repeat(3);
        let frame = IndexedFrame::new(
            FrameSize {
                width: 6,
                height: 3,
            },
            6,
            &pixels,
            &palette,
        )
        .unwrap();
        let mut renderer = Renderer::default();
        for (color, expected) in [(ColorMode::Dark, " ▌█\n"), (ColorMode::Light, "█▐ \n")] {
            let options = DisplayOptions {
                columns: 3,
                color,
                noise: false,
                ..Default::default()
            };
            assert_eq!(
                renderer.render(&frame, &options).unwrap(),
                expected.as_bytes()
            );
        }
    }

    fn gray_frame_at(color: ColorMode, noise: bool, elapsed_ms: u64, interval_ms: u64) -> Vec<u8> {
        let palette = [Rgb(128, 128, 128); 256];
        let frame = IndexedFrame::new(
            FrameSize {
                width: 1,
                height: 1,
            },
            1,
            &[0],
            &palette,
        )
        .unwrap();
        let options = DisplayOptions {
            columns: 12,
            color,
            noise,
            noise_speed: Duration::from_millis(interval_ms),
            ..Default::default()
        };
        Renderer::default()
            .render_at(&frame, &options, Duration::from_millis(elapsed_ms))
            .unwrap()
            .to_vec()
    }

    #[test]
    fn noise_changes_at_interval_boundaries_and_is_replayable() {
        let at = |ms, interval| gray_frame_at(ColorMode::Dark, true, ms, interval);
        assert_eq!(at(0, 75), at(74, 75));
        assert_ne!(at(74, 75), at(75, 75));
        assert_eq!(at(75, 75), at(199, 100));
        assert_eq!(at(150, 75), at(200, 100));
    }

    #[test]
    fn noise_can_be_disabled_and_never_affects_true_color() {
        for mode in [
            ColorMode::Ansi8,
            ColorMode::Ansi16,
            ColorMode::Ansi256,
            ColorMode::Dark,
        ] {
            assert_eq!(
                gray_frame_at(mode, false, 0, 75),
                gray_frame_at(mode, false, 750, 75)
            );
        }
        let no_noise = gray_frame_at(ColorMode::TrueColor, false, 0, 75);
        assert_eq!(no_noise, gray_frame_at(ColorMode::TrueColor, true, 550, 75));
        assert_ne!(
            gray_frame_at(ColorMode::Ansi8, false, 0, 75),
            gray_frame_at(ColorMode::Ansi8, true, 0, 75)
        );
    }

    #[test]
    fn sgr_state_is_reused_across_cells_and_reset_each_row() {
        let palette = [Rgb(12, 34, 56); 256];
        let frame = IndexedFrame::new(
            FrameSize {
                width: 1,
                height: 1,
            },
            1,
            &[0],
            &palette,
        )
        .unwrap();
        let mut renderer = Renderer::default();
        let bytes = renderer.render(&frame, &half(6)).unwrap();
        let row = "\x1b[38;2;12;34;56m\x1b[48;2;12;34;56m▀▀▀▀▀▀\x1b[0m\n";
        assert_eq!(std::str::from_utf8(bytes).unwrap(), row.repeat(2));
    }

    #[test]
    fn sgr_updates_only_the_plane_that_changed() {
        let mut palette = [Rgb::default(); 256];
        palette[1] = Rgb(255, 0, 0);
        let frame = IndexedFrame::new(
            FrameSize {
                width: 3,
                height: 2,
            },
            3,
            &[0, 1, 1, 0, 0, 1],
            &palette,
        )
        .unwrap();
        let mut renderer = Renderer::default();
        let bytes = renderer.render(&frame, &half(3)).unwrap();
        assert_eq!(
            std::str::from_utf8(bytes).unwrap(),
            "\x1b[38;2;0;0;0m\x1b[48;2;0;0;0m▀\x1b[38;2;255;0;0m▀\x1b[48;2;255;0;0m▀\x1b[0m\n"
        );
    }
}
