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
}
