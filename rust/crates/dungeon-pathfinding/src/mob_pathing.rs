// SPDX-License-Identifier: GPL-3.0-or-later
//
// Mob path-cache policy adapted from Shattered Pixel Dungeon Mob.java.
// Copyright (C) 2012-2015 Oleg Dolya
// Shattered Pixel Dungeon portions:
// Copyright (C) 2014-2026 Evan Debenham

//! Deterministic movement-step and cached-path policy for legacy Mob.getCloser.
//!
//! The Java Mob owns a mutable Path cache, asks Dungeon.findPath for both a
//! character-aware route and (while Hunting/Investigating) a temporary
//! character-ignoring route, repairs a blocked first step when possible, and
//! only then moves the actor. This module ports that policy while keeping
//! Actor movement, Mob.modifyPassable, Level maps and visual callbacks outside
//! the simulation kernel.
//!
//! The adapter supplies the two passability snapshots returned by the legacy
//! Dungeon.findPassable variants and the cell-pathability inputs used by
//! Mob.cellIsPathable. The route calculation itself uses the Rust
//! dungeon-pathfinding implementation, whose BFS and descent ordering mirrors
//! PathFinder.NEIGHBOURS8 and PathFinder.dir.
//!
//! All positions are row-major logical cell indices. No renderer or projected
//! coordinates participate in movement.

use std::collections::VecDeque;

use dungeon_core::geometry::PointI;

use crate::{find_path, PathError};

/// Mob states which affect whether a full or character-ignoring route is used.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MobPathState {
    Hunting,
    Investigating,
    Wandering,
    Other,
}

/// Inputs resolved from the current Mob, Level and character registry.
pub struct MobPathContext<'a> {
    pub width: usize,
    pub height: usize,
    pub position: usize,
    pub target: usize,
    pub rooted: bool,
    pub state: MobPathState,
    /// None is a null Java path; Some(empty) is an allocated empty Path.
    pub current_path: Option<&'a [usize]>,

    /// Dungeon.findPassable(..., chars=true): respects visible character
    /// occupancy and the legacy large-character open-space restriction.
    pub full_passable: &'a [bool],
    /// Dungeon.findPassable(..., chars=false): ignores character occupancy
    /// and does not apply the considerLarge restriction.
    pub ignore_characters_passable: &'a [bool],

    /// Inputs for Mob.cellIsPathable. This is distinct from either pathfinder
    /// passability snapshot because it also rejects occupied and non-open
    /// destinations for large mobs.
    pub passable: &'a [bool],
    pub avoid: &'a [bool],
    pub open_space: &'a [bool],
    pub occupied: &'a [bool],
    pub flying: bool,
    pub amok: bool,
    pub large: bool,
}

/// The reason get_closer did or did not return a movement step.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MobPathReason {
    Rooted,
    TargetIsCurrentCell,
    TargetOutsidePlayableMap,
    AdjacentTargetStep,
    AdjacentTargetBlocked,
    ReusedCachedPath,
    RepairedCachedPath,
    RecomputedFullPath,
    RecomputedIgnoringCharacters,
    WaitingForTemporaryBlockage,
    NoPath,
}

/// Result of the pure Mob.getCloser policy.
///
/// `next_step` is the cell passed to the legacy Mob.move method. The returned
/// `remaining_path` is the Path cache after the first step has been removed,
/// exactly as Mob.getCloser does before calling move(). Some(empty) is distinct
/// from None, preserving Java's allocated-empty Path behavior.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MobPathPlan {
    pub next_step: Option<usize>,
    pub remaining_path: Option<Vec<usize>>,
    pub reason: MobPathReason,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MobPathError {
    InvalidDimensions,
    DimensionOverflow,
    PositionOutOfBounds {
        field: &'static str,
        cell: usize,
    },
    PathCellOutOfBounds {
        cell: usize,
    },
    BufferLengthMismatch {
        buffer: &'static str,
        expected: usize,
        actual: usize,
    },
    Pathfinder(PathError),
}

