// SPDX-License-Identifier: GPL-3.0-or-later
//
// Adapted from Shattered Pixel Dungeon Ballistica.
// Copyright (C) 2012-2015 Oleg Dolya
// Shattered Pixel Dungeon portions:
// Copyright (C) 2014-2026 Evan Debenham

//! Platform-independent projectile line rasterization and collision selection.
//!
//! The caller supplies immutable snapshots of passability, avoidance,
//! solidity, and character occupancy. The traversal order and collision
//! precedence match the legacy Ballistica implementation.

use crate::geometry::PointI;
use crate::grid::GridSize;

/// Collision flags used by the legacy projectile and magic-bolt rules.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BallisticaParams(u8);

impl BallisticaParams {
    pub const STOP_TARGET: Self = Self(1);
    pub const STOP_CHARS: Self = Self(2);
    pub const STOP_SOLID: Self = Self(4);
    pub const IGNORE_SOFT_SOLID: Self = Self(8);

    pub const PROJECTILE: Self = Self(1 | 2 | 4);
    pub const MAGIC_BOLT: Self = Self(2 | 4);
    pub const WONT_STOP: Self = Self(0);

    pub const fn empty() -> Self {
        Self(0)
    }

    pub const fn from_bits(bits: u8) -> Self {
        Self(bits & 0x0f)
    }

    pub const fn bits(self) -> u8 {
        self.0
    }

    pub const fn contains(self, flag: Self) -> bool {
        self.0 & flag.0 == flag.0
    }
}

impl core::ops::BitOr for BallisticaParams {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl core::ops::BitOrAssign for BallisticaParams {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

/// Immutable map-state snapshots required for projectile collision checks.
#[derive(Debug, Clone, Copy)]
pub struct ProjectileMap<'a> {
    pub passable: &'a [bool],
    pub avoid: &'a [bool],
    pub solid: &'a [bool],
    pub characters: &'a [bool],
}

impl<'a> ProjectileMap<'a> {
    pub const fn new(
        passable: &'a [bool],
        avoid: &'a [bool],
        solid: &'a [bool],
        characters: &'a [bool],
    ) -> Self {
        Self {
            passable,
            avoid,
            solid,
            characters,
        }
    }
}

/// Errors detected before a trajectory is generated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BallisticaError {
    PassabilityLengthMismatch { expected: usize, actual: usize },
    AvoidLengthMismatch { expected: usize, actual: usize },
    SolidLengthMismatch { expected: usize, actual: usize },
    CharactersLengthMismatch { expected: usize, actual: usize },
    SourceOutOfBounds { x: i32, y: i32 },
    TargetOutOfBounds { x: i32, y: i32 },
    EmptyTrajectory,
}

impl core::fmt::Display for BallisticaError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::PassabilityLengthMismatch { expected, actual } => {
                write!(f, "passability map has {actual} cells; expected {expected}")
            }
            Self::AvoidLengthMismatch { expected, actual } => {
                write!(f, "avoid map has {actual} cells; expected {expected}")
            }
            Self::SolidLengthMismatch { expected, actual } => {
                write!(f, "solid map has {actual} cells; expected {expected}")
            }
            Self::CharactersLengthMismatch { expected, actual } => {
                write!(f, "character map has {actual} cells; expected {expected}")
            }
            Self::SourceOutOfBounds { x, y } => {
                write!(f, "projectile source ({x}, {y}) is outside the map")
            }
            Self::TargetOutOfBounds { x, y } => {
                write!(f, "projectile target ({x}, {y}) is outside the map")
            }
            Self::EmptyTrajectory => f.write_str("projectile trajectory contains no cells"),
        }
    }
}

impl std::error::Error for BallisticaError {}

/// A complete projectile line and its first collision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ballistica {
    /// Full rasterized line, including cells after the first collision.
    pub path: Vec<usize>,
    pub source_pos: usize,
    /// First collision, or the final path cell when no collision occurred.
    pub collision_pos: usize,
    pub collision_properties: BallisticaParams,
    /// Index of collision_pos in path, matching the legacy dist field.
    pub distance: usize,
}

