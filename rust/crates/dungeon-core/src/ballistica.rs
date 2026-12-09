// SPDX-License-Identifier: GPL-3.0-or-later
//
// Adapted from Shattered Pixel Dungeon Ballistica.
// Copyright (C) 2012-2015 Oleg Dolya
// Shattered Pixel Dungeon portions:
// Copyright (C) 2014-2026 Evan Debenham

//! Deterministic grid projectile tracing.
//!
//! The returned path is the complete rasterized line from source until it
//! exits the map, including cells after the first collision. `dist` points
//! to the first collision within that full path, or to the final in-map cell
//! when no collision rule was triggered.

use crate::grid::{GridError, GridSize};

/// Stop when the ray reaches its requested target cell.
pub const STOP_TARGET: u8 = 1;
/// Stop on the first character encountered (the character cell is included).
pub const STOP_CHARS: u8 = 2;
/// Stop on solid terrain or immediately before impassable non-solid terrain.
pub const STOP_SOLID: u8 = 4;
/// Let the ray pass through soft solids such as doors/webs when they are
/// passable or marked as avoidable.
pub const IGNORE_SOFT_SOLID: u8 = 8;

/// Standard projectile behavior.
pub const PROJECTILE: u8 = STOP_TARGET | STOP_CHARS | STOP_SOLID;
/// Magic bolts ignore the target cell and stop on characters/solid terrain.
pub const MAGIC_BOLT: u8 = STOP_CHARS | STOP_SOLID;
/// Do not stop for target, characters, or terrain.
pub const WONT_STOP: u8 = 0;

/// Per-cell flags required by the legacy Ballistica collision rules.
#[derive(Clone, Copy, Debug)]
pub struct BallisticaMap<'a> {
    pub passable: &'a [bool],
    pub avoid: &'a [bool],
    pub solid: &'a [bool],
    pub characters: &'a [bool],
}

/// Input validation errors for projectile tracing.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BallisticaError {
    Grid(GridError),
    SourceOutOfBounds { index: usize },
    TargetOutOfBounds { index: usize },
    MapLengthMismatch {
        map: &'static str,
        expected: usize,
        actual: usize,
    },
    DimensionsTooLarge,
}

impl core::fmt::Display for BallisticaError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Grid(error) => write!(f, "invalid projectile grid: {error}"),
            Self::SourceOutOfBounds { index } => {
                write!(f, "projectile source index {index} is outside the grid")
            }
            Self::TargetOutOfBounds { index } => {
                write!(f, "projectile target index {index} is outside the grid")
            }
            Self::MapLengthMismatch {
                map,
                expected,
                actual,
            } => write!(
                f,
                "{map} map contains {actual} cells; expected {expected}"
            ),
            Self::DimensionsTooLarge => {
                f.write_str("grid dimensions exceed the supported coordinate range")
            }
        }
    }
}

impl std::error::Error for BallisticaError {}

impl From<GridError> for BallisticaError {
    fn from(value: GridError) -> Self {
        Self::Grid(value)
    }
}

/// A fully traced projectile path and the first collision along it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Ballistica {
    /// Complete path, including the source and cells after the first collision.
    pub path: Vec<usize>,
    pub source_pos: usize,
    /// First collision cell; if there was no collision, the final in-map cell.
    pub collision_pos: usize,
    pub collision_properties: u8,
    /// Index into `path` for `collision_pos`.
    pub dist: usize,
}

