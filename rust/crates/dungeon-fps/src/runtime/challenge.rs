//! The Scroll of Challenge's floor-local arena and original footprint rules.
use super::{ExoticScrollKind, FpsRuntime, StatusKind};
use crate::controller::Vec2;
use dungeon_core::{geometry::PointI, grid::Grid, shadow_casting::cast_shadow};
use std::sync::Arc;

pub const REDUCTION: f32 = 0.67;
const DURATION: f32 = 100.0;

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Arena {
    // Step staging can share the immutable footprint; casts are cold.
    cells: Option<Arc<[usize]>>,
    remaining: f32,
}

impl Arena {
    fn footprint(
        grid: Grid,
        depth: i32,
        origin: usize,
        blocking: &[bool],
        passable: &[bool],
        avoid: &[bool],
    ) -> Option<Vec<usize>> {
        let (x, y) = grid.coordinates_of(origin)?;
        if [blocking.len(), passable.len(), avoid.len()] != [grid.area(); 3] {
            return None;
        }
        let range = if matches!(depth, 5 | 10 | 20) {
            1
        } else {
            let mut visible = vec![false; grid.area()];
            cast_shadow(
                grid,
                PointI::new(i32::try_from(x).ok()?, i32::try_from(y).ok()?),
                &mut visible,
                blocking,
                8,
            )
            .ok()?;
            match visible.into_iter().filter(|&seen| seen).count() {
                0..=29 => 1,
                30..=99 => 2,
                _ => 3,
            }
        };
        // At most 7x7 cells per cold cast. Closed doors count when the
        // original campaign marks them as passable; preserve avoid tiles too.
        let mut pending = Vec::with_capacity(49);
        pending.push((origin, 0));
        let mut next = 0;
        while next < pending.len() {
            let (cell, distance) = pending[next];
            next += 1;
            if distance < range {
                for adjacent in grid.neighbors8(cell)?.into_iter().flatten() {
                    if (passable[adjacent] || avoid[adjacent])
                        && pending.iter().all(|&(seen, _)| seen != adjacent)
                    {
                        pending.push((adjacent, distance + 1));
                    }
                }
            }
        }
        Some(pending.into_iter().map(|(cell, _)| cell).collect())
    }

    pub(super) fn advance(&mut self, elapsed: f32, player_cell: Option<usize>) {
        if self.remaining > 0.0 {
            self.remaining = (self.remaining - elapsed).max(0.0);
            if self.remaining == 0.0
                || !player_cell.is_some_and(|cell| self.cells().binary_search(&cell).is_ok())
            {
                *self = Self::default();
            }
        }
    }

    fn cells(&self) -> &[usize] {
        self.cells.as_deref().unwrap_or_default()
    }

    pub(super) fn active(&self) -> bool {
        self.remaining > 0.0
    }
}

pub struct ChallengeTerrain<'a> {
    pub grid: Grid,
    pub depth: i32,
    pub blocking: &'a [bool],
    pub passable: &'a [bool],
    pub avoid: &'a [bool],
}

fn cell_at(grid: Grid, position: Vec2) -> Option<usize> {
    if position.x < 0.0 || position.y < 0.0 {
        return None;
    }
    grid.index_of(position.x as usize, position.y as usize)
}

impl FpsRuntime {
    pub fn confirm_challenge(&mut self, token: u64, terrain: ChallengeTerrain<'_>) -> bool {
        if self.challenge_receipt_used
            || !self.player_health.vitals().is_alive()
            || !self.exotic_scroll_receipt.is_some_and(|receipt| {
                receipt.token == token && receipt.kind == ExoticScrollKind::Challenge
            })
        {
            return false;
        }
        let position = self.player.position();
        let Some(origin) = cell_at(terrain.grid, position) else {
            return false;
        };
        let Some(mut cells) = Arena::footprint(
            terrain.grid,
            terrain.depth,
            origin,
            terrain.blocking,
            terrain.passable,
            terrain.avoid,
        ) else {
            return false;
        };
        // Casting again while inside an existing arena extends its footprint
        // and restarts the timer, as in the campaign scroll.
        cells.extend_from_slice(self.challenge.cells());
        cells.sort_unstable();
        cells.dedup();
        self.challenge = Arena {
            cells: Some(cells.into()),
            remaining: DURATION,
        };
        self.challenge_receipt_used = true;
        self.player_health
            .status_effects_mut()
            .clear(StatusKind::Invisibility);
        for foe in &mut self.enemies {
            if foe.health.vitals().is_alive() {
                foe.brain.beckon(position);
            }
        }
        true
    }

    pub fn challenge_remaining(&self) -> f32 {
        self.challenge.remaining
    }

    pub fn challenge_cells(&self) -> &[usize] {
        self.challenge.cells()
    }

    pub fn challenge_protects(&self, cell: usize) -> bool {
        self.challenge.active()
            && self.player_health.vitals().is_alive()
            && self.challenge.cells().binary_search(&cell).is_ok()
    }

    pub fn restore_challenge(&mut self, grid: Grid, remaining: f32, cells: Vec<usize>) -> bool {
        if remaining == 0.0 && cells.is_empty() {
            self.challenge = Arena::default();
            return true;
        }
        // Mnemonic Prayer can extend the legacy scroll's base duration.
        if !(0.0..=86_400.0).contains(&remaining)
            || remaining <= 0.0
            || cells.last().map_or(true, |&cell| cell >= grid.area())
            || cells.windows(2).any(|pair| pair[0] >= pair[1])
            || !cell_at(grid, self.player.position())
                .is_some_and(|cell| cells.binary_search(&cell).is_ok())
            || !self.player_health.vitals().is_alive()
        {
            return false;
        }
        self.challenge = Arena {
            cells: Some(cells.into()),
            remaining,
        };
        true
    }

    /// A campaign trap or scripted teleport can move the player outside the
    /// arena between simulation ticks.
    pub fn reconcile_challenge_position(&mut self, cell: usize) {
        self.challenge.advance(0.0, Some(cell));
    }

    pub(super) fn advance_challenge(&mut self, elapsed: f32, player_cell: Option<usize>) {
        self.challenge.advance(elapsed, player_cell);
    }

    pub(super) fn challenge_damage_multipliers(&self) -> &'static [f32] {
        if self.challenge.active() {
            &[REDUCTION]
        } else {
            &[]
        }
    }
}
