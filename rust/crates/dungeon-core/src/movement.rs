// SPDX-License-Identifier: GPL-3.0-or-later
//
// Movement and interaction rules adapted from Shattered Pixel Dungeon Char.java.
// Copyright (C) 2012-2015 Oleg Dolya
// Copyright (C) 2014-2026 Evan Debenham

//! Platform-independent character movement and interaction decisions.
//!
//! The application adapter remains responsible for Actor registration,
//! Level occupancy, doors, sprite movement, teleport effects, scene updates,
//! hero busy state, talent/buff lookup, animation and turn spending. This
//! module ports the deterministic predicates that decide whether a movement,
//! interaction, swap or Ally Warp is permitted.

use crate::grid::GridSize;

/// Character alignment used by interaction range rules.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CharacterAlignment {
    Ally,
    Neutral,
    Enemy,
}

/// The small state subset needed by movement decisions.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CharacterMovementState {
    pub position: usize,
    pub alignment: CharacterAlignment,
    pub is_hero: bool,
    pub is_large: bool,
    pub is_immovable: bool,
    pub is_flying: bool,
    pub is_rooted: bool,
    pub paralysis: i32,
    pub has_vertigo: bool,
}

impl CharacterMovementState {
    pub const fn new(position: usize) -> Self {
        Self {
            position,
            alignment: CharacterAlignment::Neutral,
            is_hero: false,
            is_large: false,
            is_immovable: false,
            is_flying: false,
            is_rooted: false,
            paralysis: 0,
            has_vertigo: false,
        }
    }
}

/// Immutable map snapshots required by movement and interaction decisions.
#[derive(Clone, Copy, Debug)]
pub struct MovementMap<'a> {
    pub passable: &'a [bool],
    pub avoid: &'a [bool],
    pub open_space: &'a [bool],
    pub occupied: &'a [bool],
}

impl<'a> MovementMap<'a> {
    pub const fn new(
        passable: &'a [bool],
        avoid: &'a [bool],
        open_space: &'a [bool],
        occupied: &'a [bool],
    ) -> Self {
        Self {
            passable,
            avoid,
            open_space,
            occupied,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MovementError {
    PositionOutOfBounds { position: usize },
    PassabilityLengthMismatch { expected: usize, actual: usize },
    AvoidLengthMismatch { expected: usize, actual: usize },
    OpenSpaceLengthMismatch { expected: usize, actual: usize },
    OccupancyLengthMismatch { expected: usize, actual: usize },
    InvalidVertigoDirection { direction: usize },
}

impl core::fmt::Display for MovementError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::PositionOutOfBounds { position } => {
                write!(f, "character position {position} is outside the map")
            }
            Self::PassabilityLengthMismatch { expected, actual } => {
                write!(f, "passability map has {actual} cells; expected {expected}")
            }
            Self::AvoidLengthMismatch { expected, actual } => {
                write!(f, "avoid map has {actual} cells; expected {expected}")
            }
            Self::OpenSpaceLengthMismatch { expected, actual } => {
                write!(f, "open-space map has {actual} cells; expected {expected}")
            }
            Self::OccupancyLengthMismatch { expected, actual } => {
                write!(f, "occupancy map has {actual} cells; expected {expected}")
            }
            Self::InvalidVertigoDirection { direction } => {
                write!(f, "Vertigo direction {direction} is outside 0..8")
            }
        }
    }
}

impl std::error::Error for MovementError {}

/// Decision made by the deterministic checks in Char.interact.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InteractionDecision {
    /// The interaction is consumed, but neither character moves.
    Blocked,
    /// Swap the two characters through normal movement callbacks.
    Swap,
    /// Instantly exchange positions through the teleportation adapter.
    AllyWarp,
}

/// Values resolved by the application adapter before the interaction check.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct InteractionContext {
    pub ally_warp_enabled: bool,
    /// Result of the legacy pathfinder reachability check from the hero cell.
    pub warp_target_reachable: bool,
    pub ally_warp_talent_points: i32,
}

