//! Synchronous interface between a frame source and the terminal frontend.

use std::{io, time::Duration};

use crate::frame::IndexedFrame;
use crate::input::{Input, KeyEvent};
use crate::render::{DisplayOptions, RenderError, Renderer};

/// An engine owns its indexed buffer and current palette for the duration of
/// the returned borrow. No terminal reads or output occur inside a tick.
pub trait Engine {
    /// Advance using elapsed time since startup and pending input in FIFO order.
    /// Return None on a normal quit and an I/O error on a failed tick.
    fn tick(
        &mut self,
        elapsed: Duration,
        events: &[KeyEvent],
    ) -> io::Result<Option<IndexedFrame<'_>>>;
}

/// Keeps decoder, pending events and rendering buffers alive between ticks.
pub struct Frontend {
    options: DisplayOptions,
    renderer: Renderer,
    input: Input,
    events: Vec<KeyEvent>,
}

impl Frontend {
    /// Change width without losing pending input or the current palette.
    /// Report whether the caller should clear the previous image.
    pub fn set_columns(&mut self, columns: usize) -> Result<bool, RenderError> {
        if columns == self.options.columns {
            return Ok(false);
        }
        let updated = DisplayOptions {
            columns,
            ..self.options
        };
        updated.grid()?;
        self.options = updated;
        Ok(true)
    }

    /// Validate all display settings before a live session touches a TTY.
    pub fn new(options: DisplayOptions) -> Result<Self, RenderError> {
        options.grid()?;
        Ok(Self {
            options,
            renderer: Renderer::default(),
            input: Input::default(),
            events: Vec::with_capacity(Input::CAPACITY),
        })
    }

    /// Supply input as it arrives, even between frame requests.
    pub fn receive(&mut self, bytes: &[u8], elapsed: Duration) {
        self.input.feed(bytes, elapsed);
    }

    /// Return the encoded frame until the next call, or None if the engine quit.
    /// Events are consumed once, including when the engine returns an error.
    pub fn tick(
        &mut self,
        engine: &mut (impl Engine + ?Sized),
        elapsed: Duration,
    ) -> io::Result<Option<&[u8]>> {
        self.input.feed(&[], elapsed);
        self.events.clear();
        while let Some(event) = self.input.next_event() {
            self.events.push(event);
        }
        let Some(frame) = engine.tick(elapsed, &self.events)? else {
            return Ok(None);
        };
        let bytes = self
            .renderer
            .render_at(&frame, &self.options, elapsed)
            .map_err(io::Error::other)?;
        Ok(Some(bytes))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::{Palette, Rgb};
    use crate::input::Key;
    use crate::layout::{Charset, FrameSize};

    struct Fixture {
        palette: Palette,
    }

    impl Engine for Fixture {
        fn tick(
            &mut self,
            elapsed: Duration,
            events: &[KeyEvent],
        ) -> io::Result<Option<IndexedFrame<'_>>> {
            if elapsed >= Duration::from_secs(1) {
                return Ok(None);
            }
            for event in events {
                match event {
                    KeyEvent::Press(Key::UP) => self.palette[0] = Rgb(255, 0, 0),
                    KeyEvent::Release(Key::UP) => self.palette[0] = Rgb(0, 0, 255),
                    _ => {}
                }
            }
            Ok(Some(
                IndexedFrame::new(
                    FrameSize {
                        width: 1,
                        height: 1,
                    },
                    1,
                    &[0],
                    &self.palette,
                )
                .unwrap(),
            ))
        }
    }

    #[test]
    fn frontend_refreshes_the_palette_and_drains_keys_between_ticks() {
        let mut frontend = Frontend::new(DisplayOptions {
            columns: 3,
            charset: Charset::Space,
            ..Default::default()
        })
        .unwrap();
        let mut engine = Fixture {
            palette: [Rgb(0, 0, 0); 256],
        };
        let idle = frontend.tick(&mut engine, Duration::ZERO).unwrap().unwrap();
        assert!(idle.starts_with(b"\x1b[48;2;0;0;0m "));
        frontend.receive(b"\x1b", Duration::from_millis(10));
        frontend.receive(b"[A", Duration::from_millis(15));
        let pressed = frontend
            .tick(&mut engine, Duration::from_millis(30))
            .unwrap()
            .unwrap();
        assert!(pressed.starts_with(b"\x1b[48;2;255;0;0m "));
        let released = frontend
            .tick(&mut engine, Duration::from_millis(535))
            .unwrap()
            .unwrap();
        assert!(released.starts_with(b"\x1b[48;2;0;0;255m "));
        assert!(
            frontend
                .tick(&mut engine, Duration::from_secs(1))
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn frontend_propagates_engine_failure_without_replaying_old_events() {
        struct Fallible;
        impl Engine for Fallible {
            fn tick(
                &mut self,
                _: Duration,
                events: &[KeyEvent],
            ) -> io::Result<Option<IndexedFrame<'_>>> {
                if events == [KeyEvent::Press(Key::FIRE), KeyEvent::Press(Key(b'Z'))] {
                    return Err(io::ErrorKind::BrokenPipe.into());
                }
                Ok(None)
            }
        }
        let mut frontend = Frontend::new(DisplayOptions::default()).unwrap();
        frontend.receive(b"z", Duration::ZERO);
        assert_eq!(
            frontend
                .tick(&mut Fallible, Duration::ZERO)
                .unwrap_err()
                .kind(),
            io::ErrorKind::BrokenPipe
        );
        assert!(
            frontend
                .tick(&mut Fallible, Duration::ZERO)
                .unwrap()
                .is_none()
        );
    }
}

pub mod process;