impl core::fmt::Display for MobPathError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::InvalidDimensions => f.write_str("grid width and height must be non-zero"),
            Self::DimensionOverflow => f.write_str("grid area overflows usize"),
            Self::PositionOutOfBounds { field, cell } => {
                write!(f, "{field} cell {cell} is outside the grid")
            }
            Self::PathCellOutOfBounds { cell } => {
                write!(f, "cached path cell {cell} is outside the grid")
            }
            Self::BufferLengthMismatch {
                buffer,
                expected,
                actual,
            } => write!(f, "{buffer} has {actual} cells; expected {expected}"),
            Self::Pathfinder(error) => write!(f, "pathfinder failed: {error}"),
        }
    }
}

impl std::error::Error for MobPathError {}

impl From<PathError> for MobPathError {
    fn from(value: PathError) -> Self {
        Self::Pathfinder(value)
    }
}

fn grid_area(width: usize, height: usize) -> Result<usize, MobPathError> {
    if width == 0 || height == 0 {
        return Err(MobPathError::InvalidDimensions);
    }
    width
        .checked_mul(height)
        .ok_or(MobPathError::DimensionOverflow)
}

fn coordinates(width: usize, cell: usize) -> (usize, usize) {
    (cell % width, cell / width)
}

fn chebyshev_distance(width: usize, a: usize, b: usize) -> usize {
    let (ax, ay) = coordinates(width, a);
    let (bx, by) = coordinates(width, b);
    ax.abs_diff(bx).max(ay.abs_diff(by))
}

fn adjacent(width: usize, a: usize, b: usize) -> bool {
    a != b && chebyshev_distance(width, a, b) == 1
}

/// Level.insideMap excludes the outer border ring.
fn inside_playable_map(width: usize, height: usize, cell: usize) -> bool {
    if width < 3 || height < 3 {
        return false;
    }
    let (x, y) = coordinates(width, cell);
    x > 0 && y > 0 && x < width - 1 && y < height - 1
}

/// Resolved terrain and actor facts required by Mob.cellIsPathable.
#[derive(Clone, Copy)]
pub struct MobCellPathability<'a> {
    pub passable: &'a [bool],
    pub avoid: &'a [bool],
    pub open_space: &'a [bool],
    pub occupied: &'a [bool],
    pub flying: bool,
    pub amok: bool,
    pub large: bool,
}

/// Flying or Amok mobs may enter avoid cells, but not arbitrary solids.
pub fn mob_cell_is_pathable(cell: usize, state: MobCellPathability<'_>) -> bool {
    let area = state.passable.len();
    if cell >= area
        || state.avoid.len() != area
        || state.open_space.len() != area
        || state.occupied.len() != area
    {
        return false;
    }

    let can_enter_terrain =
        state.passable[cell] || ((state.flying || state.amok) && state.avoid[cell]);
    can_enter_terrain && (!state.large || state.open_space[cell]) && !state.occupied[cell]
}

fn validate_context(context: &MobPathContext<'_>) -> Result<usize, MobPathError> {
    let area = grid_area(context.width, context.height)?;
    for (field, cell) in [("position", context.position), ("target", context.target)] {
        if cell >= area {
            return Err(MobPathError::PositionOutOfBounds { field, cell });
        }
    }

    for (buffer, actual) in [
        ("full passability", context.full_passable.len()),
        (
            "character-ignoring passability",
            context.ignore_characters_passable.len(),
        ),
        ("passable", context.passable.len()),
        ("avoid", context.avoid.len()),
        ("open space", context.open_space.len()),
        ("occupied", context.occupied.len()),
    ] {
        if actual != area {
            return Err(MobPathError::BufferLengthMismatch {
                buffer,
                expected: area,
                actual,
            });
        }
    }

    if let Some(path) = context.current_path {
        for &cell in path {
            if cell >= area {
                return Err(MobPathError::PathCellOutOfBounds { cell });
            }
        }
    }
    Ok(area)
}