impl Ballistica {
    /// Trace from `from` toward `to` using legacy Ballistica rasterization.
    ///
    /// The map slices must each contain exactly `grid.area()` entries.
    /// A terrain collision on an impassable non-solid cell without a character
    /// is recorded at the previous path cell; a solid collision is recorded
    /// on the solid cell itself. The first collision is retained while the
    /// full line continues to the map edge, matching the original contract.
    pub fn new(
        grid: GridSize,
        from: usize,
        to: usize,
        collision_properties: u8,
        map: BallisticaMap<'_>,
    ) -> Result<Self, BallisticaError> {
        let source = grid
            .coordinates_of(from)
            .ok_or(BallisticaError::SourceOutOfBounds { index: from })?;
        let target = grid
            .coordinates_of(to)
            .ok_or(BallisticaError::TargetOutOfBounds { index: to })?;

        validate_map("passable", map.passable, grid.area())?;
        validate_map("avoid", map.avoid, grid.area())?;
        validate_map("solid", map.solid, grid.area())?;
        validate_map("characters", map.characters, grid.area())?;

        let width = i64::try_from(grid.width())
            .map_err(|_| BallisticaError::DimensionsTooLarge)?;
        let height = i64::try_from(grid.height())
            .map_err(|_| BallisticaError::DimensionsTooLarge)?;

        let mut path = Vec::with_capacity(grid.width().max(grid.height()));
        let mut collision = None;

        let mut x = source.0 as i64;
        let mut y = source.1 as i64;
        let x1 = target.0 as i64;
        let y1 = target.1 as i64;

        let dx_signed = x1 - x;
        let dy_signed = y1 - y;
        let step_x = if dx_signed > 0 { 1_i64 } else { -1_i64 };
        let step_y = if dy_signed > 0 { 1_i64 } else { -1_i64 };
        let dx = dx_signed.abs();
        let dy = dy_signed.abs();

        let (step_a_x, step_a_y, step_b_x, step_b_y, distance_a, distance_b) =
            if dx > dy {
                (step_x, 0, 0, step_y, dx, dy)
            } else {
                (0, step_y, step_x, 0, dy, dx)
            };

        // A zero-length ray is well-defined in Rust: it consists of its source
        // cell. The Java implementation's zero-delta branch stepped backward
        // due to its tie handling, which was an accidental degenerate case.
        if from == to {
            path.push(from);
            let hit_target = collision_properties & STOP_TARGET != 0;
            let hit_solid = collision_properties & STOP_SOLID != 0
                && map.solid[from]
                && !(collision_properties & IGNORE_SOFT_SOLID != 0
                    && (map.passable[from] || map.avoid[from]));
            let hit_character =
                collision_properties & STOP_CHARS != 0 && map.characters[from];
            let collision_pos = if hit_target || hit_solid || hit_character {
                from
            } else {
                from
            };
            return Ok(Self {
                path,
                source_pos: from,
                collision_pos,
                collision_properties,
                dist: 0,
            });
        }

        let mut error = distance_a / 2;

        while x >= 0 && y >= 0 && x < width && y < height {
            let cell = (y as usize) * grid.width() + (x as usize);

            // Collide with the previous cell when entering non-passable,
            // non-avoidable, non-solid terrain with no character on it.
            if collision.is_none()
                && collision_properties & STOP_SOLID != 0
                && cell != from
                && !map.passable[cell]
                && !map.avoid[cell]
                && !map.characters[cell]
            {
                collision = path.last().copied();
            }

            path.push(cell);

            if collision.is_none()
                && collision_properties & STOP_SOLID != 0
                && cell != from
                && map.solid[cell]
            {
                let ignore_soft = collision_properties & IGNORE_SOFT_SOLID != 0
                    && (map.passable[cell] || map.avoid[cell]);
                if !ignore_soft {
                    collision = Some(cell);
                }
            }

            if collision.is_none()
                && cell != from
                && collision_properties & STOP_CHARS != 0
                && map.characters[cell]
            {
                collision = Some(cell);
            }

            if collision.is_none()
                && cell == to
                && collision_properties & STOP_TARGET != 0
            {
                collision = Some(cell);
            }

            x += step_a_x;
            y += step_a_y;
            error += distance_b;
            if error >= distance_a {
                error -= distance_a;
                x += step_b_x;
                y += step_b_y;
            }
        }

        // A valid source guarantees at least one path element.
        let final_cell = *path.last().expect("valid source is always in the grid");
        let collision_pos = collision.unwrap_or(final_cell);
        let dist = path
            .iter()
            .position(|&cell| cell == collision_pos)
            .unwrap_or(path.len() - 1);

        Ok(Self {
            path,
            source_pos: from,
            collision_pos,
            collision_properties,
            dist,
        })
    }

    /// Borrow an inclusive segment of the full path.
    ///
    /// `end` is clamped to the final path index. Invalid or reversed ranges
    /// return an empty slice rather than raising an exception.
    pub fn sub_path(&self, start: usize, end: usize) -> &[usize] {
        if self.path.is_empty() || start >= self.path.len() {
            return &[];
        }
        let end = end.min(self.path.len() - 1);
        if start > end {
            return &[];
        }
        &self.path[start..=end]
    }
}

