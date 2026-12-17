// SPDX-License-Identifier: GPL-3.0-or-later
//! A session-owned Corrosive Gas blob using the original tile diffusion.

use dungeon_core::blobs::{BlobError, BlobField};
use dungeon_core::grid::Grid;
use dungeon_fps::controller::Vec2;
use dungeon_fps::runtime::FpsRuntime;

const STEPS_PER_TURN: u16 = 120;

#[derive(Clone, Copy)]
pub(super) struct CorrosivePolicy {
    pub depth: i32,
    pub immune: u64,
}

#[derive(Default)]
pub(super) struct CorrosiveCloud {
    field: BlobField,
    phase: u16,
    depth: i32,
    immune: u64,
}

impl CorrosiveCloud {
    pub fn cells(&self) -> &[i32] {
        self.field.current()
    }

    pub fn visible(&self) -> bool {
        self.field.volume() > 0
    }

    pub fn seed(
        &mut self,
        grid: Grid,
        solid: &[bool],
        origin: Vec2,
        policy: CorrosivePolicy,
    ) -> Result<bool, BlobError> {
        let x = origin.x.floor() as i32;
        let y = origin.y.floor() as i32;
        let tile = |x: i32, y: i32| {
            if x <= 0 || y <= 0 || x + 1 >= grid.width() as i32 || y + 1 >= grid.height() as i32 {
                return None;
            }
            let index = y as usize * grid.width() + x as usize;
            (solid.get(index) == Some(&false)).then_some(index)
        };
        let Some(center) = tile(x, y) else {
            return Ok(false);
        };
        if !self.visible() {
            self.phase = 0;
            self.depth = policy.depth;
        } else {
            self.depth = self.depth.max(policy.depth);
        }
        self.immune = policy.immune;
        let mut volume = 25;
        for dy in -1..=1 {
            for dx in -1..=1 {
                if dx == 0 && dy == 0 {
                    continue;
                }
                if let Some(index) = tile(x + dx, y + dy) {
                    self.field.seed(grid, index, 25)?;
                } else {
                    volume += 25;
                }
            }
        }
        self.field.seed(grid, center, volume)?;
        Ok(true)
    }

    pub fn clear(&mut self, cells: &[i32]) {
        for &cell in cells {
            let _ = self.field.clear(cell as usize);
        }
    }

    pub fn step(
        &mut self,
        grid: Grid,
        solid: &[bool],
        runtime: &mut FpsRuntime,
    ) -> Result<(), BlobError> {
        if !self.visible() {
            return Ok(());
        }
        self.phase += 1;
        if self.phase < STEPS_PER_TURN {
            return Ok(());
        }
        self.phase = 0;
        self.field.tick(grid, solid)?;
        self.expose(grid, runtime);
        Ok(())
    }

    pub fn expose(&self, grid: Grid, runtime: &mut FpsRuntime) {
        let in_cloud = |p: Vec2| {
            if p.x < 0.0 || p.y < 0.0 || p.x >= grid.width() as f32 || p.y >= grid.height() as f32 {
                return false;
            }
            self.cells()[p.y.floor() as usize * grid.width() + p.x.floor() as usize] > 0
        };
        let player = runtime.player_controller();
        let exposed = player.grounded() && self.immune & 1 == 0 && in_cloud(player.position());
        runtime.expose_to_corrosive_gas(self.depth, exposed, |index, position| {
            self.immune & (1 << (index + 1)) == 0 && in_cloud(position)
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn purity_removes_only_the_reported_cloud_cells() {
        let grid = Grid::new(12, 12).unwrap();
        let open = [false; 144];
        let mut gas = CorrosiveCloud::default();
        gas.seed(
            grid,
            &open,
            Vec2::new(5.5, 5.5),
            CorrosivePolicy {
                depth: 10,
                immune: 0,
            },
        )
        .unwrap();
        gas.clear(&[5 * 12 + 5]);
        assert_eq!(gas.cells()[5 * 12 + 5], 0);
        assert_eq!(gas.field.volume(), 200);
        assert_eq!(gas.cells()[5 * 12 + 6], 25);
    }

    #[test]
    fn seeding_preserves_original_volume_and_solid_cells_do_not_leak() {
        let grid = Grid::new(12, 12).unwrap();
        let mut solid = [false; 144];
        for y in 0..12 {
            solid[y * 12 + 6] = true;
        }
        let mut gas = CorrosiveCloud::default();
        assert!(gas
            .seed(
                grid,
                &solid,
                Vec2::new(5.5, 5.5),
                CorrosivePolicy {
                    depth: 10,
                    immune: 0
                }
            )
            .unwrap());
        assert_eq!(gas.field.volume(), 225);
        assert_eq!(gas.cells()[5 * 12 + 5], 100);
        for _ in 0..80 {
            gas.field.tick(grid, &solid).unwrap();
            assert!(gas
                .cells()
                .chunks(12)
                .all(|row| row[6..].iter().all(|&volume| volume == 0)));
        }
        assert!(!gas.visible());
    }
}
