use std::io::{self, Write};
use std::process::ExitCode;
use std::time::Duration;

use doom_cli_rust::cli::{Cli, Mode};
use doom_cli_rust::demo::Bars;
use doom_cli_rust::engine::{Engine, Frontend, process::ProcessEngine};
use doom_cli_rust::terminal::write_frame;

const HELP: &str = "\
doom-cli-rust [--demo | --live | --engine PATH] [options] [-- engine arguments]

    --demo            Print one synthetic frame (default)
    --live            Run interactive color bars in a terminal
    --engine PATH     Launch a DCR1 frame source
    --frames N        Print N frames without entering interactive mode
    -columns N        Image width in cells, 3 to 1024 (default 80)
    -charset MODE     sextant (default), quadrant, half, space
    -color MODE       24bit (default), 8bit, 4bit, 3bit, light, dark
    -noise MODE       on (default) or off, ignored in 24bit
    -noise-speed MS   Positive milliseconds per pattern (default 75)
    -h, --help        Print this help

Light and dark require sextant. Use -- before literal engine options.
In live color bars, arrows rotate, Space toggles cycling and Q or Esc exits.
";

const TICK: Duration = Duration::from_nanos(1_000_000_000 / 35);

fn main() -> ExitCode {
    let cli = match Cli::parse(std::env::args_os().skip(1)) {
        Ok(cli) => cli,
        Err(e) => {
            eprintln!("doom-cli-rust: {e}. Try --help.");
            return ExitCode::from(2);
        }
    };
    match run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("doom-cli-rust: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> io::Result<()> {
    if cli.mode == Mode::Help {
        return io::stdout().lock().write_all(HELP.as_bytes());
    }
    if !matches!(cli.mode, Mode::Engine(_))
        && let Some(arg) = cli.engine_args.first()
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("unexpected argument {arg:?}. Engine arguments require --engine"),
        ));
    }
    let mut frontend = Frontend::new(cli.display).map_err(io::Error::other)?;
    let count = cli
        .frames
        .map(|n| n.get())
        .or_else(|| (cli.mode == Mode::Demo).then_some(1));
    let mut drive = |engine: &mut dyn Engine| match count {
        Some(n) => print_frames(&mut frontend, engine, n),
        None => Err(io::Error::other(
            "interactive mode needs a terminal, or use --frames N",
        )),
    };
    if let Mode::Engine(path) = cli.mode {
        let mut engine = ProcessEngine::spawn(&path, &cli.engine_args)
            .map_err(|e| io::Error::new(e.kind(), format!("cannot launch {path:?}: {e}")))?;
        drive(&mut engine)
    } else {
        drive(&mut Bars::default())
    }
}

fn print_frames(frontend: &mut Frontend, engine: &mut dyn Engine, count: u32) -> io::Result<()> {
    let mut stdout = io::stdout().lock();
    for i in 0..count {
        let Some(frame) = frontend.tick(engine, TICK * i)? else {
            break;
        };
        write_frame(&mut stdout, frame)?;
    }
    Ok(())
}
