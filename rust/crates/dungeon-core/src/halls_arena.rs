// SPDX-License-Identifier: GPL-3.0-or-later
// Arena terrain generation adapted from Shattered Pixel Dungeon HallsBossLevel.java.
// Copyright (C) 2012-2015 Oleg Dolya
// Copyright (C) 2014-2026 Evan Debenham

//! Complete deterministic Halls boss arena terrain pass. Keep authored
//! transitions and visual objects in the platform adapter.

use crate::{patch::PatchBuffers, rng::JavaRandom};

pub const WIDTH: usize = 32;
pub const HEIGHT: usize = 32;
pub const CELLS: usize = WIDTH * HEIGHT;
const CHASM: i32 = 0;
const EMPTY: i32 = 1;
const WALL: i32 = 4;
const ENTRANCE: i32 = 7;
const WALL_DECO: i32 = 12;
const EMPTY_SP: i32 = 14;
const EMPTY_DECO: i32 = 20;
const STATUE: i32 = 25;
const WATER: i32 = 29;
const REGION_DECO: i32 = 33;
const REGION_DECO_ALT: i32 = 34;

const ROOM_LEFT: usize = 12;
const ROOM_RIGHT: usize = 20;
const ROOM_TOP: usize = 8;
const ROOM_BOTTOM: usize = 16;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ArenaTransitions {
    pub entrance: usize,
    pub exit: usize,
}

fn fill(map: &mut [i32], x: usize, y: usize, w: usize, h: usize, terrain: i32) {
    for row in map.chunks_exact_mut(WIDTH).skip(y).take(h) {
        row[x..x + w].fill(terrain);
    }
}