/// Result of Char.move before doors, sprites and Level occupancy are updated.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MoveDecision {
    Moved(MoveTransition),
    /// The one randomly selected Vertigo destination was blocked.
    RejectedByVertigo,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MoveTransition {
    pub old_position: usize,
    pub new_position: usize,
    /// Java sets previousPos to oldPos when travelling, otherwise -1.
    pub previous_position: Option<usize>,
}

/// Validate all map snapshots against the logical grid.
pub fn validate_movement_map(
    grid: GridSize,
    map: MovementMap<'_>,
) -> Result<(), MovementError> {
    let expected = grid.area();
    if map.passable.len() != expected {
        return Err(MovementError::PassabilityLengthMismatch {
            expected,
            actual: map.passable.len(),
        });
    }
    if map.avoid.len() != expected {
        return Err(MovementError::AvoidLengthMismatch {
            expected,
            actual: map.avoid.len(),
        });
    }
    if map.open_space.len() != expected {
        return Err(MovementError::OpenSpaceLengthMismatch {
            expected,
            actual: map.open_space.len(),
        });
    }
    if map.occupied.len() != expected {
        return Err(MovementError::OccupancyLengthMismatch {
            expected,
            actual: map.occupied.len(),
        });
    }
    Ok(())
}

/// Java Level.distance uses Chebyshev distance: max(abs(dx), abs(dy)).
pub fn chebyshev_distance(
    grid: GridSize,
    left: usize,
    right: usize,
) -> Result<usize, MovementError> {
    let (left_x, left_y) = grid
        .coordinates_of(left)
        .ok_or(MovementError::PositionOutOfBounds { position: left })?;
    let (right_x, right_y) = grid
        .coordinates_of(right)
        .ok_or(MovementError::PositionOutOfBounds { position: right })?;

    Ok(left_x.abs_diff(right_x).max(left_y.abs_diff(right_y)))
}

/// Java Level.adjacent is true when Chebyshev distance is exactly one.
pub fn adjacent(grid: GridSize, left: usize, right: usize) -> Result<bool, MovementError> {
    Ok(chebyshev_distance(grid, left, right)? == 1)
}

/// Port of Char.canInteract.
///
/// Adjacent characters can always attempt interaction. Otherwise an ally can
/// interact with the hero at distance <= 2 * Ally Warp talent points, provided
/// the ally is not immovable. This is a range predicate; Char.interact makes
/// the separate decision whether a swap or teleport can actually happen.
pub fn can_interact(
    grid: GridSize,
    actor: CharacterMovementState,
    other: CharacterMovementState,
    ally_warp_talent_points: i32,
) -> Result<bool, MovementError> {
    if adjacent(grid, actor.position, other.position)? {
        return Ok(true);
    }

    if other.is_hero
        && actor.alignment == CharacterAlignment::Ally
        && !actor.is_immovable
    {
        let range = ally_warp_talent_points.max(0).saturating_mul(2) as usize;
        return Ok(chebyshev_distance(grid, actor.position, other.position)? <= range);
    }

    Ok(false)
}

/// Port the deterministic checks in Char.interact.
///
/// actor is the character being interacted with; instigator initiated the
/// interaction. A hazardous target cell may be entered only by a flying
/// instigator. Large characters need open space at the destination. Immovable
/// characters cannot swap or warp. Ally Warp is checked before rooted,
/// paralysis and Vertigo restrictions, matching the Java method's order.
pub fn interaction_decision(
    grid: GridSize,
    map: MovementMap<'_>,
    actor: CharacterMovementState,
    instigator: CharacterMovementState,
    context: InteractionContext,
) -> Result<InteractionDecision, MovementError> {
    validate_movement_map(grid, map)?;
    validate_position(grid, actor.position)?;
    validate_position(grid, instigator.position)?;

    // The legacy method checks passable, not (passable || avoid), here.
    if !map.passable[actor.position] && !instigator.is_flying {
        return Ok(InteractionDecision::Blocked);
    }

    if (actor.is_large && !map.open_space[instigator.position])
        || (instigator.is_large && !map.open_space[actor.position])
    {
        return Ok(InteractionDecision::Blocked);
    }

    if actor.is_immovable || instigator.is_immovable {
        return Ok(InteractionDecision::Blocked);
    }

    // Java checks the Ally Warp talent before rooted/paralysis/Vertigo.
    if instigator.is_hero && context.ally_warp_enabled {
        return Ok(if context.warp_target_reachable {
            InteractionDecision::AllyWarp
        } else {
            InteractionDecision::Blocked
        });
    }

    if actor.paralysis > 0
        || instigator.paralysis > 0
        || actor.is_rooted
        || instigator.is_rooted
        || actor.has_vertigo
        || instigator.has_vertigo
    {
        return Ok(InteractionDecision::Blocked);
    }

    Ok(InteractionDecision::Swap)
}

