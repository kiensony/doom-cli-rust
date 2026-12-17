//! Incremental terminal input translated into DoomGeneric key events.

use std::collections::VecDeque;
use std::time::Duration;

/// A DoomGeneric key code. Ordinary keys use uppercase ASCII.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Key(pub u8);

impl Key {
    pub const FIRE: Self = Self(0xa3);
    pub const USE: Self = Self(0xa2);
    pub const STRAFE: Self = Self(0xb8);
    pub const ENTER: Self = Self(13);
    pub const ESCAPE: Self = Self(27);
    pub const LEFT: Self = Self(0xac);
    pub const UP: Self = Self(0xad);
    pub const RIGHT: Self = Self(0xae);
    pub const DOWN: Self = Self(0xaf);

    /// Map a non-escape input byte to its action first and text second.
    /// A raw carriage return represents the same key as a cooked newline.
    pub fn ordinary(byte: u8) -> impl Iterator<Item = Self> {
        let ascii = if byte == b'\r' {
            b'\n'
        } else {
            byte.to_ascii_uppercase()
        };
        let action = match ascii {
            b'Z' => Some(Self::FIRE),
            b'X' => Some(Self::STRAFE),
            b' ' => Some(Self::USE),
            b'\n' => Some(Self::ENTER),
            b'+' => Some(Self(b'=')),
            _ => None,
        };
        action
            .into_iter()
            .chain(ascii.is_ascii().then_some(Self(ascii)))
    }
}

/// Incremental decoder for ordinary keys and terminal escape sequences.
#[derive(Default)]
pub struct Decoder {
    state: Escape,
    parameters: Vec<u8>,
    reports_releases: bool,
}

#[derive(Default)]
enum Escape {
    #[default]
    Idle,
    Started(Duration),
    Sequence(Duration),
}

impl Decoder {
    /// Supply the time since session start, including on empty polls. Wait
    /// up to 30 ms between escape bytes, then discard an unfinished CSI or SS3 sequence.
    pub fn feed(&mut self, bytes: &[u8], now: Duration, mut emit: impl FnMut(Key)) {
        self.decode(bytes, now, false, |event, _| {
            if let KeyEvent::Press(key) = event {
                emit(key);
            }
        });
    }

    fn decode(
        &mut self,
        bytes: &[u8],
        now: Duration,
        game: bool,
        mut emit: impl FnMut(KeyEvent, bool),
    ) {
        let expired = |at| now.saturating_sub(at) >= Duration::from_millis(30);
        match self.state {
            Escape::Started(at) if expired(at) => {
                self.state = Escape::Idle;
                emit(KeyEvent::Press(Key::ESCAPE), false);
            }
            Escape::Sequence(at) if expired(at) => self.state = Escape::Idle,
            _ => {}
        }
        for &byte in bytes {
            match std::mem::take(&mut self.state) {
                Escape::Started(_) if matches!(byte, b'[' | b'O') => {
                    self.parameters.clear();
                    self.state = Escape::Sequence(now);
                    continue;
                }
                Escape::Started(_) => emit(KeyEvent::Press(Key::ESCAPE), false),
                Escape::Sequence(_) if byte != 27 => {
                    if (0x20..=0x3f).contains(&byte) {
                        // Discard oversized reports through their final byte.
                        if game && self.parameters.len() <= 32 {
                            self.parameters.push(byte);
                        }
                        self.state = Escape::Sequence(now);
                    } else if self.parameters.len() <= 32 {
                        self.sequence(byte, game, &mut emit);
                    }
                    continue;
                }
                _ => {}
            }
            if byte == 27 {
                self.state = Escape::Started(now);
            } else {
                Key::ordinary(byte).for_each(|key| emit(KeyEvent::Press(key), false));
            }
        }
    }

