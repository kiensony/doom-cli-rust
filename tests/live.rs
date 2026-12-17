//! Run the real CLI with a private pseudoterminal for each test.

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::termios::{Termios, tcgetattr};
use rustix_openpty::{Pty, openpty};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

struct Live {
    pair: Pty,
    before: Termios,
    process: Child,
    pending: Vec<u8>,
}

impl Live {
    fn start(args: &[&str]) -> Self {
        let pair = openpty(None, None).unwrap();
        let before = tcgetattr(&pair.user).unwrap();
        let process = Command::new(env!("CARGO_BIN_EXE_doom-cli-rust"))
            .args(args)
            .args(["-columns", "6", "-charset", "space"])
            .stdin(Stdio::from(pair.user.try_clone().unwrap()))
            .stdout(Stdio::from(pair.user.try_clone().unwrap()))
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        Self {
            pair,
            before,
            process,
            pending: Vec::new(),
        }
    }

    fn wait_for(&mut self, needle: &[u8]) {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            if let Some(pos) = self.pending.windows(needle.len()).position(|w| w == needle) {
                self.pending.drain(..pos + needle.len());
                return;
            }
            // Keep a possible partial match and any bytes following a match.
            let discard = self.pending.len().saturating_sub(needle.len() - 1);
            self.pending.drain(..discard);
            let wait = deadline
                .saturating_duration_since(Instant::now())
                .min(Duration::from_millis(100));
            assert!(!wait.is_zero(), "timed out waiting for {needle:?}");
            let timeout = Timespec::try_from(wait).unwrap();
            if poll(
                &mut [PollFd::new(&self.pair.controller, PollFlags::IN)],
                Some(&timeout),
            )
            .unwrap()
                == 0
            {
                assert!(
                    self.process.try_wait().unwrap().is_none(),
                    "exited without writing {needle:?}"
                );
                continue;
            }
            let mut chunk = [0; 4096];
            let n = rustix::io::read(&self.pair.controller, &mut chunk[..]).unwrap();
            assert!(n > 0);
            self.pending.extend_from_slice(&chunk[..n]);
        }
    }

    fn send(&self, input: &[u8]) {
        assert_eq!(
            rustix::io::write(&self.pair.controller, input).unwrap(),
            input.len()
        );
    }

    fn resize(&self, cols: u16, rows: u16) {
        rustix::termios::tcsetwinsize(
            &self.pair.user,
            rustix::termios::Winsize {
                ws_row: rows,
                ws_col: cols,
                ws_xpixel: 0,
                ws_ypixel: 0,
            },
        )
        .unwrap();
    }

    fn check_exit(mut self, success: bool) {
        self.wait_for(b"\x1b[?25h\x1b[?1049l");
        let deadline = Instant::now() + Duration::from_secs(5);
        let status = loop {
            if let Some(status) = self.process.try_wait().unwrap() {
                break status;
            }
            assert!(Instant::now() < deadline, "frontend did not exit");
            std::thread::sleep(Duration::from_millis(5));
        };
        assert_eq!(status.success(), success);
        let after = tcgetattr(&self.pair.user).unwrap();
        assert_eq!(after.local_modes, self.before.local_modes);
        assert_eq!(after.input_modes, self.before.input_modes);
        assert_eq!(after.output_modes, self.before.output_modes);
    }
}

impl Drop for Live {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

#[test]
fn external_engine_responds_to_left_and_quit_in_a_terminal() {
    let mut live = Live::start(&["--engine", env!("CARGO_BIN_EXE_synthetic-engine")]);
    live.wait_for(b"\x1b[H\x1b[48;2;255;255;255m ");
    live.send(b"\x1b[D");
    live.wait_for(b"\x1b[H\x1b[48;2;255;255;0m ");
    live.send(b"\x1bOC");
    live.wait_for(b"\x1b[H\x1b[48;2;255;255;255m ");
    live.send(b"q");
    live.check_exit(true);
}

#[test]
fn live_ctrl_c_restores_terminal_modes() {
    let mut live = Live::start(&["--live"]);
    live.wait_for(b"\x1b[?2026l");
    live.send(b"\x03");
    live.check_exit(true);
}

#[test]
fn failed_child_restores_the_terminal_before_reporting_failure() {
    Live::start(&["--engine", "/bin/false"]).check_exit(false);
}

#[test]
fn live_view_shrinks_and_grows_with_a_terminal_resize() {
    let mut live = Live::start(&["--live"]);
    live.wait_for(b"\x1b[?2026l");
    for (cols, rows, needle) in [
        (4, 2, b"\x1b[48;2;0;0;255m \x1b[0m\x1b[?2026l".as_slice()),
        (8, 2, b"\x1b[48;2;0;0;255m \x1b[0m\r\n"),
        (6, 1, b"\x1b[48;2;0;0;255m \x1b[0m\x1b[?2026l"),
    ] {
        live.resize(cols, rows);
        live.wait_for(b"\x1b[2J");
        live.wait_for(needle);
    }
    live.send(b"q");
    live.check_exit(true);
}

#[test]
fn tiny_window_keeps_input_live_until_a_row_fits_again() {
    let mut live = Live::start(&["--live"]);
    live.wait_for(b"\x1b[?2026l");
    live.resize(2, 1);
    live.wait_for(b"\x1b[2J");
    live.send(b"\x1b[D");
    live.resize(6, 2);
    live.wait_for(b"\x1b[H\x1b[48;2;255;255;0m ");
    live.resize(1, 1);
    live.wait_for(b"\x1b[2J");
    live.send(b"q");
    live.check_exit(true);
}

#[test]
fn play_menu_handles_input_and_restores_the_terminal() {
    let mut live = Live::start(&["--play", "-columns", "36"]);
    live.wait_for(b"\x1b[?2026l");
    live.send(b"\r");
    live.wait_for(b"\x1b[48;2;49;232;255m ");
    live.wait_for(b"\x1b[?2026l");
    live.send(b"\x1b[B");
    live.wait_for(b"\x1b[?2026l");
    live.send(b"q");
    live.check_exit(true);
}

#[test]
fn play_restores_keyboard_reporting_after_encoded_ctrl_c() {
    let mut live = Live::start(&["--play"]);
    live.wait_for(b"\x1b[>11u\x1b[?u");
    live.send(b"\x1b[?11u\x1b[13u\x1b[13;1:3u");
    live.wait_for(b"\x1b[?2026l");
    live.send(b"\x1b[99;5u");
    live.wait_for(b"\x1b[<u");
    live.check_exit(true);
}
