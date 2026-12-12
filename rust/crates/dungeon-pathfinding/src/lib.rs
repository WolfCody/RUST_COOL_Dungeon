// SPDX-License-Identifier: GPL-3.0-or-later
//
// Adapted from Shattered Pixel Dungeon PathFinder.
// Copyright (C) 2012-2015 Oleg Dolya
// Shattered Pixel Dungeon portions:
// Copyright (C) 2014-2026 Evan Debenham

//! Deterministic eight-neighbour pathfinding for the dungeon's square grid.
//!
//! The neighbour order intentionally mirrors the legacy PathFinder so equal
//! length routes remain stable. Diagonal movement does not require both
//! adjacent orthogonal cells to be passable, matching the existing game rules.

use std::collections::VecDeque;

use dungeon_core::geometry::PointI;

const BFS_DIRECTIONS: [(i8, i8); 8] = [
    (-1, -1), // north-west
    (-1, 0),  // west
    (-1, 1),  // south-west
    (0, -1),  // north
    (0, 1),   // south
    (1, -1),  // north-east
    (1, 0),   // east
    (1, 1),   // south-east
];

const DESCENT_DIRECTIONS: [(i8, i8); 8] = [
    (-1, 0),  // west
    (1, 0),   // east
    (0, -1),  // north
    (0, 1),   // south
    (-1, -1), // north-west
    (1, -1),  // north-east
    (-1, 1),  // south-west
    (1, 1),   // south-east
];

/// Errors detected before running a pathfinding operation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PathError {
    InvalidDimensions,
    DimensionsTooLarge,
    DimensionOverflow,
    PassabilityLengthMismatch { expected: usize, actual: usize },
    GoalMaskLengthMismatch { expected: usize, actual: usize },
    OccupancyMaskLengthMismatch { expected: usize, actual: usize },
    DistanceBufferLengthMismatch { expected: usize, actual: usize },
    QueueBufferLengthMismatch { expected: usize, actual: usize },
    CellIndexOverflow,
    CoordinateOutOfBounds { x: i32, y: i32 },
    DistanceOverflow,
}

impl core::fmt::Display for PathError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::InvalidDimensions => f.write_str("grid width and height must be non-zero"),
            Self::DimensionsTooLarge => {
                f.write_str("grid dimensions cannot be represented by PointI")
            }
            Self::DimensionOverflow => f.write_str("grid area overflows the address space"),
            Self::PassabilityLengthMismatch { expected, actual } => write!(
                f,
                "passability map has length {actual}, expected {expected}"
            ),
            Self::GoalMaskLengthMismatch { expected, actual } => {
                write!(f, "goal mask has length {actual}, expected {expected}")
            }
            Self::OccupancyMaskLengthMismatch { expected, actual } => {
                write!(f, "occupancy mask has length {actual}, expected {expected}")
            }
            Self::DistanceBufferLengthMismatch { expected, actual } => {
                write!(
                    f,
                    "distance buffer has length {actual}, expected {expected}"
                )
            }
            Self::QueueBufferLengthMismatch { expected, actual } => {
                write!(f, "queue buffer has length {actual}, expected {expected}")
            }
            Self::CellIndexOverflow => {
                f.write_str("grid contains more cells than an i32 queue index can represent")
            }
            Self::CoordinateOutOfBounds { x, y } => {
                write!(f, "grid coordinate ({x}, {y}) is out of bounds")
            }
            Self::DistanceOverflow => f.write_str("path distance exceeds u32"),
        }
    }
}

impl std::error::Error for PathError {}

#[derive(Clone, Copy, Debug)]
struct GridShape {
    width: usize,
    height: usize,
    len: usize,
}

impl GridShape {
    fn new(width: usize, height: usize) -> Result<Self, PathError> {
        if width == 0 || height == 0 {
            return Err(PathError::InvalidDimensions);
        }
        if width > i32::MAX as usize || height > i32::MAX as usize {
            return Err(PathError::DimensionsTooLarge);
        }
        let len = width
            .checked_mul(height)
            .ok_or(PathError::DimensionOverflow)?;
        Ok(Self { width, height, len })
    }

    fn index_of(self, point: PointI) -> Result<usize, PathError> {
        if point.x < 0
            || point.y < 0
            || point.x as usize >= self.width
            || point.y as usize >= self.height
        {
            return Err(PathError::CoordinateOutOfBounds {
                x: point.x,
                y: point.y,
            });
        }
        Ok(point.y as usize * self.width + point.x as usize)
    }

    fn point_at(self, index: usize) -> PointI {
        PointI::new((index % self.width) as i32, (index / self.width) as i32)
    }

    fn neighbour(self, index: usize, dx: i8, dy: i8) -> Option<usize> {
        let x = index % self.width;
        let y = index / self.width;

        let next_x = match dx {
            -1 => x.checked_sub(1)?,
            0 => x,
            1 => {
                let value = x.checked_add(1)?;
                if value >= self.width {
                    return None;
                }
                value
            }
            _ => return None,
        };

        let next_y = match dy {
            -1 => y.checked_sub(1)?,
            0 => y,
            1 => {
                let value = y.checked_add(1)?;
                if value >= self.height {
                    return None;
                }
                value
            }
            _ => return None,
        };

        Some(next_y * self.width + next_x)
    }
}