fn validate_map(
    name: &'static str,
    values: &[bool],
    expected: usize,
) -> Result<(), BallisticaError> {
    if values.len() != expected {
        return Err(BallisticaError::MapLengthMismatch {
            map: name,
            expected,
            actual: values.len(),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open_map(area: usize) -> BallisticaMap<'static> {
        // The arrays below are only used by helpers with small fixed grids.
        let _ = area;
        BallisticaMap {
            passable: &[true; 64],
            avoid: &[false; 64],
            solid: &[false; 64],
            characters: &[false; 64],
        }
    }

    #[test]
    fn line_uses_the_legacy_error_accumulator_and_extends_past_target() {
        let grid = GridSize::new(5, 5).unwrap();
        let result = Ballistica::new(
            grid,
            0,
            13, // (3, 2)
            STOP_TARGET,
            open_map(25),
        )
        .unwrap();

        assert_eq!(result.path, vec![0, 6, 7, 13, 14]);
        assert_eq!(result.collision_pos, 13);
        assert_eq!(result.dist, 3);
    }

    #[test]
    fn projectile_stops_on_first_character_but_keeps_full_path() {
        let grid = GridSize::new(5, 3).unwrap();
        let passable = [true; 15];
        let avoid = [false; 15];
        let solid = [false; 15];
        let mut characters = [false; 15];
        characters[7] = true;

        let result = Ballistica::new(
            grid,
            5,
            9,
            STOP_CHARS,
            BallisticaMap {
                passable: &passable,
                avoid: &avoid,
                solid: &solid,
                characters: &characters,
            },
        )
        .unwrap();

        assert_eq!(result.collision_pos, 7);
        assert_eq!(result.dist, 2);
        assert_eq!(result.path, vec![5, 6, 7, 8, 9]);
    }

    #[test]
    fn impassable_non_solid_terrain_collides_with_the_previous_cell() {
        let grid = GridSize::new(5, 1).unwrap();
        let passable = [true, true, false, true, true];
        let avoid = [false; 5];
        let solid = [false; 5];
        let characters = [false; 5];

        let result = Ballistica::new(
            grid,
            0,
            4,
            STOP_SOLID,
            BallisticaMap {
                passable: &passable,
                avoid: &avoid,
                solid: &solid,
                characters: &characters,
            },
        )
        .unwrap();

        assert_eq!(result.path, vec![0, 1, 2, 3, 4]);
        assert_eq!(result.collision_pos, 1);
        assert_eq!(result.dist, 1);
    }

    #[test]
    fn solid_terrain_collides_on_its_own_cell() {
        let grid = GridSize::new(5, 1).unwrap();
        let passable = [true; 5];
        let avoid = [false; 5];
        let mut solid = [false; 5];
        solid[2] = true;
        let characters = [false; 5];

        let result = Ballistica::new(
            grid,
            0,
            4,
            STOP_SOLID,
            BallisticaMap {
                passable: &passable,
                avoid: &avoid,
                solid: &solid,
                characters: &characters,
            },
        )
        .unwrap();

        assert_eq!(result.collision_pos, 2);
        assert_eq!(result.dist, 2);
    }

    #[test]
    fn ignore_soft_solid_allows_passable_doors_and_webs() {
        let grid = GridSize::new(5, 1).unwrap();
        let passable = [true, true, true, true, true];
        let avoid = [false; 5];
        let mut solid = [false; 5];
        solid[2] = true;
        let characters = [false; 5];

        let result = Ballistica::new(
            grid,
            0,
            4,
            STOP_SOLID | IGNORE_SOFT_SOLID,
            BallisticaMap {
                passable: &passable,
                avoid: &avoid,
                solid: &solid,
                characters: &characters,
            },
        )
        .unwrap();

        assert_eq!(result.collision_pos, 4);
        assert_eq!(result.dist, 4);
    }

    #[test]
    fn sub_path_is_inclusive_and_clamps_end_index() {
        let grid = GridSize::new(5, 3).unwrap();
        let result = Ballistica::new(
            grid,
            5,
            9,
            WONT_STOP,
            BallisticaMap {
                passable: &[true; 15],
                avoid: &[false; 15],
                solid: &[false; 15],
                characters: &[false; 15],
            },
        )
        .unwrap();

        assert_eq!(result.sub_path(1, 3), &[6, 7, 8]);
        assert_eq!(result.sub_path(3, 99), &[8, 9]);
        assert!(result.sub_path(50, 99).is_empty());
        assert!(result.sub_path(4, 2).is_empty());
    }

    #[test]
    fn invalid_indices_and_map_lengths_are_rejected() {
        let grid = GridSize::new(2, 2).unwrap();
        let valid = BallisticaMap {
            passable: &[true; 4],
            avoid: &[false; 4],
            solid: &[false; 4],
            characters: &[false; 4],
        };

        assert_eq!(
            Ballistica::new(grid, 4, 0, PROJECTILE, valid).unwrap_err(),
            BallisticaError::SourceOutOfBounds { index: 4 }
        );
        assert_eq!(
            Ballistica::new(
                grid,
                0,
                4,
                PROJECTILE,
                valid
            )
            .unwrap_err(),
            BallisticaError::TargetOutOfBounds { index: 4 }
        );
        assert_eq!(
            Ballistica::new(
                grid,
                0,
                3,
                PROJECTILE,
                BallisticaMap {
                    passable: &[true; 3],
                    ..valid
                }
            )
            .unwrap_err(),
            BallisticaError::MapLengthMismatch {
                map: "passable",
                expected: 4,
                actual: 3
            }
        );
    }
}
