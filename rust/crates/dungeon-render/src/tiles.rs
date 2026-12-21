// SPDX-License-Identifier: GPL-3.0-or-later
//! Flat and vertical atlas faces from the same four-neighbour terrain sample.
//! Terrain IDs follow Terrain.java, sprite IDs follow DungeonTileSheet.
const WATER: i32 = 29;
const CHASM: i32 = 0;
const BOOKSHELF: i32 = 27;
const WALL_DECO: i32 = 12;
const STATUE: i32 = 25;
const STATUE_SP: i32 = 26;
const REGION_DECO: i32 = 33;
const REGION_DECO_ALT: i32 = 34;
const CRYSTAL: i32 = 35;
const BOULDER: i32 = 36;
const ALCHEMY: i32 = 28;
const BARRICADE: i32 = 13;
const HIGH_GRASS: i32 = 15;
const FURROWED_GRASS: i32 = 30;
const PEDESTAL: i32 = 11;
const WELL: i32 = 24;

const BASE: usize = 40 * 6;
pub const PALETTE: usize = BASE + 160 * 5;

#[derive(Default)]
pub struct Projection {
    pub map: Vec<i32>,
    pub variance: Vec<i8>,
    pub palette: Vec<i32>,
    pub floors: Vec<i32>,
    pub walls: Vec<i32>,
}

fn vary(palette: &[i32], visual: i32, v: Option<&i8>) -> i32 {
    let Some(&sample) = v else { return visual };
    if !(0..160).contains(&visual) {
        return visual;
    }
    let at = BASE + visual as usize * 5;
    let mut result = visual;
    for &pair in &palette[at..at + 5] {
        if pair == 0 {
            break;
        }
        if i32::from(sample) < pair >> 16 {
            result = pair & 0xffff;
        }
    }
    result
}

impl Projection {
    pub fn project(&mut self, width: usize, mining: bool, depth: i32) -> Option<bool> {
        let Self {
            map,
            variance,
            palette,
            floors,
            walls,
        } = self;
        if width == 0
            || map.is_empty()
            || map.len() % width != 0
            || floors.len() != map.len()
            || walls.len() != map.len()
            || palette.len() != PALETTE
        {
            return None;
        }
        let row = |id: i32| -> &[i32] {
            if id == -1 {
                return &[-1, -1, 24, 0, 1, -1];
            }
            if !(0..40).contains(&id) {
                return &[-1, -1, 24, 0, 0, -1];
            }
            let at = id as usize * 6;
            &palette[at..at + 6]
        };
        let mut changed = false;
        for (i, &tile) in map.iter().enumerate() {
            let x = i % width;
            let above = if i >= width { map[i - width] } else { -1 };
            let adj = [
                above,
                if x + 1 < width { map[i + 1] } else { -1 },
                map.get(i + width).copied().unwrap_or(-1),
                if x > 0 { map[i - 1] } else { -1 },
            ];
            let data = row(tile);
            let alt = |visual| vary(palette, visual, variance.get(i));
            let flat = data[1];
            let (base, wall) = match tile {
                _ if data[0] >= 0 => {
                    let face = if mining && data[0] == 1 && adj.contains(&BOULDER) {
                        5
                    } else {
                        data[0]
                    };
                    (face, alt(face))
                }
                WATER => {
                    let water = adj
                        .iter()
                        .enumerate()
                        .fold(32, |mask, (bit, &id)| mask | (row(id)[3] << bit));
                    (water, water)
                }
                CHASM => {
                    let chasm = row(above)[2];
                    (chasm, chasm)
                }
                _ => {
                    let raised = match tile {
                        _ if data[5] >= 0 => {
                            if row(above)[4] != 0 {
                                116
                            } else {
                                data[5]
                            }
                        }
                        BOOKSHELF => alt(92),
                        WALL_DECO => alt(84),
                        _ if data[4] != 0 => alt(80),
                        STATUE => 128,
                        STATUE_SP => 129,
                        REGION_DECO => 130,
                        REGION_DECO_ALT => 131,
                        CRYSTAL | BOULDER => alt(132),
                        ALCHEMY => 120,
                        BARRICADE => 121,
                        HIGH_GRASS => alt(122),
                        FURROWED_GRASS => alt(123),
                        _ => alt(flat),
                    };
                    (flat.max(0), raised)
                }
            };
            // Raised props own their geometry; use only their supporting floor.
            let floor = alt(match tile {
                PEDESTAL | 26 => 4,
                WELL | 25 | 33 | 35 | 36 | 28 | 27 | 13 => 0,
                REGION_DECO_ALT => {
                    if depth <= 5 || (11..=20).contains(&depth) {
                        4
                    } else {
                        0
                    }
                }
                _ => base,
            });
            changed |= floors[i] != floor || walls[i] != wall;
            floors[i] = floor;
            walls[i] = wall;
        }
        Some(changed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn last_matching_variant_wins_and_missing_variance_is_plain() {
        let mut p = [0; PALETTE];
        p[BASE] = 53 << 16 | 6;
        p[BASE + 1] = 5 << 16 | 7;
        assert_eq!(vary(&p, 0, Some(&4)), 7);
        assert_eq!(vary(&p, 0, Some(&52)), 6);
        assert_eq!(vary(&p, 0, Some(&53)), 0);
        assert_eq!(vary(&p, 0, None), 0);
    }
    #[test]
    fn incomplete_rows_leave_both_layers_untouched() {
        let mut work = Projection {
            map: vec![WATER; 3],
            floors: vec![8; 3],
            walls: vec![4; 3],
            palette: vec![0; PALETTE],
            ..Default::default()
        };
        assert_eq!(work.project(2, false, 1), None);
        assert_eq!(work.floors, [8; 3]);
        assert_eq!(work.walls, [4; 3]);
    }
}