/// A value used by the legacy passability/goal masks.
///
/// Java's JNI `jboolean` arrays are byte-backed, so implementing this trait
/// for `u8` lets the Android adapter borrow those arrays without allocating a
/// converted `Vec<bool>`.
pub trait PathMaskValue {
    /// Returns whether the mask cell is enabled.
    fn is_set(&self) -> bool;
}

impl PathMaskValue for bool {
    fn is_set(&self) -> bool {
        *self
    }
}

impl PathMaskValue for u8 {
    fn is_set(&self) -> bool {
        *self != 0
    }
}

fn validate_work_buffers(
    shape: GridShape,
    distances: &[i32],
    queue: &[i32],
) -> Result<(), PathError> {
    if shape.len > i32::MAX as usize {
        return Err(PathError::CellIndexOverflow);
    }
    if distances.len() != shape.len {
        return Err(PathError::DistanceBufferLengthMismatch {
            expected: shape.len,
            actual: distances.len(),
        });
    }
    if queue.len() != shape.len {
        return Err(PathError::QueueBufferLengthMismatch {
            expected: shape.len,
            actual: queue.len(),
        });
    }
    Ok(())
}

fn build_distance_map_into_internal<P, I>(
    shape: GridShape,
    passable: &[P],
    distances: &mut [i32],
    queue: &mut [i32],
    seeds: I,
    limit: Option<i32>,
    stop_at: Option<usize>,
) -> Result<bool, PathError>
where
    P: PathMaskValue,
    I: IntoIterator<Item = usize>,
{
    distances.fill(i32::MAX);

    let mut tail = 0_usize;
    for seed in seeds {
        if distances[seed] != 0 {
            distances[seed] = 0;
            queue[tail] = seed as i32;
            tail += 1;
        }
    }

    let mut head = 0_usize;
    while head < tail {
        let step = queue[head] as usize;
        head += 1;

        if stop_at == Some(step) {
            return Ok(true);
        }

        let next_distance = distances[step]
            .checked_add(1)
            .ok_or(PathError::DistanceOverflow)?;
        if limit.is_some_and(|max_distance| next_distance > max_distance) {
            break;
        }

        // This order mirrors Java PathFinder.dirLR exactly:
        // NW, W, SW, N, S, NE, E, SE.
        for (dx, dy) in BFS_DIRECTIONS {
            let Some(next) = shape.neighbour(step, dx, dy) else {
                continue;
            };

            // The starting actor cell is a permitted terminal even when it
            // is blocked; this matches both legacy single- and multi-goal BFS.
            if (passable[next].is_set() || stop_at == Some(next)) && distances[next] > next_distance
            {
                distances[next] = next_distance;
                queue[tail] = next as i32;
                tail += 1;
            }
        }
    }

    Ok(stop_at.is_none())
}

/// Build a legacy-compatible distance map directly into caller-owned buffers.
///
/// Distances use Java's `Integer.MAX_VALUE` sentinel. The destination is
/// seeded even when it is blocked. When `stop_at` is supplied, the search
/// stops as soon as that cell is removed from the queue, as in PathFinder's
/// private path-search overload. A blocked `stop_at` cell is still admitted
/// as the terminal actor position.
///
/// The function does not allocate and validates all lengths/coordinates
/// before mutating the output buffers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DistanceMapRequest {
    pub width: usize,
    pub height: usize,
    pub destination: PointI,
    pub limit: Option<i32>,
    pub stop_at: Option<PointI>,
}

/// Build a legacy-compatible distance map directly into caller-owned buffers.
///
/// Distances use Java's `Integer.MAX_VALUE` sentinel. The destination is
/// seeded even when it is blocked. When `stop_at` is supplied, the search
/// stops as soon as that cell is removed from the queue, as in PathFinder's
/// private path-search overload. A blocked `stop_at` cell is still admitted
/// as the terminal actor position.
///
/// The request struct groups scalar search options while keeping the passability
/// mask and output work buffers borrowed and allocation-free.
pub fn build_distance_map_into<P: PathMaskValue>(
    request: DistanceMapRequest,
    passable: &[P],
    distances: &mut [i32],
    queue: &mut [i32],
) -> Result<bool, PathError> {
    let shape = GridShape::new(request.width, request.height)?;
    validate_passability(shape, passable)?;
    validate_work_buffers(shape, distances, queue)?;

    let destination_index = shape.index_of(request.destination)?;
    let stop_index = request
        .stop_at
        .map(|point| shape.index_of(point))
        .transpose()?;
    if stop_index == Some(destination_index) {
        // Legacy PathFinder returns false without resetting its existing map.
        return Ok(false);
    }

    build_distance_map_into_internal(
        shape,
        passable,
        distances,
        queue,
        core::iter::once(destination_index),
        request.limit,
        stop_index,
    )
}

/// Build a multi-source distance map from a caller-owned goal mask.
///
/// Goals are seeded in ascending cell-index order, matching Java's scan over
/// the boolean goal array. The same blocked-start terminal exception and early
/// stop semantics as the single-destination overload are preserved.
pub fn build_distance_map_to_any_into<P, G>(
    width: usize,
    height: usize,
    passable: &[P],
    goals: &[G],
    distances: &mut [i32],
    queue: &mut [i32],
    stop_at: Option<PointI>,
) -> Result<bool, PathError>
where
    P: PathMaskValue,
    G: PathMaskValue,
{
    let shape = GridShape::new(width, height)?;
    if passable.len() != shape.len {
        return Err(PathError::PassabilityLengthMismatch {
            expected: shape.len,
            actual: passable.len(),
        });
    }
    if goals.len() != shape.len {
        return Err(PathError::GoalMaskLengthMismatch {
            expected: shape.len,
            actual: goals.len(),
        });
    }
    validate_work_buffers(shape, distances, queue)?;

    let stop_index = stop_at.map(|point| shape.index_of(point)).transpose()?;
    if stop_index.is_some_and(|index| goals[index].is_set()) {
        // Legacy multi-goal PathFinder also leaves the previous map intact.
        return Ok(false);
    }

    build_distance_map_into_internal(
        shape,
        passable,
        distances,
        queue,
        goals
            .iter()
            .enumerate()
            .filter_map(|(index, goal)| goal.is_set().then_some(index)),
        None,
        stop_index,
    )
}