/// Resolve the position selected by Char.move.
///
/// With Vertigo active, travelling into an adjacent cell chooses exactly one
/// of the eight neighbours using Random.Int(8). If the chosen cell is invalid,
/// blocked, lacks room for a Large character, or is occupied, Java cancels
/// movement without retrying another direction.
///
/// vertigo_direction is the already-consumed Random.Int(8) result. The adapter
/// supplies it so this module does not change Java RNG stream consumption.
pub fn resolve_move(
    grid: GridSize,
    map: MovementMap<'_>,
    actor: CharacterMovementState,
    requested_step: usize,
    travelling: bool,
    vertigo_direction: Option<usize>,
) -> Result<MoveDecision, MovementError> {
    validate_movement_map(grid, map)?;
    validate_position(grid, actor.position)?;
    validate_position(grid, requested_step)?;

    let mut destination = requested_step;
    if travelling && actor.has_vertigo && adjacent(grid, requested_step, actor.position)? {
        let direction = vertigo_direction.ok_or(MovementError::InvalidVertigoDirection {
            direction: usize::MAX,
        })?;
        if direction >= 8 {
            return Err(MovementError::InvalidVertigoDirection { direction });
        }

        let neighbours = grid
            .neighbors8(actor.position)
            .ok_or(MovementError::PositionOutOfBounds {
                position: actor.position,
            })?;
        let Some(random_cell) = neighbours[direction] else {
            return Ok(MoveDecision::RejectedByVertigo);
        };

        if !(map.passable[random_cell] || map.avoid[random_cell])
            || (actor.is_large && !map.open_space[random_cell])
            || map.occupied[random_cell]
        {
            return Ok(MoveDecision::RejectedByVertigo);
        }
        destination = random_cell;
    }

    Ok(MoveDecision::Moved(MoveTransition {
        old_position: actor.position,
        new_position: destination,
        previous_position: if travelling {
            Some(actor.position)
        } else {
            None
        },
    }))
}

