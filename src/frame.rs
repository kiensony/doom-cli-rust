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

    /// Source dimensions before sampling, excluding row padding.
    pub fn size(&self) -> FrameSize {
        self.size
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

    /// Iterate the target grid in row-major order, rounding source coordinates
    /// down. Reject an empty grid or one whose sample count exceeds usize.
    pub fn nearest_indices(
        &self,
        target: FrameSize,
    ) -> Result<impl Iterator<Item = u8> + '_, FrameError> {
        validate_grid(target)?;

        // The product may exceed usize even when both grids fit.
        let scale = |pos: usize, src: usize, dst: usize| {
            ((pos as u128 * src as u128) / dst as u128) as usize
        };
        Ok((0..target.height).flat_map(move |y| {
            let offset = scale(y, self.size.height, target.height) * self.stride;
            let row = &self.indices[offset..offset + self.size.width];
            (0..target.width).map(move |x| row[scale(x, self.size.width, target.width)])
        }))
    }

    /// Resolve each scaled index through this frame's palette. Invalid target
    /// dimensions produce the same errors as [Self::nearest_indices].
    pub fn samples(&self, target: FrameSize) -> Result<impl Iterator<Item = Rgb> + '_, FrameError> {
        Ok(self
            .nearest_indices(target)?
            .map(|index| self.palette[usize::from(index)]))
    }

    /// Average the RGB colors covered by each target pixel, weighted by
    /// overlap area. Reject an empty grid or a sample count that overflows.
    pub fn box_samples(
        &self,
        target: FrameSize,
    ) -> Result<impl Iterator<Item = Rgb> + '_, FrameError> {
        validate_grid(target)?;
        let area = self.size.width as u128 * self.size.height as u128;
        Ok((0..target.height).flat_map(move |y| {
            let vertical = overlap(y, self.size.height, target.height);
            (0..target.width).map(move |x| {
                let horizontal = overlap(x, self.size.width, target.width);
                let mut sum = [0u128; 3];
                for (sy, dy) in vertical.clone() {
                    let start = sy * self.stride;
                    for (sx, dx) in horizontal.clone() {
                        let Rgb(r, g, b) = self.palette[usize::from(self.indices[start + sx])];
                        let weight = dx * dy;
                        sum[0] += u128::from(r) * weight;
                        sum[1] += u128::from(g) * weight;
                        sum[2] += u128::from(b) * weight;
                    }
                }
                let [r, g, b] = sum.map(|channel| ((channel + area / 2) / area) as u8);
                Rgb(r, g, b)
            })
        }))
    }
}

fn validate_grid(target: FrameSize) -> Result<(), FrameError> {
    if target.width == 0 || target.height == 0 {
        return Err(FrameError::Empty);
    }
    target
        .width
        .checked_mul(target.height)
        .ok_or(FrameError::Overflow)?;
    Ok(())
}

