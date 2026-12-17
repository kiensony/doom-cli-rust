//! Borrowed, row-major indexed pixels and their current RGB palette.

use crate::layout::FrameSize;

pub const SOURCE_SIZE: FrameSize = FrameSize {
    width: 320,
    height: 200,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

pub type Palette = [Rgb; 256];

#[derive(Debug, PartialEq, Eq)]
pub enum FrameError {
    Empty,
    InvalidStride,
    Overflow,
    ShortBuffer,
}

impl std::fmt::Display for FrameError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Empty => "frame dimensions must be positive",
            Self::InvalidStride => "row stride is shorter than the visible width",
            Self::Overflow => "frame dimensions overflow the address space",
            Self::ShortBuffer => "pixel buffer is shorter than the visible frame",
        })
    }
}

impl std::error::Error for FrameError {}

#[derive(Debug)]
pub struct IndexedFrame<'a> {
    size: FrameSize,
    stride: usize,
    indices: &'a [u8],
    palette: &'a Palette,
}

impl<'a> IndexedFrame<'a> {
    /// Borrow a nonempty frame, rejecting overlapping rows, arithmetic
    /// overflow and truncated data. Stride counts bytes between row starts.
    pub fn new(
        size: FrameSize,
        stride: usize,
        indices: &'a [u8],
        palette: &'a Palette,
    ) -> Result<Self, FrameError> {
        if size.width == 0 || size.height == 0 {
            return Err(FrameError::Empty);
        }
        if stride < size.width {
            return Err(FrameError::InvalidStride);
        }
        let end = (size.height - 1)
            .checked_mul(stride)
            .and_then(|start| start.checked_add(size.width))
            .ok_or(FrameError::Overflow)?;
        let indices = indices.get(..end).ok_or(FrameError::ShortBuffer)?;
        Ok(Self {
            size,
            stride,
            indices,
            palette,
        })
    }

    /// Visible palette indices per row, excluding any padding.
    pub fn rows(&self) -> impl ExactSizeIterator<Item = &[u8]> {
        self.indices
            .chunks(self.stride)
            .map(|row| &row[..self.size.width])
    }

    /// The palette associated with this frame.
    pub fn palette(&self) -> &Palette {
        self.palette
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const PALETTE: Palette = [Rgb(0, 0, 0); 256];
    const SMALL: FrameSize = FrameSize {
        width: 2,
        height: 2,
    };

    #[test]
    fn accepts_a_complete_source_and_rejects_a_missing_last_pixel() {
        let pixels = vec![255; 64_000];
        assert!(IndexedFrame::new(SOURCE_SIZE, 320, &pixels, &PALETTE).is_ok());
        assert_eq!(
            IndexedFrame::new(SOURCE_SIZE, 320, &pixels[..63_999], &PALETTE).unwrap_err(),
            FrameError::ShortBuffer
        );
    }

    #[test]
    fn padded_rows_require_only_the_visible_bytes_in_the_last_row() {
        let frame = IndexedFrame::new(SMALL, 3, &[1, 2, 99, 3, 4, 99, 99], &PALETTE).unwrap();
        assert_eq!(frame.rows().collect::<Vec<_>>(), [&[1, 2], &[3, 4]]);
        assert!(IndexedFrame::new(SMALL, 3, &[0; 5], &PALETTE).is_ok());
        assert_eq!(
            IndexedFrame::new(SMALL, 3, &[0; 4], &PALETTE).unwrap_err(),
            FrameError::ShortBuffer
        );
    }

    #[test]
    fn rejects_empty_overlapping_and_overflowing_rows() {
        for (width, height, stride, error) in [
            (0, 1, 1, FrameError::Empty),
            (1, 0, 1, FrameError::Empty),
            (2, 2, 1, FrameError::InvalidStride),
            (1, 2, usize::MAX, FrameError::Overflow),
            (1, usize::MAX, 2, FrameError::Overflow),
        ] {
            assert_eq!(
                IndexedFrame::new(FrameSize { width, height }, stride, &[0; 4], &PALETTE)
                    .unwrap_err(),
                error
            );
        }
    }
}
