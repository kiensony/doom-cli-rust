//! Synthetic indexed data for checking terminal color and glyph support.

use std::time::Duration;

use crate::engine::Engine;
use crate::frame::{IndexedFrame, Palette, Rgb, SOURCE_SIZE};
use crate::input::{Key, KeyEvent};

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

/// An interactive synthetic engine. Only its palette changes between ticks.
pub struct Bars {
    pixels: Vec<u8>,
    palette: Palette,
    cycle_start: Option<Duration>,
}

impl Default for Bars {
    fn default() -> Self {
        let (pixels, palette) = color_bars();
        Self {
            pixels,
            palette,
            cycle_start: None,
        }
    }
}

impl Engine for Bars {
    fn tick(
        &mut self,
        elapsed: Duration,
        events: &[KeyEvent],
    ) -> std::io::Result<Option<IndexedFrame<'_>>> {
        let bars = &mut self.palette[..8];
        if let Some(start) = self.cycle_start {
            let ms = elapsed.saturating_sub(start).as_millis();
            if ms >= 750 {
                bars.rotate_left(((ms / 750) % 8) as usize);
                self.cycle_start = Some(elapsed - Duration::from_millis((ms % 750) as u64));
            }
        }
        for event in events {
            let KeyEvent::Press(key) = *event else {
                continue;
            };
            match key {
                Key::ESCAPE | Key(b'Q') => return Ok(None),
                Key::LEFT => bars.rotate_left(1),
                Key::RIGHT => bars.rotate_right(1),
                Key::USE => self.cycle_start = self.cycle_start.is_none().then_some(elapsed),
                _ => {}
            }
        }
        IndexedFrame::new(SOURCE_SIZE, SOURCE_SIZE.width, &self.pixels, &self.palette)
            .map(Some)
            .map_err(std::io::Error::other)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

    fn first_bar(engine: &mut Bars, ms: u64, events: &[KeyEvent]) -> Rgb {
        let frame = engine
            .tick(Duration::from_millis(ms), events)
            .unwrap()
            .unwrap();
        let index = frame.rows().next().unwrap()[0];
        frame.palette()[usize::from(index)]
    }

    #[test]
    fn bars_engine_handles_arrows_releases_and_orderly_quit() {
        let mut engine = Bars::default();
        assert_eq!(first_bar(&mut engine, 0, &[]), Rgb(255, 255, 255));
        assert_eq!(
            first_bar(&mut engine, 50, &[KeyEvent::Press(Key::LEFT)]),
            Rgb(255, 255, 0)
        );
        assert_eq!(
            first_bar(&mut engine, 100, &[KeyEvent::Release(Key::LEFT)]),
            Rgb(255, 255, 0)
        );
        assert_eq!(
            first_bar(&mut engine, 150, &[KeyEvent::Press(Key::RIGHT)]),
            Rgb(255, 255, 255)
        );
        assert!(
            engine
                .tick(Duration::from_secs(1), &[KeyEvent::Press(Key(b'Q'))])
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn bars_engine_cycles_only_after_space_and_catches_up_on_slow_ticks() {
        let mut engine = Bars::default();
        let space = [KeyEvent::Press(Key::USE), KeyEvent::Press(Key(b' '))];
        assert_eq!(first_bar(&mut engine, 2000, &space), Rgb(255, 255, 255));
        assert_eq!(first_bar(&mut engine, 2749, &[]), Rgb(255, 255, 255));
        assert_eq!(first_bar(&mut engine, 3500, &[]), Rgb(0, 255, 255));
        assert_eq!(first_bar(&mut engine, 3600, &space), Rgb(0, 255, 255));
        assert_eq!(first_bar(&mut engine, 9000, &[]), Rgb(0, 255, 255));
        assert!(
            engine
                .tick(Duration::from_secs(10), &[KeyEvent::Press(Key::ESCAPE)])
                .unwrap()
                .is_none()
        );
    }
}