impl Ballistica {
    /// Builds a trajectory from logical tile coordinates.
    ///
    /// Each map-state slice must contain exactly grid.area() entries.
    /// Collision checks never stop rasterization: path records the full line,
    /// while collision_pos records only the first collision.
    pub fn build(
        grid: GridSize,
        from: PointI,
        to: PointI,
        map: ProjectileMap<'_>,
        params: BallisticaParams,
    ) -> Result<Self, BallisticaError> {
        let ProjectileMap {
            passable,
            avoid,
            solid,
            characters,
        } = map;
        let source = checked_index(grid, from, true)?;
        let target = checked_index(grid, to, false)?;
        let area = grid.area();

        validate_len(passable, area, |expected, actual| {
            BallisticaError::PassabilityLengthMismatch { expected, actual }
        })?;
        validate_len(avoid, area, |expected, actual| {
            BallisticaError::AvoidLengthMismatch { expected, actual }
        })?;
        validate_len(solid, area, |expected, actual| {
            BallisticaError::SolidLengthMismatch { expected, actual }
        })?;
        validate_len(characters, area, |expected, actual| {
            BallisticaError::CharactersLengthMismatch { expected, actual }
        })?;

        // Match Level.insideMap: the outer tile ring is not traversable
        // by Ballistica and must not be included in a projectile trajectory.
        if !inside_map(grid, source) {
            // Java Ballistica skips the traversal when the source is outside
            // Level.insideMap, then its constructor falls back to [source].
            return Ok(Self {
                path: vec![source],
                source_pos: source,
                collision_pos: source,
                collision_properties: params,
                distance: 0,
            });
        }

        // Define a zero-length ray as a one-cell trajectory.
        if source == target {
            return Ok(Self {
                path: vec![source],
                source_pos: source,
                collision_pos: source,
                collision_properties: params,
                distance: 0,
            });
        }

        let dx_signed = i64::from(to.x) - i64::from(from.x);
        let dy_signed = i64::from(to.y) - i64::from(from.y);
        let dx = dx_signed.abs();
        let dy = dy_signed.abs();
        let step_x = if dx_signed > 0 { 1_i64 } else { -1_i64 };
        let step_y = if dy_signed > 0 { 1_i64 } else { -1_i64 };

        let (step_a, step_b, major, minor) = if dx > dy {
            (step_x, step_y * grid.width() as i64, dx, dy)
        } else {
            (step_y * grid.width() as i64, step_x, dy, dx)
        };

        let stop_target = params.contains(BallisticaParams::STOP_TARGET);
        let stop_chars = params.contains(BallisticaParams::STOP_CHARS);
        let stop_solid = params.contains(BallisticaParams::STOP_SOLID);
        let ignore_soft_solid = params.contains(BallisticaParams::IGNORE_SOFT_SOLID);

        let mut path = Vec::with_capacity(major as usize + 1);
        let mut first_collision = None;
        let mut cell = source as i64;
        let mut error = major / 2;
        let area_i64 = i64::try_from(area).unwrap_or(i64::MAX);

        while cell >= 0 && cell < area_i64 && inside_map(grid, cell as usize) {
            let index = cell as usize;

            // Impassable, non-avoidable terrain without a character collides
            // with the previous path cell rather than the wall itself.
            if first_collision.is_none()
                && stop_solid
                && index != source
                && !passable[index]
                && !avoid[index]
                && !characters[index]
            {
                if let Some(previous) = path.last().copied() {
                    first_collision = Some(previous);
                }
            }

            path.push(index);

            if first_collision.is_none()
                && stop_solid
                && index != source
                && solid[index]
                && !(ignore_soft_solid && (passable[index] || avoid[index]))
            {
                first_collision = Some(index);
            }

            if first_collision.is_none() && index != source && stop_chars && characters[index] {
                first_collision = Some(index);
            }

            if first_collision.is_none() && index == target && stop_target {
                first_collision = Some(index);
            }

            cell += step_a;
            error += minor;
            if error >= major {
                error -= major;
                cell += step_b;
            }
        }

        let collision_pos = first_collision
            .or_else(|| path.last().copied())
            .ok_or(BallisticaError::EmptyTrajectory)?;
        let distance = path
            .iter()
            .position(|&path_cell| path_cell == collision_pos)
            .ok_or(BallisticaError::EmptyTrajectory)?;

        Ok(Self {
            path,
            source_pos: source,
            collision_pos,
            collision_properties: params,
            distance,
        })
    }

    /// Returns an inclusive path segment. Invalid ranges return an empty vec.
    pub fn sub_path(&self, start: usize, end: usize) -> Vec<usize> {
        if start >= self.path.len() {
            return Vec::new();
        }
        let end = end.min(self.path.len() - 1);
        if start > end {
            return Vec::new();
        }
        self.path[start..=end].to_vec()
    }

    /// Returns the segment from the source through the collision cell.
    pub fn path_to_collision(&self) -> Vec<usize> {
        self.sub_path(0, self.distance)
    }
}

