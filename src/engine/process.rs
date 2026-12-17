//! Versioned request/response transport for a separately launched frame source.

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use std::ffi::{OsStr, OsString};
use std::io::{self, BufRead, BufReader, BufWriter, Read, Write};
use std::os::fd::AsFd;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use super::Engine;
use crate::frame::{IndexedFrame, Palette, Rgb, SOURCE_SIZE};
use crate::input::{Input, Key, KeyEvent};

const MAGIC: &[u8; 4] = b"DCR1";
const PIXELS: usize = SOURCE_SIZE.width * SOURCE_SIZE.height;
const PALETTE_BYTES: usize = 256 * 3;

/// Run the engine side of the DCR1 protocol over stdin and stdout. Each
/// request carries elapsed milliseconds and at most 64 ordered transitions.
/// A clean EOF between ticks asks the engine to stop. Truncated requests and
/// frames with dimensions other than 320 by 200 are protocol errors.
pub fn serve(engine: &mut impl Engine, input: impl Read, output: impl Write) -> io::Result<()> {
    let mut input = BufReader::new(input);
    let mut output = BufWriter::with_capacity(1 + PALETTE_BYTES + PIXELS, output);
    let mut events = Vec::with_capacity(Input::CAPACITY);
    while !input.fill_buf()?.is_empty() {
        let mut version = [0; 4];
        input.read_exact(&mut version)?;
        if &version != MAGIC {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "expected a DCR1 request",
            ));
        }
        let mut clock = [0; 8];
        let mut count = [0];
        input.read_exact(&mut clock)?;
        input.read_exact(&mut count)?;
        if usize::from(count[0]) > Input::CAPACITY {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "too many key events",
            ));
        }
        events.clear();
        for _ in 0..count[0] {
            let mut pair = [0; 2];
            input.read_exact(&mut pair)?;
            events.push(match pair {
                [code, 1] => KeyEvent::Press(Key(code)),
                [code, 0] => KeyEvent::Release(Key(code)),
                _ => {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "invalid key state",
                    ));
                }
            });
        }
        let elapsed = Duration::from_millis(u64::from_le_bytes(clock));
        let Some(frame) = engine.tick(elapsed, &events)? else {
            output.write_all(b"Q")?;
            return output.flush();
        };
        if frame.size() != SOURCE_SIZE {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "DCR1 requires a 320 by 200 frame",
            ));
        }
        output.write_all(b"F")?;
        for &Rgb(r, g, b) in frame.palette() {
            output.write_all(&[r, g, b])?;
        }
        for row in frame.rows() {
            output.write_all(row)?;
        }
        output.flush()?;
    }
    Ok(())
}

/// One child and its most recent complete indexed frame.
pub struct ProcessEngine {
    child: Child,
    pixels: Vec<u8>,
    palette: Palette,
    finished: bool,
}

impl ProcessEngine {
    /// Launch a trusted DCR1 engine directly, without shell interpretation.
    /// Use pipes for requests and frames and inherit stderr.
    pub fn spawn(program: &OsStr, args: &[OsString]) -> io::Result<Self> {
        let child = Command::new(program)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        Ok(Self {
            child,
            pixels: vec![0; PIXELS],
            palette: [Rgb::default(); 256],
            finished: false,
        })
    }

    /// Close the pipes and wait for a successful exit. Report a failed
    /// exit or an engine that ignores EOF for more than 250 ms. Further
    /// ticks after shutdown return None.
    pub fn close(&mut self) -> io::Result<()> {
        if self.finished {
            return Ok(());
        }
        // Let a cooperative engine see EOF and release its resources. Bound
        // shutdown even when it ignores EOF or dies while drawing a frame.
        self.child.stdin.take();
        self.child.stdout.take();
        let started = Instant::now();
        loop {
            if let Some(status) = self.child.try_wait()? {
                self.finished = true;
                return if status.success() {
                    Ok(())
                } else {
                    Err(io::Error::other(format!("engine exited with {status}")))
                };
            }
            if started.elapsed() >= Duration::from_millis(250) {
                self.child.kill()?;
                self.child.wait()?;
                self.finished = true;
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "engine did not exit",
                ));
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }
}

fn wait_for(pipe: &impl AsFd, flags: PollFlags, deadline: Instant) -> io::Result<()> {
    let remaining = deadline.saturating_duration_since(Instant::now());
    let timeout = Timespec::try_from(remaining).map_err(io::Error::other)?;
    if remaining.is_zero() || poll(&mut [PollFd::new(pipe, flags)], Some(&timeout))? == 0 {
        return Err(io::Error::new(
            io::ErrorKind::TimedOut,
            "engine tick exceeded two seconds",
        ));
    }
    Ok(())
}

