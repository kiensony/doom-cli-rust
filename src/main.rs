use std::io::{self, IsTerminal, Write};
use std::process::ExitCode;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::time::{Duration, Instant};

use doom_cli_rust::cli::{Cli, Mode};
use doom_cli_rust::demo::Bars;
use doom_cli_rust::engine::{Engine, Frontend, process::ProcessEngine};
use doom_cli_rust::game::Game;
use doom_cli_rust::terminal::{Session, write_frame};
use signal_hook::consts::signal::{SIGHUP, SIGINT, SIGTERM};

const HELP: &str = "\
doom-cli-rust [--play | --demo | --live | --engine PATH] [options] [-- args]

    --play              Play Relay Zero, the built-in first-person shooter
    --demo              Print one synthetic frame (default)
    --live              Run interactive color bars in a terminal
    --engine PATH       Launch a DCR1 frame source
    --frames N          Print N frames without entering interactive mode
    --filter MODE       nearest (default) or box for area-averaged RGB
    --noise-strength N  Dither amplitude, 0 to 100 (default varies by mode)
    -columns N          Image width in cells, 3 to 1024 (default 80)
    -charset MODE       sextant (default), quadrant, half, space
    -color MODE         24bit (default), 8bit, 4bit, 3bit, light, dark
    -noise MODE         on (default) or off, ignored in 24bit
    -noise-speed MS     Positive milliseconds per pattern (default 75)
    -h, --help          Print this help

Light and dark require sextant. Use -- before literal engine options.
In live color bars, Left/Right rotate, Space toggles cycling and Q or Esc exits.

Relay Zero
    Power both relays, then use the exit. Up/Down move, Left/Right turn.
    X + Left/Right or A/D strafe. Z fires. 1-7 select a weapon.
    Space opens doors, switches on relays and uses the exit.
    Enter opens the menu or confirms a choice. M map, H help, Q quit.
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
    if count.is_none() && (!io::stdin().is_terminal() || !io::stdout().is_terminal()) {
        return Err(io::Error::other(
            "interactive mode needs a terminal, or use --frames N",
        ));
    }
    let mut drive = |engine: &mut dyn Engine| match count {
        Some(n) => print_frames(&mut frontend, engine, n),
        None => live(
            &mut frontend,
            engine,
            cli.display.columns,
            cli.mode == Mode::Play,
        ),
    };
    if let Mode::Engine(path) = &cli.mode {
        let mut engine = ProcessEngine::spawn(path, &cli.engine_args)
            .map_err(|e| io::Error::new(e.kind(), format!("cannot launch {path:?}: {e}")))?;
        drive(&mut engine)?;
        engine.close()
    } else if cli.mode == Mode::Play {
        drive(&mut Game::default())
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

fn live(
    frontend: &mut Frontend,
    engine: &mut dyn Engine,
    requested: usize,
    play: bool,
) -> io::Result<()> {
    let stop = Arc::new(AtomicBool::new(false));
    for signal in [SIGINT, SIGHUP, SIGTERM] {
        signal_hook::flag::register(signal, Arc::clone(&stop))?;
    }
    let stdin = io::stdin();
    let mut session = Session::start(&stdin, io::stdout().lock())?;
    if play {
        frontend.use_game_controls();
        session.request_key_reports()?;
    }
    let start = Instant::now();
    let mut next = Duration::ZERO;
    let mut visible = true;
    let mut bytes = [0; 256];
    while !stop.load(Ordering::Relaxed) {
        let Some(n) = session.read(&mut bytes)? else {
            break;
        };
        let now = start.elapsed();
        if !frontend.poll_input(engine, &bytes[..n], now) {
            break;
        }
        if now >= next {
            let size = rustix::termios::tcgetwinsize(&stdin)?;
            // Some PTYs report zero until the first window size update.
            let mut columns = requested;
            if size.ws_col > 0 {
                columns = columns.min(usize::from(size.ws_col));
            }
            if size.ws_row > 0 {
                columns = columns.min(usize::from(size.ws_row) * 3 + 2);
            }
            // Keep ticking at the smallest valid grid while the window
            // cannot fit even one row. Input, including quit, stays live.
            let fits = columns >= 3;
            let resized = frontend
                .set_columns(columns.max(3))
                .map_err(io::Error::other)?;
            if resized || fits != visible {
                session.clear()?;
            }
            visible = fits;
            let Some(frame) = frontend.tick(engine, now)? else {
                break;
            };
            if visible {
                // The last line feed would scroll a frame that exactly fits.
                session.present(frame.strip_suffix(b"\n").unwrap_or(frame))?;
            }
            next = now + TICK;
        }
        let remaining = next.saturating_sub(start.elapsed());
        std::thread::sleep(remaining.min(Duration::from_millis(4)));
    }
    session.finish()
}
