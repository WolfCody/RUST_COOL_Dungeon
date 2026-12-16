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
//! Navigation composes both masks from live actor and terrain data. The
//! compatibility adapter supplies the two passability snapshots returned by the legacy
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

/// Resolved logical cell maps and mob capabilities used by Mob.cellIsPathable.
#[derive(Clone, Copy, Debug)]
pub struct MobCellPathability<'a> {
    pub passable: &'a [bool],
    pub avoid: &'a [bool],
    pub open_space: &'a [bool],
    pub occupied: &'a [bool],
    pub flying: bool,
    pub amok: bool,
    pub large: bool,
}

/// Mob.cellIsPathable, with the actor/buff facts and cell maps resolved by the
/// adapter. Flying or Amok mobs may enter avoid cells, but not arbitrary solids.
pub fn mob_cell_is_pathable(cell: usize, context: &MobCellPathability<'_>) -> bool {
    let MobCellPathability {
        passable,
        avoid,
        open_space,
        occupied,
        flying,
        amok,
        large,
    } = *context;
    let area = passable.len();
    if cell >= area || avoid.len() != area || open_space.len() != area || occupied.len() != area {
        return false;
    }

    let can_enter_terrain = passable[cell] || ((flying || amok) && avoid[cell]);
    can_enter_terrain && (!large || open_space[cell]) && !occupied[cell]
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
        &MobCellPathability {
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

/// Terrain exceptions supplied by built-in Char.modifyPassable implementations.
/// A guardian's AI target can differ from the current movement destination.
#[derive(Clone, Copy)]
pub enum TerrainRule<'a> {
    Normal,
    Wisp {
        map: &'a [i32],
        crystal: i32,
    },
    Guardian {
        map: &'a [i32],
        crystal: i32,
        target: usize,
    },
}

pub struct LiveMob<'a> {
    pub width: usize,
    pub height: usize,
    pub position: usize,
    pub target: usize,
    pub state: MobPathState,
    pub path: Option<&'a [usize]>,
    pub passable: &'a [bool],
    pub avoid: &'a [bool],
    pub open_space: &'a [bool],
    pub visible: &'a [u8],
    pub positions: &'a [i32],
    pub flying: bool,
    pub amok: bool,
    pub large: bool,
    pub terrain: TerrainRule<'a>,
}

/// Per-thread working memory. The two routing policies have different large
/// actor and occupancy rules. Both share the original collision inputs.
#[derive(Default)]
pub struct Navigation {
    full: Vec<bool>,
    ignore: Vec<bool>,
    occupied: Vec<bool>,
    distances: Vec<i32>,
    queue: Vec<i32>,
    guardian_distance: Vec<i32>,
}

fn prepare<T: Copy>(buf: &mut Vec<T>, n: usize, value: T) -> Option<()> {
    buf.try_reserve(n.saturating_sub(buf.len())).ok()?;
    buf.resize(n, value);
    Some(())
}

impl Navigation {
    /// Last public PathFinder.distance produced by CrystalGuardian.modifyPassable.
    pub fn guardian_distance(&self) -> &[i32] {
        &self.guardian_distance
    }

