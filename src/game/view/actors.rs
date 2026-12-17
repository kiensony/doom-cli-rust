//! Project indexed, transparent billboards in depth order.

use super::{
    CYAN, DECK, FOCAL, GOLD, H, HALF_WALL, HORIZON, MINT, ORANGE, Point, RED, STEEL, State, VIOLET,
    View, W, WHITE,
};

// Right halves, from the center of the object to its outer edge.
const SENTRY: &[&str] = &[
    ".............#",
    "...........#S#",
    "####......#SO#",
    "WWWW##...#OOO#",
    "OOOOOO#..#OOo#",
    "OOOOOOO###Ro#",
    "oRRRROO#s#Ro#",
    "#####rR#ss###",
    "YYYY##r#ssSW#",
    "WWYYR#r#ssOO#",
    "WWYYR#r#s#OO#",
    "YYYY##r#s#Ro#",
    "#####rR###Ro#",
    "ssSSso#..#o#",
    "s#ss##..#S#",
    "#s##....#s#",
    "ss#.....##",
    "##",
];
const HUNTER: &[&str] = &[
    ".........#..#",
    ".......#S#.#V#",
    "......#VV##Vv#",
    ".....#VVV#Vv#",
    "####Svvv##v#",
    "SSSSVVV##Vv#",
    "svvvvV##Vv#",
    "###ss#s#VS#",
    "WCC##ss#Vv#",
    "CCCCC###s#V#",
    "vvCC#ss##s#V#",
    "ss##sv#..#vV#",
    "svvvv#..#SSv#",
    "#svv#...#Sv#",
    ".##V#...#v#",
    "..#V#..#W#",
    "..#S#..#S#",
    "...#...##",
];
const KIT: &[&str] = &[
    "####", "sss#", "#######", "WWWWWWW#", "MMWWWSS#", "MMWWWSS#", "MMMMWSS#", "MMMMWSS#",
    "MMWWWSS#", "MMWWWSS#", "SSSSSSs#", "#######",
];
const CELLS: &[&str] = &[
    ".###.###",
    ".SSS#SSS#",
    ".YYY#YYY#",
    "#########",
    "SSSSSSSS#",
    "sYYssYYs#",
    "sYYssYYs#",
    "sYYssYYs#",
    "sYYssYYs#",
    "soossOOs#",
    "#########",
    "SSSSSSSS#",
    "#########",
];

#[derive(Clone, Copy)]
enum Art {
    Drone {
        hunter: bool,
        flash: bool,
        warning: bool,
    },
    Medkit,
    Cells,
    Bolt(bool),
    Sparks(u8),
}

pub(super) struct Sprite {
    art: Art,
    depth: f32,
    center: f32,
    height: f32,
    width: f32,
}

impl View {
    pub(super) fn actors(&mut self, state: &State) {
        self.sprites.clear();
        let forward = Point::direction(state.angle);
        let mut queue = |at: Point, art, size: f32, offset: f32| {
            let delta = at - state.pos;
            let depth = forward.dot(delta);
            if depth <= 0.05 {
                return;
            }
            let scale = FOCAL / depth.max(0.65);
            let center = W as f32 / 2.0 + FOCAL * forward.right().dot(delta) / depth;
            let width = size * scale;
            if center + width * 0.5 >= 0.0 && center - width * 0.5 < W as f32 {
                self.sprites.push(Sprite {
                    art,
                    depth,
                    center,
                    height: HORIZON + offset * scale,
                    width,
                });
            }
        };
        for (y, row) in state.map.0.iter().enumerate() {
            for (x, tile) in row.iter().enumerate() {
                let art = match tile {
                    b'h' => Art::Medkit,
                    b'a' => Art::Cells,
                    _ => continue,
                };
                queue(Point::center(x, y), art, 0.58, 0.56);
            }
        }
        for (i, d) in state.combat.drones.iter().enumerate() {
            let bob = ((state.ticks % 160) as f32 * std::f32::consts::TAU / 160.0 + i as f32).sin()
                * 0.055;
            if d.health > 0 {
                queue(
                    d.pos,
                    Art::Drone {
                        hunter: d.hunter,
                        flash: d.flash > 0,
                        warning: d.cooldown < 40,
                    },
                    1.08,
                    bob,
                );
            } else if d.flash > 0 {
                queue(d.pos, Art::Sparks(d.flash), 1.4, bob);
            }
        }
        for bolt in &state.combat.shots {
            queue(
                bolt.pos,
                Art::Bolt(bolt.hostile),
                if bolt.hostile { 0.24 } else { 0.35 },
                0.0,
            );
        }

        self.sprites
            .sort_unstable_by(|a, b| b.depth.total_cmp(&a.depth));
        for sprite in &self.sprites {
            sprite.paint(&mut self.pixels, &self.depth);
        }
    }
}

