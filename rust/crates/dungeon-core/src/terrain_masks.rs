// SPDX-License-Identifier: GPL-3.0-or-later
// Adapted from Level, SewerLevel and LastLevel (Oleg Dolya, 2012-2015,
// Evan Debenham, 2014-2026).
//! The campaign's collision, occlusion, hazard, clearance and discovery layers.
//! Blob callbacks run between decode and finish, on the live Java arrays.

use crate::grid::Grid;

pub const LAYERS: usize = 8;
const WALL: i32 = 4;
const WALL_DECO: i32 = 12;
const WATER: i32 = 29;
const REGION_DECO: i32 = 33;
const REGION_DECO_ALT: i32 = 34;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Floor {
    Regular,
    Sewer,
    Last { room_top: usize },
}

#[derive(Default)]
pub struct Masks {
    // Terrain.flags bit order. Keep the public Java buffers in this same order.
    pub layers: [Vec<u8>; LAYERS],
    pub open: Vec<u8>,
    pub discoverable: Vec<u8>,
    pub visited: Vec<u8>,
}

fn barrel(tile: i32) -> bool {
    matches!(tile, REGION_DECO | REGION_DECO_ALT)
}

fn lower_area(grid: Grid, room_top: usize) -> Option<usize> {
    grid.height()
        .checked_sub(room_top)?
        .checked_add(2)?
        .checked_mul(grid.width())
}

fn always_visited(grid: Grid, cell: usize) -> bool {
    (4..=12).contains(&(cell % grid.width())) && cell < grid.area() - grid.width()
}

#[derive(Debug, PartialEq, Eq)]
pub struct LastCell {
    pub wall: bool,
    pub discovery: Option<bool>,
}

pub fn last_cell(grid: Grid, room_top: usize, cell: usize, pit: bool) -> Option<LastCell> {
    let lower = lower_area(grid, room_top)?;
    if cell >= grid.area() {
        return None;
    }
    Some(LastCell {
        wall: pit || cell > lower,
        discovery: (cell > lower.checked_sub(grid.width())?).then(|| always_visited(grid, cell)),
    })
}

/// A single edit uses terrain identity for water and applies barrel flammability
/// before blob hooks. Full rebuilds apply the barrel rule after the hooks.
pub fn cell_flags(tile: i32, flags: i32, sewer: bool) -> i32 {
    let mut result = (flags & 0xbf) | (i32::from(tile == WATER) << 6);
    if sewer && barrel(tile) {
        result |= 4;
    }
    result
}

impl Masks {
    pub fn decode(&mut self, map: &[i32], table: &[i32]) -> Option<()> {
        for layer in &mut self.layers {
            layer.resize(map.len(), 0);
        }
        for (i, &tile) in map.iter().enumerate() {
            let flags = *table.get(tile as usize)?;
            for (bit, layer) in self.layers.iter_mut().enumerate() {
                layer[i] = ((flags >> bit) & 1) as u8;
            }
        }
        Some(())
    }

    pub fn finish(&mut self, grid: Grid, floor: Floor, map: &[i32]) -> Option<()> {
        let n = grid.area();
        let w = grid.width();
        let [pass, los, fire, _, solid, avoid, _, pit] = &mut self.layers;
        if [pass.len(), los.len(), solid.len(), avoid.len()]
            .iter()
            .any(|&len| len != n)
        {
            return None;
        }
        for i in 0..n {
            if i < w || i >= n - w || i % w == 0 || i % w == w - 1 {
                pass[i] = 0;
                avoid[i] = 0;
                solid[i] = 1;
                los[i] = 1;
            }
        }
        self.open.resize(n, 0);
        self.open.fill(0);
        // Mark all four cells of each clear 2x2. A closed but passable door
        // qualifies here, even though incremental updates test solidity alone.
        let clear = |i: usize| solid[i] == 0 || pass[i] != 0;
        for y in 1..grid.height().saturating_sub(2) {
            for x in 1..w.saturating_sub(2) {
                let i = y * w + x;
                if clear(i) && clear(i + 1) && clear(i + w) && clear(i + w + 1) {
                    self.open[i..i + 2].fill(1);
                    self.open[i + w..i + w + 2].fill(1);
                }
            }
        }
        match floor {
            Floor::Regular => {}
            Floor::Sewer => {
                if map.len() != n || fire.len() != n {
                    return None;
                }
                for (flammable, &tile) in fire.iter_mut().zip(map) {
                    if barrel(tile) {
                        *flammable = 1;
                    }
                }
            }
            Floor::Last { room_top } => {
                if pit.len() != n {
                    return None;
                }
                let lower = lower_area(grid, room_top)?;
                for i in 0..n {
                    if pit[i] != 0 || i > lower {
                        pass[i] = 0;
                        avoid[i] = 0;
                        solid[i] = 1;
                    }
                }
            }
        }
        Some(())
    }