fn validate_passability<P: PathMaskValue>(
    shape: GridShape,
    passable: &[P],
) -> Result<(), PathError> {
    if passable.len() != shape.len {
        return Err(PathError::PassabilityLengthMismatch {
            expected: shape.len,
            actual: passable.len(),
        });
    }
    Ok(())
}

fn build_distance_map_internal(
    shape: GridShape,
    passable: &[bool],
    destination: PointI,
    limit: Option<u32>,
    allowed_terminal: Option<usize>,
) -> Result<Vec<Option<u32>>, PathError> {
    validate_passability(shape, passable)?;
    let destination_index = shape.index_of(destination)?;

    let mut distances: Vec<Option<u32>> = vec![None; shape.len];
    let mut queue = VecDeque::with_capacity(shape.len);

    distances[destination_index] = Some(0_u32);
    queue.push_back(destination_index);

    while let Some(current) = queue.pop_front() {
        let current_distance = distances[current].expect("queued cells have a distance");
        let next_distance = current_distance
            .checked_add(1)
            .ok_or(PathError::DistanceOverflow)?;

        if limit.is_some_and(|max_distance| next_distance > max_distance) {
            continue;
        }

        for (dx, dy) in BFS_DIRECTIONS {
            let Some(next) = shape.neighbour(current, dx, dy) else {
                continue;
            };

            let is_allowed_terminal = allowed_terminal == Some(next);
            if (passable[next] || is_allowed_terminal) && distances[next].is_none() {
                distances[next] = Some(next_distance);
                queue.push_back(next);
            }
        }
    }

    Ok(distances)
}

/// Build an eight-neighbour distance map radiating outward from destination.
///
/// Impassable cells are not entered. The destination is seeded even if its
/// passability flag is false, which matches the legacy PathFinder contract.
/// A finite limit keeps cells farther than that distance as None.
pub fn build_distance_map(
    width: usize,
    height: usize,
    passable: &[bool],
    destination: PointI,
    limit: Option<u32>,
) -> Result<Vec<Option<u32>>, PathError> {
    let shape = GridShape::new(width, height)?;
    build_distance_map_internal(shape, passable, destination, limit, None)
}

/// Find a shortest route from start to destination.
///
/// The returned route excludes start and includes destination, matching
/// the legacy PathFinder.Path sequence. Ok(None) means no route exists or
/// start equals destination. The start is allowed even when marked blocked,
/// because a moving actor can occupy a tile that other actors cannot enter.
pub fn find_path(
    width: usize,
    height: usize,
    passable: &[bool],
    start: PointI,
    destination: PointI,
) -> Result<Option<Vec<PointI>>, PathError> {
    let shape = GridShape::new(width, height)?;
    validate_passability(shape, passable)?;
    let start_index = shape.index_of(start)?;
    let destination_index = shape.index_of(destination)?;

    if start_index == destination_index {
        return Ok(None);
    }

    let distances =
        build_distance_map_internal(shape, passable, destination, None, Some(start_index))?;

    if distances[start_index].is_none() {
        return Ok(None);
    }

    let mut path = Vec::new();
    let mut current = start_index;

    while current != destination_index {
        let current_distance = distances[current].expect("reachable path cells have a distance");
        let mut best = None;
        let mut best_distance = current_distance;

        for (dx, dy) in DESCENT_DIRECTIONS {
            let Some(next) = shape.neighbour(current, dx, dy) else {
                continue;
            };
            if let Some(next_distance) = distances[next] {
                if next_distance < best_distance {
                    best = Some(next);
                    best_distance = next_distance;
                }
            }
        }

        let Some(next) = best else {
            return Ok(None);
        };
        current = next;
        path.push(shape.point_at(current));
    }

    Ok(Some(path))
}

/// Return only the first movement step toward destination, if one exists.
pub fn get_step(
    width: usize,
    height: usize,
    passable: &[bool],
    start: PointI,
    destination: PointI,
) -> Result<Option<PointI>, PathError> {
    Ok(find_path(width, height, passable, start, destination)?
        .and_then(|path| path.first().copied()))
}