    fn compose(&mut self, mob: &LiveMob<'_>) -> Option<()> {
        let area = grid_area(mob.width, mob.height).ok()?;
        if area > i32::MAX as usize
            || mob.position >= area
            || mob.target >= area
            || [
                mob.passable.len(),
                mob.avoid.len(),
                mob.open_space.len(),
                mob.visible.len(),
            ]
            .into_iter()
            .any(|n| n != area)
        {
            return None;
        }
        prepare(&mut self.full, area, false)?;
        prepare(&mut self.ignore, area, false)?;
        prepare(&mut self.occupied, area, false)?;
        prepare(&mut self.distances, area, 0)?;
        prepare(&mut self.queue, area, 0)?;
        self.guardian_distance.clear();
        self.occupied.fill(false);
        for &cell in mob.positions {
            *self.occupied.get_mut(cell as usize)? = true;
        }
        for i in 0..area {
            let open = mob.passable[i] || ((mob.flying || mob.amok) && mob.avoid[i]);
            self.ignore[i] = open;
            self.full[i] = open && (!mob.large || mob.open_space[i]);
        }
        // The terrain hook runs after the clearance filter and before actors.
        // Guardians make their detour decision independently for each map.
        for mask in [&mut self.full, &mut self.ignore] {
            let (map, crystal) = match mob.terrain {
                TerrainRule::Normal => continue,
                TerrainRule::Wisp { map, crystal } => (map, crystal),
                TerrainRule::Guardian {
                    map,
                    crystal,
                    target,
                } => {
                    if mob.state != MobPathState::Hunting {
                        continue;
                    }
                    if target >= area {
                        return None;
                    }
                    prepare(&mut self.guardian_distance, area, 0)?;
                    crate::build_distance_map_into(
                        crate::DistanceMapRequest {
                            width: mob.width,
                            height: mob.height,
                            destination: PointI::new(
                                (target % mob.width) as i32,
                                (target / mob.width) as i32,
                            ),
                            limit: None,
                            stop_at: None,
                        },
                        mask,
                        &mut self.guardian_distance,
                        &mut self.queue,
                    )
                    .ok()?;
                    let direct = chebyshev_distance(mob.width, mob.position, target);
                    if self.guardian_distance[mob.position] as usize <= 2 * direct {
                        continue;
                    }
                    (map, crystal)
                }
            };
            if map.len() != area {
                return None;
            }
            for (cell, &tile) in mask.iter_mut().zip(map) {
                *cell |= tile == crystal;
            }
        }
        for &cell in mob.positions {
            let i = cell as usize;
            if mob.visible[i] != 0 {
                self.full[i] = false;
            }
        }
        Some(())
    }

    /// Run after the caller's rooted, same-cell and border guards.
    pub fn plan(&mut self, mob: &LiveMob<'_>) -> Option<MobPathPlan> {
        self.compose(mob)?;
        let context = MobPathContext {
            width: mob.width,
            height: mob.height,
            position: mob.position,
            target: mob.target,
            rooted: false,
            state: mob.state,
            current_path: mob.path,
            full_passable: &self.full,
            ignore_characters_passable: &self.ignore,
            passable: mob.passable,
            avoid: mob.avoid,
            open_space: mob.open_space,
            occupied: &self.occupied,
            flying: mob.flying,
            amok: mob.amok,
            large: mob.large,
        };
        get_closer_using(&context, |w, h, mask, start, target| {
            let point = |i: usize| PointI::new((i % w) as i32, (i / w) as i32);
            Ok(crate::find_path_into(
                w,
                h,
                mask,
                point(start),
                point(target),
                &mut self.distances,
                &mut self.queue,
            )?
            .map(|route| {
                route
                    .into_iter()
                    .map(|p| p.y as usize * w + p.x as usize)
                    .collect()
            }))
        })
        .ok()
    }
}

/// Port of the deterministic Mob.getCloser policy.
///
/// The adapter prepares the same two passability maps used by
/// Dungeon.findPath(this, target, passable, fieldOfView, true/false):
/// `full_passable` blocks visible actors and applies the full large-mob
/// restriction; `ignore_characters_passable` ignores actors and follows the
/// legacy overload's considerLarge=false behavior. No RNG is consumed here.
pub fn get_closer(context: &MobPathContext<'_>) -> Result<MobPathPlan, MobPathError> {
    get_closer_using(context, path_cells)
}