    pub fn clean_walls(
        &mut self,
        grid: Grid,
        map: &[i32],
        last_room_top: Option<usize>,
    ) -> Option<()> {
        let n = grid.area();
        if map.len() != n {
            return None;
        }
        let w = grid.width() as i64;
        self.discoverable.resize(n, 0);
        // Legacy NEIGHBOURS9 checks linear bounds, even at the left/right seam.
        let offsets = [-w - 1, -w, -w + 1, -1, 0, 1, w - 1, w, w + 1];
        for (i, out) in self.discoverable.iter_mut().enumerate() {
            *out = u8::from(offsets.iter().any(|offset| {
                map.get((i as i64 + offset) as usize)
                    .is_some_and(|&v| !matches!(v, WALL | WALL_DECO))
            }));
        }
        if let Some(room_top) = last_room_top {
            if self.visited.len() != n {
                return None;
            }
            for i in lower_area(grid, room_top)?..n {
                if always_visited(grid, i) {
                    self.visited[i] = 1;
                } else {
                    self.discoverable[i] = 0;
                }
            }
        }
        Some(())
    }
}

/// A single edit only needs the 5x5 solid window and the previous 3x3 clearance.
/// Out-of-map samples are padded. Border outputs are never changed.
pub fn update_open(grid: Grid, cell: usize, solid: &[u8; 25], open: &mut [u8; 9]) -> Option<()> {
    let (x, y) = grid.coordinates_of(cell)?;
    for (i, value) in open.iter_mut().enumerate() {
        let px = x + i % 3;
        let py = y + i / 3;
        if px < 2 || py < 2 || px >= grid.width() || py >= grid.height() {
            continue;
        }
        let center = (i / 3 + 1) * 5 + (i % 3 + 1);
        if solid[center] != 0 {
            *value = 0;
            continue;
        }
        let cardinal = [center - 5, center + 1, center + 5, center - 1];
        let diagonal = [center - 4, center + 6, center + 4, center - 6];
        // If only the diagonals are blocked Java retains the previous value.
        for j in 0..4 {
            if solid[cardinal[j]] != 0 {
                *value = 0;
            } else if solid[diagonal[j]] == 0 && solid[cardinal[(j + 1) % 4]] == 0 {
                *value = 1;
                break;
            }
        }
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_flag_bytes_and_single_tile_exceptions() {
        let table: Vec<_> = (0..256).collect();
        let mut m = Masks::default();
        for single in [false, true] {
            m.decode(&table, &table).unwrap();
            for i in 0..256 {
                let mut expected = i;
                if single {
                    expected &= !64;
                    if i == 29 {
                        expected |= 64;
                    }
                    if i == 33 || i == 34 {
                        expected |= 4;
                    }
                }
                for bit in 0..8 {
                    let actual = if single {
                        ((cell_flags(i as i32, i as i32, true) >> bit) & 1) as u8
                    } else {
                        m.layers[bit][i]
                    };
                    assert_eq!(actual, ((expected >> bit) & 1) as u8);
                }
            }
        }
        assert!(m.decode(&[-1], &table).is_none());
        assert!(m.decode(&[256], &table).is_none());
    }

    #[test]
    fn rebuild_matches_all_512_neighbourhoods_including_passable_solid_doors() {
        let grid = Grid::new(5, 5).unwrap();
        let mut m = Masks::default();
        let cells = [6, 7, 8, 11, 12, 13, 16, 17, 18];
        for bits in 0..512 {
            let mut map = [2; 25];
            for (bit, &index) in cells.iter().enumerate() {
                map[index] = if bits & (1 << bit) != 0 {
                    2
                } else {
                    bit as i32 % 2
                };
            }
            m.decode(&map, &[1, 17, 16]).unwrap();
            m.finish(grid, Floor::Regular, &[]).unwrap();
            for i in 0..25 {
                let expected = (1..=3).contains(&(i % 5))
                    && (1..=3).contains(&(i / 5))
                    && [[1, 6, 5], [5, 4, -1], [-1, -6, -5], [-5, -4, 1]]
                        .iter()
                        .any(|corner| {
                            map[i] != 2 && corner.iter().all(|&d| map[(i as i32 + d) as usize] != 2)
                        });
                assert_eq!(m.open[i] != 0, expected, "{bits} at {i}");
            }
            assert_eq!(m.layers[0][0], 0);
            assert_eq!(m.layers[1][0], 1);
        }
    }

    #[test]
    fn incremental_clearance_keeps_previous_bit_only_for_blocked_diagonals() {
        let grid = Grid::new(5, 5).unwrap();
        for bits in 0..512 {
            let mut walls = [1; 25];
            for (bit, i) in [6, 7, 8, 11, 12, 13, 16, 17, 18].into_iter().enumerate() {
                walls[i] = ((bits >> bit) & 1) as u8;
            }
            for old in [0, 1] {
                let mut open = [old; 9];
                update_open(grid, 12, &walls, &mut open).unwrap();
                let corner = [0b000_011_011, 0b000_110_110, 0b011_011_000, 0b110_110_000]
                    .iter()
                    .any(|m| bits & m == 0);
                assert_eq!(open[4] != 0, corner || (bits == 0b101_000_101 && old == 1));
            }
        }
        assert!(update_open(grid, 25, &[0; 25], &mut [0; 9]).is_none());
    }

    #[test]
    fn last_level_uses_distinct_thresholds_and_preserves_visited_cells() {
        let grid = Grid::new(16, 64).unwrap();
        let lower = 56 * 16;
        assert!(!last_cell(grid, 10, lower, false).unwrap().wall);
        assert!(last_cell(grid, 10, lower + 1, false).unwrap().wall);
        assert!(last_cell(grid, 10, 55, true).unwrap().wall);
        assert_eq!(
            last_cell(grid, 10, lower - 16, false).unwrap().discovery,
            None
        );
        assert_eq!(
            last_cell(grid, 10, lower - 12, false).unwrap().discovery,
            Some(true)
        );
        let mut m = Masks {
            visited: vec![0; 1024],
            ..Default::default()
        };
        m.visited[lower + 1] = 1;
        m.clean_walls(grid, &[1; 1024], Some(10)).unwrap();
        assert_eq!(m.visited[lower + 1], 1);
        assert_eq!(m.discoverable[lower + 1], 0);
        assert_eq!(&m.visited[lower + 4..lower + 13], &[1; 9]);
        assert_eq!(&m.discoverable[1008..], &[0; 16]);
    }

    #[test]
    fn discovery_uses_flat_offsets_and_rejects_mismatched_inputs() {
        let grid = Grid::new(5, 5).unwrap();
        let mut m = Masks::default();
        let mut map = [WALL_DECO; 25];
        map[5] = 1;
        m.clean_walls(grid, &map, None).unwrap();
        assert_eq!(m.discoverable[4], 1);
        assert_eq!(m.discoverable[3], 0);
        assert!(m.clean_walls(grid, &map[1..], None).is_none());
        assert!(m.finish(grid, Floor::Regular, &map).is_none());
    }
}
