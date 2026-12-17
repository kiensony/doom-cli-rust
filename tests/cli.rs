use std::process::{Command, Output};

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_doom-cli-rust"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn help_does_not_emit_a_frame_or_change_the_terminal() {
    let out = run(&["--help"]);
    assert!(out.status.success());
    assert!(out.stderr.is_empty());
    let help = String::from_utf8(out.stdout).unwrap();
    assert!(help.contains("-charset") && help.contains("--engine"));
    assert!(!help.contains('\x1b'));
}

#[test]
fn demo_renders_one_frame_to_stdout_by_default() {
    let out = run(&[]);
    assert!(out.status.success());
    assert!(out.stderr.is_empty());
    let frame = std::str::from_utf8(&out.stdout).unwrap();
    assert_eq!(frame.lines().count(), 26);
    assert!(!frame.contains("\x1b[?25l"));
    assert!(frame.starts_with("\x1b[48;2;255;255;255m "));
}

#[test]
fn standalone_frames_match_the_in_process_demo() {
    let path = env!("CARGO_BIN_EXE_synthetic-engine");
    let demo = run(&["--demo", "-charset", "half", "-columns", "6"]);
    let out = run(&[
        "--engine", path, "--frames", "2", "-charset", "half", "-columns", "6",
    ]);
    assert!(out.status.success(), "{:?}", out.stderr);
    assert!(out.stderr.is_empty());
    assert_eq!(out.stdout.iter().filter(|&&c| c == b'\n').count(), 4);
    assert_eq!(out.stdout, demo.stdout.repeat(2));
}

#[test]
fn failures_go_to_stderr_before_any_terminal_bytes() {
    for args in [
        vec!["-columns", "1"],
        vec!["-filter", "box"],
        vec!["-color", "dark", "-charset", "half"],
        vec!["--typo"],
        vec!["--live"],
        vec!["--engine", "/nonexistent/no-engine", "--frames", "1"],
    ] {
        let out = run(&args);
        assert!(!out.status.success(), "{args:?}");
        assert!(out.stdout.is_empty());
        assert!(!out.stderr.is_empty());
    }
}
