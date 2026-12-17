//! Cockpit readouts and a north-up map.

use super::{CYAN, DECK, GOLD, H, MINT, ORANGE, Point, RED, STEEL, State, VIOLET, View, W, WHITE};
use crate::game::{MENU, Screen, Weapon, map};

impl View {
    pub(super) fn hud(&mut self, state: &State) {
        if state.screen != Screen::Playing {
            self.overlay(state);
            return;
        }
        if state.combat.hurt != 0 {
            let edge = i32::from(state.combat.hurt) / 2 + 2;
            self.rect(0, 0, edge, H as i32, RED + 15);
            self.rect(W as i32 - edge, 0, edge, H as i32, RED + 15);
        }

        self.rect(0, 171, W as i32, 29, 0);
        self.rect(0, 171, W as i32, 2, STEEL + 8);
        self.rect(87, 174, 143, 26, DECK + 2);
        let health = if state.health <= 25 {
            RED + 15
        } else {
            MINT + 15
        };
        self.rect(7, 182, 19, 7, health);
        self.rect(13, 176, 7, 19, health);
        self.text(32, 176, &format!("{:03}", state.health), 4, WHITE + 15);
        self.rect(0, 197, i32::from(state.health) * 84 / 100, 3, health);

        let name = match state.weapon {
            Weapon::Blade => "BLADE",
            Weapon::Pulse => "PULSE",
            Weapon::Split => "SPLIT",
            Weapon::Auto => "AUTO",
            Weapon::Rail => "RAIL",
            Weapon::Nova => "NOVA",
            Weapon::Storm => "STORM",
        };
        self.text(100, 176, &(state.weapon as u8).to_string(), 4, CYAN + 15);
        self.text(128, 176, name, 4, WHITE + 15);

        let ammo = if state.ammo == 0 { RED + 15 } else { GOLD + 15 };
        for i in 0..3 {
            self.rect(241 + i * 8, 178, 5, 14, ammo);
            self.rect(241 + i * 8, 193, 5, 3, ammo);
        }
        self.text(278, 176, &format!("{:02}", state.ammo), 4, WHITE + 15);
        self.rect(234, 197, i32::from(state.ammo) * 86 / 99, 3, ammo);

        self.radar(state, 240, 4, 4);
        let online = state
            .map
            .0
            .iter()
            .flatten()
            .filter(|&&tile| tile == b'*')
            .count();
        let color = if state.powered() {
            MINT + 15
        } else {
            GOLD + 15
        };
        self.rect(4, 4, 76, 27, 0);
        // A lightning bolt distinguishes the relay counter from health.
        self.rect(16, 7, 8, 6, color);
        self.rect(12, 12, 8, 6, color);
        self.rect(8, 16, 16, 4, color);
        self.rect(16, 20, 6, 4, color);
        self.rect(12, 24, 6, 4, color);
        self.text(30, 8, &format!("{online}/2"), 4, color);

        let prompt = state.target().and_then(|(x, y)| match state.map.0[y][x] {
            b'D' => Some("SPACE OPEN"),
            b'!' => Some("SPACE RELAY"),
            b'E' if state.powered() => Some("SPACE EXIT"),
            b'E' => Some("EXIT LOCKED"),
            _ => None,
        });
        let banner = prompt
            .or(state.notice.map(|n| n.0))
            .or((!state.active).then_some("H HELP"));
        if let Some(label) = banner {
            let size = if label.len() > 9 { 3 } else { 4 };
            let half = label.len() as i32 * size * 2 + 4;
            self.rect(160 - half, 4, half * 2, 27, 0);
            self.center_text(18 - size * 5 / 2, label, size, WHITE + 15);
        }
    }

