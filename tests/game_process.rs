//! Check the standalone game against the same session in memory.

use std::{ffi::OsStr, time::Duration};

use doom_cli_rust::engine::{Engine, process::ProcessEngine};
use doom_cli_rust::game::Game;
use doom_cli_rust::input::{Key, KeyEvent};

#[test]
fn game_process_matches_the_in_process_engine_and_quits() {
    use KeyEvent::{Press, Release};

    let mut child =
        ProcessEngine::spawn(OsStr::new(env!("CARGO_BIN_EXE_game-engine")), &[]).unwrap();
    let mut game = Game::default();
    for (ms, events) in [
        (0, &[][..]),
        (100, &[Press(Key(b'6')), Press(Key::FIRE)]),
        (250, &[Release(Key::FIRE), Press(Key::UP)]),
        (
            650,
            &[Release(Key::UP), Press(Key::STRAFE), Press(Key::LEFT)],
        ),
        (720, &[Release(Key::LEFT), Release(Key::STRAFE)]),
        (800, &[Press(Key::ENTER), Release(Key::ENTER)]),
        (850, &[Press(Key::DOWN), Press(Key::ENTER)]),
        (900, &[Press(Key::ESCAPE)]),
    ] {
        let now = Duration::from_millis(ms);
        let local = game.tick(now, events).unwrap().unwrap();
        let remote = child.tick(now, events).unwrap().unwrap();
        assert_eq!(local.size(), remote.size());
        assert_eq!(local.palette(), remote.palette());
        assert!(local.rows().eq(remote.rows()), "frame at {ms} ms");
    }
    let quit = [Release(Key::ESCAPE), Press(Key::ESCAPE)];
    assert!(child.tick(Duration::from_secs(1), &quit).unwrap().is_none());
    child.close().unwrap();
}
