//! Print a single frame without changing the shell's input settings.

use doom_cli_rust::demo::color_bars;
use doom_cli_rust::frame::{IndexedFrame, SOURCE_SIZE};
use doom_cli_rust::layout::Charset;
use doom_cli_rust::render::{DisplayOptions, Renderer};
use doom_cli_rust::terminal::write_frame;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (pixels, palette) = color_bars();
    let frame = IndexedFrame::new(SOURCE_SIZE, SOURCE_SIZE.width, &pixels, &palette)?;
    let mut renderer = Renderer::default();
    let options = DisplayOptions {
        charset: Charset::Half,
        ..DisplayOptions::default()
    };
    let bytes = renderer.render(&frame, &options)?;
    write_frame(&mut std::io::stdout().lock(), bytes)?;
    Ok(())
}