fn path_cells(
    width: usize,
    height: usize,
    passable: &[bool],
    start: usize,
    target: usize,
) -> Result<Option<VecDeque<usize>>, MobPathError> {
    let route = find_path(
        width,
        height,
        passable,
        PointI::new((start % width) as i32, (start / width) as i32),
        PointI::new((target % width) as i32, (target / width) as i32),
    )?;

    Ok(route.map(|cells| {
        cells
            .into_iter()
            .map(|point| point.y as usize * width + point.x as usize)
            .collect()
    }))
}

fn pathable(context: &MobPathContext<'_>, cell: usize) -> bool {
    mob_cell_is_pathable(
        cell,
        MobCellPathability {
            passable: context.passable,
            avoid: context.avoid,
            open_space: context.open_space,
            occupied: context.occupied,
            flying: context.flying,
            amok: context.amok,
            large: context.large,
        },
    )
}

/// Ordered neighbours matching PathFinder.NEIGHBOURS8:
/// NW, N, NE, W, E, SW, S, SE.
fn neighbours8(width: usize, height: usize, cell: usize) -> [Option<usize>; 8] {
    let (x, y) = coordinates(width, cell);
    let west = x.checked_sub(1);
    let east = (x + 1 < width).then_some(x + 1);
    let north = y.checked_sub(1);
    let south = (y + 1 < height).then_some(y + 1);
    let make = |x: Option<usize>, y: Option<usize>| match (x, y) {
        (Some(x), Some(y)) => Some(y * width + x),
        _ => None,
    };

    [
        make(west, north),
        make(Some(x), north),
        make(east, north),
        make(west, Some(y)),
        make(east, Some(y)),
        make(west, south),
        make(Some(x), south),
        make(east, south),
    ]
}

fn into_vec(path: Option<VecDeque<usize>>) -> Option<Vec<usize>> {
    path.map(|cells| cells.into_iter().collect())
}