/// Return the first movement step while preserving caller-owned legacy work buffers.
///
/// This is the adapter equivalent of Java `PathFinder.getStep`: it writes the
/// complete/early-stopped distance map and BFS queue into the supplied arrays,
/// then applies the original neighbour-priority order to select the next cell.
pub fn get_step_into<P: PathMaskValue>(
    width: usize,
    height: usize,
    passable: &[P],
    start: PointI,
    destination: PointI,
    distances: &mut [i32],
    queue: &mut [i32],
) -> Result<Option<PointI>, PathError> {
    let found = build_distance_map_into(
        DistanceMapRequest {
            width,
            height,
            destination,
            limit: None,
            stop_at: Some(start),
        },
        passable,
        distances,
        queue,
    )?;
    if !found {
        return Ok(None);
    }

    let shape = GridShape::new(width, height)?;
    let start_index = shape.index_of(start)?;
    let mut best_distance = distances[start_index];
    let mut best_step = start_index;

    for (dx, dy) in DESCENT_DIRECTIONS {
        let Some(next) = shape.neighbour(start_index, dx, dy) else {
            continue;
        };
        if distances[next] < best_distance {
            best_distance = distances[next];
            best_step = next;
        }
    }

    Ok(Some(shape.point_at(best_step)))
}

/// Reconstruct a complete legacy-compatible path into the existing work buffers.
///
/// The distance map and queue are populated by the same early-stopping BFS used
/// by Java `PathFinder.find`. The returned path excludes the start cell and
/// includes the destination; unreachable or identical endpoints return None.
pub fn find_path_into<P: PathMaskValue>(
    width: usize,
    height: usize,
    passable: &[P],
    start: PointI,
    destination: PointI,
    distances: &mut [i32],
    queue: &mut [i32],
) -> Result<Option<Vec<PointI>>, PathError> {
    let found = build_distance_map_into(
        DistanceMapRequest {
            width,
            height,
            destination,
            limit: None,
            stop_at: Some(start),
        },
        passable,
        distances,
        queue,
    )?;
    if !found {
        return Ok(None);
    }

    let shape = GridShape::new(width, height)?;
    let mut current = shape.index_of(start)?;
    let destination_index = shape.index_of(destination)?;
    let mut path = Vec::new();

    while current != destination_index {
        let mut best_distance = distances[current];
        let mut best_step = current;

        for (dx, dy) in DESCENT_DIRECTIONS {
            let Some(next) = shape.neighbour(current, dx, dy) else {
                continue;
            };
            if distances[next] < best_distance {
                best_distance = distances[next];
                best_step = next;
            }
        }

        if best_step == current {
            return Ok(None);
        }

        current = best_step;
        path.push(shape.point_at(current));
        if path.len() > shape.len {
            // Strictly decreasing distances should make this unreachable.
            return Ok(None);
        }
    }

    Ok(Some(path))
}

/// Build the legacy escape-distance field from the threat position.
///
/// Unreachable tiles retain `u32::MAX`, mirroring Java's
/// `Integer.MAX_VALUE` sentinel. The returned target distance is either
/// `distance[cur] + lookahead` when reachable, capped at the outermost
/// reachable ring when lookahead exceeds the component, or the greatest
/// reachable distance when `cur` is not reachable from the threat.
fn build_escape_distance_map(
    shape: GridShape,
    passable: &[bool],
    cur: usize,
    from: usize,
    lookahead: u32,
) -> Result<(Vec<u32>, u32), PathError> {
    let mut distances = vec![u32::MAX; shape.len];
    let mut queue = VecDeque::with_capacity(shape.len);
    let mut escape_distance = None;
    let mut last_distance = 0_u32;

    distances[from] = 0;
    queue.push_back(from);

    while let Some(step) = queue.pop_front() {
        let distance = distances[step];
        last_distance = distance;

        if let Some(target_distance) = escape_distance {
            if distance > target_distance {
                return Ok((distances, target_distance));
            }
        }

        if step == cur {
            escape_distance = Some(
                distance
                    .checked_add(lookahead)
                    .ok_or(PathError::DistanceOverflow)?,
            );
        }

        let next_distance = distance.checked_add(1).ok_or(PathError::DistanceOverflow)?;

        for (dx, dy) in BFS_DIRECTIONS {
            let Some(next) = shape.neighbour(step, dx, dy) else {
                continue;
            };

            if passable[next] && distances[next] > next_distance {
                distances[next] = next_distance;
                queue.push_back(next);
            }
        }
    }

    // If the requested lookahead extends beyond the reachable component,
    // retreat to its outermost reachable ring instead of producing no goal.
    let target_distance = escape_distance
        .map(|requested| requested.min(last_distance))
        .unwrap_or(last_distance);
    Ok((distances, target_distance))
}

