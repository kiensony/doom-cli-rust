//! Run Relay Zero over DCR1. All terminal I/O stays in the frontend.

use doom_cli_rust::{engine::process::serve, game::Game};

fn main() -> std::io::Result<()> {
    serve(
        &mut Game::default(),
        std::io::stdin().lock(),
        std::io::stdout().lock(),
    )
}
