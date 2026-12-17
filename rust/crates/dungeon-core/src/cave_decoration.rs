// SPDX-License-Identifier: GPL-3.0-or-later
// Adapted from CavesPainter.java. Copyright (C) 2012-2015 Oleg Dolya
// and (C) 2014-2026 Evan Debenham.
//! Cave terrain after per-room merge hooks. Door coordinates, terrain flags
//! and the floor visual mask are supplied by the Java content adapter.
use crate::rng::JavaRandom;
const WALL: i32 = 4;
const WALL_DECO: i32 = 12;
const EMPTY: i32 = 1;
const EMPTY_DECO: i32 = 20;
const TRAP: i32 = 18;
const SOLID: i32 = 16;

struct Room<'a> {
    left: usize,
    top: usize,
    right: usize,
    bottom: usize,
    doors: &'a [i32],
}
impl<'a> Room<'a> {
    fn read(data: &mut &'a [i32], w: usize, h: usize) -> Option<Self> {
        let &[l, t, r, b, num, ..] = *data else {
            return None;
        };
        if l < 0 || t < 0 || r < l || b < t || r as usize >= w || b as usize >= h {
            return None;
        }
        let end = usize::try_from(num).ok()?.checked_mul(2)?.checked_add(5)?;
        let doors = data.get(5..end)?;
        *data = &data[end..];
        Some(Self {
            left: l as usize,
            top: t as usize,
            right: r as usize,
            bottom: b as usize,
            doors,
        })
    }

    fn has_door(&self, x: usize, y: usize) -> bool {
        self.doors
            .chunks_exact(2)
            .any(|p| p[0] == x as i32 && p[1] == y as i32)
    }
}

pub struct CavePass<'a> {
    pub width: usize,
    pub rooms: &'a [i32],
    pub flags: &'a [i32],
    /// Bit i is DungeonTileSheet.floorTile(i). None leaves the virtual
    /// generateGold hook to a subclass such as MiningLevelPainter.
    pub floors: Option<u64>,
}

impl CavePass<'_> {
    pub fn decorate(
        &self,
        map: &mut [i32],
        rng: &mut JavaRandom,
        removed: &mut Vec<i32>,
    ) -> Option<()> {
        let w = self.width;
        let n = map.len();
        if w < 3
            || n / w < 3
            || n % w != 0
            || n > i32::MAX as usize
            || self.flags.len() <= EMPTY_DECO as usize
            || map
                .iter()
                .any(|&v| v as usize >= self.flags.len() || (self.floors.is_some() && v >= 64))
        {
            return None;
        }
        let mut data = self.rooms;
        let mut count = 0;
        while !data.is_empty() {
            Room::read(&mut data, w, n / w)?;
            count += 1;
        }
        removed.clear();
        removed.try_reserve(4 * count).ok()?;
        data = self.rooms;
        while !data.is_empty() {
            let room = Room::read(&mut data, w, n / w)?;
            let width = room.right - room.left + 1;
            let height = room.bottom - room.top + 1;
            if width <= 4 || height <= 4 {
                continue;
            }
            for (y, edge_y, inner_y) in [
                (room.top + 1, room.top, room.top + 2),
                (room.bottom - 1, room.bottom, room.bottom - 2),
            ] {
                for (x, edge_x, inner_x) in [
                    (room.left + 1, room.left, room.left + 2),
                    (room.right - 1, room.right, room.right - 2),
                ] {
                    if rng.next_i32_bound((width * height) as i32) <= 8 {
                        continue;
                    }
                    let corner = x + y * w;
                    if self.flags[map[corner] as usize] & SOLID == 0
                        && map[edge_x + y * w] == WALL
                        && !room.has_door(edge_x, y)
                        && map[x + edge_y * w] == WALL
                        && !room.has_door(x, edge_y)
                        && map[inner_x + y * w] != TRAP
                        && map[x + inner_y * w] != TRAP
                    {
                        map[corner] = WALL;
                        removed.push(corner as i32);
                    }
                }
            }
        }
        // Caves include one extra cell compared with the Sewer scan.
        for i in w + 1..n - w {
            if map[i] == EMPTY {
                let walls = [i - 1, i + 1, i - w, i + w]
                    .into_iter()
                    .filter(|&j| map[j] == WALL)
                    .count();
                if rng.next_i32_bound(6) <= walls as i32 {
                    map[i] = EMPTY_DECO;
                }
            }
        }
        if let Some(floors) = self.floors {
            for i in 0..n - w {
                if map[i] == WALL
                    && floors & (1_u64 << map[i + w]) != 0
                    && rng.next_i32_bound(4) == 0
                {
                    map[i] = WALL_DECO;
                }
            }
        }
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn doors_traps_solid_and_free_corner() {
        let mut flags = [0; 40];
        flags[WALL as usize] = SOLID;
        let pass = CavePass {
            width: 7,
            rooms: &[0, 0, 6, 6, 1, 0, 1],
            flags: &flags,
            floors: None,
        };
        let mut hit = false;
        for seed in 0..64 {
            let mut map = [WALL; 49];
            map[8] = 2;
            map[12] = 2;
            map[11] = TRAP;
            map[40] = 2;
            let mut removed = vec![];
            pass.decorate(&mut map, &mut JavaRandom::new(seed), &mut removed)
                .unwrap();
            assert_eq!(map[8], 2);
            assert_eq!(map[12], 2);
            assert!(removed.is_empty() || removed == [40]);
            hit |= map[40] == WALL;
        }
        assert!(hit);
    }
    #[test]
    fn truncated_door_list_is_atomic() {
        let pass = CavePass {
            width: 7,
            rooms: &[0, 0, 6, 6, 1, 0],
            flags: &[0; 40],
            floors: Some(2),
        };
        let mut map = [EMPTY; 49];
        let mut rng = JavaRandom::new(33);
        assert_eq!(pass.decorate(&mut map, &mut rng, &mut vec![]), None);
        assert_eq!(map, [EMPTY; 49]);
        assert_eq!(rng, JavaRandom::new(33));
    }
}