// Work in units of 1/target of a source pixel. Each output interval is then
// exactly source units long, including at fractional scaling ratios.
fn overlap(
    pos: usize,
    source: usize,
    target: usize,
) -> impl Iterator<Item = (usize, u128)> + Clone {
    let step = target as u128;
    let start = pos as u128 * source as u128;
    let end = start + source as u128;
    (start / step..end.div_ceil(step)).map(move |pixel| {
        let left = start.max(pixel * step);
        let right = end.min((pixel + 1) * step);
        (pixel as usize, right - left)
    })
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

    #[test]
    fn nearest_downsampling_selects_top_left_source_pixels() {
        let grid = std::array::from_fn::<_, 16, _>(|n| n as u8);
        let frame = IndexedFrame::new(
            FrameSize {
                width: 4,
                height: 4,
            },
            4,
            &grid,
            &PALETTE,
        )
        .unwrap();
        let sampled: Vec<_> = frame.nearest_indices(SMALL).unwrap().collect();
        assert_eq!(sampled, [0, 2, 8, 10]);
    }

    #[test]
    fn nearest_upscaling_rounds_down_and_skips_row_padding() {
        let frame = IndexedFrame::new(SMALL, 3, &[0, 1, 99, 2, 3], &PALETTE).unwrap();
        let sampled: Vec<_> = frame
            .nearest_indices(FrameSize {
                width: 3,
                height: 3,
            })
            .unwrap()
            .collect();
        assert_eq!(sampled, [0, 0, 1, 0, 0, 1, 2, 2, 3]);
    }

    #[test]
    fn nearest_rejects_empty_and_overflowing_grids() {
        let frame = IndexedFrame::new(SMALL, 2, &[1; 4], &PALETTE).unwrap();
        assert!(matches!(
            frame.nearest_indices(FrameSize {
                width: 0,
                height: 3
            }),
            Err(FrameError::Empty)
        ));
        assert!(matches!(
            frame.nearest_indices(FrameSize {
                width: usize::MAX,
                height: 2
            }),
            Err(FrameError::Overflow)
        ));
    }

    #[test]
    fn palette_change_only_recolors_the_affected_indices() {
        let indices = [255, 1, 1, 0];
        let mut palette = PALETTE;
        let red = Rgb(255, 0, 0);
        let green = Rgb(0, 255, 0);
        let blue = Rgb(0, 0, 255);
        palette[255] = red;
        palette[1] = green;
        let render = |colors: &Palette| {
            IndexedFrame::new(SMALL, 2, &indices, colors)
                .unwrap()
                .samples(SMALL)
                .unwrap()
                .collect::<Vec<_>>()
        };
        assert_eq!(render(&palette), [red, green, green, Rgb(0, 0, 0)]);
        palette[1] = blue;
        assert_eq!(render(&palette), [red, blue, blue, Rgb(0, 0, 0)]);
    }

    #[test]
    fn box_filter_preserves_checkerboard_energy_instead_of_picking_one_color() {
        let indices = [
            0, 200, 0, 200, 200, 0, 200, 0, 0, 200, 0, 200, 200, 0, 200, 0,
        ];
        let mut palette = PALETTE;
        palette[200] = Rgb(255, 255, 255);
        palette[100] = Rgb(255, 0, 0);
        let frame = IndexedFrame::new(
            FrameSize {
                width: 4,
                height: 4,
            },
            4,
            &indices,
            &palette,
        )
        .unwrap();
        assert_eq!(
            frame.samples(SMALL).unwrap().collect::<Vec<_>>(),
            [Rgb(0, 0, 0); 4]
        );
        assert_eq!(
            frame.box_samples(SMALL).unwrap().collect::<Vec<_>>(),
            [Rgb(128, 128, 128); 4]
        );
    }

    #[test]
    fn box_filter_weights_fractional_pixels_and_ignores_stride_padding() {
        let mut palette = PALETTE;
        palette[1] = Rgb(255, 0, 0);
        palette[2] = Rgb(0, 0, 255);
        palette[3] = Rgb(0, 255, 0);
        let indices = [1, 2, 3, 99, 1, 2, 3];
        let frame = IndexedFrame::new(
            FrameSize {
                width: 3,
                height: 2,
            },
            4,
            &indices,
            &palette,
        )
        .unwrap();
        let rgb = frame
            .box_samples(FrameSize {
                width: 2,
                height: 1,
            })
            .unwrap()
            .collect::<Vec<_>>();
        assert_eq!(rgb, [Rgb(170, 0, 85), Rgb(0, 170, 85)]);
    }

    #[test]
    fn box_filter_handles_enlargement_and_rejects_invalid_grids() {
        let mut palette = PALETTE;
        palette[1] = Rgb(255, 255, 255);
        let frame = IndexedFrame::new(
            FrameSize {
                width: 1,
                height: 2,
            },
            1,
            &[0, 1],
            &palette,
        )
        .unwrap();
        let rgb = frame
            .box_samples(FrameSize {
                width: 1,
                height: 3,
            })
            .unwrap()
            .collect::<Vec<_>>();
        assert_eq!(rgb, [Rgb(0, 0, 0), Rgb(128, 128, 128), Rgb(255, 255, 255)]);
        assert!(matches!(
            frame.box_samples(FrameSize {
                width: 1,
                height: 0
            }),
            Err(FrameError::Empty)
        ));
        assert!(matches!(
            frame.box_samples(FrameSize {
                width: usize::MAX,
                height: 2
            }),
            Err(FrameError::Overflow)
        ));
    }
}
