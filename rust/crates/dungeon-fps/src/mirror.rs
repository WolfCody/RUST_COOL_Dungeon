// SPDX-License-Identifier: GPL-3.0-or-later
//! Bounded roster of independently simulated one-hit Mirror Image allies.

use crate::amok::{self, Candidate};
use crate::controller::{GridCollision, Vec2};

pub(crate) const COUNT: usize = 2;
pub(crate) const RADIUS: f32 = 0.29;
const REACH: f32 = 0.95;
const BASE_ID: u64 = u64::MAX - COUNT as u64 + 1;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Image {
    pub(crate) position: Vec2,
    pub(crate) revealed: bool,
    cooldown: f32,
    retarget_in: f32,
    target_id: Option<u64>,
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
            images[slot] = Some(Image {
                position,
                revealed: false,
                cooldown: 0.0,
                retarget_in: 0.0,
                target_id: None,
            });
        }
    }
}

pub(crate) fn overlaps(a: Vec2, b: Vec2) -> bool {
    Vec2::new(a.x - b.x, a.y - b.y).length() < RADIUS * 2.0
}

impl Image {
    pub(crate) fn tick(
        &mut self,
        index: usize,
        delta: f32,
        candidates: &[Candidate],
        collision: GridCollision<'_>,
        mut vacant: impl FnMut(Vec2) -> bool,
    ) -> Option<u64> {
        self.cooldown = (self.cooldown - delta).max(0.0);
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
            target?
        } else {
            let target = candidates
                .iter()
                .find(|candidate| Some(candidate.id) == self.target_id)?;
            amok::target(source, 8.0, std::slice::from_ref(target), collision)?
        };
        let direction = Vec2::new(
            target.position.x - self.position.x,
            target.position.y - self.position.y,
        );
        let distance = direction.length();
        if distance <= REACH {
            if self.cooldown > 0.0 {
                return None;
            }
            self.cooldown = 1.0;
            self.revealed = true;
            return Some(target.id);
        }
        let scale = (delta * 2.5).min(distance - REACH) / distance;
        let next = Vec2::new(
            self.position.x + direction.x * scale,
            self.position.y + direction.y * scale,
        );
        if collision.safe_mirror_position(next, self.position, RADIUS) && vacant(next) {
            self.position = next;
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(image.tick(0, 0.01, &nearby, grid, |_| true), Some(1));
        assert!(image.revealed);
        assert_eq!(image.tick(0, 0.01, &nearby, grid, |_| true), None);
    }
}