/// Recreate the legacy retreat/step-back selection from `PathFinder`.
///
/// Returns the next tile toward the best reachable escape ring, or `None`
/// when the current tile is already the source tile or no retreat route can
/// be built. The `lookahead` is the requested additional distance beyond
/// the current tile's distance from `from`.
///
/// When `can_approach_from_pos` is false, this function deliberately mutates
/// `passable`: cells closer to `from` than the current tile are marked
/// impassable, matching the legacy Java routine's approach restriction. All
/// dimensions, coordinates, and the passability length are checked before
/// this mutation can occur.
pub fn get_step_back(
    width: usize,
    height: usize,
    passable: &mut [bool],
    cur: PointI,
    from: PointI,
    lookahead: u32,
    can_approach_from_pos: bool,
) -> Result<Option<PointI>, PathError> {
    let shape = GridShape::new(width, height)?;
    validate_passability(shape, passable)?;
    let cur_index = shape.index_of(cur)?;
    let from_index = shape.index_of(from)?;

    let (escape_distances, mut target_distance) =
        build_escape_distance_map(shape, passable, cur_index, from_index, lookahead)?;

    if target_distance == 0 {
        return Ok(None);
    }

    if !can_approach_from_pos {
        let current_distance = escape_distances[cur_index];
        let mut farthest_distance = current_distance;
        let mut queued = vec![false; shape.len];
        let mut queue = VecDeque::with_capacity(shape.len);

        queue.push_back(cur_index);
        queued[cur_index] = true;

        while let Some(step) = queue.pop_front() {
            let step_distance = escape_distances[step];
            farthest_distance = farthest_distance.max(step_distance);

            for (dx, dy) in BFS_DIRECTIONS {
                let Some(next) = shape.neighbour(step, dx, dy) else {
                    continue;
                };

                if !passable[next] {
                    continue;
                }

                if escape_distances[next] < current_distance {
                    // Do not allow the retreat route to move closer to threat.
                    passable[next] = false;
                } else if escape_distances[next] >= step_distance && !queued[next] {
                    queue.push_back(next);
                    queued[next] = true;
                }
            }
        }

        target_distance = target_distance.min(farthest_distance);
    }

    // The legacy implementation seeds every tile exactly at the selected
    // escape distance, then searches backward from those goals to cur.
    let mut distances_to_goal = vec![u32::MAX; shape.len];
    let mut queue = VecDeque::with_capacity(shape.len);

    for (index, &distance) in escape_distances.iter().enumerate() {
        if distance == target_distance {
            distances_to_goal[index] = 0;
            queue.push_back(index);
        }
    }

    let mut found_current = false;
    while let Some(step) = queue.pop_front() {
        if step == cur_index {
            found_current = true;
            break;
        }

        let next_distance = distances_to_goal[step]
            .checked_add(1)
            .ok_or(PathError::DistanceOverflow)?;

        for (dx, dy) in BFS_DIRECTIONS {
            let Some(next) = shape.neighbour(step, dx, dy) else {
                continue;
            };

            if next == cur_index || (passable[next] && distances_to_goal[next] > next_distance) {
                distances_to_goal[next] = next_distance;
                queue.push_back(next);
            }
        }
    }

    if !found_current {
        return Ok(None);
    }

    let mut best_distance = distances_to_goal[cur_index];
    let mut best_step = cur_index;

    for (dx, dy) in DESCENT_DIRECTIONS {
        let Some(next) = shape.neighbour(cur_index, dx, dy) else {
            continue;
        };

        let next_distance = distances_to_goal[next];
        if next_distance < best_distance {
            best_distance = next_distance;
            best_step = next;
        }
    }

    if best_step == cur_index {
        Ok(None)
    } else {
        Ok(Some(shape.point_at(best_step)))
    }
}

/// Inputs that control one legacy-compatible `Dungeon.flee` decision.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FleeStepRequest {
    pub width: usize,
    pub height: usize,
    pub current: PointI,
    pub from: PointI,
    pub lookahead: u32,
    pub can_approach_from_pos: bool,
    pub chars: bool,
}

