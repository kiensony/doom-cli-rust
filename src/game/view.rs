//! Perspective projection and procedural metal, glass and light panels.

mod actors;
mod hud;
mod text;
mod weapon;

use super::{Point, State};
use crate::frame::{IndexedFrame, Palette, Rgb, SOURCE_SIZE};

const W: usize = SOURCE_SIZE.width;
const H: usize = SOURCE_SIZE.height;
const HORIZON: f32 = 88.0;
const FOCAL: f32 = 190.0;
const HALF_WALL: f32 = 148.0;

// Each material has 16 shades. The first entries are deep navy in shadow.
const STEEL: u8 = 0;
const DECK: u8 = 16;
const GOLD: u8 = 32;
const CYAN: u8 = 48;
const MINT: u8 = 64;
const RED: u8 = 80;
const WHITE: u8 = 96;
const ORANGE: u8 = 112;
const VIOLET: u8 = 128;

fn palette() -> Palette {
    let colors = [
        Rgb(146, 187, 221),
        Rgb(109, 129, 170),
        Rgb(255, 177, 52),
        Rgb(49, 232, 255),
        Rgb(71, 255, 161),
        Rgb(251, 70, 62),
        Rgb(247, 253, 255),
        Rgb(255, 106, 28),
        Rgb(192, 101, 255),
    ];
    std::array::from_fn(|index| {
        let Rgb(r, g, b) = colors.get(index / 16).copied().unwrap_or_default();
        let light = (index % 16) as u16;
        let mix = |base: u16, end: u8| ((base * (15 - light) + u16::from(end) * light) / 15) as u8;
        Rgb(mix(6, r), mix(9, g), mix(23, b))
    })
}

pub(super) struct View {
    pixels: Vec<u8>,
    depth: [f32; W],
    palette: Palette,
    sprites: Vec<actors::Sprite>,
}

impl Default for View {
    fn default() -> Self {
        Self {
            pixels: vec![0; W * H],
            depth: [0.0; W],
            palette: palette(),
            sprites: Vec::new(),
        }
    }
}

impl View {
    fn rect(&mut self, x: i32, y: i32, width: i32, height: i32, color: u8) {
        let left = x.clamp(0, W as i32) as usize;
        let right = (x + width).clamp(0, W as i32) as usize;
        for row in y.max(0) as usize..(y + height).min(H as i32).max(0) as usize {
            self.pixels[row * W + left..row * W + right].fill(color);
        }
    }

    pub fn draw(&mut self, state: &State) -> std::io::Result<IndexedFrame<'_>> {
        let forward = Point::direction(state.angle);
        let across = forward.right() * (1.0 / FOCAL);
        // At a fixed screen row, floor and ceiling coordinates vary linearly.
        for (y, row) in self.pixels.chunks_exact_mut(W).enumerate() {
            let height = y as f32 + 0.5 - HORIZON;
            let depth = HALF_WALL / height.abs();
            let step = across * depth;
            let mut at = state.pos + forward * depth + step * (0.5 - W as f32 * 0.5);
            let shade = (height.abs() * 0.065) as u8;
            for pixel in row {
                *pixel = panel(at, height < 0.0, shade);
                at = at + step;
            }
        }

        let powered = state.powered();
        for (column, z) in self.depth.iter_mut().enumerate() {
            let ray = forward + across * (column as f32 + 0.5 - W as f32 * 0.5);
            let hit = state.map.cast(state.pos, ray);
            *z = hit.distance;
            let half = HALF_WALL / hit.distance;
            let top = HORIZON - half;
            let end = ((HORIZON + half).ceil() as usize).min(H);
            let u = (hit.u * 64.0) as u8;
            let (x, y) = hit.cell;
            let tile = state.map.0[y][x];
            let dim = (hit.distance * 0.9).min(8.0) as u8 + if hit.side { 2 } else { 0 };
            for row in top.max(0.0) as usize..end {
                let v = ((row as f32 + 0.5 - top) * 32.0 / half).clamp(0.0, 63.0) as u8;
                self.pixels[row * W + column] = wall(tile, u, v, dim, powered);
            }
        }
        self.actors(state);
        self.weapon(state);
        self.hud(state);
        IndexedFrame::new(SOURCE_SIZE, W, &self.pixels, &self.palette)
            .map_err(std::io::Error::other)
    }
}