fn get_closer_using(
    context: &MobPathContext<'_>,
    mut route: impl FnMut(
        usize,
        usize,
        &[bool],
        usize,
        usize,
    ) -> Result<Option<VecDeque<usize>>, MobPathError>,
) -> Result<MobPathPlan, MobPathError> {
    validate_context(context)?;

    let original_path = || context.current_path.map(<[usize]>::to_vec);
    if context.rooted {
        return Ok(MobPathPlan {
            next_step: None,
            remaining_path: original_path(),
            reason: MobPathReason::Rooted,
        });
    }
    if context.target == context.position {
        return Ok(MobPathPlan {
            next_step: None,
            remaining_path: original_path(),
            reason: MobPathReason::TargetIsCurrentCell,
        });
    }
    if !inside_playable_map(context.width, context.height, context.target) {
        return Ok(MobPathPlan {
            next_step: None,
            remaining_path: original_path(),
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
    let mut new_path = match path.as_ref() {
        None => true,
        Some(cached) => {
            cached.is_empty()
                || !adjacent(
                    context.width,
                    context.position,
                    *cached.front().expect("non-empty"),
                )
                || (cached.len() as f32) > long_factor * (distance as f32)
        }
    };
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
        let full_path = route(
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
            let ignore_characters_path = route(
                context.width,
                context.height,
                context.ignore_characters_passable,
                context.position,
                context.target,
            )?;

            let prefer_ignore_characters = match ignore_characters_path.as_ref() {
                None => false,
                Some(ignore) => match full_path.as_ref() {
                    None => true,
                    Some(full) => full.len() > ignore.len().saturating_mul(2),
                },
            };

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

    #[allow(clippy::too_many_arguments)]
    fn context<'a>(
        position: usize,
        target: usize,
        state: MobPathState,
        current_path: Option<&'a [usize]>,
        full_passable: &'a [bool],
        ignore_characters_passable: &'a [bool],
        passable: &'a [bool],
        avoid: &'a [bool],
        open_space: &'a [bool],
        occupied: &'a [bool],
    ) -> MobPathContext<'a> {
        MobPathContext {
            width: 7,
            height: 7,
            position,
            target,
            rooted: false,
            state,
            current_path,
            full_passable,
            ignore_characters_passable,
            passable,
            avoid,
            open_space,
            occupied,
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
            &MobCellPathability {
                passable: &passable,
                avoid: &avoid,
                open_space: &open_space,
                occupied: &occupied,
                flying: true,
                amok: false,
                large: false,
            },
        ));
        assert!(mob_cell_is_pathable(
            0,
            &MobCellPathability {
                passable: &passable,
                avoid: &avoid,
                open_space: &open_space,
                occupied: &occupied,
                flying: false,
                amok: true,
                large: false,
            },
        ));
        assert!(!mob_cell_is_pathable(
            0,
            &MobCellPathability {
                passable: &passable,
                avoid: &avoid,
                open_space: &open_space,
                occupied: &occupied,
                flying: false,
                amok: false,
                large: false,
            },
        ));
        assert!(!mob_cell_is_pathable(
            2,
            &MobCellPathability {
                passable: &passable,
                avoid: &avoid,
                open_space: &open_space,
                occupied: &occupied,
                flying: true,
                amok: false,
                large: true,
            },
        ));

        passable[1] = true;
        occupied[1] = true;
        assert!(!mob_cell_is_pathable(
            1,
            &MobCellPathability {
                passable: &passable,
                avoid: &avoid,
                open_space: &open_space,
                occupied: &occupied,
                flying: false,
                amok: false,
                large: false,
            },
        ));
        assert!(!mob_cell_is_pathable(
            4,
            &MobCellPathability {
                passable: &passable,
                avoid: &avoid,
                open_space: &open_space,
                occupied: &occupied,
                flying: true,
                amok: false,
                large: false,
            },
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
            &full,
            &full,
            &passable,
            &avoid,
            &open,
            &occupied,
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
            &full,
            &full,
            &passable,
            &avoid,
            &open,
            &occupied,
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
            &full,
            &full,
            &passable,
            &avoid,
            &open,
            &occupied,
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
            &none,
            &none,
            &passable,
            &avoid,
            &open,
            &occupied,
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
            &full,
            &full,
            &passable,
            &avoid,
            &open,
            &occupied,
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
            &full,
            &full,
            &passable,
            &avoid,
            &open,
            &occupied,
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
            &no_path,
            &open_map,
            &passable,
            &avoid,
            &open,
            &occupied,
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
            &no_path,
            &open_map,
            &passable,
            &avoid,
            &open,
            &occupied,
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
            &no_path,
            &open_map,
            &passable,
            &avoid,
            &open,
            &occupied,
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
            &open_map,
            &open_map,
            &passable,
            &avoid,
            &open,
            &occupied,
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
            &valid,
            &valid,
            &passable,
            &avoid,
            &open,
            &occupied,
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

#[cfg(test)]
mod live_tests {
    use super::*;

    fn actor<'a>(pass: &'a [bool; 25], avoid: &'a [bool; 25], open: &'a [bool; 25]) -> LiveMob<'a> {
        LiveMob {
            width: 5,
            height: 5,
            position: 11,
            target: 13,
            state: MobPathState::Hunting,
            path: None,
            passable: pass,
            avoid,
            open_space: open,
            visible: &[0; 25],
            positions: &[],
            flying: false,
            amok: false,
            large: false,
            terrain: TerrainRule::Normal,
        }
    }

    #[test]
    fn all_combinations_of_visibility_occupancy_and_movement_rules() {
        let mut work = Navigation::default();
        for bits in 0u16..512 {
            let pass = [bits & 1 != 0; 25];
            let avoid = [bits & 2 != 0; 25];
            let open = [bits & 4 != 0; 25];
            let visible = [u8::from(bits & 8 != 0); 25];
            let occupied = bits & 16 != 0;
            let wisp = bits & 32 != 0;
            let mut m = actor(&pass, &avoid, &open);
            m.visible = &visible;
            if occupied {
                m.positions = &[12, 12];
            }
            if wisp {
                m.terrain = TerrainRule::Wisp {
                    map: &[35; 25],
                    crystal: 35,
                };
            }
            m.flying = bits & 64 != 0;
            m.amok = bits & 128 != 0;
            m.large = bits & 256 != 0;
            work.compose(&m).unwrap();
            let mut full = pass[12];
            if m.flying || m.amok {
                full |= avoid[12];
            }
            let ignore = full || wisp;
            if m.large {
                full &= open[12];
            }
            if wisp {
                full = true;
            }
            if occupied && visible[12] != 0 {
                full = false;
            }
            assert_eq!(work.full[12], full, "flags {bits}");
            assert_eq!(work.ignore[12], ignore, "flags {bits}");
            assert_eq!(work.occupied[12], occupied);
        }
    }

    #[test]
    fn guardians_measure_both_routes_before_blocking_visible_actors() {
        let mut open = [true; 25];
        let mut map = [0; 25];
        for i in [2, 7, 12, 17, 22] {
            open[i] = false;
            map[i] = 35;
        }
        let mut m = actor(&[true; 25], &[false; 25], &open);
        m.large = true;
        m.terrain = TerrainRule::Guardian {
            map: &map,
            crystal: 35,
            target: 13,
        };
        m.visible = &[1; 25];
        m.positions = &[7, 17];
        let mut work = Navigation::default();
        work.compose(&m).unwrap();
        assert!(!work.full[7] && work.full[12] && !work.full[17]);
        assert!(work.ignore[7] && work.ignore[17]);
        assert_eq!(work.guardian_distance()[11], 2);
        m.state = MobPathState::Wandering;
        work.compose(&m).unwrap();
        assert!(!work.full[12] && work.ignore[12]);
        assert!(work.guardian_distance().is_empty());
        m.positions = &[-1];
        assert!(work.plan(&m).is_none());
    }

    #[test]
    fn reusable_bfs_matches_legacy_routes_for_every_three_by_three_interior() {
        let mut work = Navigation::default();
        for pattern in 0..512 {
            let mut pass = [false; 25];
            for (index, cell) in [6, 7, 8, 11, 12, 13, 16, 17, 18].into_iter().enumerate() {
                pass[cell] = pattern & (1 << index) != 0;
            }
            let mut mob = actor(&pass, &[false; 25], &[true; 25]);
            mob.positions = &[12];
            mob.visible = &[1; 25];
            for cache in [None, Some(&[][..]), Some(&[12, 13][..]), Some(&[7, 8][..])] {
                mob.path = cache;
                let live = work.plan(&mob).unwrap();
                let reference = get_closer(&MobPathContext {
                    width: 5,
                    height: 5,
                    position: 11,
                    target: 13,
                    rooted: false,
                    state: mob.state,
                    current_path: cache,
                    full_passable: &work.full,
                    ignore_characters_passable: &work.ignore,
                    passable: &pass,
                    avoid: mob.avoid,
                    open_space: mob.open_space,
                    occupied: &work.occupied,
                    flying: false,
                    amok: false,
                    large: false,
                })
                .unwrap();
                assert_eq!(live, reference, "pattern {pattern}, cache {cache:?}");
            }
        }
    }
}
