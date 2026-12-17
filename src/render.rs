//! Encode sampled pixels into terminal cells without accessing a terminal.

use std::io::Write;

use crate::frame::{FrameError, IndexedFrame, Rgb};
use crate::layout::{Charset, LayoutError, frame_size};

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

/// Bound temporary storage for frames requested through the CLI.
pub const MAX_COLUMNS: usize = 1024;

#[derive(Debug, PartialEq, Eq)]
pub enum RenderError {
    Layout(LayoutError),
    Frame(FrameError),
    TooWide,
}

impl std::fmt::Display for RenderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Layout(e) => e.fmt(f),
            Self::Frame(e) => e.fmt(f),
            Self::TooWide => write!(f, "maximum frame width is {MAX_COLUMNS} columns"),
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
    /// Render a full half-block frame with a reset and newline after each row.
    /// Reject unrenderable sizes before growing the buffers.
    pub fn render(
        &mut self,
        frame: &IndexedFrame<'_>,
        columns: usize,
    ) -> Result<&[u8], RenderError> {
        if columns > MAX_COLUMNS {
            return Err(RenderError::TooWide);
        }
        let grid = frame_size(columns, Charset::Half).map_err(RenderError::Layout)?;
        self.samples.clear();
        self.samples
            .extend(frame.samples(grid).map_err(RenderError::Frame)?);
        self.bytes.clear();
        for rows in self.samples.chunks_exact(grid.width * 2) {
            let (upper, lower) = rows.split_at(grid.width);
            for (&top, &bottom) in upper.iter().zip(lower) {
                Cell::half(top, bottom).encode(&mut self.bytes);
            }
            self.bytes.extend_from_slice(b"\x1b[0m\n");
        }
        Ok(&self.bytes)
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

    use crate::layout::FrameSize;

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
        let large = renderer.render(&frame, 80).unwrap();
        let rows = std::str::from_utf8(large)
            .unwrap()
            .split_terminator('\n')
            .collect::<Vec<_>>();
        assert_eq!(rows.len(), 26);
        for row in rows {
            assert!(row.ends_with("\x1b[0m"));
            assert_eq!(row.matches('▀').count(), 80);
        }
        let small = renderer.render(&frame, 3).unwrap();
        let expected = "\x1b[38;2;255;0;0m\x1b[48;2;0;0;255m▀".repeat(3) + "\x1b[0m\n";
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
            renderer.render(&frame, 2),
            Err(RenderError::Layout(LayoutError::NoRows))
        );
        assert_eq!(
            renderer.render(&frame, 10_000_000),
            Err(RenderError::TooWide)
        );
    }
}