    fn overlay(&mut self, state: &State) {
        for pixel in &mut self.pixels {
            *pixel = DECK + (*pixel % 16) / 4;
        }
        match state.screen {
            Screen::Menu(index) => {
                self.rect(30, 6, 260, 188, 0);
                self.rect(30, 6, 260, 3, CYAN + 15);
                self.rect(30, 191, 260, 3, CYAN + 15);
                self.center_text(17, "RELAY ZERO", 5, WHITE + 15);
                for (i, label) in MENU.iter().enumerate() {
                    let y = 54 + i as i32 * 28;
                    let selected = i == index;
                    if selected {
                        self.rect(46, y - 3, 228, 26, CYAN + 15);
                        self.text(56, y, ">", 4, 0);
                    }
                    self.center_text(y, label, 4, if selected { 0 } else { STEEL + 15 });
                }
            }
            Screen::Map => {
                self.rect(4, 3, 312, 194, 0);
                self.center_text(6, "STATION MAP", 4, WHITE + 15);
                self.radar(state, 12, 34, 10);
                for (i, (label, color)) in [
                    ("YOU", CYAN),
                    ("BOT", RED),
                    ("DOOR", ORANGE),
                    ("RELAY", GOLD),
                    ("ON", MINT),
                    ("EXIT", if state.powered() { MINT } else { VIOLET }),
                ]
                .into_iter()
                .enumerate()
                {
                    let y = 34 + i as i32 * 22;
                    self.rect(214, y + 2, 12, 12, color + 15);
                    self.text(234, y, label, 3, WHITE + 15);
                }
                self.center_text(172, "M RESUME", 4, CYAN + 15);
            }
            Screen::Help => {
                self.rect(4, 2, 312, 196, 0);
                self.center_text(6, "POWER BOTH RELAYS", 4, GOLD + 15);
                self.center_text(30, "THEN USE THE EXIT", 4, GOLD + 15);
                for (i, label) in [
                    "ARROWS MOVE/TURN",
                    "X + L/R STRAFE",
                    "Z FIRE  1-7 GUNS",
                    "SPACE USE  M MAP",
                    "ENTER MENU  Q QUIT",
                ]
                .into_iter()
                .enumerate()
                {
                    self.center_text(55 + i as i32 * 24, label, 4, WHITE + 15);
                }
                self.center_text(175, "H RESUME", 4, CYAN + 15);
            }
            Screen::Won | Screen::Lost => {
                let (label, accent) = if state.screen == Screen::Won {
                    ("POWER ONLINE", MINT + 15)
                } else {
                    ("SIGNAL LOST", RED + 15)
                };
                self.rect(18, 20, 284, 160, 0);
                self.rect(18, 20, 284, 4, accent);
                self.rect(18, 176, 284, 4, accent);
                self.center_text(36, label, 5, accent);
                let drones = &state.combat.drones;
                let kills = drones.iter().filter(|d| d.health == 0).count();
                self.center_text(77, &format!("BOTS {kills}/{}", drones.len()), 4, WHITE + 15);
                self.center_text(114, "ENTER RESTART", 4, CYAN + 15);
                self.center_text(142, "Q QUIT", 4, STEEL + 15);
            }
            Screen::Playing => {}
        }
    }

    fn radar(&mut self, state: &State, left: i32, top: i32, size: i32) {
        let w = map::WIDTH as i32 * size;
        let h = map::HEIGHT as i32 * size;
        self.rect(left - 2, top - 2, w + 4, h + 4, 0);
        for (y, row) in state.map.0.iter().enumerate() {
            for (x, tile) in row.iter().enumerate() {
                let color = match tile {
                    b'#' | b'%' => STEEL + 6,
                    b'D' => ORANGE + 13,
                    b'!' => GOLD + 15,
                    b'*' => MINT + 15,
                    b'E' if state.powered() => MINT + 15,
                    b'E' => VIOLET + 15,
                    _ => 0,
                };
                self.rect(
                    left + x as i32 * size,
                    top + y as i32 * size,
                    size,
                    size,
                    color,
                );
                if *tile == b'E' && size >= 10 {
                    self.text(left + x as i32 * size + 2, top + y as i32 * size, ">", 2, 0);
                }
            }
        }
        let mut dot = |at: Point, color, width| {
            self.rect(
                left + (at.x * size as f32) as i32 - width / 2,
                top + (at.y * size as f32) as i32 - width / 2,
                width,
                width,
                color,
            );
        };
        for drone in &state.combat.drones {
            if drone.health > 0 {
                dot(drone.pos, RED + 15, size);
            }
        }
        dot(state.pos + Point::direction(state.angle), CYAN + 15, size);
        dot(state.pos, WHITE + 15, size + 2);
    }
}