fn read_response(
    pipe: &mut (impl Read + AsFd),
    mut buf: &mut [u8],
    deadline: Instant,
) -> io::Result<()> {
    while !buf.is_empty() {
        wait_for(pipe, PollFlags::IN, deadline)?;
        let n = pipe.read(buf)?;
        if n == 0 {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "engine stopped before completing its response",
            ));
        }
        buf = &mut buf[n..];
    }
    Ok(())
}

impl Engine for ProcessEngine {
    fn tick(
        &mut self,
        elapsed: Duration,
        events: &[KeyEvent],
    ) -> io::Result<Option<IndexedFrame<'_>>> {
        if self.finished {
            return Ok(None);
        }
        if events.len() > Input::CAPACITY {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "too many key events",
            ));
        }
        let ms = u64::try_from(elapsed.as_millis()).map_err(|_| io::ErrorKind::InvalidInput)?;
        let mut request = [0; 13 + 2 * Input::CAPACITY];
        request[..4].copy_from_slice(MAGIC);
        request[4..12].copy_from_slice(&ms.to_le_bytes());
        request[12] = events.len() as u8;
        for (pair, event) in request[13..].chunks_exact_mut(2).zip(events) {
            let bytes = match *event {
                KeyEvent::Press(Key(code)) => [code, 1],
                KeyEvent::Release(Key(code)) => [code, 0],
            };
            pair.copy_from_slice(&bytes);
        }
        let deadline = Instant::now() + Duration::from_secs(2);
        let input = self.child.stdin.as_mut().ok_or(io::ErrorKind::BrokenPipe)?;
        let output = self
            .child
            .stdout
            .as_mut()
            .ok_or(io::ErrorKind::BrokenPipe)?;
        wait_for(input, PollFlags::OUT, deadline)?;
        input.write_all(&request[..13 + events.len() * 2])?;
        let mut tag = [0];
        read_response(output, &mut tag, deadline)?;
        match tag[0] {
            b'Q' => {
                self.close()?;
                return Ok(None);
            }
            b'F' => {}
            _ => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "expected a DCR1 frame or quit response",
                ));
            }
        }
        let mut colors = [0; PALETTE_BYTES];
        read_response(output, &mut colors, deadline)?;
        read_response(output, &mut self.pixels, deadline)?;
        for (entry, rgb) in self.palette.iter_mut().zip(colors.chunks_exact(3)) {
            *entry = Rgb(rgb[0], rgb[1], rgb[2]);
        }
        IndexedFrame::new(SOURCE_SIZE, SOURCE_SIZE.width, &self.pixels, &self.palette)
            .map(Some)
            .map_err(io::Error::other)
    }
}

impl Drop for ProcessEngine {
    fn drop(&mut self) {
        let _ = self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::Bars;

    #[test]
    fn serve_emits_rgb_palette_then_indices_and_quits_on_q() {
        let mut output = Vec::new();
        let mut requests = b"DCR1\0\0\0\0\0\0\0\0\x00".to_vec();
        requests.extend_from_slice(b"DCR1\x20\0\0\0\0\0\0\0\x01\xac\x01");
        requests.extend_from_slice(b"DCR1\x40\0\0\0\0\0\0\0\x01Q\x01");
        serve(&mut Bars::default(), requests.as_slice(), &mut output).unwrap();
        let frame_bytes = 1 + 768 + 64_000;
        assert_eq!(output.len(), 2 * frame_bytes + 1);
        assert_eq!(&output[..4], b"F\xff\xff\xff");
        assert_eq!(&output[frame_bytes..frame_bytes + 4], b"F\xff\xff\x00");
        assert_eq!(&output[769..809], &[0; 40]);
        assert_eq!(&output[809..849], &[1; 40]);
        assert_eq!(output.last(), Some(&b'Q'));
    }

    #[test]
    fn serve_rejects_bad_versions_counts_states_and_partial_messages() {
        for (bytes, expected) in [
            (b"DCR0".as_slice(), io::ErrorKind::InvalidData),
            (b"DCR1\0\0\0\0\0\0\0\0\x41", io::ErrorKind::InvalidData),
            (b"DCR1\0\0\0\0\0\0\0\0\x01z\x02", io::ErrorKind::InvalidData),
            (b"DCR", io::ErrorKind::UnexpectedEof),
            (b"DCR1\0\0\0\0\0\0\0\0\x01x", io::ErrorKind::UnexpectedEof),
        ] {
            let result = serve(&mut Bars::default(), bytes, io::sink());
            assert_eq!(result.unwrap_err().kind(), expected);
        }
        serve(&mut Bars::default(), io::empty(), io::sink()).unwrap();
    }
}