/// Generate the same terrain and preliminary passability map as the Java
/// build method. The supplied flags are the live mutable Terrain.flags table.
/// The caller runs the existing native PathFinder after constructing transitions,
/// preserving its globally observable distance-map state.
pub fn generate(
    map: &mut [i32],
    passable: &mut [u8],
    flags: &[i32],
    chasm: bool,
    patch: &mut PatchBuffers,
    rng: &mut JavaRandom,
) -> Option<ArenaTransitions> {
    if map.len() != CELLS || passable.len() != CELLS || flags.len() <= REGION_DECO_ALT as usize {
        return None;
    }
    patch.reserve(CELLS).ok()?;
    map.fill(if chasm { CHASM } else { WALL });
    let mut entrance = 0;
    for i in 0..5 {
        let (top_min, top_max, bottom_min, bottom_max) = match i {
            0 | 4 => (ROOM_TOP - 1, ROOM_TOP + 3, ROOM_BOTTOM + 2, ROOM_BOTTOM + 6),
            1 | 3 => (
                ROOM_TOP - 5,
                ROOM_TOP - 1,
                ROOM_BOTTOM + 6,
                ROOM_BOTTOM + 10,
            ),
            _ => (
                ROOM_TOP - 6,
                ROOM_TOP - 3,
                ROOM_BOTTOM + 8,
                ROOM_BOTTOM + 12,
            ),
        };
        let top = top_min + rng.next_i32_bound((top_max - top_min + 1) as i32) as usize;
        let bottom = bottom_min + rng.next_i32_bound((bottom_max - bottom_min + 1) as i32) as usize;
        fill(map, 4 + i * 5, top, 5, bottom - top + 1, EMPTY);
        if i == 2 {
            entrance = 6 + i * 5 + (bottom - 1) * WIDTH;
        }
    }
    let exit = WIDTH / 2 + (ROOM_TOP + 1) * WIDTH;
    let boss = exit + 3 * WIDTH;

    let mask = patch.generate(WIDTH, HEIGHT, 0.20, 0, true, rng).ok()?;
    for (i, tile) in map.iter_mut().enumerate() {
        if *tile == EMPTY && mask[i] != 0 {
            let distance = (i % WIDTH)
                .abs_diff(boss % WIDTH)
                .max((i / WIDTH).abs_diff(boss / WIDTH));
            *tile = if distance + rng.next_i32_bound(5) as usize >= 10 {
                REGION_DECO
            } else {
                STATUE
            };
        }
    }
    map[entrance] = ENTRANCE;
    fill(map, ROOM_LEFT - 1, ROOM_TOP - 1, 11, 11, EMPTY);
    let mask = patch.generate(WIDTH, HEIGHT, 0.30, 3, true, rng).ok()?;
    for (tile, &wet) in map.iter_mut().zip(mask.iter()) {
        if matches!(*tile, EMPTY | STATUE | REGION_DECO) && wet != 0 {
            *tile = WATER;
        }
    }
    for tile in map.iter_mut() {
        if *tile == EMPTY && rng.next_i32_bound(4) == 0 {
            *tile = EMPTY_DECO;
        }
    }
    fill(map, ROOM_LEFT, ROOM_TOP, 9, 9, EMPTY_SP);
    fill(map, ROOM_LEFT, ROOM_TOP, 9, 2, WALL_DECO);
    fill(map, ROOM_LEFT, ROOM_BOTTOM - 1, 2, 2, WALL_DECO);
    fill(map, ROOM_RIGHT - 1, ROOM_BOTTOM - 1, 2, 2, WALL_DECO);
    fill(map, ROOM_LEFT + 3, ROOM_TOP + 2, 3, 4, EMPTY);
    for (tile, pass) in map.iter_mut().zip(passable) {
        if *tile == REGION_DECO && rng.next_i32_bound(2) == 0 {
            *tile = REGION_DECO_ALT;
        }
        *pass = u8::from(flags[*tile as usize] & 1 != 0);
    }
    Some(ArenaTransitions { entrance, exit })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arena_invariants_and_replay() {
        let mut map = [0; CELLS];
        let mut passable = [0; CELLS];
        let mut patch = PatchBuffers::default();
        let mut flags = [0; 256];
        for tile in [EMPTY, ENTRANCE, EMPTY_SP, EMPTY_DECO, WATER] {
            flags[tile as usize] = 1;
        }
        for seed in 0..200 {
            let mut rng = JavaRandom::new(seed);
            let transitions = generate(
                &mut map,
                &mut passable,
                &flags,
                seed % 2 != 0,
                &mut patch,
                &mut rng,
            )
            .unwrap();
            assert_eq!(transitions.exit, 304);
            assert_eq!(transitions.entrance % WIDTH, 16);
            assert!((23..=27).contains(&(transitions.entrance / WIDTH)));
            assert_eq!(map[transitions.entrance], ENTRANCE);
            assert_eq!(map[transitions.exit], WALL_DECO);
            assert!(map
                .iter()
                .zip(passable)
                .all(|(&tile, p)| p == u8::from(flags[tile as usize] & 1 != 0)));
            let before = map;
            let tail = rng.next_f32().to_bits();
            let mut replay = JavaRandom::new(seed);
            assert_eq!(
                generate(
                    &mut map,
                    &mut passable,
                    &flags,
                    seed % 2 != 0,
                    &mut patch,
                    &mut replay
                ),
                Some(transitions)
            );
            assert_eq!(map, before);
            assert_eq!(replay.next_f32().to_bits(), tail);
        }
    }

    #[test]
    fn invalid_buffer_leaves_state_and_rng_untouched() {
        let mut map = [54; CELLS];
        let mut passable = [9; CELLS];
        let mut rng = JavaRandom::new(23);
        let mut replay = JavaRandom::new(23);
        assert!(generate(
            &mut map,
            &mut passable,
            &[0; 10],
            false,
            &mut PatchBuffers::default(),
            &mut rng
        )
        .is_none());
        assert_eq!(map, [54; CELLS]);
        assert_eq!(passable, [9; CELLS]);
        assert_eq!(rng.next_f32().to_bits(), replay.next_f32().to_bits());
    }
}
