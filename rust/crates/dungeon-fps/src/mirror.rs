// SPDX-License-Identifier: GPL-3.0-or-later
//! Bounded roster of independently simulated one-hit Mirror Image allies.

use crate::amok::{self, Candidate};
use crate::controller::{GridCollision, Vec2};

pub(crate) const COUNT: usize = 2;
pub(crate) const PRISM: usize = COUNT;
pub(crate) const SLOTS: usize = COUNT + 1;
pub(crate) const RADIUS: f32 = 0.29;
const REACH: f32 = 0.98;
const WALK_SPEED: f32 = 2.5;
const ATTACK_POSE: f32 = 4.0 / 15.0;
const FOLLOW_DISTANCE: f32 = 2.25;
const BASE_ID: u64 = u64::MAX - SLOTS as u64 + 1;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Image {
    pub(crate) position: Vec2,
    pub(crate) revealed: bool,
    cooldown: f32,
    retarget_in: f32,
    target_id: Option<u64>,
    last_seen: Option<(Vec2, f32)>,
    waypoint: Option<Vec2>,
    route_delay: f32,
    yaw: f32,
    walk_time: f32,
    attack_time: f32,
    moving: bool,
}

pub(crate) fn id(index: usize) -> u64 {
    BASE_ID + index as u64
}

pub(crate) fn slot(id: u64) -> Option<usize> {
    (id >= BASE_ID).then(|| (id - BASE_ID) as usize)
}

pub(crate) fn spawn(
    origin: Vec2,
    collision: GridCollision<'_>,
    mut seed: u64,
    mut vacant: impl FnMut(Vec2) -> bool,
    images: &mut [Option<Image>; COUNT],
) {
    let base = Vec2::new(origin.x.floor() + 0.5, origin.y.floor() + 0.5);
    let mut offsets = [
        (0., -1.),
        (1., -1.),
        (1., 0.),
        (1., 1.),
        (0., 1.),
        (-1., 1.),
        (-1., 0.),
        (-1., -1.),
    ];
    for i in 0..offsets.len() {
        let Some(slot) = images.iter().position(Option::is_none) else {
            break;
        };
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        let j = i + ((seed >> 32) as usize) % (offsets.len() - i);
        offsets.swap(i, j);
        let position = Vec2::new(base.x + offsets[i].0, base.y + offsets[i].1);
        if collision.safe_mirror_position(position, origin, RADIUS)
            && vacant(position)
            && images
                .iter()
                .flatten()
                .all(|image| !overlaps(position, image.position))
        {
            images[slot] = Some(Image::new(position, false));
        }
    }
}

impl Image {
    pub(crate) fn new(position: Vec2, revealed: bool) -> Self {
        Self {
            position,
            revealed,
            cooldown: 0.0,
            retarget_in: 0.0,
            target_id: None,
            last_seen: None,
            waypoint: None,
            route_delay: 0.0,
            yaw: 0.0,
            walk_time: 0.0,
            attack_time: 0.0,
            moving: false,
        }
    }
}

pub(crate) fn overlaps(a: Vec2, b: Vec2) -> bool {
    Vec2::new(a.x - b.x, a.y - b.y).length() < RADIUS * 2.0
}

fn distance(a: Vec2, b: Vec2) -> f32 {
    Vec2::new(a.x - b.x, a.y - b.y).length()
}

// At most 121 cells, only on blocked pursuit and at most four plans/sec per
// copy. Search progress toward the goal rather than requiring it to fit the
// window. Collision and dynamic actor occupancy still gate every real step.
fn detour(
    from: Vec2,
    goal: Vec2,
    collision: GridCollision<'_>,
    vacant: &mut impl FnMut(Vec2) -> bool,
) -> Option<Vec2> {
    const N: usize = 11;
    let base = Vec2::new(from.x.floor() + 0.5, from.y.floor() + 0.5);
    let point = |i: usize| {
        Vec2::new(
            base.x + (i % N) as f32 - (N / 2) as f32,
            base.y + (i / N) as f32 - (N / 2) as f32,
        )
    };
    let start = N * (N / 2) + N / 2;
    let mut first = [usize::MAX; N * N];
    let mut queue = [0; N * N];
    let (mut read, mut write) = (0, 1);
    queue[0] = start;
    first[start] = start;
    let mut best = (distance(from, goal), None);
    while read < write {
        let here = queue[read];
        read += 1;
        let pos = if here == start { from } else { point(here) };
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let x = (here % N) as i32 + dx;
            let y = (here / N) as i32 + dy;
            if !(0..N as i32).contains(&x) || !(0..N as i32).contains(&y) {
                continue;
            }
            let next = y as usize * N + x as usize;
            let end = point(next);
            if first[next] != usize::MAX || !collision.mirror_step(pos, end, RADIUS) || !vacant(end)
            {
                continue;
            }
            first[next] = if here == start { next } else { first[here] };
            queue[write] = next;
            write += 1;
            let score = distance(end, goal);
            if score < best.0 {
                best = (score, Some(point(first[next])));
            }
        }
    }
    best.1
}

impl Image {
    pub(crate) fn pose(self) -> (f32, f32) {
        let animation = if self.attack_time > 0.0 {
            ATTACK_POSE - self.attack_time + 0.001
        } else if self.moving {
            -(self.walk_time + 0.001)
        } else {
            0.0
        };
        (self.yaw, animation)
    }

