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

#[test]
fn filter_option_selects_rgb_averaging_without_changing_the_default() {
    let render = |extra: &[&str]| {
        let mut args = vec!["-columns", "3", "-charset", "space"];
        args.extend_from_slice(extra);
        run(&args)
    };
    let nearest = render(&["--filter", "nearest"]);
    assert!(nearest.status.success(), "{:?}", nearest.stderr);
    assert_eq!(nearest.stdout, render(&[]).stdout);
    assert_eq!(
        nearest.stdout,
        b"\x1b[48;2;255;255;255m \x1b[48;2;0;255;255m \x1b[48;2;255;0;0m \x1b[0m\n"
    );
    let filtered = render(&["--filter", "box"]);
    assert!(filtered.status.success(), "{:?}", filtered.stderr);
    assert_eq!(
        filtered.stdout,
        b"\x1b[48;2;148;185;130m \x1b[48;2;128;128;128m \x1b[48;2;107;70;125m \x1b[0m\n"
    );
    for args in [
        vec!["--filter"],
        vec!["--filter", "bad"],
        vec!["-filter", "box"],
    ] {
        let out = render(&args);
        assert_eq!(out.status.code(), Some(2));
        assert!(out.stdout.is_empty());
        assert!(String::from_utf8(out.stderr).unwrap().contains("--filter"));
    }
}

#[test]
fn noise_strength_scales_dithering_and_respects_disabled_modes() {
    let render = |color: &str, extra: &[&str]| {
        let mut args = vec!["-columns", "24", "-color", color];
        args.extend_from_slice(extra);
        let out = run(&args);
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        out.stdout
    };
    let quiet = render("dark", &["-noise", "off"]);
    assert_eq!(render("dark", &["--noise-strength", "0"]), quiet);
    assert_eq!(
        render("dark", &["-noise", "off", "--noise-strength", "100"]),
        quiet
    );
    let full = render("dark", &["--noise-strength", "100"]);
    let low = render("dark", &["--noise-strength", "20"]);
    assert_ne!(full, low);
    assert_ne!(low, quiet);
    assert_eq!(
        render("24bit", &["--noise-strength", "100"]),
        render("24bit", &[])
    );
    for (mode, strength) in [
        ("dark", "95"),
        ("light", "95"),
        ("3bit", "30"),
        ("4bit", "20"),
        ("8bit", "2"),
    ] {
        assert_eq!(
            render(mode, &["--noise-strength", strength]),
            render(mode, &[]),
            "{mode}"
        );
    }
}

#[test]
fn noise_strength_rejects_bad_values_before_terminal_setup() {
    for args in [
        vec!["--noise-strength"],
        vec!["--noise-strength", "101"],
        vec!["--noise-strength", "-1"],
        vec!["--noise-strength", "10%"],
        vec!["-noise-strength", "50"],
    ] {
        let out = run(&args);
        assert_eq!(out.status.code(), Some(2));
        assert!(out.stdout.is_empty());
        assert!(
            String::from_utf8(out.stderr)
                .unwrap()
                .contains("--noise-strength")
        );
    }
}

#[test]
fn reports_engine_failure_after_the_last_requested_frame() {
    // Consume one event-free request, send a valid all-black frame and fail.
    let script = "head -c 13 >/dev/null; printf F; head -c 64768 /dev/zero; exit 7";
    let out = run(&[
        "--engine", "/bin/sh", "--frames", "1", "-columns", "3", "--", "-c", script,
    ]);
    assert_eq!(out.stdout, b"\x1b[48;2;0;0;0m   \x1b[0m\n");
    assert_eq!(out.status.code(), Some(1));
    let error = String::from_utf8(out.stderr).unwrap();
    assert!(
        error.contains("engine exited") && error.contains('7'),
        "{error}"
    );
}
