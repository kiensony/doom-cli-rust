//! Exercise the independent synthetic binary through the public engine API.

use std::ffi::OsStr;
use std::time::Duration;

use doom_cli_rust::engine::{Engine, process::ProcessEngine};
use doom_cli_rust::frame::{Rgb, SOURCE_SIZE};
use doom_cli_rust::input::{Key, KeyEvent};

#[test]
fn exchanges_frames_input_and_shutdown_with_the_standalone_engine() {
    let mut engine =
        ProcessEngine::spawn(OsStr::new(env!("CARGO_BIN_EXE_synthetic-engine")), &[]).unwrap();
    let frame = engine.tick(Duration::ZERO, &[]).unwrap().unwrap();
    assert_eq!(frame.size(), SOURCE_SIZE);
    assert_eq!(frame.rows().next().unwrap()[40], 1);
    assert_eq!(frame.palette()[0], Rgb(255, 255, 255));
    let frame = engine
        .tick(Duration::from_millis(25), &[KeyEvent::Press(Key::LEFT)])
        .unwrap()
        .unwrap();
    assert_eq!(frame.rows().next().unwrap()[40], 1);
    assert_eq!(frame.palette()[0], Rgb(255, 255, 0));
    let frame = engine
        .tick(
            Duration::from_millis(50),
            &[KeyEvent::Release(Key::LEFT), KeyEvent::Press(Key::USE)],
        )
        .unwrap()
        .unwrap();
    assert_eq!(frame.palette()[0], Rgb(255, 255, 0));
    let frame = engine
        .tick(Duration::from_millis(800), &[])
        .unwrap()
        .unwrap();
    assert_eq!(frame.palette()[0], Rgb(0, 255, 255));
    assert!(
        engine
            .tick(Duration::from_secs(1), &[KeyEvent::Press(Key::ESCAPE)])
            .unwrap()
            .is_none()
    );
}

#[test]
fn rejects_a_missing_program_and_unexpected_eof() {
    assert!(ProcessEngine::spawn(OsStr::new("/nonexistent/doom-cli-rust-engine"), &[]).is_err());
    let mut engine = ProcessEngine::spawn(OsStr::new("/bin/true"), &[]).unwrap();
    assert!(engine.tick(Duration::ZERO, &[]).is_err());
}

#[test]
fn rejects_oversized_input_before_sending_a_partial_tick() {
    let mut engine =
        ProcessEngine::spawn(OsStr::new(env!("CARGO_BIN_EXE_synthetic-engine")), &[]).unwrap();
    let too_many = [KeyEvent::Press(Key::LEFT); 65];
    assert_eq!(
        engine.tick(Duration::ZERO, &too_many).unwrap_err().kind(),
        std::io::ErrorKind::InvalidInput
    );
    assert!(engine.tick(Duration::ZERO, &[]).unwrap().is_some());
}
