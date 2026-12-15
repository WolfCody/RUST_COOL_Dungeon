// SPDX-License-Identifier: GPL-3.0-or-later
//! Localized, bounded wooden-panel fracture. Coordinates are those of the
//! existing shared door mesh: X in [-0.5, 0.5], Z in [0, 1], Y in [-0.08, 0.08].
//! The campaign tile remains the owner's responsibility.

use crate::destruction::Stage;

pub const COLS: usize = 8;
pub const ROWS: usize = 12;
pub const COUNT: usize = COLS * ROWS;
pub const HALF_THICKNESS: f32 = 0.08;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    pub col: usize,
    pub row: usize,
}

impl Piece {
    fn index(self) -> Option<usize> {
        (self.col < COLS && self.row < ROWS).then(|| self.row * COLS + self.col)
    }

    pub fn bounds(self) -> Option<([f32; 3], [f32; 3])> {
        self.index()?;
        Some((
            [
                self.col as f32 / COLS as f32 - 0.5,
                -HALF_THICKNESS,
                self.row as f32 / ROWS as f32,
            ],
            [
                (self.col + 1) as f32 / COLS as f32 - 0.5,
                HALF_THICKNESS,
                (self.row + 1) as f32 / ROWS as f32,
            ],
        ))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DoorFracture {
    stages: [Stage; COUNT],
    revision: u64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PanelHit {
    pub piece: Piece,
    /// Ray parameter, in the same units as the caller's supplied direction.
    pub t: f32,
}

impl Default for DoorFracture {
    fn default() -> Self {
        Self {
            stages: [Stage::Intact; COUNT],
            revision: 0,
        }
    }
}

impl DoorFracture {
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn stage(&self, piece: Piece) -> Option<Stage> {
        Some(self.stages[piece.index()?])
    }

    pub fn occupied(&self, col: usize, row: usize) -> bool {
        self.stage(Piece { col, row })
            .is_some_and(|stage| stage != Stage::Gone)
    }

    pub fn cleared(&self) -> bool {
        self.stages.iter().all(|&stage| stage == Stage::Gone)
    }

    /// Apply a single confirmed contact, not a per-frame overlap. The struck
    /// piece breaks; immediate intact neighbours become dented, and already
    /// dented neighbours break. Removed pieces are returned once for debris.
    /// A repeated contact on a hole is a no-op.
    pub fn apply_contact(&mut self, piece: Piece) -> Vec<Piece> {
        let Some(index) = piece.index() else {
            return Vec::new();
        };
        if self.stages[index] == Stage::Gone {
            return Vec::new();
        }
        let mut removed = Vec::with_capacity(5);
        self.stages[index] = Stage::Gone;
        removed.push(piece);
        for (col, row) in [
            (piece.col.wrapping_sub(1), piece.row),
            (piece.col + 1, piece.row),
            (piece.col, piece.row.wrapping_sub(1)),
            (piece.col, piece.row + 1),
        ] {
            let neighbour = Piece { col, row };
            let Some(i) = neighbour.index() else {
                continue;
            };
            match self.stages[i] {
                Stage::Intact => self.stages[i] = Stage::Dented,
                Stage::Dented => {
                    self.stages[i] = Stage::Gone;
                    removed.push(neighbour);
                }
                Stage::Gone => {}
            }
        }
        self.revision = self.revision.wrapping_add(1);
        removed
    }

    /// Nearest occupied fragment, including the inner edge of a hole. This
    /// deliberately uses full 3D boxes rather than a centre-plane mask, so
    /// diagonal rays cannot pass through material behind the opening.
    pub fn first_hit(
        &self,
        origin: [f32; 3],
        direction: [f32; 3],
        max_t: f32,
    ) -> Option<PanelHit> {
        if !origin.iter().chain(&direction).all(|v| v.is_finite())
            || !max_t.is_finite()
            || max_t < 0.0
            || direction.iter().all(|&v| v == 0.0)
        {
            return None;
        }
        ray_box(
            origin,
            direction,
            [-0.5, -HALF_THICKNESS, 0.0],
            [0.5, HALF_THICKNESS, 1.0],
            max_t,
        )?;
        let mut best: Option<PanelHit> = None;
        for row in 0..ROWS {
            for col in 0..COLS {
                if !self.occupied(col, row) {
                    continue;
                }
                let piece = Piece { col, row };
                let (min, max) = piece.bounds()?;
                let limit = best.map_or(max_t, |hit| hit.t);
                if let Some(t) = ray_box(origin, direction, min, max, limit) {
                    if best.map_or(true, |hit| t < hit.t) {
                        best = Some(PanelHit { piece, t });
                    }
                }
            }
        }
        best
    }
}

fn ray_box(
    origin: [f32; 3],
    direction: [f32; 3],
    min: [f32; 3],
    max: [f32; 3],
    max_t: f32,
) -> Option<f32> {
    let mut enter = 0.0_f32;
    let mut exit = max_t;
    for i in 0..3 {
        if direction[i] == 0.0 {
            if origin[i] < min[i] || origin[i] > max[i] {
                return None;
            }
        } else {
            let a = (min[i] - origin[i]) / direction[i];
            let b = (max[i] - origin[i]) / direction[i];
            enter = enter.max(a.min(b));
            exit = exit.min(a.max(b));
            if enter > exit {
                return None;
            }
        }
    }
    Some(enter)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_contact_preserves_unrelated_pieces_and_is_idempotent() {
        let mut door = DoorFracture::default();
        let center = Piece { col: 3, row: 5 };
        assert_eq!(door.apply_contact(center), vec![center]);
        assert_eq!(door.stage(center), Some(Stage::Gone));
        assert_eq!(
            door.stage(Piece { col: 4, row: 5 }),
            Some(Stage::Dented)
        );
        assert_eq!(door.stage(Piece { col: 7, row: 11 }), Some(Stage::Intact));
        assert!(door.apply_contact(center).is_empty());
        assert_eq!(door.revision(), 1);
        let second = Piece { col: 3, row: 4 };
        assert!(!door.apply_contact(second).is_empty());
        assert!(!door.cleared());
    }

    #[test]
    fn actual_hole_is_clear_in_both_directions_but_neighbour_stays_solid() {
        let mut door = DoorFracture::default();
        let x = 3.5 / COLS as f32 - 0.5;
        let z = 5.5 / ROWS as f32;
        let hit = door.first_hit([x, -1.0, z], [0.0, 1.0, 0.0], 2.0).unwrap();
        assert_eq!(hit.piece, Piece { col: 3, row: 5 });
        door.apply_contact(hit.piece);
        assert!(door.first_hit([x, -1.0, z], [0.0, 1.0, 0.0], 2.0).is_none());
        assert!(door.first_hit([x, 1.0, z], [0.0, -1.0, 0.0], 2.0).is_none());
        assert!(door.first_hit([x + 0.125, -1.0, z], [0.0, 1.0, 0.0], 2.0).is_some());
        // Enter the missing piece at its front, then hit the neighbouring
        // piece through the thickness before exiting the rear.
        assert!(door.first_hit([x, -HALF_THICKNESS, z], [1.0, 1.0, 0.0], 1.0).is_some());
    }

    #[test]
    fn edge_contacts_do_not_wrap_or_damage_the_opposite_edge() {
        let mut door = DoorFracture::default();
        door.apply_contact(Piece { col: 0, row: 0 });
        assert_eq!(door.stage(Piece { col: 7, row: 0 }), Some(Stage::Intact));
        assert_eq!(door.stage(Piece { col: 0, row: 11 }), Some(Stage::Intact));
        assert!(door.apply_contact(Piece { col: usize::MAX, row: 0 }).is_empty());
        assert!(door.first_hit([f32::NAN, 0.0, 0.0], [1.0, 0.0, 0.0], 1.0).is_none());
    }
}
