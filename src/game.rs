//! Relay Zero, a first-person game using the indexed engine interface.

mod combat;
mod map;
mod view;

use std::{io, time::Duration};

use crate::engine::Engine;
use crate::frame::IndexedFrame;
use crate::input::{Key, KeyEvent};

use combat::Combat;
use map::{Map, Point};
use view::View;

/// A self-contained session. The caller supplies time and input.
#[derive(Default)]
pub struct Game {
    state: State,
    view: View,
    last_step: u128,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Screen {
    Playing,
    Menu(usize),
    Map,
    Help,
    Won,
    Lost,
}

const MENU: [&str; 5] = ["RESUME", "MAP", "CONTROLS", "RESTART", "QUIT"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Weapon {
    Blade = 1,
    Pulse,
    Split,
    Auto,
    Rail,
    Nova,
    Storm,
}

const SLOTS: [Weapon; 7] = [
    Weapon::Blade,
    Weapon::Pulse,
    Weapon::Split,
    Weapon::Auto,
    Weapon::Rail,
    Weapon::Nova,
    Weapon::Storm,
];

struct State {
    combat: Combat,
    active: bool,
    ticks: u32,
    stride: f32,
    screen: Screen,
    weapon: Weapon,
    health: u8,
    ammo: u8,
    map: Map,
    pos: Point,
    angle: f32,
    held: [bool; 256],
    tapped: [bool; 256],
    notice: Option<(&'static str, u16)>,
}

impl Default for State {
    fn default() -> Self {
        let map = Map::default();
        let pos = map
            .0
            .iter()
            .enumerate()
            .find_map(|(y, row)| {
                row.iter()
                    .position(|&tile| tile == b'@')
                    .map(|x| Point::center(x, y))
            })
            .expect("the built-in map has a start cell");
        Self {
            combat: Combat::new(&map),
            active: false,
            ticks: 0,
            stride: 0.0,
            screen: Screen::Playing,
            weapon: Weapon::Pulse,
            health: 100,
            ammo: 40,
            map,
            pos,
            angle: 0.0,
            held: [false; 256],
            tapped: [false; 256],
            notice: None,
        }
    }
}

impl State {
    fn step(&mut self) {
        if self.screen != Screen::Playing {
            return;
        }
        self.ticks = self.ticks.wrapping_add(1);
        if let Some((text, time)) = self.notice {
            self.notice = (time > 1).then_some((text, time - 1));
        }
        // A press and its release can arrive between two frames. Sample
        // movement for one simulation step even for these brief taps.
        let down = |Key(code)| self.held[usize::from(code)] || self.tapped[usize::from(code)];
        let axis = |positive, negative| (i8::from(positive) - i8::from(negative)) as f32;
        let turn = axis(down(Key::RIGHT), down(Key::LEFT));
        let walk = axis(
            down(Key::UP) || down(Key(b'W')),
            down(Key::DOWN) || down(Key(b'S')),
        );
        let strafe = down(Key::STRAFE);
        let side = axis(
            down(Key(b'D')) || (strafe && turn > 0.0),
            down(Key(b'A')) || (strafe && turn < 0.0),
        );
        self.tapped.fill(false);
        if !strafe && turn != 0.0 {
            self.angle = (self.angle + turn * std::f32::consts::TAU / 300.0)
                .rem_euclid(std::f32::consts::TAU);
        }
        let magnitude = walk.hypot(side);
        if magnitude > 0.0 {
            let forward = Point::direction(self.angle);
            let delta = (forward * walk + forward.right() * side) * (0.025 / magnitude);
            let next = self.map.slide(self.pos, delta);
            self.stride = (self.stride + (self.pos - next).length() * 3.9) % std::f32::consts::TAU;
            self.pos = next;
        }
        self.collect();
        self.advance_weapons();
        if self.active {
            self.advance_drones();
        }
        if self.health == 0 {
            self.screen = Screen::Lost;
        }
    }

    fn collect(&mut self) {
        let cell = &mut self.map.0[self.pos.y as usize][self.pos.x as usize];
        let message = match *cell {
            b'h' if self.health < 100 => {
                self.health = (self.health + 40).min(100);
                if self.health == 100 {
                    "HEALTH FULL"
                } else {
                    "+40 HEALTH"
                }
            }
            b'a' if self.ammo < 99 => {
                self.ammo = (self.ammo + 24).min(99);
                if self.ammo == 99 {
                    "CELLS FULL"
                } else {
                    "+24 CELLS"
                }
            }
            _ => return,
        };
        *cell = b'.';
        self.notice = Some((message, 100));
    }

    fn powered(&self) -> bool {
        !self.map.0.iter().any(|row| row.contains(&b'!'))
    }

    fn target(&self) -> Option<(usize, usize)> {
        let hit = self.map.cast(self.pos, Point::direction(self.angle));
        (hit.distance <= 1.35).then_some(hit.cell)
    }

    fn interact(&mut self) {
        let Some((x, y)) = self.target() else {
            return;
        };
        let message = match self.map.0[y][x] {
            b'D' => {
                self.map.0[y][x] = b'.';
                "DOOR OPEN"
            }
            b'!' => {
                self.map.0[y][x] = b'*';
                if self.powered() {
                    "EXIT ONLINE"
                } else {
                    "RELAY ON"
                }
            }
            b'*' => "ALREADY ON",
            b'E' if self.powered() => {
                self.screen = Screen::Won;
                return;
            }
            b'E' => "NEED RELAYS",
            _ => return,
        };
        self.notice = Some((message, 120));
    }

    fn input(&mut self, event: KeyEvent) -> bool {
        let (key, pressed) = match event {
            KeyEvent::Press(key) => (key, true),
            KeyEvent::Release(key) => (key, false),
        };
        if self.screen == Screen::Playing {
            self.held[usize::from(key.0)] = pressed;
            self.tapped[usize::from(key.0)] |= pressed;
        }
        if !pressed {
            return true;
        }
        if self.screen == Screen::Playing
            && matches!(
                key,
                Key::UP
                    | Key::DOWN
                    | Key::LEFT
                    | Key::RIGHT
                    | Key::FIRE
                    | Key::USE
                    | Key(b'W' | b'S' | b'A' | b'D')
            )
        {
            self.active = true;
        }
        // The terminal sends both an action code and its ASCII text.
        // Only the action code triggers Enter, use, strafe or fire.
        match (self.screen, key) {
            (_, Key(b'Q' | 3)) | (Screen::Playing | Screen::Won | Screen::Lost, Key::ESCAPE) => {
                return false;
            }
            (_, Key::ESCAPE)
            | (Screen::Map | Screen::Help, Key::ENTER)
            | (Screen::Map, Key(b'M'))
            | (Screen::Help, Key(b'H')) => self.screen = Screen::Playing,
            (Screen::Playing, Key::ENTER) => self.screen = Screen::Menu(0),
            (Screen::Playing, Key(b'M')) => self.screen = Screen::Map,
            (Screen::Playing, Key(b'H')) => self.screen = Screen::Help,
            (Screen::Playing, Key::USE) => self.interact(),
            (Screen::Playing, Key::FIRE) => self.fire(),
            (Screen::Playing, Key(digit @ b'1'..=b'7')) => {
                self.weapon = SLOTS[usize::from(digit - b'1')];
            }
            (Screen::Menu(i), Key::UP) => {
                self.screen = Screen::Menu((i + MENU.len() - 1) % MENU.len())
            }
            (Screen::Menu(i), Key::DOWN) => self.screen = Screen::Menu((i + 1) % MENU.len()),
            (Screen::Menu(0), Key::ENTER) => self.screen = Screen::Playing,
            (Screen::Menu(1), Key::ENTER) => self.screen = Screen::Map,
            (Screen::Menu(2), Key::ENTER) => self.screen = Screen::Help,
            (Screen::Menu(3) | Screen::Won | Screen::Lost, Key::ENTER) => *self = Self::default(),
            (Screen::Menu(4), Key::ENTER) => return false,
            _ => {}
        }
        if self.screen != Screen::Playing {
            self.held.fill(false);
            self.tapped.fill(false);
        }
        true
    }
}

impl Engine for Game {
    fn poll_input(
        &mut self,
        elapsed: Duration,
        events: &mut dyn Iterator<Item = KeyEvent>,
    ) -> bool {
        // Fixed 10 ms steps also match the millisecond clock on the wire.
        // Bound catch-up after a suspended terminal or a stalled connection.
        let now = elapsed.as_millis() / 10;
        let steps = now.saturating_sub(self.last_step).min(200);
        self.last_step = self.last_step.max(now);
        for _ in 0..steps {
            self.state.step();
        }
        for event in events {
            if !self.state.input(event) {
                return false;
            }
        }
        true
    }

    fn tick(
        &mut self,
        elapsed: Duration,
        events: &[KeyEvent],
    ) -> io::Result<Option<IndexedFrame<'_>>> {
        if !self.poll_input(elapsed, &mut events.iter().copied()) {
            return Ok(None);
        }
        self.view.draw(&self.state).map(Some)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::SOURCE_SIZE;
    use crate::input::Key;

    #[test]
    fn camera_frame_has_textured_geometry_and_handles_quit() {
        let mut game = Game::default();
        let frame = game.tick(Duration::ZERO, &[]).unwrap().unwrap();
        assert_eq!(frame.size(), SOURCE_SIZE);
        let colors = frame
            .rows()
            .flatten()
            .map(|&i| {
                let color = frame.palette()[i as usize];
                (color.0, color.1, color.2)
            })
            .collect::<std::collections::BTreeSet<_>>();
        assert!(colors.len() >= 32, "found {} distinct colors", colors.len());
        assert!(
            game.tick(Duration::ZERO, &[KeyEvent::Press(Key(b'Q'))])
                .unwrap()
                .is_none()
        );
    }

    fn tick(game: &mut Game, ms: u64, events: &[KeyEvent]) {
        game.tick(Duration::from_millis(ms), events)
            .unwrap()
            .unwrap();
    }

    #[test]
    fn movement_is_time_based_stops_on_release_and_cannot_cross_a_door() {
        use KeyEvent::{Press, Release};
        let mut game = Game::default();
        tick(&mut game, 0, &[Press(Key::UP)]);
        tick(&mut game, 400, &[Release(Key::UP)]);
        assert!((game.state.pos.x - 3.5).abs() < 0.001);
        let pos = game.state.pos;
        tick(&mut game, 500, &[Press(Key::DOWN)]);
        assert_eq!(game.state.pos, pos);
        tick(&mut game, 900, &[Release(Key::DOWN), Press(Key::UP)]);
        assert!((game.state.pos.x - 2.5).abs() < 0.001);
        tick(&mut game, 2900, &[]);
        tick(&mut game, 3100, &[]);
        assert!((7.7..7.85).contains(&game.state.pos.x));
        let stopped = game.state.pos;
        tick(&mut game, 3000, &[]);
        assert_eq!(game.state.pos, stopped);
    }

    #[test]
    fn movement_arrows_turn_or_strafe_with_x_and_aliases() {
        use KeyEvent::{Press, Release};
        let mut game = Game::default();
        let start = game.state.pos;
        tick(&mut game, 0, &[Press(Key::LEFT)]);
        tick(&mut game, 750, &[Release(Key::LEFT), Press(Key::RIGHT)]);
        assert!((game.state.angle.cos()).abs() < 0.001 && game.state.angle.sin() < 0.0);
        tick(&mut game, 1500, &[Press(Key::STRAFE)]);
        assert_eq!(game.state.pos, start);
        tick(
            &mut game,
            1700,
            &[Release(Key::RIGHT), Release(Key::STRAFE), Press(Key(b'A'))],
        );
        assert!((game.state.pos.y - 7.0).abs() < 0.001);
        tick(&mut game, 1900, &[Release(Key(b'A'))]);
        assert!((game.state.pos.y - start.y).abs() < 0.001);
        assert!(game.state.angle.cos() > 0.999);
    }

    #[test]
    fn movement_matches_across_tick_rates_and_bounds_long_stalls() {
        let mut a = Game::default();
        let mut b = Game::default();
        for game in [&mut a, &mut b] {
            tick(
                game,
                0,
                &[KeyEvent::Press(Key::UP), KeyEvent::Press(Key(b'D'))],
            );
        }
        for i in 1..20 {
            tick(&mut a, 21 * i, &[]);
        }
        tick(&mut a, 400, &[]);
        tick(&mut b, 400, &[]);
        assert_eq!(a.state.pos, b.state.pos);
        let travel = (a.state.pos.x - 2.5).hypot(a.state.pos.y - 6.5);
        assert!((travel - 1.0).abs() < 0.001);
        tick(&mut b, u64::MAX, &[]);
        assert!(b.state.pos.y < 7.85);
        assert!(b.state.pos.x > a.state.pos.x);
    }

    fn tap(state: &mut State, key: Key) {
        assert!(state.input(KeyEvent::Press(key)));
        assert!(state.input(KeyEvent::Release(key)));
    }

    #[test]
    fn use_opens_only_a_nearby_door_in_front_and_allows_passage() {
        let mut game = Game::default();
        tap(&mut game.state, Key::USE);
        assert_eq!(game.state.map.0[6][8], b'D');
        game.state.pos = Point { x: 7.5, y: 6.5 };
        game.state.angle = std::f32::consts::PI;
        tap(&mut game.state, Key::USE);
        assert_eq!(game.state.map.0[6][8], b'D');
        game.state.angle = 0.0;
        tap(&mut game.state, Key::USE);
        assert_eq!(game.state.map.0[6][8], b'.');
        assert_eq!(game.state.map.0[4][4], b'D');
        tick(&mut game, 0, &[KeyEvent::Press(Key::UP)]);
        tick(&mut game, 700, &[]);
        assert!(game.state.pos.x > 9.0);
    }

    #[test]
    fn use_requires_both_distinct_switches_before_the_exit() {
        let mut state = State::default();
        let exit = Point { x: 17.5, y: 6.5 };
        state.pos = exit;
        tap(&mut state, Key::USE);
        assert_eq!(state.screen, Screen::Playing);
        state.pos = Point { x: 4.5, y: 1.5 };
        tap(&mut state, Key::USE);
        tap(&mut state, Key::USE);
        assert_eq!(state.map.0[1][5], b'*');
        state.pos = exit;
        tap(&mut state, Key::USE);
        assert_eq!(state.screen, Screen::Playing);
        state.pos = Point { x: 16.5, y: 11.5 };
        state.angle = std::f32::consts::PI;
        tap(&mut state, Key::USE);
        assert_eq!(state.map.0[11][15], b'*');
        state.pos = exit;
        state.angle = 0.0;
        tap(&mut state, Key::USE);
        assert_eq!(state.screen, Screen::Won);
        state.input(KeyEvent::Press(Key::DOWN));
        state.step();
        assert_eq!(state.pos, exit);
    }

    #[test]
    fn menu_wraps_and_enter_activates_each_option() {
        let mut state = State::default();
        let spawn = state.pos;
        state.input(KeyEvent::Press(Key::UP));
        state.step();
        let moved = state.pos;
        assert_ne!(spawn, moved);
        tap(&mut state, Key::ENTER);
        assert_eq!(state.screen, Screen::Menu(0));
        state.step();
        assert_eq!(state.pos, moved);
        tap(&mut state, Key::UP);
        assert_eq!(state.screen, Screen::Menu(4));
        tap(&mut state, Key::DOWN);
        tap(&mut state, Key::ENTER);
        assert_eq!(state.screen, Screen::Playing);
        state.step();
        assert_eq!(state.pos, moved, "stale movement must not survive pause");

        for (index, expected) in [(1, Screen::Map), (2, Screen::Help), (3, Screen::Playing)] {
            tap(&mut state, Key::ENTER);
            for _ in 0..index {
                tap(&mut state, Key::DOWN);
            }
            tap(&mut state, Key::ENTER);
            assert_eq!(state.screen, expected);
            if index != 3 {
                tap(&mut state, Key::ESCAPE);
            }
        }
        assert_eq!(state.pos, spawn);
        tap(&mut state, Key::ENTER);
        tap(&mut state, Key::UP);
        assert!(!state.input(KeyEvent::Press(Key::ENTER)));
    }

    #[test]
    fn menu_selects_all_seven_slots_only_while_playing() {
        let mut state = State::default();
        for (digit, weapon) in (b'1'..=b'7').zip([
            Weapon::Blade,
            Weapon::Pulse,
            Weapon::Split,
            Weapon::Auto,
            Weapon::Rail,
            Weapon::Nova,
            Weapon::Storm,
        ]) {
            tap(&mut state, Key(digit));
            assert_eq!(state.weapon, weapon);
        }
        tap(&mut state, Key(b'8'));
        assert_eq!(state.weapon, Weapon::Storm);
        tap(&mut state, Key::ENTER);
        tap(&mut state, Key(b'3'));
        assert_eq!(state.weapon, Weapon::Storm);
        tap(&mut state, Key::ESCAPE);
        tap(&mut state, Key(b'M'));
        assert_eq!(state.screen, Screen::Map);
        tap(&mut state, Key(b'M'));
        assert_eq!(state.screen, Screen::Playing);
    }

    #[test]
    fn menu_receives_one_enter_for_a_terminal_carriage_return() {
        let mut input = crate::input::Input::default();
        let mut state = State::default();
        input.feed(b"\r", Duration::ZERO);
        while let Some(e) = input.next_event() {
            state.input(e);
        }
        assert_eq!(state.screen, Screen::Menu(0));
    }

    #[test]
    fn terminal_keys_can_complete_the_station_and_restart() {
        let mut game = Game::default();
        let mut frontend = crate::engine::Frontend::new(Default::default()).unwrap();
        frontend.use_game_controls();
        let mut now = Duration::ZERO;
        let mut poll = |bytes: &[u8]| {
            assert!(frontend.poll_input(&mut game, bytes, now));
            now += Duration::from_millis(25);
        };
        // Hold arrows by repeating their terminal bytes. Allow two polls
        // for the decoder to release each one. No direct state changes.
        let mut hold = |keys: &[u8], ms: u32| {
            for _ in 0..ms / 25 - 1 {
                poll(keys);
            }
            poll(b"");
            poll(b"");
        };
        let up = b"\x1b[A";
        let left = b"\x1b[D";
        let right = b"\x1b[C";
        hold(b"5z", 100);
        hold(up, 800);
        // Visit the north-west relay, then cross the central hall.
        hold(left, 750);
        hold(up, 400);
        hold(b" 7z", 100);
        hold(up, 1600);
        hold(right, 750);
        hold(b" ", 100);
        hold(right, 750);
        hold(up, 2000);
        hold(left, 750);
        hold(up, 1200);
        hold(b" 5z", 100);
        hold(up, 3600);
        // Visit the south-east relay and return to the exit.
        hold(right, 750);
        hold(up, 400);
        hold(b" 7z", 100);
        hold(up, 1600);
        hold(right, 750);
        hold(b" ", 100);
        hold(right, 750);
        hold(up, 2000);
        hold(right, 750);
        hold(up, 400);
        hold(b" ", 100);
        assert_eq!(game.state.screen, Screen::Won);
        assert!(game.state.powered());
        assert!(game.state.health > 0);
        assert_eq!(game.state.ammo, 6);

        tap(&mut game.state, Key::ENTER);
        assert_eq!(game.state.screen, Screen::Playing);
        assert!(!game.state.powered());
        assert_eq!(game.state.health, 100);
        assert_eq!(game.state.ammo, 40);
        assert_eq!(game.state.weapon, Weapon::Pulse);
    }

    #[test]
    fn pickup_medkits_and_cells_apply_once_and_never_overfill() {
        let mut state = State {
            pos: Point { x: 5.5, y: 7.5 },
            ..State::default()
        };
        state.step();
        assert_eq!(state.map.0[7][5], b'h', "save unused medkits");
        state.health = 85;
        state.step();
        assert_eq!(state.health, 100);
        assert_eq!(state.map.0[7][5], b'.');
        state.health = 20;
        state.step();
        assert_eq!(state.health, 20);
        state.pos.y = 5.5;
        state.ammo = 99;
        state.step();
        assert_eq!(state.map.0[5][5], b'a');
        state.ammo = 90;
        state.step();
        assert_eq!(state.ammo, 99);
        assert_eq!(state.map.0[5][5], b'.');
    }

    #[test]
    fn pickup_walk_over_ammunition_with_controlled_time() {
        let mut game = Game::default();
        game.state.pos = Point { x: 4.5, y: 5.5 };
        tick(&mut game, 0, &[KeyEvent::Press(Key::UP)]);
        tick(&mut game, 450, &[]);
        assert_eq!(game.state.ammo, 64);
        assert_eq!(game.state.notice.map(|n| n.0), Some("+24 CELLS"));
    }

    #[test]
    fn movement_shorter_than_a_frame_lasts_exactly_one_step() {
        use KeyEvent::{Press, Release};
        let mut game = Game::default();
        let tap = [
            Press(Key::STRAFE),
            Press(Key::RIGHT),
            Release(Key::RIGHT),
            Release(Key::STRAFE),
        ];
        let spawn = game.state.pos;
        assert!(game.poll_input(Duration::ZERO, &mut tap.into_iter()));
        assert_eq!(game.state.pos, spawn, "no time has passed");
        assert!(game.poll_input(Duration::from_millis(100), &mut std::iter::empty()));
        assert_eq!(game.state.angle, 0.0);
        assert_eq!(game.state.pos.x, spawn.x);
        assert!((game.state.pos.y - spawn.y - 0.025).abs() < 0.001);
        let stopped = game.state.pos;
        assert!(game.poll_input(Duration::from_millis(200), &mut std::iter::empty()));
        assert_eq!(game.state.pos, stopped);
    }

    #[test]
    fn movement_preserves_timed_turns_between_display_frames() {
        use crate::engine::Frontend;
        let mut game = Game::default();
        let mut frontend = Frontend::new(Default::default()).unwrap();
        frontend.use_game_controls();
        let ms = Duration::from_millis;
        assert!(frontend.poll_input(&mut game, b"\x1b[?11u\x1b[C", ms(4)));
        frontend.tick(&mut game, ms(28)).unwrap().unwrap();
        assert!(frontend.poll_input(&mut game, b"\x1b[1;1:3C", ms(754)));
        frontend.tick(&mut game, ms(780)).unwrap().unwrap();
        assert!((game.state.angle - std::f32::consts::FRAC_PI_2).abs() < 0.001);
        let before = game.state.pos;
        assert!(frontend.poll_input(&mut game, b"\x1b[A", ms(780)));
        assert!(frontend.poll_input(&mut game, b"\x1b[1;1:3A", ms(880)));
        frontend.tick(&mut game, ms(990)).unwrap().unwrap();
        assert!((game.state.pos.y - before.y - 0.25).abs() < 0.001);
        assert!(!frontend.poll_input(&mut game, b"q", ms(1000)));
    }
}