fn panel(at: Point, ceiling: bool, shade: u8) -> u8 {
    let u = (at.x * 64.0).floor() as i32 & 63;
    let v = (at.y * 64.0).floor() as i32 & 63;
    // The ceiling light has a cyan halo and a dimmer reflection on the deck.
    if at.x.floor() as i32 & 1 == 0 {
        let rim = (u - 32).abs().saturating_sub(18).max((v - 32).abs());
        if rim <= 15 {
            if ceiling && rim <= 5 && (11..53).contains(&u) {
                return WHITE + 15;
            }
            let glow = (15 - rim) as u8;
            return CYAN
                + if ceiling {
                    glow + 1
                } else {
                    glow / 3 + shade / 2 + 1
                };
        }
    }
    if u < 2 || v < 2 {
        return 1;
    }
    if u < 4 || v < 4 {
        return STEEL + shade + 3;
    }
    if !ceiling && (v == 9 || v == 54) {
        return STEEL + shade + 2;
    }
    DECK + shade + if ceiling { 0 } else { 2 }
}

fn wall(tile: u8, u: u8, v: u8, dim: u8, powered: bool) -> u8 {
    let edge = u.min(63 - u);
    let shade = |base: u8, value: u8| base + value.saturating_sub(dim);
    if edge <= 1 || !(3..=60).contains(&v) {
        return 1;
    }
    if v == 3 || v == 60 || edge == 2 {
        return shade(STEEL, 13);
    }
    match tile {
        b'D' => {
            if edge <= 7 || (49..=55).contains(&v) {
                return if ((u + v) / 6).is_multiple_of(2) {
                    shade(GOLD, 15)
                } else {
                    1
                };
            }
            if edge == 31 {
                return 0;
            }
            if (25..=32).contains(&v) && edge >= 18 {
                return GOLD + 15;
            }
            if (9..=12).contains(&v) || v == 45 {
                return 2;
            }
            shade(STEEL, 10)
        }
        b'!' | b'*' | b'E' if (12..=51).contains(&v) && edge >= 10 => {
            if edge <= 13 || !(16..=47).contains(&v) {
                return 0;
            }
            if tile == b'E' {
                let arrow = v.abs_diff(32);
                if (22..=42).contains(&u) && ((arrow < 3 && u < 37) || (u + arrow).abs_diff(42) < 4)
                {
                    return WHITE + 15;
                }
                return if powered { MINT + 10 } else { VIOLET + 11 };
            }
            let (bulb, color) = if tile == b'*' { (24, MINT) } else { (40, GOLD) };
            if edge >= 24 && v.abs_diff(bulb) < 5 {
                WHITE + 15
            } else if edge >= 20 {
                2
            } else {
                color + 15
            }
        }
        b'%' => {
            if (u / 5) & 1 == 0 {
                shade(GOLD, 9)
            } else {
                shade(GOLD, 5)
            }
        }
        _ => match (edge, v) {
            (0..=6, _) | (_, 4..=9 | 53..=60) => shade(DECK, 6),
            (7, _) | (_, 10 | 52) => shade(STEEL, 14),
            (11..=28, 12..=14) | (9..=27, 49..=50) => CYAN + 14,
            (_, 17..=44) if edge >= 12 => shade(STEEL, 7 + v / 15),
            (15..=25, 46..=47) => shade(DECK, 4),
            _ => shade(STEEL, 11),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn center(state: &State) -> Vec<u8> {
        let mut view = View::default();
        view.draw(state)
            .unwrap()
            .rows()
            .skip(60)
            .take(65)
            .flat_map(|row| row[103..217].iter().copied())
            .collect()
    }

    #[test]
    fn actors_are_depth_tested_against_doors() {
        let mut state = State::default();
        let drones = std::mem::take(&mut state.combat.drones);
        let empty = center(&state);
        let mut drone = drones.into_iter().next().unwrap();
        drone.pos = Point::center(6, 6);
        state.combat.drones.push(drone);
        assert!(
            center(&state) != empty,
            "the foreground drone should be visible"
        );
        state.combat.drones[0].pos = Point::center(10, 6);
        assert!(center(&state) == empty, "a door must hide a distant drone");
        state.map.0[6][8] = b'.';
        let open = center(&state);
        state.combat.drones.clear();
        assert!(
            center(&state) != open,
            "opening the door should reveal the drone"
        );
    }

    #[test]
    fn actors_medkit_and_energy_are_visible_and_distinct() {
        let mut state = State::default();
        let strip = |s: &State| {
            let mut view = View::default();
            view.draw(s)
                .unwrap()
                .rows()
                .skip(113)
                .take(50)
                .flat_map(|row| row[44..275].iter().copied())
                .collect::<Vec<_>>()
        };
        let both = strip(&state);
        assert!(both.contains(&(MINT + 15)));
        assert!(both.contains(&(GOLD + 15)));
        state.map.0[7][5] = b'.';
        state.map.0[5][5] = b'.';
        assert!(both != strip(&state));
    }

    #[test]
    fn weapon_view_projects_unique_equipment_and_a_hit_marker() {
        use crate::game::SLOTS;
        use crate::input::{Key, KeyEvent};
        let mut state = State::default();
        let lower = |s: &State| {
            let mut view = View::default();
            view.draw(s)
                .unwrap()
                .rows()
                .skip(118)
                .take(50)
                .flat_map(|row| row[108..266].iter().copied())
                .collect::<Vec<_>>()
        };
        let pulse = lower(&state);
        let mut views = Vec::new();
        for slot in SLOTS {
            state.weapon = slot;
            let gun = lower(&state);
            assert!(!views.contains(&gun), "missing artwork for {slot:?}");
            views.push(gun);
        }
        state.weapon = crate::game::Weapon::Pulse;
        state.input(KeyEvent::Press(Key::FIRE));
        assert!(lower(&state) != pulse);
        let mut view = View::default();
        let fired = view.draw(&state).unwrap();
        let reticle = fired
            .rows()
            .skip(75)
            .take(27)
            .flat_map(|row| &row[145..175]);
        assert!(reticle.into_iter().any(|&color| color == GOLD + 15));
    }

    #[test]
    fn hud_health_cells_weapon_and_damage_are_readable_in_the_frame() {
        let mut state = State::default();
        let bar = |s: &State| {
            let mut view = View::default();
            view.draw(s)
                .unwrap()
                .rows()
                .skip(174)
                .flatten()
                .copied()
                .collect::<Vec<_>>()
        };
        let initial = bar(&state);
        state.health = 12;
        let critical = bar(&state);
        assert!(critical != initial && critical.contains(&(RED + 15)));
        state.ammo = 0;
        let empty = bar(&state);
        assert!(empty != critical);
        state.weapon = crate::game::Weapon::Storm;
        assert!(bar(&state) != empty);
        state.combat.hurt = 12;
        let mut view = View::default();
        let frame = view.draw(&state).unwrap();
        assert_eq!(frame.rows().nth(90).unwrap()[0], RED + 15);
    }

    #[test]
    fn hud_map_tracks_switches_and_the_player() {
        let mut state = State::default();
        let corner = |s: &State| {
            let mut view = View::default();
            view.draw(s)
                .unwrap()
                .rows()
                .take(58)
                .flat_map(|row| row[240..].iter().copied())
                .collect::<Vec<_>>()
        };
        let initial = corner(&state);
        state.map.0[1][5] = b'*';
        let powered = corner(&state);
        assert!(powered != initial);
        state.pos.x += 1.0;
        assert!(corner(&state) != powered);
    }

    #[test]
    fn overlay_screens_are_distinct_and_menu_highlights_selection() {
        use crate::game::Screen;
        let mut state = State::default();
        let mut seen = Vec::new();
        for screen in [
            Screen::Playing,
            Screen::Menu(0),
            Screen::Menu(1),
            Screen::Map,
            Screen::Help,
            Screen::Won,
            Screen::Lost,
        ] {
            state.screen = screen;
            let mut view = View::default();
            let pixels = view
                .draw(&state)
                .unwrap()
                .rows()
                .flatten()
                .copied()
                .collect::<Vec<_>>();
            assert!(!seen.contains(&pixels), "missing overlay for {screen:?}");
            seen.push(pixels);
        }
    }

    #[test]
    fn overlay_pause_freezes_the_scene_and_resumes_without_skipping_time() {
        use crate::engine::Engine;
        use crate::game::Game;
        use crate::input::{Key, KeyEvent};
        use std::time::Duration;
        let mut game = Game::default();
        let mut frame = |ms, key| {
            game.tick(
                Duration::from_millis(ms),
                &[KeyEvent::Press(key), KeyEvent::Release(key)],
            )
            .unwrap()
            .unwrap()
            .rows()
            .flatten()
            .copied()
            .collect::<Vec<_>>()
        };
        let start = frame(0, Key(b'3'));
        let pause = frame(0, Key::ENTER);
        assert!(start != pause);
        assert!(frame(1500, Key(b'5')) == pause);
        assert!(frame(3000, Key::ENTER) == start);
    }

    #[test]
    fn exit_marker_stands_out_from_drones_and_changes_when_powered() {
        use crate::game::Screen;
        let mut state = State {
            screen: Screen::Map,
            ..Default::default()
        };
        let mut view = View::default();
        let frame = view.draw(&state).unwrap();
        let row = frame.rows().nth(95).unwrap();
        assert_eq!(row[77], RED + 15);
        assert_eq!(row[193], VIOLET + 15);
        state.map.0[1][5] = b'*';
        state.map.0[11][15] = b'*';
        let frame = view.draw(&state).unwrap();
        assert_eq!(frame.rows().nth(95).unwrap()[193], MINT + 15);
    }
}