    pub(crate) fn tick(
        &mut self,
        index: usize,
        delta: f32,
        owner: Vec2,
        candidates: &[Candidate],
        collision: GridCollision<'_>,
        mut vacant: impl FnMut(Vec2) -> bool,
    ) -> Option<u64> {
        self.moving = false;
        self.cooldown = (self.cooldown - delta).max(0.0);
        self.attack_time = (self.attack_time - delta).max(0.0);
        self.route_delay -= delta;
        let source = Candidate {
            id: id(index),
            position: self.position,
            alive: true,
        };
        self.retarget_in -= delta;
        let target = if self.retarget_in <= 0.0 {
            self.retarget_in = 0.125;
            let target = amok::target(source, 8.0, candidates, collision);
            self.target_id = target.map(|candidate| candidate.id);
            target
        } else {
            candidates
                .iter()
                .find(|c| Some(c.id) == self.target_id)
                .and_then(|c| amok::target(source, 8.0, std::slice::from_ref(c), collision))
        };

        self.last_seen = match (target, self.last_seen) {
            (Some(target), _) => Some((target.position, 2.0)),
            (None, Some((point, time)))
                if time > delta && distance(self.position, point) > 0.26 =>
            {
                Some((point, time - delta))
            }
            _ => None,
        };

        if let Some(target) = target {
            if distance(target.position, self.position) <= REACH
                && collision
                    .floor_height_at(target.position)
                    .zip(collision.floor_height_at(self.position))
                    .map_or(true, |(a, b)| (a - b).abs() < 0.65)
            {
                self.yaw = (target.position.x - self.position.x)
                    .atan2(target.position.y - self.position.y);
                if self.cooldown == 0.0 {
                    self.cooldown = 1.0;
                    self.attack_time = ATTACK_POSE;
                    self.revealed = true;
                    return Some(target.id);
                }
                return None;
            }
        }

        let (goal, stop) = if let Some(target) = target {
            (target.position, REACH - 0.01)
        } else if let Some((point, _)) = self.last_seen {
            (point, 0.2)
        } else {
            (owner, FOLLOW_DISTANCE)
        };
        if distance(self.position, goal) <= stop || self.attack_time > 0.0 {
            return None;
        }
        let mut allowed = |from, to| collision.mirror_step(from, to, RADIUS) && vacant(to);
        let direct = step_toward(self.position, goal, delta, stop);
        let next = if self.waypoint.is_none() && allowed(self.position, direct) {
            self.waypoint = None;
            Some(direct)
        } else {
            if self
                .waypoint
                .is_some_and(|p| distance(self.position, p) < 0.06)
            {
                self.waypoint = None;
                self.route_delay = 0.0;
            }
            if self.waypoint.is_none() && self.route_delay <= 0.0 {
                self.route_delay = 0.25;
                self.waypoint = detour(self.position, goal, collision, &mut vacant);
            }
            self.waypoint
                .map(|p| step_toward(self.position, p, delta, 0.0))
                .filter(|p| collision.mirror_step(self.position, *p, RADIUS) && vacant(*p))
        };
        if let Some(next) = next.filter(|p| *p != self.position) {
            self.yaw = (next.x - self.position.x).atan2(next.y - self.position.y);
            self.position = next;
            self.moving = true;
            self.walk_time = (self.walk_time + delta) % (6.0 / 20.0);
        } else if self.route_delay <= 0.0 {
            self.waypoint = None;
        }
        None
    }
}

fn step_toward(from: Vec2, goal: Vec2, delta: f32, stop: f32) -> Vec2 {
    let dist = distance(from, goal);
    if dist <= stop {
        return from;
    }
    let scale = (delta * WALK_SPEED).min(dist - stop) / dist;
    Vec2::new(
        from.x + (goal.x - from.x) * scale,
        from.y + (goal.y - from.y) * scale,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_regroup_around_wall_when_owner_moves_away() {
        let mut walls = [false; 12 * 12];
        for y in 3..8 {
            walls[y * 12 + 5] = true;
        }
        let grid = GridCollision::new(12, 12, &walls).unwrap();
        let origin = Vec2::new(3.5, 5.5);
        let owner = Vec2::new(8.5, 5.5);
        let mut copies = [None; COUNT];
        spawn(origin, grid, 19, |p| p == Vec2::new(4.5, 5.5), &mut copies);
        let mut image = copies[0].unwrap();
        for _ in 0..300 {
            assert_eq!(image.tick(0, 1.0 / 60.0, owner, &[], grid, |_| true), None);
            assert!(grid.can_occupy(image.position, RADIUS));
        }
        assert!(
            image.position.x > 6.0,
            "regroup failed: {:?}",
            image.position
        );
        assert!(distance(image.position, owner) < FOLLOW_DISTANCE + 0.05);
    }

    #[test]
    fn two_spawn_without_using_hero_or_occupied_cell_and_reveal_on_attack() {
        let grid = GridCollision::new(6, 6, &[false; 36]).unwrap();
        let origin = Vec2::new(2.5, 2.5);
        let excluded = Vec2::new(2.5, 3.5);
        let mut copies = [None; COUNT];
        spawn(origin, grid, 19, |p| p != excluded, &mut copies);
        let first = copies[0].unwrap();
        let other = copies[1].unwrap();
        assert!(!first.revealed && !other.revealed);
        assert_ne!(first.position, other.position);
        assert_ne!(first.position, origin);
        assert_ne!(other.position, origin);
        assert_ne!(first.position, excluded);
        assert_ne!(other.position, excluded);
        let mut image = first;
        let nearby = [Candidate {
            id: 1,
            position: Vec2::new(first.position.x + 0.45, first.position.y),
            alive: true,
        }];
        assert_eq!(
            image.tick(0, 0.01, origin, &nearby, grid, |_| true),
            Some(1)
        );
        assert!(image.revealed);
        assert_eq!(image.tick(0, 0.01, origin, &nearby, grid, |_| true), None);
    }
}