fn inside_map(grid: GridSize, index: usize) -> bool {
    let width = grid.width();
    let height = grid.height();
    if width < 3 || height < 3 {
        return false;
    }

    let x = index % width;
    let y = index / width;
    x > 0 && x < width - 1 && y > 0 && y < height - 1
}

fn checked_index(grid: GridSize, point: PointI, is_source: bool) -> Result<usize, BallisticaError> {
    let index = usize::try_from(point.x)
        .ok()
        .zip(usize::try_from(point.y).ok())
        .and_then(|(x, y)| grid.index_of(x, y));

    index.ok_or(if is_source {
        BallisticaError::SourceOutOfBounds {
            x: point.x,
            y: point.y,
        }
    } else {
        BallisticaError::TargetOutOfBounds {
            x: point.x,
            y: point.y,
        }
    })
}

fn validate_len(
    values: &[bool],
    expected: usize,
    error: impl FnOnce(usize, usize) -> BallisticaError,
) -> Result<(), BallisticaError> {
    if values.len() == expected {
        Ok(())
    } else {
        Err(error(expected, values.len()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open_map(
        width: usize,
        height: usize,
    ) -> (GridSize, Vec<bool>, Vec<bool>, Vec<bool>, Vec<bool>) {
        let grid = GridSize::new(width, height).unwrap();
        (
            grid,
            vec![true; grid.area()],
            vec![false; grid.area()],
            vec![false; grid.area()],
            vec![false; grid.area()],
        )
    }

    fn at(grid: GridSize, x: usize, y: usize) -> usize {
        grid.index_of(x, y).unwrap()
    }

    #[test]
    fn horizontal_line_contains_tiles_in_order() {
        let (grid, passable, avoid, solid, characters) = open_map(7, 3);
        let line = Ballistica::build(
            grid,
            PointI::new(1, 1),
            PointI::new(5, 1),
            ProjectileMap::new(&passable, &avoid, &solid, &characters),
            BallisticaParams::WONT_STOP,
        )
        .unwrap();

        assert_eq!(line.path, (8..=12).collect::<Vec<_>>());
        assert_eq!(line.source_pos, 8);
        assert_eq!(line.collision_pos, 12);
        assert_eq!(line.distance, 4);
    }

    #[test]
    fn diagonal_line_uses_legacy_major_axis_tie_rule() {
        let (grid, passable, avoid, solid, characters) = open_map(6, 6);
        let line = Ballistica::build(
            grid,
            PointI::new(1, 1),
            PointI::new(4, 4),
            ProjectileMap::new(&passable, &avoid, &solid, &characters),
            BallisticaParams::WONT_STOP,
        )
        .unwrap();

        assert_eq!(line.path, vec![7, 14, 21, 28]);
    }

    #[test]
    fn target_collision_keeps_the_full_trajectory() {
        let (grid, passable, avoid, solid, characters) = open_map(7, 3);
        let line = Ballistica::build(
            grid,
            PointI::new(1, 1),
            PointI::new(3, 1),
            ProjectileMap::new(&passable, &avoid, &solid, &characters),
            BallisticaParams::STOP_TARGET,
        )
        .unwrap();

        assert_eq!(line.collision_pos, at(grid, 3, 1));
        assert_eq!(line.path, (8..=12).collect::<Vec<_>>());
        assert_eq!(line.path_to_collision(), vec![8, 9, 10]);
    }

    #[test]
    fn impassable_empty_wall_collides_with_previous_tile() {
        let (grid, mut passable, avoid, solid, characters) = open_map(7, 3);
        passable[at(grid, 3, 1)] = false;
        let line = Ballistica::build(
            grid,
            PointI::new(1, 1),
            PointI::new(5, 1),
            ProjectileMap::new(&passable, &avoid, &solid, &characters),
            BallisticaParams::STOP_SOLID,
        )
        .unwrap();

        assert_eq!(line.collision_pos, at(grid, 2, 1));
        assert_eq!(line.distance, 1);
    }

    #[test]
    fn character_on_solid_tile_collides_at_its_own_position() {
        let (grid, mut passable, avoid, mut solid, mut characters) = open_map(7, 3);
        let occupied = at(grid, 3, 1);
        passable[occupied] = false;
        solid[occupied] = true;
        characters[occupied] = true;
        let line = Ballistica::build(
            grid,
            PointI::new(1, 1),
            PointI::new(5, 1),
            ProjectileMap::new(&passable, &avoid, &solid, &characters),
            BallisticaParams::STOP_SOLID | BallisticaParams::STOP_CHARS,
        )
        .unwrap();

        assert_eq!(line.collision_pos, occupied);
    }

    #[test]
    fn ignore_soft_solid_skips_passable_or_avoidable_solids() {
        let (grid, mut passable, mut avoid, mut solid, mut characters) = open_map(7, 3);
        solid[at(grid, 2, 1)] = true;
        avoid[at(grid, 3, 1)] = true;
        solid[at(grid, 3, 1)] = true;
        let hard_wall = at(grid, 4, 1);
        passable[hard_wall] = false;
        characters[hard_wall] = true;
        solid[hard_wall] = true;

        let line = Ballistica::build(
            grid,
            PointI::new(1, 1),
            PointI::new(5, 1),
            ProjectileMap::new(&passable, &avoid, &solid, &characters),
            BallisticaParams::STOP_SOLID | BallisticaParams::IGNORE_SOFT_SOLID,
        )
        .unwrap();

        assert_eq!(line.collision_pos, hard_wall);
    }

    #[test]
    fn sub_path_is_inclusive_and_invalid_ranges_are_empty() {
        let (grid, passable, avoid, solid, characters) = open_map(8, 3);
        let line = Ballistica::build(
            grid,
            PointI::new(1, 1),
            PointI::new(5, 1),
            ProjectileMap::new(&passable, &avoid, &solid, &characters),
            BallisticaParams::WONT_STOP,
        )
        .unwrap();

        assert_eq!(line.sub_path(1, 2), vec![10, 11]);
        assert_eq!(line.sub_path(3, 99), vec![12, 13, 14]);
        assert!(line.sub_path(15, 16).is_empty());
        assert!(line.sub_path(2, 1).is_empty());
    }

    #[test]
    fn same_source_and_target_is_one_cell() {
        let (grid, passable, avoid, solid, characters) = open_map(3, 3);
        let line = Ballistica::build(
            grid,
            PointI::new(1, 1),
            PointI::new(1, 1),
            ProjectileMap::new(&passable, &avoid, &solid, &characters),
            BallisticaParams::PROJECTILE,
        )
        .unwrap();

        assert_eq!(line.path, vec![4]);
        assert_eq!(line.collision_pos, 4);
        assert_eq!(line.distance, 0);
    }

    #[test]
    fn invalid_buffers_and_coordinates_are_rejected() {
        let (grid, passable, avoid, solid, characters) = open_map(3, 3);

        assert_eq!(
            Ballistica::build(
                grid,
                PointI::new(0, 0),
                PointI::new(1, 1),
                ProjectileMap::new(&passable[..8], &avoid, &solid, &characters),
                BallisticaParams::WONT_STOP,
            ),
            Err(BallisticaError::PassabilityLengthMismatch {
                expected: 9,
                actual: 8,
            })
        );
        assert_eq!(
            Ballistica::build(
                grid,
                PointI::new(-1, 0),
                PointI::new(1, 1),
                ProjectileMap::new(&passable, &avoid, &solid, &characters),
                BallisticaParams::WONT_STOP,
            ),
            Err(BallisticaError::SourceOutOfBounds { x: -1, y: 0 })
        );
        assert_eq!(
            Ballistica::build(
                grid,
                PointI::new(0, 0),
                PointI::new(4, 1),
                ProjectileMap::new(&passable, &avoid, &solid, &characters),
                BallisticaParams::WONT_STOP,
            ),
            Err(BallisticaError::TargetOutOfBounds { x: 4, y: 1 })
        );
    }
    #[test]
    fn projectile_path_excludes_outer_border_and_stops_before_border_target() {
        let (grid, passable, avoid, solid, characters) = open_map(5, 5);
        let line = Ballistica::build(
            grid,
            PointI::new(1, 2),
            PointI::new(4, 2),
            ProjectileMap::new(&passable, &avoid, &solid, &characters),
            BallisticaParams::STOP_TARGET,
        )
        .unwrap();

        assert_eq!(
            line.path,
            vec![at(grid, 1, 2), at(grid, 2, 2), at(grid, 3, 2)]
        );
        assert_eq!(line.collision_pos, at(grid, 3, 2));
        assert_eq!(line.distance, 2);
    }

    #[test]
    fn source_on_outer_border_matches_java_single_cell_fallback() {
        let (grid, passable, avoid, solid, characters) = open_map(5, 5);
        let source = at(grid, 0, 2);
        let line = Ballistica::build(
            grid,
            PointI::new(0, 2),
            PointI::new(3, 2),
            ProjectileMap::new(&passable, &avoid, &solid, &characters),
            BallisticaParams::PROJECTILE,
        )
        .unwrap();

        assert_eq!(line.path, vec![source]);
        assert_eq!(line.source_pos, source);
        assert_eq!(line.collision_pos, source);
        assert_eq!(line.distance, 0);
    }
}
