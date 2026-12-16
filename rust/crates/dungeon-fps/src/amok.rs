// SPDX-License-Identifier: GPL-3.0-or-later
//! Bounded Rust target policy and perception cache for Rage.

use crate::controller::{GridCollision, Vec2};
use crate::ray::{AimRay, Vec3};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Amok {
    seconds: f32,
    retarget_in: f32,
    rival: Option<u64>,
}

impl Amok {
    pub(crate) fn apply(&mut self) {
        self.seconds = self.seconds.max(5.0);
        self.retarget_in = 0.0;
    }

    pub(crate) fn advance(&mut self, delta: f32) {
        if delta.is_finite() && delta > 0.0 {
            self.seconds = (self.seconds - delta).max(0.0);
            self.retarget_in = (self.retarget_in - delta).max(0.0);
        }
    }

    pub(crate) fn active(self) -> bool {
        self.seconds > 0.0
    }

    /// Search the roster at 8 Hz while keeping per-tick visibility for the
    /// cached rival. An obstruction cancels the attack rather than becoming
    /// a stale through-wall target.
    pub(crate) fn choose(
        &mut self,
        source: Candidate,
        sight_range: f32,
        candidates: &[Candidate],
        collision: GridCollision<'_>,
    ) -> Option<Candidate> {
        if !self.active() {
            return None;
        }
        if self.retarget_in <= 0.0 {
            self.retarget_in = 0.125;
            let rival = target(source, sight_range, candidates, collision);
            self.rival = rival.map(|entry| entry.id);
            return rival;
        }
        let cached = *candidates
            .iter()
            .find(|entry| Some(entry.id) == self.rival)?;
        target(source, sight_range, &[cached], collision)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Candidate {
    pub id: u64,
    pub position: Vec2,
    pub alive: bool,
}

/// Pick the nearest unobstructed living opponent, with stable ID tie-breaking.
/// Use actual elevations to avoid switching across a solid landing or wall.
pub(crate) fn target(
    source: Candidate,
    sight_range: f32,
    candidates: &[Candidate],
    collision: GridCollision<'_>,
) -> Option<Candidate> {
    if !source.alive || !sight_range.is_finite() || sight_range <= 0.0 {
        return None;
    }
    let origin = Vec3::new(
        source.position.x,
        source.position.y,
        collision
            .floor_height_at(source.position)
            .unwrap_or_default()
            + 0.8,
    );
    candidates
        .iter()
        .copied()
        .filter(|c| c.alive && c.id != source.id)
        .filter_map(|c| {
            let delta = Vec3::new(
                c.position.x - origin.x,
                c.position.y - origin.y,
                collision.floor_height_at(c.position).unwrap_or_default() + 0.8 - origin.z,
            );
            let distance = (delta.x * delta.x + delta.y * delta.y + delta.z * delta.z).sqrt();
            (distance.is_finite()
                && distance > 0.0
                && distance <= sight_range
                && collision
                    .projectile_obstruction_distance(
                        AimRay {
                            origin,
                            direction: delta,
                        },
                        distance,
                    )
                    .is_none())
            .then_some((distance, c))
        })
        .min_by(|(a, x), (b, y)| a.total_cmp(b).then(x.id.cmp(&y.id)))
        .map(|(_, c)| c)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn actor(id: u64, x: f32, y: f32) -> Candidate {
        Candidate {
            id,
            position: Vec2::new(x, y),
            alive: true,
        }
    }

    #[test]
    fn timer_saturates_and_invalid_delta_does_not_extend_amok() {
        let mut amok = Amok::default();
        assert!(!amok.active());
        amok.apply();
        amok.advance(4.0);
        amok.advance(-2.0);
        amok.advance(f32::NAN);
        assert!(amok.active());
        amok.advance(1.0);
        assert!(!amok.active());
    }

    #[test]
    fn retarget_is_stable_and_respects_walls_life_and_range() {
        let mut solid = [false; 25];
        solid[2 * 5 + 2] = true;
        let grid = GridCollision::new(5, 5, &solid).unwrap();
        let source = actor(9, 1.5, 2.5);
        let behind_wall = actor(1, 3.5, 2.5);
        let up = actor(3, 1.5, 4.5);
        let down = actor(2, 1.5, 0.5);
        let dead = Candidate {
            alive: false,
            ..actor(0, 1.5, 1.5)
        };
        assert_eq!(
            target(source, 3.0, &[up, dead, down, behind_wall, source], grid),
            Some(down)
        );
        assert_eq!(
            target(source, 3.0, &[behind_wall, down, up, dead], grid),
            Some(down)
        );
        assert_eq!(target(source, 1.9, &[up, down, behind_wall], grid), None);
    }
}