/// Select the legacy retreat step while rejecting occupied candidate cells.
///
/// This is the coarse-grained Rust equivalent of `Dungeon.flee`: Java supplies
/// the movement passability and actor-occupancy snapshots, and Rust owns the
/// retry loop. Occupied cells are removed only when the currently selected
/// retreat step lands on one, matching the original Java behavior.
pub fn get_flee_step(
    request: FleeStepRequest,
    passable: &mut [bool],
    occupied: &[bool],
) -> Result<Option<PointI>, PathError> {
    let FleeStepRequest {
        width,
        height,
        current,
        from,
        lookahead,
        can_approach_from_pos,
        chars,
    } = request;
    let shape = GridShape::new(width, height)?;
    validate_passability(shape, passable)?;
    if occupied.len() != shape.len {
        return Err(PathError::OccupancyMaskLengthMismatch {
            expected: shape.len,
            actual: occupied.len(),
        });
    }

    // Validate both points before get_step_back is allowed to mutate passability.
    shape.index_of(current)?;
    shape.index_of(from)?;

    for _ in 0..shape.len {
        let Some(step) = get_step_back(
            width,
            height,
            passable,
            current,
            from,
            lookahead,
            can_approach_from_pos,
        )?
        else {
            return Ok(None);
        };
        let step_index = shape.index_of(step)?;
        if !chars || !occupied[step_index] {
            return Ok(Some(step));
        }

        // Dungeon.flee retries only when the selected tile is occupied.
        passable[step_index] = false;
    }

    // Every candidate cell was blocked by occupancy. The bounded loop keeps
    // malformed inputs from turning this adapter into an unbounded retry.
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caller_owned_distance_map_matches_java_neighbour_order() {
        let passable = [true; 9];
        let mut distances = [i32::MAX; 9];
        let mut queue = [-1; 9];

        assert!(build_distance_map_into(
            DistanceMapRequest {
                width: 3,
                height: 3,
                destination: PointI::new(1, 1),
                limit: None,
                stop_at: None,
            },
            &passable,
            &mut distances,
            &mut queue,
        )
        .unwrap());

        assert_eq!(distances, [1, 1, 1, 1, 0, 1, 1, 1, 1]);
        assert_eq!(&queue, &[4, 0, 3, 6, 1, 7, 2, 5, 8]);
    }

    #[test]
    fn caller_owned_distance_map_preserves_finite_and_negative_limits() {
        let passable = [true; 5];
        let mut distances = [77; 5];
        let mut queue = [0; 5];

        build_distance_map_into(
            DistanceMapRequest {
                width: 5,
                height: 1,
                destination: PointI::new(2, 0),
                limit: Some(1),
                stop_at: None,
            },
            &passable,
            &mut distances,
            &mut queue,
        )
        .unwrap();
        assert_eq!(distances, [i32::MAX, 1, 0, 1, i32::MAX]);

        build_distance_map_into(
            DistanceMapRequest {
                width: 5,
                height: 1,
                destination: PointI::new(2, 0),
                limit: Some(-1),
                stop_at: None,
            },
            &passable,
            &mut distances,
            &mut queue,
        )
        .unwrap();
        assert_eq!(distances, [i32::MAX, i32::MAX, 0, i32::MAX, i32::MAX]);
    }

    #[test]
    fn caller_owned_distance_map_allows_a_blocked_start_and_stops_early() {
        let passable = [true, true, false, true, true];
        let mut distances = [i32::MAX; 5];
        let mut queue = [0; 5];

        let found = build_distance_map_into(
            DistanceMapRequest {
                width: 5,
                height: 1,
                destination: PointI::new(0, 0),
                limit: None,
                stop_at: Some(PointI::new(2, 0)),
            },
            &passable,
            &mut distances,
            &mut queue,
        )
        .unwrap();

        assert!(found);
        assert_eq!(distances, [0, 1, 2, i32::MAX, i32::MAX]);
        assert_eq!(&queue[..3], &[0, 1, 2]);
    }

    #[test]
    fn caller_owned_multi_goal_map_preserves_java_seed_order_and_blocked_start() {
        let passable = [true; 9];
        let mut goals = [false; 9];
        goals[2] = true;
        goals[6] = true;
        let mut distances = [i32::MAX; 9];
        let mut queue = [0; 9];

        assert!(build_distance_map_to_any_into(
            3,
            3,
            &passable,
            &goals,
            &mut distances,
            &mut queue,
            Some(PointI::new(1, 1)),
        )
        .unwrap());
        assert_eq!(&queue[..2], &[2, 6]);
        assert_eq!(distances[4], 1);
    }

    #[test]
    fn caller_owned_multi_goal_map_keeps_previous_field_when_start_is_a_goal() {
        let passable = [true; 4];
        let mut goals = [false; 4];
        goals[0] = true;
        let mut distances = [17; 4];
        let mut queue = [23; 4];

        assert!(!build_distance_map_to_any_into(
            2,
            2,
            &passable,
            &goals,
            &mut distances,
            &mut queue,
            Some(PointI::new(0, 0)),
        )
        .unwrap());
        assert_eq!(distances, [17; 4]);
        assert_eq!(queue, [23; 4]);
    }

    #[test]
    fn caller_owned_distance_map_validates_all_buffers_before_mutation() {
        let passable = [true; 4];
        let mut distances = [17; 4];
        let mut short_queue = [23; 3];

        assert_eq!(
            build_distance_map_into(
                DistanceMapRequest {
                    width: 2,
                    height: 2,
                    destination: PointI::new(0, 0),
                    limit: None,
                    stop_at: None,
                },
                &passable,
                &mut distances,
                &mut short_queue,
            ),
            Err(PathError::QueueBufferLengthMismatch {
                expected: 4,
                actual: 3
            }),
        );
        assert_eq!(distances, [17; 4]);
    }

    #[test]
    fn caller_owned_distance_map_accepts_byte_backed_jni_masks() {
        let passable = [1_u8, 0, 1, 1, 1, 1];
        let mut distances = [i32::MAX; 6];
        let mut queue = [0; 6];

        build_distance_map_into(
            DistanceMapRequest {
                width: 3,
                height: 2,
                destination: PointI::new(0, 0),
                limit: None,
                stop_at: None,
            },
            &passable,
            &mut distances,
            &mut queue,
        )
        .unwrap();
        assert_eq!(distances[1], i32::MAX);
        assert_eq!(distances[5], 2);
    }

    #[test]
    fn path_excludes_start_and_includes_destination() {
        let passable = [true; 15];
        let path = find_path(5, 3, &passable, PointI::new(0, 1), PointI::new(4, 1))
            .unwrap()
            .unwrap();

        assert_eq!(path.first(), Some(&PointI::new(1, 1)));
        assert_eq!(path.last(), Some(&PointI::new(4, 1)));
        assert_eq!(path.len(), 4);
    }

    #[test]
    fn blocked_start_can_still_leave_its_occupied_cell() {
        let passable = [false, true, true];
        let path = find_path(3, 1, &passable, PointI::new(0, 0), PointI::new(2, 0))
            .unwrap()
            .unwrap();

        assert_eq!(path, vec![PointI::new(1, 0), PointI::new(2, 0)]);
    }

    #[test]
    fn blocked_cells_are_avoided_but_diagonal_moves_remain_allowed() {
        let passable = [true, false, true, true, true, true, true, true, true];
        let path = find_path(3, 3, &passable, PointI::new(0, 0), PointI::new(2, 0))
            .unwrap()
            .unwrap();

        assert_eq!(path.len(), 2);
        assert!(!path.contains(&PointI::new(1, 0)));
    }

    #[test]
    fn distance_map_does_not_wrap_across_row_edges() {
        let passable = [true; 6];
        let distances = build_distance_map(3, 2, &passable, PointI::new(0, 0), None).unwrap();

        assert_eq!(distances[5], Some(2));
    }

    #[test]
    fn finite_distance_limit_keeps_farther_cells_unvisited() {
        let passable = [true; 5];
        let distances = build_distance_map(5, 1, &passable, PointI::new(2, 0), Some(1)).unwrap();

        assert_eq!(distances, vec![None, Some(1), Some(0), Some(1), None]);
    }

    #[test]
    fn same_cell_and_unreachable_destinations_have_no_path() {
        let passable = [true, false, true];
        assert_eq!(
            find_path(3, 1, &passable, PointI::new(0, 0), PointI::new(0, 0)).unwrap(),
            None
        );
        assert_eq!(
            find_path(3, 1, &passable, PointI::new(0, 0), PointI::new(2, 0)).unwrap(),
            None
        );
    }

    #[test]
    fn invalid_maps_and_coordinates_return_errors() {
        assert_eq!(
            build_distance_map(0, 2, &[], PointI::new(0, 0), None),
            Err(PathError::InvalidDimensions)
        );
        assert_eq!(
            build_distance_map(2, 2, &[true], PointI::new(0, 0), None),
            Err(PathError::PassabilityLengthMismatch {
                expected: 4,
                actual: 1,
            })
        );
        assert_eq!(
            build_distance_map(2, 2, &[true; 4], PointI::new(-1, 0), None),
            Err(PathError::CoordinateOutOfBounds { x: -1, y: 0 })
        );
    }

    #[test]
    fn get_step_matches_the_first_element_of_the_full_path() {
        let passable = [true; 25];
        let start = PointI::new(1, 1);
        let destination = PointI::new(4, 4);
        let path = find_path(5, 5, &passable, start, destination)
            .unwrap()
            .unwrap();
        assert_eq!(
            get_step(5, 5, &passable, start, destination).unwrap(),
            path.first().copied()
        );
    }
    #[test]
    fn find_path_into_reconstructs_path_and_preserves_legacy_work_buffers() {
        let passable = [true; 5];
        let mut distances = [77; 5];
        let mut queue = [-1; 5];

        let path = find_path_into(
            5,
            1,
            &passable,
            PointI::new(0, 0),
            PointI::new(4, 0),
            &mut distances,
            &mut queue,
        )
        .unwrap()
        .unwrap();

        assert_eq!(
            path,
            vec![
                PointI::new(1, 0),
                PointI::new(2, 0),
                PointI::new(3, 0),
                PointI::new(4, 0),
            ]
        );
        assert_eq!(distances, [4, 3, 2, 1, 0]);
        assert_eq!(queue, [4, 3, 2, 1, 0]);
    }

    #[test]
    fn find_path_into_preserves_null_results_for_same_and_unreachable_endpoints() {
        let passable = [true; 3];
        let mut distances = [17; 3];
        let mut queue = [23; 3];

        assert_eq!(
            find_path_into(
                3,
                1,
                &passable,
                PointI::new(1, 0),
                PointI::new(1, 0),
                &mut distances,
                &mut queue,
            )
            .unwrap(),
            None
        );
        assert_eq!(distances, [17; 3]);
        assert_eq!(queue, [23; 3]);

        let blocked = [true, false, true];
        let mut distances = [i32::MAX; 3];
        let mut queue = [-1; 3];
        assert_eq!(
            find_path_into(
                3,
                1,
                &blocked,
                PointI::new(0, 0),
                PointI::new(2, 0),
                &mut distances,
                &mut queue,
            )
            .unwrap(),
            None
        );
        assert_eq!(distances, [i32::MAX, i32::MAX, 0]);
        assert_eq!(queue, [2, -1, -1]);
    }

    #[test]
    fn get_step_into_preserves_legacy_early_stopped_buffers() {
        let passable = [true; 5];
        let mut distances = [77; 5];
        let mut queue = [-1; 5];

        let step = get_step_into(
            5,
            1,
            &passable,
            PointI::new(2, 0),
            PointI::new(0, 0),
            &mut distances,
            &mut queue,
        )
        .unwrap();

        assert_eq!(step, Some(PointI::new(1, 0)));
        // Legacy getStep calls buildDistanceMap(from, to), which stops when
        // the start cell is dequeued. Remaining array slots keep their values.
        assert_eq!(distances, [0, 1, 2, i32::MAX, i32::MAX]);
        assert_eq!(queue, [0, 1, 2, -1, -1]);
    }

    #[test]
    fn get_step_into_allows_a_blocked_start_and_returns_none_when_unreachable() {
        let passable = [true, true, true, true, false];
        let mut distances = [i32::MAX; 5];
        let mut queue = [-1; 5];

        let step = get_step_into(
            5,
            1,
            &passable,
            PointI::new(4, 0),
            PointI::new(0, 0),
            &mut distances,
            &mut queue,
        )
        .unwrap();

        assert_eq!(step, Some(PointI::new(3, 0)));
        assert_eq!(distances, [0, 1, 2, 3, 4]);

        let blocked = [true, true, false, true, true];
        let mut distances = [i32::MAX; 5];
        let mut queue = [-1; 5];
        let step = get_step_into(
            5,
            1,
            &blocked,
            PointI::new(4, 0),
            PointI::new(0, 0),
            &mut distances,
            &mut queue,
        )
        .unwrap();

        assert_eq!(step, None);
        assert_eq!(distances, [0, 1, i32::MAX, i32::MAX, i32::MAX]);
    }

    #[test]
    fn step_back_moves_toward_the_requested_escape_ring() {
        let mut passable = [true; 5];
        let step = get_step_back(
            5,
            1,
            &mut passable,
            PointI::new(2, 0),
            PointI::new(0, 0),
            1,
            true,
        )
        .unwrap();

        assert_eq!(step, Some(PointI::new(3, 0)));
        assert_eq!(passable, [true; 5]);
    }

    #[test]
    fn step_back_caps_lookahead_to_the_farthest_reachable_ring() {
        let mut passable = [true; 49];
        let current = PointI::new(3, 3);
        let threat = PointI::new(3, 1);

        let step = get_step_back(7, 7, &mut passable, current, threat, 8, true)
            .unwrap()
            .expect("an oversized lookahead should use the reachable outer ring");

        let chebyshev_distance = |a: PointI, b: PointI| (a.x - b.x).abs().max((a.y - b.y).abs());
        assert_eq!(chebyshev_distance(current, threat), 2);
        assert_eq!(chebyshev_distance(step, threat), 3);
    }

    #[test]
    fn step_back_can_block_tiles_that_approach_the_threat() {
        let mut passable = [true; 5];
        let step = get_step_back(
            5,
            1,
            &mut passable,
            PointI::new(2, 0),
            PointI::new(0, 0),
            1,
            false,
        )
        .unwrap();

        assert_eq!(step, Some(PointI::new(3, 0)));
        assert_eq!(passable, [true, false, true, true, true]);
    }

    #[test]
    fn step_back_returns_none_when_the_escape_region_is_disconnected() {
        let mut passable = [true, true, false, true, true];
        let step = get_step_back(
            5,
            1,
            &mut passable,
            PointI::new(4, 0),
            PointI::new(0, 0),
            2,
            true,
        )
        .unwrap();

        assert_eq!(step, None);
    }

    #[test]
    fn flee_step_retries_only_when_the_selected_tile_is_occupied() {
        // Keep the escape corridor finite and explicit: the first valid
        // retreat is the cell immediately beyond the current position.
        let width = 5;
        let height = 1;
        let current = PointI::new(2, 0);
        let threat = PointI::new(0, 0);
        let mut first_passable = vec![true; width * height];
        let first_step = get_step_back(
            width,
            height,
            &mut first_passable,
            current,
            threat,
            1,
            true,
        )
        .unwrap()
        .expect("the open corridor must provide an initial retreat step");
        let first_index = first_step.y as usize * width + first_step.x as usize;

        let mut occupied = vec![false; width * height];
        occupied[first_index] = true;

        // Mirror the old Java while-loop as the reference behavior.
        let mut expected_passable = vec![true; width * height];
        let expected = loop {
            let next = get_step_back(
                width,
                height,
                &mut expected_passable,
                current,
                threat,
                1,
                true,
            )
            .unwrap();
            match next {
                Some(point) => {
                    let index = point.y as usize * width + point.x as usize;
                    if occupied[index] {
                        expected_passable[index] = false;
                        continue;
                    }
                    break Some(point);
                }
                None => break None,
            }
        };

        let mut actual_passable = vec![true; width * height];
        let actual = get_flee_step(
            FleeStepRequest {
                width,
                height,
                current,
                from: threat,
                lookahead: 1,
                can_approach_from_pos: true,
                chars: true,
            },
            &mut actual_passable,
            &occupied,
        )
        .unwrap();

        assert_eq!(actual, expected);
        assert_eq!(actual_passable, expected_passable);
        assert_ne!(actual, Some(first_step));
    }

    #[test]
    fn flee_step_ignores_occupancy_when_character_blocking_is_disabled() {
        let width = 7;
        let height = 7;
        let current = PointI::new(3, 3);
        let threat = PointI::new(3, 1);
        let mut baseline_passable = vec![true; width * height];
        let expected = get_step_back(
            width,
            height,
            &mut baseline_passable,
            current,
            threat,
            4,
            false,
        )
        .unwrap();

        let occupied = vec![true; width * height];
        let mut actual_passable = vec![true; width * height];
        let actual = get_flee_step(
            FleeStepRequest {
                width,
                height,
                current,
                from: threat,
                lookahead: 4,
                can_approach_from_pos: false,
                chars: false,
            },
            &mut actual_passable,
            &occupied,
        )
        .unwrap();

        assert_eq!(actual, expected);
        assert_eq!(actual_passable, baseline_passable);
    }

    #[test]
    fn flee_step_rejects_mismatched_occupancy_before_mutating_passability() {
        let mut passable = [true; 9];
        let before = passable;
        let error = get_flee_step(
            FleeStepRequest {
                width: 3,
                height: 3,
                current: PointI::new(1, 1),
                from: PointI::new(2, 2),
                lookahead: 4,
                can_approach_from_pos: true,
                chars: true,
            },
            &mut passable,
            &[false; 8],
        )
        .unwrap_err();

        assert_eq!(
            error,
            PathError::OccupancyMaskLengthMismatch {
                expected: 9,
                actual: 8
            }
        );
        assert_eq!(passable, before);
    }

    #[test]
    fn step_back_validates_inputs_before_mutating_passability() {
        let mut passable = [true, true, true];
        let before = passable;
        let error = get_step_back(
            3,
            1,
            &mut passable,
            PointI::new(-1, 0),
            PointI::new(0, 0),
            1,
            false,
        )
        .unwrap_err();

        assert_eq!(error, PathError::CoordinateOutOfBounds { x: -1, y: 0 });
        assert_eq!(passable, before);
    }
}

pub mod mob_pathing;
