//! Versioned request/response transport for a separately launched frame source.

use std::io::{self, BufRead, BufReader, BufWriter, Read, Write};
use std::time::Duration;

use super::Engine;
use crate::frame::{Rgb, SOURCE_SIZE};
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