    // Kitty keyboard protocol. Only trust holds after the terminal confirms
    // both event types (2) and reporting of ordinary keys (8).
    fn sequence(&mut self, byte: u8, game: bool, mut emit: impl FnMut(KeyEvent, bool)) {
        let params = std::str::from_utf8(&self.parameters).expect("CSI parameters are ASCII");
        if game
            && byte == b'u'
            && let Some(flags) = params.strip_prefix('?')
        {
            self.reports_releases = flags.parse::<u8>().is_ok_and(|flags| flags & 10 == 10);
            return;
        }
        let mut fields = params.split(';');
        let code = fields.next().unwrap_or_default();
        let mut mods = fields.next().unwrap_or("1").split(':');
        let modifiers = mods.next().unwrap_or("1").parse::<u16>().unwrap_or(1);
        let action = match mods.next() {
            Some("3") => KeyEvent::Release,
            Some("2" | "1") | None => KeyEvent::Press,
            _ => return,
        };
        let mut key = |k| emit(action(k), self.reports_releases);
        match byte {
            b'A' => key(Key::UP),
            b'B' => key(Key::DOWN),
            b'C' => key(Key::RIGHT),
            b'D' => key(Key::LEFT),
            b'u' if game => {
                let Ok(ascii) = code.parse::<u8>() else {
                    return;
                };
                if ascii.eq_ignore_ascii_case(&b'c') && modifiers.saturating_sub(1) & 4 != 0 {
                    key(Key(3));
                } else {
                    Key::ordinary(ascii).for_each(key);
                }
            }
            _ => {}
        }
    }
}

/// Timing for one key. Track delay separately from the subsequent repeat rate.
pub struct RepeatTiming {
    last: Duration,
    phase: RepeatPhase,
}

enum RepeatPhase {
    Pressed,
    Chord,
    FirstRepeat,
    Repeating(Duration),
}

impl RepeatTiming {
    /// Start tracking at the first press, using time since session start.
    pub fn press(now: Duration) -> Self {
        Self {
            last: now,
            phase: RepeatPhase::Pressed,
        }
    }

    /// The first gap includes the keyboard's startup delay. Estimate the
    /// period only from later gaps and smooth jitter in the polling cadence.
    pub fn repeat(&mut self, now: Duration) {
        if now <= self.last {
            return;
        }
        let gap = (now - self.last).clamp(Duration::from_millis(10), Duration::from_millis(500));
        self.phase = match self.phase {
            RepeatPhase::Pressed | RepeatPhase::Chord => RepeatPhase::FirstRepeat,
            RepeatPhase::FirstRepeat => RepeatPhase::Repeating(gap),
            RepeatPhase::Repeating(rate) => RepeatPhase::Repeating((rate * 3 + gap) / 4),
        };
        self.last = now;
    }

