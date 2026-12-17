//! A standalone DCR1 engine. Reserve stdout for binary responses.

use doom_cli_rust::{demo::Bars, engine::process::serve};

fn main() -> std::io::Result<()> {
    serve(
        &mut Bars::default(),
        std::io::stdin().lock(),
        std::io::stdout().lock(),
    )
}