impl Sprite {
    fn paint(&self, pixels: &mut [u8], depth: &[f32; W]) {
        let size = self.width * 0.5;
        let bounds =
            |mid: f32, limit| ((mid - size) as usize)..(((mid + size).ceil() as usize).min(limit));
        for x in bounds(self.center, W) {
            if self.depth >= depth[x] {
                continue;
            }
            let u = (x as f32 + 0.5 - self.center) / size;
            if matches!(self.art, Art::Drone { .. } | Art::Medkit | Art::Cells) {
                let base = HORIZON + HALF_WALL / self.depth;
                let shadow = ((1.0 - u * u).max(0.0).sqrt() * size * 0.18) as usize;
                for y in (base as usize).saturating_sub(shadow)..(base as usize + shadow).min(H) {
                    pixels[y * W + x] = DECK + 1;
                }
            }
            for y in bounds(self.height, H) {
                let v = (y as f32 + 0.5 - self.height) / size;
                if let Some(color) = self.art.sample(u, v) {
                    pixels[y * W + x] = color;
                }
            }
        }
    }
}

impl Art {
    fn sample(self, u: f32, v: f32) -> Option<u8> {
        let (rows, radius) = match self {
            Art::Bolt(hostile) => {
                let radius = u * u + v * v;
                let band = if hostile { RED } else { CYAN };
                return match radius {
                    0.0..0.18 => Some(WHITE + 15),
                    0.18..0.48 => Some(if hostile { GOLD + 15 } else { CYAN + 15 }),
                    0.48..1.0 => Some(band + 11),
                    _ => None,
                };
            }
            Art::Sparks(time) => {
                let r = u.hypot(v);
                let t = f32::from(time) / 26.0;
                let streak = (u.atan2(v) * 6.0).sin().abs();
                if r < t * 0.33 {
                    return Some(WHITE + 15);
                }
                return (r < 1.0 - t * 0.35 && r > 0.75 - t && streak < t)
                    .then_some(if streak < 0.3 { GOLD + 15 } else { ORANGE + 15 });
            }
            Art::Drone { hunter, .. } => (if hunter { HUNTER } else { SENTRY }, 14.0),
            Art::Medkit => (KIT, 8.0),
            Art::Cells => (CELLS, 9.0),
        };
        let row = (v * radius + rows.len() as f32 * 0.5).floor();
        if row < 0.0 {
            return None;
        }
        let symbol = *rows
            .get(row as usize)?
            .as_bytes()
            .get((u.abs() * radius) as usize)?;
        let color = match symbol {
            b'#' => 0,
            b's' => STEEL + 5,
            b'S' => STEEL + 12,
            b'W' => WHITE + 15,
            b'G' | b'Y' => GOLD + 15,
            b'M' => MINT + 15,
            b'V' => VIOLET + 15,
            b'v' => VIOLET + 7,
            b'O' => ORANGE + 15,
            b'o' => ORANGE + 8,
            b'r' => RED + 6,
            b'R' => RED + 15,
            b'C' => CYAN + 15,
            _ => return None,
        };
        match self {
            Art::Drone { flash: true, .. } if color != 0 => Some(WHITE + 15),
            Art::Drone { warning: true, .. } if symbol == b'Y' => Some(RED + 15),
            _ => Some(color),
        }
    }
}