    /// Allow a 20 ms margin for polling and delivery jitter.
    pub fn expired(&self, now: Duration) -> bool {
        let delay = match self.phase {
            RepeatPhase::Pressed | RepeatPhase::Chord => Duration::from_millis(500),
            RepeatPhase::FirstRepeat => Duration::from_millis(100),
            RepeatPhase::Repeating(rate) => rate,
        };
        now.saturating_sub(self.last) >= delay + Duration::from_millis(20)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyEvent {
    Press(Key),
    Release(Key),
}

/// Converts timed byte batches into a stream of key transitions.
#[derive(Default)]
pub struct Input {
    game_controls: bool,
    decoder: Decoder,
    // None means the terminal reports the release itself.
    held: Vec<(Key, Option<RepeatTiming>)>,
    events: VecDeque<KeyEvent>,
}

impl Input {
    /// Includes reserved slots for future releases.
    pub const CAPACITY: usize = 64;

    /// Allow explicit key reports and limit the duration of estimated taps.
    pub(crate) fn use_game_controls(&mut self) {
        self.game_controls = true;
    }

    /// Process new input and expire old presses, including when bytes is empty.
    /// An expired key must be released before a new press can be delivered.
    pub fn feed(&mut self, bytes: &[u8], now: Duration) {
        self.expire(now);
        self.decoder
            .decode(bytes, now, self.game_controls, |event, reported| {
                let key = match event {
                    KeyEvent::Release(key) => {
                        if let Some(i) = self.held.iter().position(|(k, _)| *k == key) {
                            self.held.remove(i);
                            self.events.push_back(event);
                        }
                        return;
                    }
                    KeyEvent::Press(key) => key,
                };
                if let Some((_, timing)) = self.held.iter_mut().find(|(k, _)| *k == key) {
                    if let Some(timing) = timing {
                        timing.repeat(now);
                    }
                } else if self.events.len() + self.held.len() + 2 <= Self::CAPACITY {
                    if self.game_controls
                        && !reported
                        && matches!(key, Key::LEFT | Key::RIGHT)
                        && let Some((_, Some(timing))) =
                            self.held.iter_mut().find(|(k, _)| *k == Key::STRAFE)
                        && !matches!(timing.phase, RepeatPhase::Chord)
                    {
                        // Give the arrow its own initial keyboard repeat delay,
                        // even if X had already been repeating at full speed.
                        timing.phase = RepeatPhase::Chord;
                        timing.last = now;
                    }
                    // Each accepted press consumes a queue entry and reserves one
                    // for its release. Ignore excess new keys, never a release.
                    self.held
                        .push((key, (!reported).then(|| RepeatTiming::press(now))));
                    self.events.push_back(event);
                }
            });
    }

    fn expire(&mut self, now: Duration) {
        let expired = |timing: &RepeatTiming| {
            timing.expired(now)
                || (self.game_controls
                    && now.saturating_sub(timing.last) >= Duration::from_millis(90))
        };
        // A terminal often repeats only the last key of a chord. Preserve
        // X while its arrow repeats, even if no more X bytes arrive.
        let strafing = self.game_controls
            && self.held.iter().any(|(key, timing)| {
                matches!(*key, Key::LEFT | Key::RIGHT)
                    && timing.as_ref().is_some_and(|t| !expired(t))
            });
        self.held.retain(|(key, timing)| {
            let Some(timing) = timing else { return true };
            let released = if *key == Key::STRAFE {
                !strafing && timing.expired(now)
            } else {
                expired(timing)
            };
            if released {
                self.events.push_back(KeyEvent::Release(*key));
                false
            } else {
                true
            }
        });
    }

    /// Remove the oldest pending event, or return None on an idle poll.
    pub fn next_event(&mut self) -> Option<KeyEvent> {
        self.events.pop_front()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordinary_actions_precede_text_without_duplicate_codes() {
        for (byte, expected) in [
            (b'z', vec![Key::FIRE, Key(b'Z')]),
            (b'X', vec![Key::STRAFE, Key(b'X')]),
            (b' ', vec![Key::USE, Key(b' ')]),
            (b'\r', vec![Key::ENTER, Key(b'\n')]),
            (b'\n', vec![Key::ENTER, Key(b'\n')]),
            (b'+', vec![Key(b'='), Key(b'+')]),
            (b'-', vec![Key(b'-')]),
            (b'=', vec![Key(b'=')]),
            (b'y', vec![Key(b'Y')]),
            (b'5', vec![Key(b'5')]),
            (0xff, vec![]),
        ] {
            assert_eq!(Key::ordinary(byte).collect::<Vec<_>>(), expected);
        }
    }

    fn decode(chunks: &[(u64, &[u8])]) -> Vec<Key> {
        let mut decoder = Decoder::default();
        let mut keys = Vec::new();
        for &(ms, bytes) in chunks {
            decoder.feed(bytes, Duration::from_millis(ms), |key| keys.push(key));
        }
        keys
    }

    #[test]
    fn decoder_handles_split_arrows_and_numeric_parameters() {
        assert_eq!(
            decode(&[
                (0, b"\x1b"),
                (5, b"["),
                (10, b"A\x1b[1;"),
                (14, b"5B\x1b[C\x1b[Dq")
            ]),
            [Key::UP, Key::DOWN, Key::RIGHT, Key::LEFT, Key(b'Q')]
        );
    }

    #[test]
    fn application_cursor_arrows_do_not_trigger_escape_or_leak_text() {
        assert_eq!(
            decode(&[
                (0, b"\x1bO"),
                (5, b"D\x1b"),
                (9, b"OC\x1bOA\x1bOB"),
                (12, b"\x1bOPq"),
            ]),
            [Key::LEFT, Key::RIGHT, Key::UP, Key::DOWN, Key(b'Q')]
        );
        assert_eq!(decode(&[(0, b"\x1bO"), (40, b"a")]), [Key(b'A')]);
    }

    #[test]
    fn decoder_defers_lone_escape_and_reprocesses_non_csi_bytes() {
        assert!(decode(&[(0, b"\x1b"), (29, b"")]).is_empty());
        assert_eq!(decode(&[(0, b"\x1b"), (30, b""), (31, b"")]), [Key::ESCAPE]);
        assert_eq!(decode(&[(0, b"\x1by")]), [Key::ESCAPE, Key(b'Y')]);
        assert_eq!(
            decode(&[(0, b"\x1b"), (35, b"[A")]),
            [Key::ESCAPE, Key(b'['), Key(b'A')]
        );
    }

    #[test]
    fn decoder_discards_stale_or_unknown_control_sequences() {
        assert_eq!(
            decode(&[(0, b"\x1b[1"), (31, b"A\x1b[3~b")]),
            [Key(b'A'), Key(b'B')]
        );
        assert_eq!(decode(&[(0, b"\x1b[\x1b[B")]), [Key::DOWN]);
    }

    fn ms(value: u64) -> Duration {
        Duration::from_millis(value)
    }

    #[test]
    fn repeat_tap_expires_after_the_initial_delay_with_tolerance() {
        let tap = RepeatTiming::press(ms(100));
        assert!(!tap.expired(ms(619)));
        assert!(tap.expired(ms(620)));
        assert!(tap.expired(Duration::MAX));
    }

    #[test]
    fn repeat_uses_the_rate_after_a_delayed_first_repeat() {
        let mut key = RepeatTiming::press(ms(0));
        key.repeat(ms(400));
        assert!(!key.expired(ms(519)));
        assert!(key.expired(ms(520)));
        key.repeat(ms(430));
        key.repeat(ms(460));
        assert!(!key.expired(ms(509)));
        assert!(key.expired(ms(510)));
    }

    #[test]
    fn repeat_timing_is_independent_and_ignores_coalesced_bytes() {
        let mut fast = RepeatTiming::press(ms(0));
        let mut slow = RepeatTiming::press(ms(0));
        for key in [&mut fast, &mut slow] {
            key.repeat(ms(300));
        }
        fast.repeat(ms(330));
        fast.repeat(ms(330));
        slow.repeat(ms(390));
        assert!(fast.expired(ms(400)));
        assert!(!slow.expired(ms(400)));
        assert!(slow.expired(ms(500)));
    }

    #[test]
    fn release_is_sent_once_after_a_tap_and_never_on_idle_polls() {
        let mut input = Input::default();
        input.feed(b"z", ms(0));
        assert_eq!(input.next_event(), Some(KeyEvent::Press(Key::FIRE)));
        assert_eq!(input.next_event(), Some(KeyEvent::Press(Key(b'Z'))));
        input.feed(b"", ms(519));
        assert_eq!(input.next_event(), None);
        input.feed(b"", ms(520));
        assert_eq!(input.next_event(), Some(KeyEvent::Release(Key::FIRE)));
        assert_eq!(input.next_event(), Some(KeyEvent::Release(Key(b'Z'))));
        input.feed(b"", ms(1100));
        assert_eq!(input.next_event(), None);
    }

    #[test]
    fn release_precedes_a_new_press_after_a_gap() {
        let mut input = Input::default();
        for time in [0, 400, 440, 480] {
            input.feed(b"\x1b[A", ms(time));
        }
        assert_eq!(input.next_event(), Some(KeyEvent::Press(Key::UP)));
        assert_eq!(input.next_event(), None);
        input.feed(b"\x1b[A", ms(545));
        assert_eq!(input.next_event(), Some(KeyEvent::Release(Key::UP)));
        assert_eq!(input.next_event(), Some(KeyEvent::Press(Key::UP)));
        assert_eq!(input.next_event(), None);
    }

    #[test]
    fn queue_overflow_reserves_releases_and_recovers_after_a_drain() {
        let mut input = Input::default();
        let burst = (b'0'..=b'Z').collect::<Vec<_>>();
        input.feed(&burst, ms(0));
        input.feed(b"", ms(550));
        let mut drained = Vec::new();
        while let Some(event) = input.next_event() {
            drained.push(event);
        }
        assert_eq!(drained.len(), 64);
        for (i, &ascii) in burst[..32].iter().enumerate() {
            assert_eq!(drained[i], KeyEvent::Press(Key(ascii)));
            assert_eq!(drained[i + 32], KeyEvent::Release(Key(ascii)));
        }
        input.feed(b"z", ms(600));
        assert_eq!(input.next_event(), Some(KeyEvent::Press(Key::FIRE)));
        assert_eq!(input.next_event(), Some(KeyEvent::Press(Key(b'Z'))));
    }

    #[test]
    fn queue_preserves_pending_releases_even_when_new_presses_arrive() {
        let mut input = Input::default();
        for ms_now in 0..70 {
            input.feed(b"b", ms(ms_now * 600));
        }
        for _ in 0..32 {
            assert_eq!(input.next_event(), Some(KeyEvent::Press(Key(b'B'))));
            assert_eq!(input.next_event(), Some(KeyEvent::Release(Key(b'B'))));
        }
        assert_eq!(input.next_event(), None);
    }

    #[test]
    fn strafe_survives_the_keyboard_delay_before_an_arrow_repeats() {
        let mut input = Input::default();
        input.use_game_controls();
        for t in [0, 400, 440, 480] {
            input.feed(b"x", ms(t));
        }
        input.feed(b"\x1b[D", ms(500));
        input.feed(b"", ms(600));
        input.feed(b"\x1b[D", ms(990));
        input.feed(b"\x1b[D", ms(1030));
        assert!(!input.events.contains(&KeyEvent::Release(Key::STRAFE)));
        input.feed(b"", ms(1130));
        assert!(input.events.contains(&KeyEvent::Release(Key::STRAFE)));
    }

    #[test]
    fn reported_chords_hold_until_release_and_ignore_os_repeats() {
        let mut input = Input::default();
        input.use_game_controls();
        input.feed(b"\x1b[?", ms(0));
        input.feed(b"11u\x1b[120u\x1b[D\x1b[122;1:1u", ms(1));
        for k in [Key::STRAFE, Key(b'X'), Key::LEFT, Key::FIRE, Key(b'Z')] {
            assert_eq!(input.next_event(), Some(KeyEvent::Press(k)));
        }
        input.feed(b"\x1b[1;1:2D", ms(900));
        input.feed(b"\x1b[122;1:2u", ms(1950));
        assert_eq!(input.next_event(), None);
        input.feed(b"\x1b[120;1:3u\x1b[1;1:", ms(2000));
        input.feed(b"3D\x1b[122;1:3u", ms(2010));
        for k in [Key::STRAFE, Key(b'X'), Key::LEFT, Key::FIRE, Key(b'Z')] {
            assert_eq!(input.next_event(), Some(KeyEvent::Release(k)));
        }
        assert_eq!(input.next_event(), None);
    }

    #[test]
    fn reported_fallback_preserves_presses_and_rejects_spurious_releases() {
        let mut input = Input::default();
        input.use_game_controls();
        // Partial support must not leave a key held indefinitely.
        input.feed(b"\x1b[?3u\x1b[49u\x1b[1;1:3C", ms(0));
        input.feed(b"", ms(100));
        assert_eq!(input.next_event(), Some(KeyEvent::Press(Key(b'1'))));
        assert_eq!(input.next_event(), Some(KeyEvent::Release(Key(b'1'))));
        assert_eq!(input.next_event(), None);

        input.feed(
            b"\x1b[?11u\x1b[13u\x1b[13;1:3u\x1b[32u\x1b[32;1:3u",
            ms(200),
        );
        input.feed(b"\x1b[55u\x1b[55;1:3u\x1b[27u\x1b[27;1:3u", ms(220));
        for codes in [
            &[Key::ENTER, Key(b'\n')][..],
            &[Key::USE, Key(b' ')],
            &[Key(b'7')],
            &[Key::ESCAPE],
        ] {
            for action in [KeyEvent::Press as fn(Key) -> _, KeyEvent::Release] {
                for &key in codes {
                    assert_eq!(input.next_event(), Some(action(key)));
                }
            }
        }
        input.feed(
            b"\x1b[0000000000000000000000000000000099u\x1b[57350u",
            ms(250),
        );
        assert_eq!(input.next_event(), None);
        // Pasted literal bytes must still expire when reports are enabled.
        input.feed(b"w", ms(300));
        input.feed(b"", ms(400));
        assert_eq!(input.next_event(), Some(KeyEvent::Press(Key(b'W'))));
        assert_eq!(input.next_event(), Some(KeyEvent::Release(Key(b'W'))));
    }
}
