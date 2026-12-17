//! POSIX input modes and buffered terminal output.

use std::io;
use std::os::fd::{AsFd, BorrowedFd};

use rustix::termios::{self, OptionalActions, SpecialCodeIndex, Termios};

/// A noncanonical input session. Keep ownership of the original descriptor
/// with the caller and leave its file flags and output processing unchanged.
pub struct InputMode<'a> {
    fd: BorrowedFd<'a>,
    original: Option<Termios>,
}

impl<'a> InputMode<'a> {
    /// Switch a TTY to immediate byte reads, preserving the previous settings.
    pub fn enter(fd: &'a impl AsFd) -> io::Result<Self> {
        let original = termios::tcgetattr(fd)?;
        let mut active = original.clone();
        active.make_raw();
        active.output_modes = original.output_modes;
        active.special_codes[SpecialCodeIndex::VMIN] = 0;
        active.special_codes[SpecialCodeIndex::VTIME] = 0;
        termios::tcsetattr(fd, OptionalActions::Now, &active)?;
        Ok(Self {
            fd: fd.as_fd(),
            original: Some(original),
        })
    }

    /// Read up to the buffer length without waiting. Zero means no input yet.
    pub fn read(&self, bytes: &mut [u8]) -> io::Result<usize> {
        match rustix::io::read(self.fd, bytes) {
            Ok(n) => Ok(n),
            Err(rustix::io::Errno::AGAIN | rustix::io::Errno::INTR) => Ok(0),
            Err(e) => Err(e.into()),
        }
    }

    /// End the session and report any failure to restore terminal settings.
    pub fn restore(mut self) -> io::Result<()> {
        self.reset()
    }

    fn reset(&mut self) -> io::Result<()> {
        if let Some(original) = &self.original {
            termios::tcsetattr(self.fd, OptionalActions::Now, original)?;
            self.original = None;
        }
        Ok(())
    }
}

impl Drop for InputMode<'_> {
    fn drop(&mut self) {
        let _ = self.reset();
    }
}

/// A live terminal using the alternate screen.
pub struct Session<'a, W: io::Write> {
    input: InputMode<'a>,
    output: W,
    last_frame: Vec<u8>,
    key_reports: bool,
    active: bool,
}

impl<'a, W: io::Write> Session<'a, W> {
    /// Enter raw input and hide the cursor. Roll back partial setup on error.
    pub fn start(input: &'a impl AsFd, output: W) -> io::Result<Self> {
        let mut session = Self {
            input: InputMode::enter(input)?,
            output,
            last_frame: Vec::new(),
            key_reports: false,
            active: true,
        };
        session.output.write_all(b"\x1b[?1049h\x1b[?25l\x1b[2J")?;
        session.output.flush()?;
        Ok(session)
    }

    /// Request the Kitty keyboard protocol on the alternate screen. Push
    /// disambiguation, event types and all keys, then query the active flags.
    /// The game decoder estimates releases until it sees confirmation.
    pub fn request_key_reports(&mut self) -> io::Result<()> {
        if !self.key_reports {
            self.key_reports = true;
            self.output.write_all(b"\x1b[>11u\x1b[?u")?;
            self.output.flush()?;
        }
        Ok(())
    }

    /// Read without blocking. In raw mode Ctrl+C arrives as a byte, so
    /// return None to request a clean exit instead of terminating in a signal.
    pub fn read(&self, bytes: &mut [u8]) -> io::Result<Option<usize>> {
        let n = self.input.read(bytes)?;
        Ok((!bytes[..n].contains(&3)).then_some(n))
    }

    /// Remove stale rows when the next frame changes dimensions.
    pub fn clear(&mut self) -> io::Result<()> {
        self.last_frame.clear();
        self.output.write_all(b"\x1b[2J")?;
        self.output.flush()
    }

    /// Bracket each changed frame with synchronized updates at the origin.
    /// Clearing the screen forces the next frame to be written in full.
    pub fn present(&mut self, bytes: &[u8]) -> io::Result<()> {
        if !self.last_frame.is_empty() && self.last_frame == bytes {
            return Ok(());
        }
        self.last_frame.clear();
        self.output.write_all(b"\x1b[?2026h\x1b[H")?;
        self.output.write_all(bytes)?;
        self.output.write_all(b"\x1b[?2026l")?;
        self.output.flush()?;
        self.last_frame.extend_from_slice(bytes);
        Ok(())
    }

