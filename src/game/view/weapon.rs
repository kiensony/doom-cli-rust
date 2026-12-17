//! First-person equipment. The gun is built from nested, bevelled sections.

use super::{CYAN, DECK, GOLD, MINT, ORANGE, RED, STEEL, State, VIOLET, View, W, WHITE};
use crate::game::Weapon;

impl View {
    pub(super) fn weapon(&mut self, state: &State) {
        let flash = i32::from(state.combat.muzzle);
        let sway = (state.stride.sin() * 5.0) as i32;
        let bob = ((state.stride * 2.0).sin() * 2.0) as i32;
        if state.weapon == Weapon::Blade {
            self.blade(sway, bob, flash);
        } else {
            let (accent, barrel, gap, length) = match state.weapon {
                Weapon::Pulse => (CYAN, 10, 0, 49),
                Weapon::Split => (GOLD, 12, 13, 48),
                Weapon::Auto => (RED, 8, 0, 58),
                Weapon::Rail => (VIOLET, 6, 11, 68),
                Weapon::Nova => (ORANGE, 24, 0, 50),
                Weapon::Storm => (MINT, 9, 18, 60),
                Weapon::Blade => unreachable!("blade has its own silhouette"),
            };
            let x = 163 + sway;
            let y = 174 - length + bob + flash;
            if flash > 0 {
                self.flare(x, y, accent, flash);
            }
            // Each receiver widens towards the viewer. Offset the grip to the right.
            for row in 0..(180 - y) {
                let center = x + row / 2;
                let taper = row / 4;
                let overhang = if state.weapon == Weapon::Auto { 12 } else { 0 };
                if row > length / 2 {
                    let grip = barrel + gap + taper + 7;
                    self.rect(center - grip - 3, y + row, grip * 2 + 6 + overhang, 1, 0);
                    self.rect(
                        center - grip,
                        y + row,
                        grip * 2 + overhang,
                        1,
                        DECK + if row % 8 < 2 { 3 } else { 6 },
                    );
                }
                for offset in [-gap, gap] {
                    let bevel = (5 - row).max(0);
                    let half = barrel + taper - bevel;
                    let mid = center + offset;
                    let seam = row == 6 || row == length / 2;
                    self.rect(mid - half - 2, y + row, half * 2 + 4, 1, 0);
                    if !seam {
                        self.rect(mid - half, y + row, half * 2, 1, STEEL + 6);
                        self.rect(mid - half, y + row, half / 2, 1, STEEL + 13);
                        self.rect(mid + half / 2, y + row, half / 2, 1, DECK + 3);
                        self.rect(
                            mid - half / 2,
                            y + row,
                            half,
                            1,
                            if row < 6 { STEEL + 13 } else { DECK + 8 },
                        );
                        if row > 8 && row < length / 2 - 2 {
                            self.rect(mid - 2, y + row, 4, 1, accent + 15);
                        }
                    }
                    if gap == 0 {
                        break;
                    }
                }
                if row > length / 2 - 2 {
                    let housing = barrel / 2 + gap / 2 + taper + 3;
                    let t = row - length / 2;
                    self.rect(center - housing - 2, y + row, housing * 2 + 4, 1, 0);
                    if t >= 0 {
                        self.rect(
                            center - housing,
                            y + row,
                            housing * 2,
                            1,
                            if t < 3 { STEEL + 12 } else { DECK + 4 },
                        );
                        for edge in [-housing, housing - 4] {
                            self.rect(
                                center + edge,
                                y + row,
                                4,
                                1,
                                if t % 10 < 7 { accent + 10 } else { 1 },
                            );
                        }
                        if t >= 5 {
                            self.rect(center - 9, y + row, 18, 1, 0);
                            if (8..=12).contains(&t) {
                                self.rect(center - 6, y + row, 12, 1, accent + 15);
                            }
                        }
                    }
                }
            }
        }
        self.reticle(state.combat.hit > 0);
    }

    fn blade(&mut self, sway: i32, bob: i32, flash: i32) {
        for y in 46..180 {
            let x = 218 + sway + (150 - y) * (5 - flash * 2) / 9;
            let (width, edge, fill) = match y {
                46..=123 => ((y - 44).min(8), MINT + 14, WHITE + 15),
                124..=134 => (23, 0, STEEL + 11),
                _ => (13, 0, DECK + if y % 10 < 3 { 10 } else { 5 }),
            };
            self.rect(x - width, y + bob, width * 2, 1, edge);
            self.rect(x - width / 2, y + bob, width, 1, fill);
        }
    }

    fn flare(&mut self, x: i32, y: i32, accent: u8, flash: i32) {
        let radius = 12 + flash * 2;
        for i in -radius..=radius {
            let width = if i.abs() < 4 {
                radius
            } else {
                (radius - i.abs()) / 2
            };
            self.rect(x - width, y + i, width * 2, 1, accent + 15);
            self.rect(x - width / 2, y + i, width, 1, WHITE + 15);
        }
    }

    fn reticle(&mut self, hit: bool) {
        let cx = W as i32 / 2;
        let color = if hit { GOLD + 15 } else { WHITE + 15 };
        for (x, y, w, h) in [
            (-14, -1, 6, 3),
            (8, -1, 6, 3),
            (-1, -14, 3, 6),
            (-1, 8, 3, 6),
        ] {
            self.rect(cx + x - 1, 88 + y - 1, w + 2, h + 2, 0);
            self.rect(cx + x, 88 + y, w, h, color);
        }
        if hit {
            for dx in [-10, 7] {
                for dy in [-10, 7] {
                    self.rect(cx + dx, 88 + dy, 4, 4, color);
                }
            }
        }
    }
}
