//! Player weapons and the machines guarding the relay.

use super::{Key, Map, Point, State, Weapon};

pub(super) struct Drone {
    pub hunter: bool,
    pub cooldown: u16,
    pub pos: Point,
    pub health: u8,
    pub flash: u8,
}

impl Drone {
    fn damage(&mut self, damage: u8) {
        self.health = self.health.saturating_sub(damage);
        self.flash = if self.health == 0 { 26 } else { 9 };
    }
}

pub(super) struct Shot {
    pub pos: Point,
    pub hostile: bool,
    velocity: Point,
}

#[derive(Default)]
pub(super) struct Combat {
    pub drones: Vec<Drone>,
    pub shots: Vec<Shot>,
    pub cooldown: u16,
    pub muzzle: u8,
    pub hit: u8,
    pub hurt: u8,
}

impl Combat {
    pub fn new(map: &Map) -> Self {
        let mut combat = Self::default();
        for (y, row) in map.0.iter().enumerate() {
            for (x, tile) in row.iter().enumerate() {
                if matches!(tile, b'o' | b'v') {
                    combat.drones.push(Drone {
                        hunter: *tile == b'v',
                        cooldown: 120,
                        pos: Point::center(x, y),
                        health: if *tile == b'v' { 75 } else { 60 },
                        flash: 0,
                    });
                }
            }
        }
        combat
    }

    fn beam(&mut self, map: &Map, pos: Point, angle: f32, power: u8) {
        let forward = Point::direction(angle);
        let target = self
            .drones
            .iter_mut()
            .filter(|drone| {
                let delta = drone.pos - pos;
                let depth = forward.dot(delta);
                drone.health > 0
                    && depth > 0.0
                    && forward.right().dot(delta).abs() <= 0.28 + depth * 0.025
                    && map.visible(pos, drone.pos)
            })
            .min_by(|a, b| {
                (a.pos - pos)
                    .dot(forward)
                    .total_cmp(&(b.pos - pos).dot(forward))
            });
        if let Some(drone) = target {
            drone.damage(power);
            self.hit = 12;
        }
    }

    // Cosine of the half-angle controls the spread. A threshold of -1
    // makes a circular blast, still blocked by walls and closed doors.
    fn sweep(&mut self, map: &Map, origin: Point, forward: Point, cosine: f32, range: f32) {
        for drone in &mut self.drones {
            let delta = drone.pos - origin;
            let distance = delta.length();
            if drone.health > 0
                && distance <= range
                && forward.dot(delta) >= distance * cosine
                && map.visible(origin, drone.pos)
            {
                drone.damage(90);
                self.hit = 12;
            }
        }
    }
}

impl State {
    pub(super) fn fire(&mut self) {
        if self.combat.cooldown > 0 {
            return;
        }
        // Shared cells per shot and recovery in 10 ms steps.
        let (cost, recovery) = match self.weapon {
            Weapon::Blade => (0, 36),
            Weapon::Pulse => (0, 28),
            Weapon::Split => (3, 55),
            Weapon::Auto => (1, 8),
            Weapon::Rail => (5, 70),
            Weapon::Nova => (6, 65),
            Weapon::Storm => (12, 95),
        };
        if self.ammo < cost {
            self.notice = Some(("USE SLOT 2", 80));
            return;
        }
        self.ammo -= cost;
        let combat = &mut self.combat;
        combat.cooldown = recovery;
        combat.muzzle = 9;
        let forward = Point::direction(self.angle);
        match self.weapon {
            Weapon::Blade => combat.sweep(&self.map, self.pos, forward, 0.55, 1.35),
            Weapon::Pulse => combat.beam(&self.map, self.pos, self.angle, 32),
            Weapon::Auto => combat.beam(&self.map, self.pos, self.angle, 14),
            Weapon::Split => {
                for i in -2..=2 {
                    combat.beam(&self.map, self.pos, self.angle + i as f32 * 0.10, 22);
                }
            }
            Weapon::Rail => combat.sweep(&self.map, self.pos, forward, 0.995, 24.0),
            Weapon::Nova => combat.shots.push(Shot {
                pos: self.pos,
                hostile: false,
                velocity: forward * 0.08,
            }),
            Weapon::Storm => combat.sweep(&self.map, self.pos, forward, 0.6, 7.0),
        }
    }