fn validate_position(grid: GridSize, position: usize) -> Result<(), MovementError> {
    if position < grid.area() {
        Ok(())
    } else {
        Err(MovementError::PositionOutOfBounds { position })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(
        width: usize,
        height: usize,
    ) -> (GridSize, Vec<bool>, Vec<bool>, Vec<bool>, Vec<bool>) {
        let grid = GridSize::new(width, height).unwrap();
        (
            grid,
            vec![true; grid.area()],
            vec![false; grid.area()],
            vec![true; grid.area()],
            vec![false; grid.area()],
        )
    }

    fn pos(grid: GridSize, x: usize, y: usize) -> usize {
        grid.index_of(x, y).unwrap()
    }

    #[test]
    fn chebyshev_distance_and_adjacency_match_level_helpers() {
        let (grid, _, _, _, _) = map(7, 7);
        let center = pos(grid, 3, 3);
        assert_eq!(chebyshev_distance(grid, center, pos(grid, 4, 4)), Ok(1));
        assert!(adjacent(grid, center, pos(grid, 4, 4)).unwrap());
        assert!(!adjacent(grid, center, pos(grid, 5, 3)).unwrap());
        assert!(!adjacent(grid, center, center).unwrap());
    }

    #[test]
    fn ally_warp_interaction_range_is_twice_the_talent_points() {
        let (grid, _, _, _, _) = map(9, 9);
        let ally = CharacterMovementState {
            alignment: CharacterAlignment::Ally,
            ..CharacterMovementState::new(pos(grid, 2, 2))
        };
        let hero = CharacterMovementState {
            is_hero: true,
            ..CharacterMovementState::new(pos(grid, 6, 2))
        };

        assert!(can_interact(grid, ally, hero, 2).unwrap());
        assert!(!can_interact(grid, ally, hero, 1).unwrap());
        assert!(!can_interact(grid, ally, hero, -2).unwrap());
    }

    #[test]
    fn adjacent_interaction_is_available_even_if_swap_is_blocked() {
        let (grid, _, _, _, _) = map(5, 5);
        let actor = CharacterMovementState::new(pos(grid, 2, 2));
        let other = CharacterMovementState::new(pos(grid, 3, 2));
        assert!(can_interact(grid, actor, other, 0).unwrap());
    }

    #[test]
    fn hazardous_target_cell_blocks_non_flying_instigator() {
        let (grid, mut passable, avoid, open_space, occupied) = map(5, 5);
        let actor_pos = pos(grid, 2, 2);
        passable[actor_pos] = false;
        let actor = CharacterMovementState::new(actor_pos);
        let instigator = CharacterMovementState::new(pos(grid, 3, 2));
        let movement_map = MovementMap::new(&passable, &avoid, &open_space, &occupied);

        assert_eq!(
            interaction_decision(
                grid,
                movement_map,
                actor,
                instigator,
                InteractionContext::default()
            )
            .unwrap(),
            InteractionDecision::Blocked
        );

        let flying = CharacterMovementState {
            is_flying: true,
            ..instigator
        };
        assert_eq!(
            interaction_decision(
                grid,
                movement_map,
                actor,
                flying,
                InteractionContext::default()
            )
            .unwrap(),
            InteractionDecision::Swap
        );
    }

    #[test]
    fn large_characters_require_open_space_at_both_destinations() {
        let (grid, passable, avoid, mut open_space, occupied) = map(5, 5);
        let actor_pos = pos(grid, 2, 2);
        let other_pos = pos(grid, 3, 2);
        open_space[other_pos] = false;
        let actor = CharacterMovementState {
            is_large: true,
            ..CharacterMovementState::new(actor_pos)
        };
        let other = CharacterMovementState::new(other_pos);

        assert_eq!(
            interaction_decision(
                grid,
                MovementMap::new(&passable, &avoid, &open_space, &occupied),
                actor,
                other,
                InteractionContext::default()
            )
            .unwrap(),
            InteractionDecision::Blocked
        );
    }

    #[test]
    fn immovable_and_restricted_characters_cannot_normal_swap() {
        let (grid, passable, avoid, open_space, occupied) = map(5, 5);
        let actor = CharacterMovementState::new(pos(grid, 2, 2));
        let other = CharacterMovementState {
            has_vertigo: true,
            ..CharacterMovementState::new(pos(grid, 3, 2))
        };
        let movement_map = MovementMap::new(&passable, &avoid, &open_space, &occupied);

        assert_eq!(
            interaction_decision(
                grid,
                movement_map,
                actor,
                other,
                InteractionContext::default()
            )
            .unwrap(),
            InteractionDecision::Blocked
        );

        let immovable = CharacterMovementState {
            is_immovable: true,
            ..actor
        };
        assert_eq!(
            interaction_decision(
                grid,
                movement_map,
                immovable,
                other,
                InteractionContext::default()
            )
            .unwrap(),
            InteractionDecision::Blocked
        );
    }

    #[test]
    fn ally_warp_is_checked_before_rooted_paralysis_and_vertigo() {
        let (grid, passable, avoid, open_space, occupied) = map(5, 5);
        let actor = CharacterMovementState {
            is_rooted: true,
            has_vertigo: true,
            ..CharacterMovementState::new(pos(grid, 2, 2))
        };
        let hero = CharacterMovementState {
            is_hero: true,
            paralysis: 3,
            ..CharacterMovementState::new(pos(grid, 3, 2))
        };
        let movement_map = MovementMap::new(&passable, &avoid, &open_space, &occupied);
        let context = InteractionContext {
            ally_warp_enabled: true,
            warp_target_reachable: true,
            ally_warp_talent_points: 2,
        };

        assert_eq!(
            interaction_decision(grid, movement_map, actor, hero, context).unwrap(),
            InteractionDecision::AllyWarp
        );
        assert_eq!(
            interaction_decision(
                grid,
                movement_map,
                actor,
                hero,
                InteractionContext {
                    warp_target_reachable: false,
                    ..context
                }
            )
            .unwrap(),
            InteractionDecision::Blocked
        );
    }

    #[test]
    fn vertigo_uses_the_legacy_neighbour_order_and_cancels_blocked_destination() {
        let (grid, passable, avoid, open_space, occupied) = map(7, 7);
        let actor_pos = pos(grid, 3, 3);
        let actor = CharacterMovementState {
            has_vertigo: true,
            ..CharacterMovementState::new(actor_pos)
        };
        let movement_map = MovementMap::new(&passable, &avoid, &open_space, &occupied);
        let moved = resolve_move(
            grid,
            movement_map,
            actor,
            pos(grid, 4, 3),
            true,
            Some(0),
        )
        .unwrap();

        assert_eq!(
            moved,
            MoveDecision::Moved(MoveTransition {
                old_position: actor_pos,
                new_position: pos(grid, 2, 2),
                previous_position: Some(actor_pos)
            })
        );

        let mut blocked = occupied;
        blocked[pos(grid, 2, 2)] = true;
        assert_eq!(
            resolve_move(
                grid,
                MovementMap::new(&passable, &avoid, &open_space, &blocked),
                actor,
                pos(grid, 4, 3),
                true,
                Some(0)
            )
            .unwrap(),
            MoveDecision::RejectedByVertigo
        );
    }

    #[test]
    fn large_vertigo_destination_must_be_open_space() {
        let (grid, passable, avoid, mut open_space, occupied) = map(7, 7);
        let actor_pos = pos(grid, 3, 3);
        open_space[pos(grid, 2, 2)] = false;
        let actor = CharacterMovementState {
            has_vertigo: true,
            is_large: true,
            ..CharacterMovementState::new(actor_pos)
        };

        assert_eq!(
            resolve_move(
                grid,
                MovementMap::new(&passable, &avoid, &open_space, &occupied),
                actor,
                pos(grid, 4, 3),
                true,
                Some(0)
            )
            .unwrap(),
            MoveDecision::RejectedByVertigo
        );
    }

    #[test]
    fn regular_move_preserves_travel_history_and_nontravelling_move_clears_it() {
        let (grid, passable, avoid, open_space, occupied) = map(7, 7);
        let actor_pos = pos(grid, 3, 3);
        let actor = CharacterMovementState::new(actor_pos);
        let movement_map = MovementMap::new(&passable, &avoid, &open_space, &occupied);

        assert_eq!(
            resolve_move(grid, movement_map, actor, pos(grid, 4, 3), true, None).unwrap(),
            MoveDecision::Moved(MoveTransition {
                old_position: actor_pos,
                new_position: pos(grid, 4, 3),
                previous_position: Some(actor_pos)
            })
        );
        assert_eq!(
            resolve_move(grid, movement_map, actor, pos(grid, 4, 3), false, None).unwrap(),
            MoveDecision::Moved(MoveTransition {
                old_position: actor_pos,
                new_position: pos(grid, 4, 3),
                previous_position: None
            })
        );
    }

    #[test]
    fn invalid_map_lengths_and_positions_are_rejected() {
        let (grid, passable, avoid, open_space, occupied) = map(4, 4);
        let actor = CharacterMovementState::new(0);

        assert_eq!(
            resolve_move(
                grid,
                MovementMap::new(&passable[..15], &avoid, &open_space, &occupied),
                actor,
                1,
                false,
                None
            ),
            Err(MovementError::PassabilityLengthMismatch {
                expected: 16,
                actual: 15
            })
        );
        assert_eq!(
            can_interact(
                grid,
                CharacterMovementState::new(16),
                CharacterMovementState::new(0),
                1
            ),
            Err(MovementError::PositionOutOfBounds { position: 16 })
        );
    }
}
