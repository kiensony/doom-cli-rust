//! Repeatable in-memory renderer measurements. Use an optimized build.

use doom_cli_rust::demo::color_bars;
use doom_cli_rust::frame::{IndexedFrame, Rgb, SOURCE_SIZE};
use doom_cli_rust::layout::Charset;
use doom_cli_rust::render::{ColorMode, DisplayOptions, Filter, RenderError, Renderer};
use std::hint::black_box;
use std::time::{Duration, Instant};

fn measure(
    frame: &IndexedFrame<'_>,
    options: &DisplayOptions,
    frames: u32,
) -> Result<(Duration, usize), RenderError> {
    let mut renderer = Renderer::default();
    black_box(renderer.render(frame, options)?);
    let mut bytes = 0;
    let start = Instant::now();
    for tick in 0..frames {
        let elapsed = Duration::from_nanos(u64::from(tick) * 1_000_000_000 / 35);
        bytes += black_box(renderer.render_at(frame, options, elapsed)?).len();
    }
    Ok((start.elapsed(), bytes))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    const FRAMES: u32 = 100;
    let (pixels, palette) = color_bars();
    let bars = IndexedFrame::new(SOURCE_SIZE, 320, &pixels, &palette)?;
    let pattern: Vec<u8> = (0..64_000)
        .map(|n| ((n % 320) * 13 + (n / 320) * 31) as u8)
        .collect();
    let colors = std::array::from_fn(|i| Rgb(i as u8, (i * 3) as u8, (i * 7) as u8));
    let detail = IndexedFrame::new(SOURCE_SIZE, 320, &pattern, &colors)?;
    println!("80 columns, 5 batches of {FRAMES} frames each, median CPU-side elapsed time");
    for (name, frame, charset, color, filter) in [
        (
            "bars / half / 24bit",
            &bars,
            Charset::Half,
            ColorMode::TrueColor,
            Filter::Nearest,
        ),
        (
            "bars / sextant / 24bit",
            &bars,
            Charset::Sextant,
            ColorMode::TrueColor,
            Filter::Nearest,
        ),
        (
            "detail / sextant / 24bit",
            &detail,
            Charset::Sextant,
            ColorMode::TrueColor,
            Filter::Nearest,
        ),
        (
            "detail / sextant / 24bit / box",
            &detail,
            Charset::Sextant,
            ColorMode::TrueColor,
            Filter::Box,
        ),
        (
            "detail / sextant / 8bit",
            &detail,
            Charset::Sextant,
            ColorMode::Ansi256,
            Filter::Nearest,
        ),
    ] {
        let options = DisplayOptions {
            charset,
            color,
            filter,
            ..Default::default()
        };
        let mut runs = Vec::new();
        for _ in 0..5 {
            runs.push(measure(frame, &options, FRAMES)?);
        }
        runs.sort_unstable();
        let (elapsed, bytes) = runs[2];
        let micros = elapsed.as_secs_f64() * 1_000_000.0 / f64::from(FRAMES);
        println!(
            "{name:32} {micros:7.1} us/frame   {:6} bytes/frame",
            bytes / FRAMES as usize
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use doom_cli_rust::layout::FrameSize;

    #[test]
    fn counts_only_the_requested_frames_after_warmup() {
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
        let options = DisplayOptions {
            columns: 3,
            color: ColorMode::Dark,
            noise: false,
            ..Default::default()
        };
        // Three single-byte spaces and a newline per frame.
        assert_eq!(measure(&frame, &options, 10).unwrap().1, 40);
    }
}