    pub(super) fn advance_drones(&mut self) {
        for drone in &mut self.combat.drones {
            if drone.health == 0 || !self.map.visible(drone.pos, self.pos) {
                continue;
            }
            drone.cooldown = drone.cooldown.saturating_sub(1);
            let delta = self.pos - drone.pos;
            let distance = delta.length();
            if drone.hunter && distance > 0.7 {
                drone.pos = self.map.slide(drone.pos, delta * (0.011 / distance));
            } else if drone.cooldown == 0 {
                if drone.hunter || distance < 0.3 {
                    self.health = self.health.saturating_sub(15);
                    self.combat.hurt = 22;
                    drone.cooldown = 105;
                } else {
                    // Fire along the current sightline. The bolt never homes.
                    self.combat.shots.push(Shot {
                        pos: drone.pos,
                        hostile: true,
                        velocity: delta * (0.033 / distance),
                    });
                    drone.cooldown = 180;
                }
            }
        }
    }

    pub(super) fn advance_weapons(&mut self) {
        let combat = &mut self.combat;
        combat.cooldown = combat.cooldown.saturating_sub(1);
        combat.muzzle = combat.muzzle.saturating_sub(1);
        combat.hit = combat.hit.saturating_sub(1);
        combat.hurt = combat.hurt.saturating_sub(1);
        for drone in &mut combat.drones {
            drone.flash = drone.flash.saturating_sub(1);
        }
        let mut i = 0;
        while i < combat.shots.len() {
            let shot = &mut combat.shots[i];
            let next = shot.pos + shot.velocity;
            let blocked = !self.map.visible(shot.pos, next);
            let contact = if shot.hostile {
                (self.pos - next).length() < 0.25
            } else {
                combat
                    .drones
                    .iter()
                    .any(|d| d.health > 0 && (d.pos - next).length() < 0.32)
            };
            if blocked || contact {
                let shot = combat.shots.swap_remove(i);
                if !shot.hostile {
                    combat.sweep(&self.map, shot.pos, Point::direction(0.0), -1.0, 1.85);
                } else if !blocked && contact {
                    self.health = self.health.saturating_sub(12);
                    combat.hurt = 22;
                }
            } else {
                shot.pos = next;
                i += 1;
            }
        }
        if self.held[usize::from(Key::FIRE.0)] {
            self.fire();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::{Key, KeyEvent};

    fn arena(weapon: Weapon, targets: &[(f32, f32)]) -> State {
        let mut state = State {
            weapon,
            ..State::default()
        };
        state.combat.drones = targets
            .iter()
            .map(|&(x, y)| Drone {
                hunter: false,
                cooldown: 120,
                pos: Point { x, y },
                health: 60,
                flash: 0,
            })
            .collect();
        state
    }

    fn fire(state: &mut State) {
        state.input(KeyEvent::Press(Key::FIRE));
        state.input(KeyEvent::Release(Key::FIRE));
    }

    #[test]
    fn weapon_targets_the_nearest_visible_drone_only_once_per_z() {
        let mut state = arena(Weapon::Pulse, &[(6.5, 6.5), (4.5, 6.5), (4.0, 7.5)]);
        let mut input = crate::input::Input::default();
        input.feed(b"z", std::time::Duration::ZERO);
        while let Some(e) = input.next_event() {
            state.input(e);
        }
        assert_eq!(state.combat.drones[1].health, 28);
        assert_eq!(state.combat.drones[0].health, 60);
        assert!(
            state.combat.drones[1].flash > 0 && state.combat.muzzle > 0 && state.combat.hit > 0
        );
        for _ in 0..27 {
            state.step();
        }
        assert_eq!(state.combat.drones[1].health, 28);
        state.step();
        assert_eq!(state.combat.drones[1].health, 0);
        state.input(KeyEvent::Release(Key::FIRE));
        for _ in 0..40 {
            state.step();
        }
        assert_eq!(state.combat.drones[0].health, 60);
        assert_eq!(state.combat.drones[2].health, 60);
        assert_eq!(state.ammo, 40);
    }

    #[test]
    fn weapon_melee_spread_and_piercing_have_distinct_reach() {
        let mut blade = arena(Weapon::Blade, &[(3.2, 6.9), (4.2, 6.5)]);
        fire(&mut blade);
        assert_eq!(blade.combat.drones[0].health, 0);
        assert_eq!(blade.combat.drones[1].health, 60);
        let mut split = arena(Weapon::Split, &[(4.5, 6.5), (6.5, 7.2)]);
        fire(&mut split);
        assert!(split.combat.drones.iter().all(|d| d.health < 60));
        assert_eq!(split.ammo, 37);
        let mut rail = arena(Weapon::Rail, &[(4.5, 6.5), (6.5, 6.5), (9.5, 6.5)]);
        fire(&mut rail);
        assert_eq!(rail.combat.drones[0].health, 0);
        assert_eq!(rail.combat.drones[1].health, 0);
        assert_eq!(
            rail.combat.drones[2].health, 60,
            "closed door blocks the beam"
        );
        assert_eq!(rail.ammo, 35);
    }

    #[test]
    fn weapon_auto_obeys_cooldown_and_cannot_spend_more_cells_than_available() {
        let mut state = arena(Weapon::Auto, &[(4.5, 6.5)]);
        state.ammo = 2;
        state.input(KeyEvent::Press(Key::FIRE));
        assert_eq!(state.ammo, 1);
        for _ in 0..7 {
            state.step();
        }
        assert_eq!(state.ammo, 1);
        state.step();
        assert_eq!(state.ammo, 0);
        let health = state.combat.drones[0].health;
        assert!(health > 0 && health < 60);
        for _ in 0..30 {
            state.step();
        }
        assert_eq!(state.combat.drones[0].health, health);
        assert_eq!(state.ammo, 0);
        assert!(state.notice.is_some());
    }

    #[test]
    fn weapon_storm_hits_a_visible_cone_and_nova_blast_waits_for_impact() {
        let targets = [(5.5, 6.5), (5.5, 7.5), (9.5, 6.5), (1.5, 6.5)];
        let mut storm = arena(Weapon::Storm, &targets);
        fire(&mut storm);
        assert_eq!(
            storm
                .combat
                .drones
                .iter()
                .map(|d| d.health)
                .collect::<Vec<_>>(),
            [0, 0, 60, 60]
        );
        assert_eq!(storm.ammo, 28);

        let mut nova = arena(Weapon::Nova, &targets);
        fire(&mut nova);
        assert_eq!(nova.combat.drones[0].health, 60);
        assert_eq!(nova.ammo, 34);
        for _ in 0..50 {
            nova.step();
        }
        assert_eq!(
            nova.combat
                .drones
                .iter()
                .map(|d| d.health)
                .collect::<Vec<_>>(),
            [0, 0, 60, 60]
        );
    }

    #[test]
    fn drone_sentry_waits_for_first_action_and_fires_dodgeable_bolts() {
        let mut state = arena(Weapon::Pulse, &[(6.5, 6.5)]);
        for _ in 0..400 {
            state.step();
        }
        assert!(state.combat.shots.is_empty());
        assert_eq!(state.health, 100);
        state.input(KeyEvent::Press(Key::USE));
        for _ in 0..120 {
            state.step();
        }
        assert_eq!(state.combat.shots.len(), 1);
        assert_eq!(state.health, 100, "the bolt takes time to arrive");
        state.input(KeyEvent::Press(Key(b'D')));
        for _ in 0..150 {
            state.step();
        }
        assert_eq!(state.health, 100);
    }

    #[test]
    fn drone_cannot_attack_through_the_closed_door_or_fire_after_death() {
        let mut state = arena(Weapon::Rail, &[(10.5, 6.5)]);
        state.input(KeyEvent::Press(Key::USE));
        state.combat.drones[0].cooldown = 0;
        for _ in 0..300 {
            state.step();
        }
        assert_eq!(state.health, 100);
        assert!(state.combat.shots.is_empty());
        state.map.0[6][8] = b'.';
        state.step();
        assert_eq!(state.combat.shots.len(), 1);
        state.combat.shots.clear();
        fire(&mut state);
        for _ in 0..400 {
            state.step();
        }
        assert_eq!(state.health, 100);
        assert!(state.combat.shots.is_empty());
    }

    #[test]
    fn drone_hunter_pursues_then_attacks_and_defeat_restarts_with_enter() {
        let mut state = arena(Weapon::Pulse, &[(4.5, 6.5)]);
        state.combat.drones[0].hunter = true;
        state.health = 5;
        state.input(KeyEvent::Press(Key::USE));
        for _ in 0..100 {
            state.step();
        }
        assert!(state.combat.drones[0].pos.x < 4.0);
        for _ in 0..100 {
            state.step();
        }
        assert_eq!(state.health, 0);
        assert_eq!(state.screen, crate::game::Screen::Lost);
        state.input(KeyEvent::Press(Key::ENTER));
        assert_eq!(state.screen, crate::game::Screen::Playing);
        assert_eq!(state.health, 100);
        assert_eq!(state.combat.drones.len(), 7);
        assert!(state.combat.shots.is_empty());
    }

    #[test]
    fn drone_projectile_stops_at_a_wall_even_on_an_exact_grid_boundary() {
        let mut state = arena(Weapon::Nova, &[(9.5, 6.5)]);
        state.pos.x = 7.92;
        fire(&mut state);
        state.step();
        assert!(state.combat.shots.is_empty());
        assert_eq!(state.combat.drones[0].health, 60);
    }
}