/// Port of the deterministic Mob.getCloser policy.
///
/// The adapter prepares the same two passability maps used by
/// Dungeon.findPath(this, target, passable, fieldOfView, true/false):
/// `full_passable` blocks visible actors and applies the full large-mob
/// restriction; `ignore_characters_passable` ignores actors and follows the
/// legacy overload's considerLarge=false behavior. No RNG is consumed here.
pub fn get_closer(context: &MobPathContext<'_>) -> Result<MobPathPlan, MobPathError> {
    validate_context(context)?;

    let original_path = context.current_path.map(<[usize]>::to_vec);
    if context.rooted {
        return Ok(MobPathPlan {
            next_step: None,
            remaining_path: original_path,
            reason: MobPathReason::Rooted,
        });
    }
    if context.target == context.position {
        return Ok(MobPathPlan {
            next_step: None,
            remaining_path: original_path,
            reason: MobPathReason::TargetIsCurrentCell,
        });
    }
    if !inside_playable_map(context.width, context.height, context.target) {
        return Ok(MobPathPlan {
            next_step: None,
            remaining_path: original_path,
            reason: MobPathReason::TargetOutsidePlayableMap,
        });
    }

    // An adjacent target always discards the cached route and attempts a
    // direct move, even when that cell is occupied or otherwise unpathable.
    if adjacent(context.width, context.position, context.target) {
        let can_step = pathable(context, context.target);
        return Ok(MobPathPlan {
            next_step: can_step.then_some(context.target),
            remaining_path: None,
            reason: if can_step {
                MobPathReason::AdjacentTargetStep
            } else {
                MobPathReason::AdjacentTargetBlocked
            },
        });
    }

    let distance = chebyshev_distance(context.width, context.position, context.target);
    let long_factor = if context.state == MobPathState::Wandering {
        2.0_f32
    } else {
        1.33_f32
    };
    let mut path: Option<VecDeque<usize>> = context
        .current_path
        .map(|cells| cells.iter().copied().collect());
    let mut new_path = path.as_ref().map_or(true, |cached| {
        cached.is_empty()
            || !adjacent(
                context.width,
                context.position,
                *cached.front().expect("non-empty"),
            )
            || (cached.len() as f32) > long_factor * (distance as f32)
    });
    let mut reason = MobPathReason::ReusedCachedPath;

    // Adjust a cached path's tail when the new target is adjacent to it. This
    // preserves the legacy shortening/extension decisions instead of forcing a
    // complete route search after every target change.
    if !new_path {
        if let Some(cached) = path.as_mut() {
            let last = *cached.back().expect("non-empty cached path");
            if last != context.target {
                if adjacent(context.width, context.target, last) {
                    let removed_last = cached.pop_back().expect("last cell exists");
                    if cached.is_empty() {
                        if adjacent(context.width, context.target, context.position) {
                            cached.push_back(context.target);
                        } else {
                            cached.push_back(removed_last);
                            cached.push_back(context.target);
                        }
                    } else {
                        let previous_last = *cached.back().expect("path remains non-empty");
                        if previous_last == context.target {
                            // The new target is already one step earlier in the path.
                        } else if adjacent(context.width, context.target, previous_last) {
                            cached.push_back(context.target);
                        } else {
                            cached.push_back(removed_last);
                            cached.push_back(context.target);
                        }
                    }
                } else {
                    new_path = true;
                }
            }
        }
    }

    // Validate the first cached step. If it is blocked, try the same ordered
    // one-cell detour used by PathFinder.NEIGHBOURS8 before rebuilding.
    if !new_path {
        if let Some(cached) = path.as_mut() {
            let next_cell = cached.pop_front().expect("valid cache is non-empty");
            if !pathable(context, next_cell) {
                new_path = true;
                if let Some(&following_cell) = cached.front() {
                    for neighbour in neighbours8(context.width, context.height, next_cell)
                        .into_iter()
                        .flatten()
                    {
                        if adjacent(context.width, context.position, neighbour)
                            && adjacent(context.width, neighbour, following_cell)
                            && pathable(context, neighbour)
                        {
                            cached.push_front(neighbour);
                            new_path = false;
                            reason = MobPathReason::RepairedCachedPath;
                            break;
                        }
                    }
                }
            } else {
                cached.push_front(next_cell);
            }
        }
    }

    if new_path {
        let full_path = path_cells(
            context.width,
            context.height,
            context.full_passable,
            context.position,
            context.target,
        )?;

        if !matches!(
            context.state,
            MobPathState::Hunting | MobPathState::Investigating
        ) {
            path = full_path;
            reason = MobPathReason::RecomputedFullPath;
        } else {
            // Alert mobs do not immediately take a very long detour around
            // other characters if ignoring them yields a much shorter route.
            let ignore_characters_path = path_cells(
                context.width,
                context.height,
                context.ignore_characters_passable,
                context.position,
                context.target,
            )?;

            let prefer_ignore_characters = ignore_characters_path.as_ref().is_some_and(|ignore| {
                full_path
                    .as_ref()
                    .map_or(true, |full| full.len() > ignore.len().saturating_mul(2))
            });

            if prefer_ignore_characters {
                path = ignore_characters_path;
                reason = MobPathReason::RecomputedIgnoringCharacters;

                // The shorter route may be blocked by a character. In that
                // case Mob.getCloser waits without consuming the cached step.
                if path
                    .as_ref()
                    .and_then(VecDeque::front)
                    .is_some_and(|&first| !pathable(context, first))
                {
                    return Ok(MobPathPlan {
                        next_step: None,
                        remaining_path: into_vec(path),
                        reason: MobPathReason::WaitingForTemporaryBlockage,
                    });
                }
            } else {
                path = full_path;
                reason = MobPathReason::RecomputedFullPath;
            }
        }
    }

    let Some(mut path) = path else {
        return Ok(MobPathPlan {
            next_step: None,
            remaining_path: None,
            reason: MobPathReason::NoPath,
        });
    };
    let Some(next_step) = path.pop_front() else {
        return Ok(MobPathPlan {
            next_step: None,
            remaining_path: Some(Vec::new()),
            reason: MobPathReason::NoPath,
        });
    };

    Ok(MobPathPlan {
        next_step: Some(next_step),
        remaining_path: Some(path.into()),
        reason,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cell_pathability<'a>(
        passable: &'a [bool],
        avoid: &'a [bool],
        open_space: &'a [bool],
        occupied: &'a [bool],
        flying: bool,
        amok: bool,
        large: bool,
    ) -> MobCellPathability<'a> {
        MobCellPathability {
            passable,
            avoid,
            open_space,
            occupied,
            flying,
            amok,
            large,
        }
    }

    struct TestMaps<'a> {
        full_passable: &'a [bool],
        ignore_characters_passable: &'a [bool],
        passable: &'a [bool],
        avoid: &'a [bool],
        open_space: &'a [bool],
        occupied: &'a [bool],
    }

    fn context<'a>(
        position: usize,
        target: usize,
        state: MobPathState,
        current_path: Option<&'a [usize]>,
        maps: TestMaps<'a>,
    ) -> MobPathContext<'a> {
        MobPathContext {
            width: 7,
            height: 7,
            position,
            target,
            rooted: false,
            state,
            current_path,
            full_passable: maps.full_passable,
            ignore_characters_passable: maps.ignore_characters_passable,
            passable: maps.passable,
            avoid: maps.avoid,
            open_space: maps.open_space,
            occupied: maps.occupied,
            flying: false,
            amok: false,
            large: false,
        }
    }

    fn pathable_maps() -> (Vec<bool>, Vec<bool>, Vec<bool>, Vec<bool>) {
        (
            vec![true; 49],
            vec![false; 49],
            vec![true; 49],
            vec![false; 49],
        )
    }

    #[test]
    fn cell_pathability_preserves_flying_amok_large_and_occupancy_rules() {
        let mut passable = [false; 4];
        let mut avoid = [false; 4];
        let open_space = [true, true, false, true];
        let mut occupied = [false; 4];

        avoid[0] = true;
        assert!(mob_cell_is_pathable(
            0,
            cell_pathability(
                &passable,
                &avoid,
                &open_space,
                &occupied,
                true,
                false,
                false
            )
        ));
        assert!(mob_cell_is_pathable(
            0,
            cell_pathability(
                &passable,
                &avoid,
                &open_space,
                &occupied,
                false,
                true,
                false
            )
        ));
        assert!(!mob_cell_is_pathable(
            0,
            cell_pathability(
                &passable,
                &avoid,
                &open_space,
                &occupied,
                false,
                false,
                false
            )
        ));
        assert!(!mob_cell_is_pathable(
            2,
            cell_pathability(
                &passable,
                &avoid,
                &open_space,
                &occupied,
                true,
                false,
                true
            )
        ));

        passable[1] = true;
        occupied[1] = true;
        assert!(!mob_cell_is_pathable(
            1,
            cell_pathability(
                &passable,
                &avoid,
                &open_space,
                &occupied,
                false,
                false,
                false
            )
        ));
        assert!(!mob_cell_is_pathable(
            4,
            cell_pathability(
                &passable,
                &avoid,
                &open_space,
                &occupied,
                true,
                false,
                false
            )
        ));
    }

    #[test]
    fn rooted_same_cell_and_outer_border_targets_do_not_change_the_cache() {
        let (passable, avoid, open, occupied) = pathable_maps();
        let full = [true; 49];
        let current_path = [9, 10];
        let mut input = context(
            8,
            10,
            MobPathState::Hunting,
            Some(&current_path),
            TestMaps {
                full_passable: &full,
                ignore_characters_passable: &full,
                passable: &passable,
                avoid: &avoid,
                open_space: &open,
                occupied: &occupied,
            },
        );
        input.rooted = true;
        let result = get_closer(&input).unwrap();
        assert_eq!(result.reason, MobPathReason::Rooted);
        assert_eq!(result.remaining_path, Some(vec![9, 10]));

        input.rooted = false;
        input.target = 8;
        let result = get_closer(&input).unwrap();
        assert_eq!(result.reason, MobPathReason::TargetIsCurrentCell);
        assert_eq!(result.remaining_path, Some(vec![9, 10]));

        input.target = 3; // top border
        let result = get_closer(&input).unwrap();
        assert_eq!(result.reason, MobPathReason::TargetOutsidePlayableMap);
        assert_eq!(result.remaining_path, Some(vec![9, 10]));
    }

    #[test]
    fn adjacent_target_clears_cached_path_and_uses_cell_pathability() {
        let (passable, avoid, open, mut occupied) = pathable_maps();
        let full = [true; 49];
        let cached = [9, 10];
        let input = context(
            8,
            9,
            MobPathState::Hunting,
            Some(&cached),
            TestMaps {
                full_passable: &full,
                ignore_characters_passable: &full,
                passable: &passable,
                avoid: &avoid,
                open_space: &open,
                occupied: &occupied,
            },
        );
        let result = get_closer(&input).unwrap();
        assert_eq!(result.next_step, Some(9));
        assert_eq!(result.remaining_path, None);
        assert_eq!(result.reason, MobPathReason::AdjacentTargetStep);

        occupied[9] = true;
        let blocked = context(
            8,
            9,
            MobPathState::Hunting,
            Some(&cached),
            TestMaps {
                full_passable: &full,
                ignore_characters_passable: &full,
                passable: &passable,
                avoid: &avoid,
                open_space: &open,
                occupied: &occupied,
            },
        );
        let result = get_closer(&blocked).unwrap();
        assert_eq!(result.next_step, None);
        assert_eq!(result.remaining_path, None);
        assert_eq!(result.reason, MobPathReason::AdjacentTargetBlocked);
    }

    #[test]
    fn valid_cached_path_is_reused_without_recomputing() {
        let (passable, avoid, open, occupied) = pathable_maps();
        let cached = [9, 10];
        // If route generation were called, this map would deliberately yield no route.
        let none = [false; 49];
        let input = context(
            8,
            10,
            MobPathState::Wandering,
            Some(&cached),
            TestMaps {
                full_passable: &none,
                ignore_characters_passable: &none,
                passable: &passable,
                avoid: &avoid,
                open_space: &open,
                occupied: &occupied,
            },
        );

        let result = get_closer(&input).unwrap();
        assert_eq!(result.next_step, Some(9));
        assert_eq!(result.remaining_path, Some(vec![10]));
        assert_eq!(result.reason, MobPathReason::ReusedCachedPath);
    }

    #[test]
    fn blocked_cached_first_step_is_repaired_using_legacy_neighbour_order() {
        let (mut passable, avoid, open, occupied) = pathable_maps();
        let cached = [9, 10];
        passable[9] = false;
        let full = [true; 49];
        let input = context(
            8,
            10,
            MobPathState::Hunting,
            Some(&cached),
            TestMaps {
                full_passable: &full,
                ignore_characters_passable: &full,
                passable: &passable,
                avoid: &avoid,
                open_space: &open,
                occupied: &occupied,
            },
        );

        let result = get_closer(&input).unwrap();
        // Cell 2 is the first valid detour in legacy NW, N, NE, W, E, SW, S, SE order.
        assert_eq!(result.next_step, Some(2));
        assert_eq!(result.remaining_path, Some(vec![10]));
        assert_eq!(result.reason, MobPathReason::RepairedCachedPath);
    }

    #[test]
    fn target_change_extends_cached_path_when_new_target_is_adjacent_to_its_tail() {
        let (passable, avoid, open, occupied) = pathable_maps();
        let full = [true; 49];
        let cached = [9, 10, 16];
        let input = context(
            8,
            17,
            MobPathState::Wandering,
            Some(&cached),
            TestMaps {
                full_passable: &full,
                ignore_characters_passable: &full,
                passable: &passable,
                avoid: &avoid,
                open_space: &open,
                occupied: &occupied,
            },
        );

        let result = get_closer(&input).unwrap();
        assert_eq!(result.next_step, Some(9));
        assert_eq!(result.remaining_path, Some(vec![10, 17]));
        assert_eq!(result.reason, MobPathReason::ReusedCachedPath);
    }

    #[test]
    fn hunting_uses_a_shorter_character_ignoring_path_only_when_full_path_is_missing() {
        let (passable, avoid, open, occupied) = pathable_maps();
        let no_path = [false; 49];
        let open_map = [true; 49];
        let input = context(
            8,
            40,
            MobPathState::Hunting,
            None,
            TestMaps {
                full_passable: &no_path,
                ignore_characters_passable: &open_map,
                passable: &passable,
                avoid: &avoid,
                open_space: &open,
                occupied: &occupied,
            },
        );

        let result = get_closer(&input).unwrap();
        assert_eq!(result.next_step, Some(16));
        assert_eq!(result.reason, MobPathReason::RecomputedIgnoringCharacters);
        assert_eq!(result.remaining_path, Some(vec![24, 32, 40]));
    }

    #[test]
    fn hunting_waits_without_consuming_a_character_blocked_ignored_path() {
        let (mut passable, avoid, open, occupied) = pathable_maps();
        let no_path = [false; 49];
        let open_map = [true; 49];
        // From cell 8 to cell 40, the first PathFinder descent step is 16.
        passable[16] = false;
        let input = context(
            8,
            40,
            MobPathState::Hunting,
            None,
            TestMaps {
                full_passable: &no_path,
                ignore_characters_passable: &open_map,
                passable: &passable,
                avoid: &avoid,
                open_space: &open,
                occupied: &occupied,
            },
        );

        let result = get_closer(&input).unwrap();
        assert_eq!(result.next_step, None);
        assert_eq!(result.remaining_path, Some(vec![16, 24, 32, 40]));
        assert_eq!(result.reason, MobPathReason::WaitingForTemporaryBlockage);
    }

    #[test]
    fn wandering_does_not_use_character_ignoring_path_when_full_path_is_missing() {
        let (passable, avoid, open, occupied) = pathable_maps();
        let no_path = [false; 49];
        let open_map = [true; 49];
        let input = context(
            8,
            40,
            MobPathState::Wandering,
            None,
            TestMaps {
                full_passable: &no_path,
                ignore_characters_passable: &open_map,
                passable: &passable,
                avoid: &avoid,
                open_space: &open,
                occupied: &occupied,
            },
        );

        let result = get_closer(&input).unwrap();
        assert_eq!(result.next_step, None);
        assert_eq!(result.remaining_path, None);
        assert_eq!(result.reason, MobPathReason::NoPath);
    }

    #[test]
    fn hunting_keeps_full_path_when_ignore_characters_route_is_not_twice_as_short() {
        let (passable, avoid, open, occupied) = pathable_maps();
        let open_map = [true; 49];
        let input = context(
            8,
            40,
            MobPathState::Hunting,
            None,
            TestMaps {
                full_passable: &open_map,
                ignore_characters_passable: &open_map,
                passable: &passable,
                avoid: &avoid,
                open_space: &open,
                occupied: &occupied,
            },
        );

        let result = get_closer(&input).unwrap();
        assert_eq!(result.reason, MobPathReason::RecomputedFullPath);
        assert_eq!(result.next_step, Some(16));
    }

    #[test]
    fn invalid_grid_buffers_and_positions_are_reported() {
        let (passable, avoid, open, occupied) = pathable_maps();
        let valid = [true; 49];
        let mut input = context(
            8,
            40,
            MobPathState::Hunting,
            None,
            TestMaps {
                full_passable: &valid,
                ignore_characters_passable: &valid,
                passable: &passable,
                avoid: &avoid,
                open_space: &open,
                occupied: &occupied,
            },
        );

        input.target = 49;
        assert_eq!(
            get_closer(&input),
            Err(MobPathError::PositionOutOfBounds {
                field: "target",
                cell: 49
            })
        );

        input.target = 40;
        let short = [true; 48];
        input.full_passable = &short;
        assert_eq!(
            get_closer(&input),
            Err(MobPathError::BufferLengthMismatch {
                buffer: "full passability",
                expected: 49,
                actual: 48,
            })
        );
    }
}
