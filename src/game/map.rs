//! Grid geometry shared by the camera, movement and weapons.

pub(super) const WIDTH: usize = 19;
pub(super) const HEIGHT: usize = 13;

// The outer hull is solid. @ is the starting position, facing east.
#[derive(Clone)]
pub(super) struct Map(pub [[u8; WIDTH]; HEIGHT]);

impl Default for Map {
    fn default() -> Self {
        Self([
            *b"###################",
            *b"#....!#...a...#...#",
            *b"#..v..D....o..D..h#",
            *b"#..%..#..%#%..#...#",
            *b"####D##.......##D##",
            *b"#....a..#...#.....#",
            *b"#.@...o.D.....o...E",
            *b"#....h..#...#.....#",
            *b"####D##.......##D##",
            *b"#.....#..%#%..#...#",
            *b"#..o..D..v....D..v#",
            *b"#....h#...a...#!..#",
            *b"###################",
        ])
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Point {
    pub x: f32,
    pub y: f32,
}

impl Point {
    pub fn center(x: usize, y: usize) -> Self {
        Self {
            x: x as f32 + 0.5,
            y: y as f32 + 0.5,
        }
    }

    pub fn dot(self, other: Self) -> f32 {
        self.x * other.x + self.y * other.y
    }

    pub fn length(self) -> f32 {
        self.dot(self).sqrt()
    }

    pub fn direction(angle: f32) -> Self {
        let (y, x) = angle.sin_cos();
        Self { x, y }
    }

    pub fn right(self) -> Self {
        Self {
            x: -self.y,
            y: self.x,
        }
    }
}

impl std::ops::Add for Point {
    type Output = Self;
    fn add(self, other: Self) -> Self {
        Self {
            x: self.x + other.x,
            y: self.y + other.y,
        }
    }
}

impl std::ops::Sub for Point {
    type Output = Self;
    fn sub(self, other: Self) -> Self {
        Self {
            x: self.x - other.x,
            y: self.y - other.y,
        }
    }
}

impl std::ops::Mul<f32> for Point {
    type Output = Self;
    fn mul(self, scale: f32) -> Self {
        Self {
            x: self.x * scale,
            y: self.y * scale,
        }
    }
}

pub(super) struct Hit {
    pub cell: (usize, usize),
    pub distance: f32,
    pub side: bool,
    pub u: f32,
}

pub(super) fn solid(tile: u8) -> bool {
    matches!(tile, b'#' | b'%' | b'D' | b'!' | b'*' | b'E')
}

impl Map {
    pub fn visible(&self, from: Point, to: Point) -> bool {
        // With the whole segment as a direction, its endpoint is at t = 1.
        from == to || self.cast(from, to - from).distance > 1.0
    }

    /// All movements are shorter than one collision radius. Resolve each
    /// axis separately so a diagonal approach can slide along a wall.
    pub fn slide(&self, mut from: Point, delta: Point) -> Point {
        const RADIUS: f32 = 0.19;
        let open = |x: f32, y: f32| {
            [-RADIUS, RADIUS].into_iter().all(|dx| {
                [-RADIUS, RADIUS]
                    .into_iter()
                    .all(|dy| !solid(self.0[(y + dy) as usize][(x + dx) as usize]))
            })
        };
        if open(from.x + delta.x, from.y) {
            from.x += delta.x;
        }
        if open(from.x, from.y + delta.y) {
            from.y += delta.y;
        }
        from
    }

    /// Step between grid crossings. The parameter is perpendicular depth
    /// for a camera ray and world distance for a unit-length ray.
    pub fn cast(&self, from: Point, ray: Point) -> Hit {
        fn axis(p: f32, v: f32) -> (isize, f32, f32) {
            let delta = v.recip().abs();
            if v < 0.0 {
                (-1, delta, p.fract() * delta)
            } else {
                (1, delta, (1.0 - p.fract()) * delta)
            }
        }

        let (mut x, mut y) = (from.x as usize, from.y as usize);
        let (sx, dx, mut tx) = axis(from.x, ray.x);
        let (sy, dy, mut ty) = axis(from.y, ray.y);
        // Every ray from a walkable cell must meet the sealed outer hull.
        loop {
            // At an exact corner either adjacent face can block the ray.
            // Always stepping in X first would allow one-way sightlines.
            let side = ty < tx || (ty == tx && solid(self.0[y.wrapping_add_signed(sy)][x]));
            let distance = tx.min(ty);
            if side {
                y = y.wrapping_add_signed(sy);
                ty += dy;
            } else {
                x = x.wrapping_add_signed(sx);
                tx += dx;
            }
            if solid(self.0[y][x]) {
                let point = from + ray * distance;
                return Hit {
                    cell: (x, y),
                    distance,
                    side,
                    u: if side { point.x } else { point.y }.fract(),
                };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camera_ray_stops_at_the_first_solid_face() {
        let map = Map::default();
        let eye = Point { x: 2.5, y: 6.5 };
        let hit = map.cast(eye, Point { x: 1.0, y: 0.0 });
        assert_eq!(hit.cell, (8, 6));
        assert_eq!(hit.distance, 5.5);
        assert!(!hit.side);
        assert_eq!(hit.u, 0.5);
        let left = map.cast(eye, Point { x: 0.0, y: -1.0 });
        assert_eq!(left.cell, (2, 4));
        assert_eq!(left.distance, 1.5);
        assert!(left.side);
        // An oblique camera ray reports depth along the camera axis.
        let angled = map.cast(eye, Point { x: 1.0, y: 0.5 });
        assert_eq!(angled.cell, (5, 8));
        assert_eq!(angled.distance, 3.0);
    }

    #[test]
    fn corner_sightline_is_blocked_from_either_direction() {
        let mut map = Map::default();
        let a = Point::center(1, 5);
        let b = Point::center(2, 6);
        assert!(map.visible(a, b) && map.visible(b, a));
        map.0[6][1] = b'#';
        assert!(!map.visible(a, b));
        assert!(!map.visible(b, a));
    }
}
