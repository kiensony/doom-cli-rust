//! Parse display options, Rust extensions and arguments for an engine.

use std::collections::HashSet;
use std::ffi::OsString;
use std::num::NonZeroU32;
use std::time::Duration;

use crate::layout::Charset;
use crate::render::{ColorMode, DisplayOptions, Filter, RenderError};

#[derive(Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Demo,
    Live,
    Play,
    Engine(OsString),
    Help,
}

#[derive(Debug, Default)]
pub struct Cli {
    pub mode: Mode,
    pub frames: Option<NonZeroU32>,
    pub display: DisplayOptions,
    pub engine_args: Vec<OsString>,
}

#[derive(Debug)]
pub enum ParseError {
    ConflictingModes,
    Missing(String),
    Invalid(String, OsString),
    Unsupported(String),
    Display(RenderError),
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ConflictingModes => {
                f.write_str("choose one of --play, --demo, --live or --engine")
            }
            Self::Missing(name) => write!(f, "{name} needs a value"),
            Self::Invalid(name, value) => write!(f, "invalid value {value:?} for {name}"),
            Self::Unsupported(name) => write!(
                f,
                "{name} is unsupported. Use -{name} for the Rust extension"
            ),
            Self::Display(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for ParseError {}

impl Cli {
    /// Parse arguments excluding the executable name. Preserve unknown arguments
    /// and everything after a double dash, including non-UTF-8 file names.
    pub fn parse(args: impl IntoIterator<Item = OsString>) -> Result<Self, ParseError> {
        let mut cli = Self::default();
        let mut selected = false;
        let mut seen = HashSet::new();
        let mut args = args.into_iter();
        while let Some(arg) = args.next() {
            let name = arg.to_str().unwrap_or_default().to_ascii_lowercase();
            match name.as_str() {
                "-h" | "--help" => {
                    return Ok(Self {
                        mode: Mode::Help,
                        ..Self::default()
                    });
                }
                "--demo" | "--live" | "--play" | "--engine" => {
                    if selected {
                        return Err(ParseError::ConflictingModes);
                    }
                    selected = true;
                    cli.mode = match name.as_str() {
                        "--demo" => Mode::Demo,
                        "--live" => Mode::Live,
                        "--play" => Mode::Play,
                        _ => {
                            let path = args
                                .next()
                                .filter(|p| {
                                    !p.is_empty() && !p.as_encoded_bytes().starts_with(b"-")
                                })
                                .ok_or_else(|| ParseError::Missing(name.clone()))?;
                            Mode::Engine(path)
                        }
                    };
                    continue;
                }
                "--" => {
                    cli.engine_args.extend(args);
                    break;
                }
                "-filter" | "-noise-strength" => return Err(ParseError::Unsupported(name)),
                "-columns" | "-charset" | "-color" | "-noise" | "-noise-speed" | "--frames"
                | "--filter" | "--noise-strength" => {}
                _ => {
                    cli.engine_args.push(arg);
                    continue;
                }
            }

            let value = args
                .next()
                .ok_or_else(|| ParseError::Missing(name.clone()))?;
            if !seen.insert(name.clone()) {
                continue;
            }
            let invalid = || ParseError::Invalid(name.clone(), value.clone());
            let text = value.to_str().ok_or_else(invalid)?;
            match (name.as_str(), text) {
                ("--frames", n) => cli.frames = Some(n.parse().map_err(|_| invalid())?),
                ("--filter", "nearest") => cli.display.filter = Filter::Nearest,
                ("--filter", "box") => cli.display.filter = Filter::Box,
                ("--noise-strength", n) => {
                    cli.display.noise_strength = Some(n.parse().map_err(|_| invalid())?)
                }
                ("-columns", n) => cli.display.columns = n.parse().map_err(|_| invalid())?,
                ("-charset", "space") => cli.display.charset = Charset::Space,
                ("-charset", "half") => cli.display.charset = Charset::Half,
                ("-charset", "quadrant") => cli.display.charset = Charset::Quadrant,
                ("-charset", "sextant") => cli.display.charset = Charset::Sextant,
                ("-color", "24bit") => cli.display.color = ColorMode::TrueColor,
                ("-color", "8bit") => cli.display.color = ColorMode::Ansi256,
                ("-color", "4bit") => cli.display.color = ColorMode::Ansi16,
                ("-color", "3bit") => cli.display.color = ColorMode::Ansi8,
                ("-color", "light") => cli.display.color = ColorMode::Light,
                ("-color", "dark") => cli.display.color = ColorMode::Dark,
                ("-noise", "on") => cli.display.noise = true,
                ("-noise", "off") => cli.display.noise = false,
                ("-noise-speed", n) => {
                    let ms = n.parse::<std::num::NonZeroU64>().map_err(|_| invalid())?;
                    cli.display.noise_speed = Duration::from_millis(ms.get());
                }
                _ => return Err(invalid()),
            }
        }
        cli.display.grid().map_err(ParseError::Display)?;
        Ok(cli)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Cli, ParseError> {
        Cli::parse(args.iter().map(OsString::from))
    }

    #[test]
    fn defaults_match_the_cli_build() {
        let cli = parse(&[]).unwrap();
        assert_eq!(cli.display.columns, 80);
        assert_eq!(cli.display.charset, Charset::Sextant);
        assert_eq!(cli.display.color, ColorMode::TrueColor);
        assert_eq!(cli.display.noise_speed, Duration::from_millis(75));
        assert!(!cli.display.noise_enabled());
        assert!(cli.engine_args.is_empty());
    }

    #[test]
    fn flag_names_ignore_case_and_the_first_occurrence_wins() {
        let cli = parse(&[
            "-CHARSET",
            "half",
            "-charset",
            "space",
            "-color",
            "8bit",
            "-noise",
            "off",
            "-columns",
            "81",
            "-noise-speed",
            "40",
        ])
        .unwrap();
        assert_eq!(cli.display.charset, Charset::Half);
        assert_eq!(cli.display.color, ColorMode::Ansi256);
        assert_eq!(cli.display.columns, 81);
        assert_eq!(cli.display.noise_speed, Duration::from_millis(40));
        assert!(!cli.display.noise_enabled());
        assert!(parse(&["-charset", "HALF"]).is_err());
    }

    #[test]
    fn accepts_all_color_modes_and_limits_monochrome_to_sextants() {
        for (flag, want) in [
            ("24bit", ColorMode::TrueColor),
            ("8bit", ColorMode::Ansi256),
            ("4bit", ColorMode::Ansi16),
            ("3bit", ColorMode::Ansi8),
            ("light", ColorMode::Light),
            ("dark", ColorMode::Dark),
        ] {
            let display = parse(&["-color", flag, "-noise", "on"]).unwrap().display;
            assert_eq!(display.color, want);
            assert_eq!(display.noise_enabled(), flag != "24bit");
        }
        for charset in ["space", "half", "quadrant"] {
            for color in ["light", "dark"] {
                assert!(parse(&["-color", color, "-charset", charset]).is_err());
            }
        }
    }

    #[test]
    fn rejects_missing_bad_and_unimplemented_options() {
        for flag in ["-columns", "-noise", "-noise-speed", "-charset", "-color"] {
            assert!(matches!(parse(&[flag]), Err(ParseError::Missing(_))));
        }
        for (flag, bad) in [
            ("-columns", "2"),
            ("-columns", "1025"),
            ("-columns", "-1"),
            ("-columns", "5pt"),
            ("-noise", "yes"),
            ("-noise-speed", "0"),
            ("-color", "rgb"),
            ("-charset", "-color"),
        ] {
            assert!(parse(&[flag, bad]).is_err(), "{flag} {bad}");
        }
        for flag in ["-filter", "-noise-strength"] {
            assert!(matches!(
                parse(&[flag, "1"]),
                Err(ParseError::Unsupported(_))
            ));
        }
    }

    #[test]
    #[cfg(unix)]
    fn passes_engine_args_in_order_including_non_utf8_and_literal_options() {
        use std::os::unix::ffi::OsStringExt;
        let path = OsString::from_vec(b"some path/\xff.wad".to_vec());
        let args = [
            OsString::from("-iwad"),
            path.clone(),
            "-charset".into(),
            "quadrant".into(),
            "--".into(),
            "-columns".into(),
            "100".into(),
        ];
        let cli = Cli::parse(args).unwrap();
        assert_eq!(cli.display.charset, Charset::Quadrant);
        assert_eq!(cli.display.columns, 80);
        assert_eq!(
            cli.engine_args,
            [
                OsString::from("-iwad"),
                path,
                "-columns".into(),
                "100".into()
            ]
        );
    }

    #[test]
    fn command_selects_live_or_an_engine_and_can_limit_frame_count() {
        assert_eq!(parse(&[]).unwrap().mode, Mode::Demo);
        assert_eq!(parse(&["--help"]).unwrap().mode, Mode::Help);
        assert_eq!(parse(&["--live"]).unwrap().mode, Mode::Live);
        let cli = parse(&[
            "--engine",
            "path with spaces",
            "-iwad",
            "data",
            "--frames",
            "3",
            "--",
            "--live",
        ])
        .unwrap();
        assert_eq!(cli.mode, Mode::Engine("path with spaces".into()));
        assert_eq!(cli.frames.unwrap().get(), 3);
        assert_eq!(cli.engine_args, ["-iwad", "data", "--live"]);
    }

    #[test]
    fn command_rejects_conflicting_or_incomplete_requests() {
        for args in [
            vec!["--engine"],
            vec!["--engine", ""],
            vec!["--engine", "prog", "--live"],
            vec!["--live", "--demo"],
            vec!["--demo", "--engine", "prog"],
            vec!["--frames", "0"],
            vec!["--frames", "-3"],
            vec!["--frames"],
        ] {
            assert!(parse(&args).is_err(), "{args:?}");
        }
    }
}