    /// Restore both input and display even if one of the two operations fails.
    pub fn finish(mut self) -> io::Result<()> {
        self.reset()
    }

    fn reset(&mut self) -> io::Result<()> {
        let input_result = self.input.reset();
        // Pop at most once while still on the alternate screen. A failed
        // pop must not prevent the cursor and screen restoration below.
        let keyboard_result = if std::mem::take(&mut self.key_reports) {
            self.output.write_all(b"\x1b[<u")
        } else {
            Ok(())
        };
        if self.active {
            self.output
                .write_all(b"\x1b[?2026l\x1b[0m\x1b[?25h\x1b[?1049l")?;
            self.output.flush()?;
            self.active = false;
        }
        input_result.and(keyboard_result)
    }
}

impl<W: io::Write> Drop for Session<'_, W> {
    fn drop(&mut self) {
        let _ = self.reset();
    }
}

/// Send a complete standalone frame, propagating write and flush errors.
pub fn write_frame(output: &mut impl io::Write, bytes: &[u8]) -> io::Result<()> {
    output.write_all(bytes)?;
    output.flush()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustix::termios::LocalModes;
    use rustix_openpty::openpty;

    fn assert_restored(fd: &impl AsFd, original: &Termios) {
        let after = termios::tcgetattr(fd).unwrap();
        assert_eq!(after.local_modes, original.local_modes);
        assert_eq!(after.input_modes, original.input_modes);
        assert_eq!(after.output_modes, original.output_modes);
        assert_eq!(after.control_modes, original.control_modes);
        for index in [SpecialCodeIndex::VMIN, SpecialCodeIndex::VTIME] {
            assert_eq!(after.special_codes[index], original.special_codes[index]);
        }
    }

    #[test]
    fn input_mode_reads_immediately_without_echo_or_a_newline() {
        let pair = openpty(None, None).unwrap();
        let before = termios::tcgetattr(&pair.user).unwrap();
        let input = InputMode::enter(&pair.user).unwrap();
        let active = termios::tcgetattr(&pair.user).unwrap();
        assert!(
            !active
                .local_modes
                .intersects(LocalModes::ICANON | LocalModes::ECHO)
        );
        assert_eq!(active.special_codes[SpecialCodeIndex::VMIN], 0);
        assert_eq!(active.special_codes[SpecialCodeIndex::VTIME], 0);
        let mut bytes = [0; 32];
        assert_eq!(input.read(&mut bytes).unwrap(), 0);
        rustix::io::write(&pair.controller, b"z\x1b[A").unwrap();
        let n = input.read(&mut bytes).unwrap();
        assert_eq!(&bytes[..n], b"z\x1b[A");
        input.restore().unwrap();
        assert_restored(&pair.user, &before);
    }

    #[test]
    fn dropping_input_restores_custom_settings() {
        let pair = openpty(None, None).unwrap();
        let mut before = termios::tcgetattr(&pair.user).unwrap();
        before.special_codes[SpecialCodeIndex::VMIN] = 3;
        before.local_modes.remove(LocalModes::ECHO);
        termios::tcsetattr(&pair.user, OptionalActions::Now, &before).unwrap();
        drop(InputMode::enter(&pair.user).unwrap());
        assert_restored(&pair.user, &before);
    }

    #[test]
    fn session_finishes_screen_updates_and_restores_the_shell() {
        let pair = openpty(None, None).unwrap();
        let before = termios::tcgetattr(&pair.user).unwrap();
        let mut screen = Vec::new();
        let mut session = Session::start(&pair.user, &mut screen).unwrap();
        session.present(b"frame").unwrap();
        session.finish().unwrap();
        assert_restored(&pair.user, &before);
        let text = std::str::from_utf8(&screen).unwrap();
        assert!(text.contains("\x1b[?25l"));
        assert!(text.contains("\x1b[?2026h\x1b[Hframe\x1b[?2026l"));
        assert!(text.ends_with("\x1b[?2026l\x1b[0m\x1b[?25h\x1b[?1049l"));
    }

    #[test]
    fn session_ctrl_c_returns_to_the_caller_for_cleanup() {
        let pair = openpty(None, None).unwrap();
        let before = termios::tcgetattr(&pair.user).unwrap();
        let mut screen = Vec::new();
        {
            let session = Session::start(&pair.user, &mut screen).unwrap();
            let mut bytes = [0; 64];
            assert_eq!(session.read(&mut bytes).unwrap(), Some(0));
            rustix::io::write(&pair.controller, b"z\x03").unwrap();
            assert_eq!(session.read(&mut bytes).unwrap(), None);
        }
        assert_restored(&pair.user, &before);
        assert!(screen.ends_with(b"\x1b[?25h\x1b[?1049l"));
    }

    #[test]
    fn session_write_error_still_restores_input_and_screen() {
        #[derive(Default)]
        struct FailsOnFrame(Vec<u8>);
        impl io::Write for FailsOnFrame {
            fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
                if buf == b"bad" {
                    return Err(io::ErrorKind::BrokenPipe.into());
                }
                self.0.write(buf)
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }

        let pair = openpty(None, None).unwrap();
        let before = termios::tcgetattr(&pair.user).unwrap();
        let mut out = FailsOnFrame::default();
        {
            let mut session = Session::start(&pair.user, &mut out).unwrap();
            assert_eq!(
                session.present(b"bad").unwrap_err().kind(),
                io::ErrorKind::BrokenPipe
            );
        }
        assert_restored(&pair.user, &before);
        assert!(out.0.ends_with(b"\x1b[?2026l\x1b[0m\x1b[?25h\x1b[?1049l"));
    }

    #[test]
    fn write_frame_retries_short_writes_and_reports_flush_errors() {
        struct ShortWriter(Vec<u8>);
        impl io::Write for ShortWriter {
            fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
                self.0.write(&buf[..buf.len().min(2)])
            }

            fn flush(&mut self) -> io::Result<()> {
                Err(io::ErrorKind::BrokenPipe.into())
            }
        }
        let mut writer = ShortWriter(Vec::new());
        let bytes = "a▀b\n".as_bytes();
        let result = write_frame(&mut writer, bytes);
        assert_eq!(writer.0, bytes);
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::BrokenPipe);
    }

    #[test]
    fn session_skips_identical_frames_until_a_change_or_clear() {
        let pair = openpty(None, None).unwrap();
        let mut screen = Vec::new();
        let mut session = Session::start(&pair.user, &mut screen).unwrap();
        for frame in [b"first", b"first", b"other", b"other"] {
            session.present(frame).unwrap();
        }
        session.clear().unwrap();
        session.present(b"other").unwrap();
        session.finish().unwrap();
        let text = std::str::from_utf8(&screen).unwrap();
        assert_eq!(text.matches("\x1b[Hfirst").count(), 1);
        assert_eq!(text.matches("\x1b[Hother").count(), 2);
        assert!(text.contains("\x1b[2J\x1b[?2026h\x1b[Hother"));
    }

    #[test]
    fn session_closes_screen_even_when_popping_keyboard_flags_fails() {
        #[derive(Default)]
        struct FailsOnPop(Vec<u8>);
        impl io::Write for FailsOnPop {
            fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
                if buf == b"\x1b[<u" {
                    return Err(io::ErrorKind::BrokenPipe.into());
                }
                self.0.write(buf)
            }

            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }

        let pair = openpty(None, None).unwrap();
        let before = termios::tcgetattr(&pair.user).unwrap();
        let mut screen = FailsOnPop::default();
        let mut session = Session::start(&pair.user, &mut screen).unwrap();
        session.request_key_reports().unwrap();
        session.request_key_reports().unwrap();
        assert_eq!(
            session.finish().unwrap_err().kind(),
            io::ErrorKind::BrokenPipe
        );
        assert_restored(&pair.user, &before);
        let text = std::str::from_utf8(&screen.0).unwrap();
        assert_eq!(text.matches("\x1b[>11u").count(), 1);
        assert!(text.ends_with("\x1b[?25h\x1b[?1049l"));
    }
}
