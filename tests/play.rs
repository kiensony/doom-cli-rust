//! Public game mode, including finite output without a TTY.

use std::process::{Command, Output};

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_doom-cli-rust"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn play_prints_the_same_frames_as_the_standalone_game() {
    let options = ["-charset", "half", "-columns", "48", "--frames", "4"];
    let game = run(&[&["--play"][..], &options].concat());
    assert!(
        game.status.success(),
        "{}",
        String::from_utf8_lossy(&game.stderr)
    );
    assert!(game.stderr.is_empty());
    assert_eq!(game.stdout.iter().filter(|&&b| b == b'\n').count(), 64);
    assert!(!game.stdout.starts_with(b"\x1b[?1049"));
    let external = run(&[
        &["--engine", env!("CARGO_BIN_EXE_game-engine")][..],
        &options,
    ]
    .concat());
    assert!(external.status.success());
    assert!(game.stdout == external.stdout);
    assert!(game.stdout != run(&options).stdout);
}

#[test]
fn play_requires_a_terminal_or_a_count_and_rejects_conflicting_modes() {
    let out = run(&["--play"]);
    assert!(!out.status.success() && out.stdout.is_empty());
    assert!(String::from_utf8_lossy(&out.stderr).contains("--frames"));
    for flag in ["--play", "--demo", "--live", "--engine"] {
        let out = run(&["--play", flag, "--frames", "1"]);
        assert_eq!(out.status.code(), Some(2));
        assert!(out.stdout.is_empty());
        assert!(String::from_utf8_lossy(&out.stderr).contains("--play"));
    }
}

#[test]
fn play_help_describes_the_keyboard_controls() {
    let help = String::from_utf8(run(&["--help"]).stdout).unwrap();
    for term in [
        "--play",
        "Relay Zero",
        "Up/Down",
        "Left/Right",
        "X",
        "Z",
        "Space",
        "Enter",
        "1-7",
    ] {
        assert!(help.contains(term), "missing {term}");
    }
}
