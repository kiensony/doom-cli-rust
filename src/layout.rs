//! Convert terminal cells to the sample grid consumed by the renderer.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Charset {
    Space,
    Half,
    Quadrant,
    Sextant,
}

/// Pixel or sample dimensions, counted before grouping into terminal cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameSize {
    pub width: usize,
    pub height: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub enum LayoutError {
    NoRows,
    Overflow,
}

impl Charset {
    pub(crate) fn samples_per_cell(self) -> (usize, usize) {
        match self {
            Self::Space => (1, 1),
            Self::Half => (1, 2),
            Self::Quadrant => (2, 2),
            Self::Sextant => (2, 3),
        }
    }
}

impl std::fmt::Display for LayoutError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::NoRows => "a frame needs at least 3 columns",
            Self::Overflow => "the sample grid is too large",
        })
    }
}

impl std::error::Error for LayoutError {}

/// Size the sample grid for a 4:3 image displayed in 4:9 terminal cells.
/// Round down to complete rows before expanding cells into samples.
///
/// Returns an error if no row fits or the dimensions or area overflow usize.
pub fn frame_size(columns: usize, charset: Charset) -> Result<FrameSize, LayoutError> {
    let rows = columns / 3;
    if rows == 0 {
        return Err(LayoutError::NoRows);
    }
    let (cell_width, cell_height) = charset.samples_per_cell();
    let width = columns
        .checked_mul(cell_width)
        .ok_or(LayoutError::Overflow)?;
    let height = rows.checked_mul(cell_height).ok_or(LayoutError::Overflow)?;
    width.checked_mul(height).ok_or(LayoutError::Overflow)?;
    Ok(FrameSize { width, height })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_size_rounds_down_to_complete_rows() {
        for (charset, width, height) in [
            (Charset::Space, 80, 26),
            (Charset::Half, 80, 52),
            (Charset::Quadrant, 160, 52),
            (Charset::Sextant, 160, 78),
        ] {
            assert_eq!(frame_size(80, charset), Ok(FrameSize { width, height }));
        }
    }

    #[test]
    fn frame_size_adds_a_complete_row_at_81_columns() {
        assert_eq!(
            frame_size(81, Charset::Sextant),
            Ok(FrameSize {
                width: 162,
                height: 81
            })
        );
    }

    #[test]
    fn frame_size_needs_at_least_one_row() {
        for width in 0..3 {
            assert_eq!(frame_size(width, Charset::Space), Err(LayoutError::NoRows));
        }
        assert_eq!(
            frame_size(3, Charset::Half),
            Ok(FrameSize {
                width: 3,
                height: 2
            })
        );
    }

    #[test]
    fn frame_size_rejects_width_overflow() {
        assert_eq!(
            frame_size(usize::MAX, Charset::Quadrant),
            Err(LayoutError::Overflow)
        );
    }

    #[test]
    fn frame_size_rejects_sample_count_overflow() {
        assert_eq!(
            frame_size(usize::MAX, Charset::Space),
            Err(LayoutError::Overflow)
        );
    }
}
