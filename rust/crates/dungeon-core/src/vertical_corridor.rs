// SPDX-License-Identifier: GPL-3.0-or-later
//! First campaign vertical slice: a walkable raised passage with two stairways.
//! Never changes terrain IDs, saved indices, campaign RNG or room connectivity.

use crate::terrain_height::{StairDirection, StairProfile};

const STEPS: u8 = 4;
const RISE: f32 = 0.15;
const TOP: f32 = STEPS as f32 * RISE;
const CEILING: f32 = 2.8;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Elevation {
    pub cell: usize,
    pub floor: f32,
    pub ceiling: f32,
    pub stairs: Option<StairProfile>,
}

fn mix(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

/// A rise/landing/descent inside a five- to nine-cell straight passage.
/// Every flank is a real wall, not a door, secret door, pit or prop. Flat
/// approach cells remain on both ends, and each step is below 0.22 m.
pub fn raised_corridor(
    seed: i64,
    depth: i32,
    width: usize,
    height: usize,
    tiles: &[i32],
) -> Option<Vec<Elevation>> {
    if !(1..=4).contains(&depth)
        || !(3..=256).contains(&width)
        || !(3..=256).contains(&height)
        || width.checked_mul(height)? != tiles.len()
    {
        return None;
    }
    let cell = |x: i32, y: i32| {
        if x < 0 || y < 0 || x >= width as i32 || y >= height as i32 {
            None
        } else {
            Some(y as usize * width + x as usize)
        }
    };
    let mut best = None;
    for middle in 0..tiles.len() {
        let (x, y) = ((middle % width) as i32, (middle / width) as i32);
        for (dx, dy) in [(1, 0), (0, 1)] {
            let fits = |half: i32| {
                (-half..=half).all(|offset| {
                    let (px, py) = (x + dx * offset, y + dy * offset);
                    let Some(at) = cell(px, py) else {
                        return false;
                    };
                    matches!(tiles[at], 1 | 14 | 20)
                        && [-1, 1].into_iter().all(|side| {
                            cell(px + dy * side, py + dx * side)
                                .is_some_and(|n| matches!(tiles[n], 4 | 12))
                        })
                })
            };
            let Some(half) = (2..=4).rev().find(|&half| fits(half)) else {
                continue;
            };
            let score =
                mix(seed as u64 ^ (depth as u64).rotate_left(32) ^ (middle as u64 * 2 + dy as u64));
            // Prefer a longer plateau, with seed-stable tie breaking.
            if best.map_or(true, |(length, rank, _, _, _)| {
                half > length || half == length && score < rank
            }) {
                best = Some((half, score, middle, dx, dy));
            }
        }
    }
    let (half, _, middle, dx, dy) = best?;
    let (x, y) = ((middle % width) as i32, (middle / width) as i32);
    let (up, down) = if dx != 0 {
        (StairDirection::PositiveX, StairDirection::NegativeX)
    } else {
        (StairDirection::PositiveY, StairDirection::NegativeY)
    };
    let stair = |cell, direction| Elevation {
        cell,
        floor: 0.0,
        ceiling: CEILING,
        stairs: Some(StairProfile {
            direction,
            step_count: STEPS,
            rise_per_step: RISE,
        }),
    };
    let edge = half - 1;
    let mut elevations = Vec::with_capacity((2 * edge + 1) as usize);
    for offset in -edge..=edge {
        let at = cell(x + dx * offset, y + dy * offset)?;
        elevations.push(if offset == -edge {
            stair(at, up)
        } else if offset == edge {
            stair(at, down)
        } else {
            Elevation {
                cell: at,
                floor: TOP,
                ceiling: CEILING,
                stairs: None,
            }
        });
    }
    Some(elevations)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain_height::HeightField;

    #[test]
    fn seeded_passage_has_continuous_walkable_treads_in_both_directions() {
        let mut tiles = vec![4; 7 * 5];
        for x in 1..=5 {
            tiles[2 * 7 + x] = 1;
        }
        let patch = raised_corridor(42, 1, 7, 5, &tiles).unwrap();
        assert_eq!(patch, raised_corridor(42, 1, 7, 5, &tiles).unwrap());
        let mut floors = vec![0.0; tiles.len()];
        let mut ceilings = vec![CEILING; tiles.len()];
        let mut stairs = vec![None; tiles.len()];
        for row in patch {
            floors[row.cell] = row.floor;
            ceilings[row.cell] = row.ceiling;
            stairs[row.cell] = row.stairs;
        }
        let field = HeightField::new(7, 5, floors, ceilings, stairs).unwrap();
        let mut prior = 0.0;
        for i in 0..=100 {
            let x = 1.5 + i as f32 * 0.04;
            let z = field.floor_at(x, 2.5).unwrap().height;
            assert!((z - prior).abs() <= 0.151);
            prior = z;
        }
        assert!((field.floor_at(3.5, 2.5).unwrap().height - TOP).abs() < 0.001);
        assert_eq!(prior, 0.0);
    }

    #[test]
    fn refuses_doorways_side_openings_pits_and_non_sewer_depths() {
        let mut tiles = vec![4; 7 * 5];
        for x in 1..=5 {
            tiles[2 * 7 + x] = 1;
        }
        assert!(raised_corridor(42, 0, 7, 5, &tiles).is_none());
        assert!(raised_corridor(42, 5, 7, 5, &tiles).is_none());
        for blocked in [0, 5, 6, 7, 8, 18, 29] {
            tiles[2 * 7 + 3] = blocked;
            assert!(raised_corridor(42, 1, 7, 5, &tiles).is_none());
        }
        tiles[2 * 7 + 3] = 1;
        tiles[7 + 3] = 1;
        assert!(raised_corridor(42, 1, 7, 5, &tiles).is_none());
        assert!(raised_corridor(42, 1, usize::MAX, 5, &tiles).is_none());
    }

    #[test]
    fn longer_passage_gets_five_cell_landing_and_two_flat_approaches() {
        let mut tiles = vec![4; 11 * 5];
        for x in 1..=9 {
            tiles[2 * 11 + x] = 1;
        }
        let patch = raised_corridor(42, 1, 11, 5, &tiles).unwrap();
        assert_eq!(patch.len(), 7);
        assert_eq!(patch[0].cell, 24);
        assert_eq!(patch[6].cell, 30);
        assert!(patch[1..6]
            .iter()
            .all(|row| row.floor == TOP && row.stairs.is_none()));
    }

    #[test]
    fn north_south_corridor_uses_matching_stair_directions() {
        let mut tiles = vec![4; 5 * 7];
        for y in 1..=5 {
            tiles[y * 5 + 2] = 1;
        }
        let patch = raised_corridor(42, 2, 5, 7, &tiles).unwrap();
        assert_eq!(
            patch[0].stairs.unwrap().direction,
            StairDirection::PositiveY
        );
        assert_eq!(
            patch[2].stairs.unwrap().direction,
            StairDirection::NegativeY
        );
        assert_eq!(patch[1].cell, 17);
    }
}
