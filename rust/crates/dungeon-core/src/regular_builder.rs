// SPDX-License-Identifier: GPL-3.0-or-later
//
// Adapted from Shattered Pixel Dungeon RegularBuilder.java.
// Pixel Dungeon Copyright (C) 2012-2015 Oleg Dolya.
// Shattered Pixel Dungeon portions Copyright (C) 2014-2026 Evan Debenham.

//! Rendering-independent room classification and main-path selection.
//! Random shuffling and weighted selection are injected so the game adapter
//! can preserve Java RNG state and the exact call sequence.

use crate::room_layout::{Room, RoomGraph, RoomId};
use crate::room_placement::{place_room, RoomPlacementError, RoomSizeLimits};
use std::cell::RefCell;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RegularRoomDescriptor {
    pub id: RoomId,
    pub is_shop: bool,
    pub max_connections: i32,
    pub is_standard: bool,
    pub size_factor: i32,
    pub connection_weight: usize,
    pub is_secret: bool,
    pub is_connection_room: bool,
    pub placement_limits: RoomSizeLimits,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct RegularBuilderSetup {
    pub entrance: Option<RoomId>,
    pub exit: Option<RoomId>,
    pub shop: Option<RoomId>,
    pub main_path_rooms: Vec<RoomId>,
    pub multi_connections: Vec<RoomId>,
    pub single_connections: Vec<RoomId>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RegularBuilderError {
    MissingRoom(RoomId),
    DuplicateRoom(RoomId),
    BranchableEmpty,
    RandomIndexOutOfBounds { index: usize, length: usize },
    InvalidChanceIndex(i32),
    ConnectionRoomDescriptorMismatch,
    Placement(RoomPlacementError),
}

impl core::fmt::Display for RegularBuilderError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::MissingRoom(id) => write!(f, "room {id} is not present in the graph"),
            Self::DuplicateRoom(id) => write!(f, "room {id} has more than one descriptor"),
            Self::BranchableEmpty => f.write_str("branchable room list is empty"),
            Self::RandomIndexOutOfBounds { index, length } => {
                write!(f, "random index {index} is outside a list of length {length}")
            }
            Self::InvalidChanceIndex(index) => {
                write!(f, "random chance selector returned invalid index {index}")
            }
            Self::ConnectionRoomDescriptorMismatch => {
                f.write_str("created connection room and descriptor do not match")
            }
            Self::Placement(error) => write!(f, "room placement failed: {error}"),
        }
    }
}

impl std::error::Error for RegularBuilderError {}

fn descriptor(descriptors: &[RegularRoomDescriptor], id: RoomId) -> Option<&RegularRoomDescriptor> {
    descriptors.iter().find(|room| room.id == id)
}

/// Port of RegularBuilder.weightRooms and setupRooms.
///
/// The shuffle callback is called exactly twice, even for empty or singleton
/// slices. First it receives the weighted list with duplicate IDs; after
/// stable first-occurrence de-duplication it receives the unique list.
///
/// The chance selector is called once after both shuffles, with the original
/// jitter weights. It returns the index (or -1) from Java Random.chances.
///
/// LinkedHashSet ordering is preserved by keeping the first occurrence after
/// the first shuffle. Standard rooms consume size_factor units of main-path
/// budget; other multi-connection rooms consume one unit.
pub fn setup_regular_builder(
    graph: &mut RoomGraph,
    descriptors: &[RegularRoomDescriptor],
    path_length: f32,
    path_length_jitter_chances: &[f32],
    mut shuffle: impl FnMut(&mut [RoomId]),
    mut choose_chances: impl FnMut(&[f32]) -> i32,
) -> Result<RegularBuilderSetup, RegularBuilderError> {
    let mut seen = Vec::with_capacity(descriptors.len());
    let mut setup = RegularBuilderSetup::default();

    for room_descriptor in descriptors {
        if seen.contains(&room_descriptor.id) {
            return Err(RegularBuilderError::DuplicateRoom(room_descriptor.id));
        }
        seen.push(room_descriptor.id);

        let room = graph
            .room_mut(room_descriptor.id)
            .ok_or(RegularBuilderError::MissingRoom(room_descriptor.id))?;

        // Java setupRooms begins with Room.setEmpty(); this resets only bounds.
        room.bounds = Default::default();

        if room.is_entrance {
            setup.entrance = Some(room_descriptor.id);
        } else if room.is_exit {
            setup.exit = Some(room_descriptor.id);
        } else if room_descriptor.is_shop && room_descriptor.max_connections == 1 {
            setup.shop = Some(room_descriptor.id);
        } else if room_descriptor.max_connections > 1 {
            setup.multi_connections.push(room_descriptor.id);
        } else if room_descriptor.max_connections == 1 {
            setup.single_connections.push(room_descriptor.id);
        }
    }

    // weightRooms iterates an array snapshot, appending extra room references
    // after all originals. The first shuffle sees this exact list.
    let original_multi_connections = setup.multi_connections.clone();
    for id in original_multi_connections {
        let room_descriptor =
            descriptor(descriptors, id).expect("every classified room has a descriptor");
        if room_descriptor.is_standard {
            for _ in 1..room_descriptor.connection_weight {
                setup.multi_connections.push(id);
            }
        }
    }

    shuffle(&mut setup.multi_connections);

    // LinkedHashSet preserves the first occurrence of each room identity.
    let mut unique = Vec::with_capacity(setup.multi_connections.len());
    for id in setup.multi_connections.drain(..) {
        if !unique.contains(&id) {
            unique.push(id);
        }
    }
    setup.multi_connections = unique;

    // The second shuffle randomizes the actual path order after weighting.
    shuffle(&mut setup.multi_connections);

    let base_path_count = (setup.multi_connections.len() as f32 * path_length) as i32;
    let jitter = choose_chances(path_length_jitter_chances);
    let mut rooms_on_main_path = base_path_count.wrapping_add(jitter);

    while rooms_on_main_path > 0 && !setup.multi_connections.is_empty() {
        let id = setup.multi_connections.remove(0);
        let room_descriptor =
            descriptor(descriptors, id).expect("every selected room has a descriptor");
        let path_cost = if room_descriptor.is_standard {
            room_descriptor.size_factor
        } else {
            1
        };
        rooms_on_main_path = rooms_on_main_path.wrapping_sub(path_cost);
        setup.main_path_rooms.push(id);
    }

    Ok(setup)
}

/// RNG calls and room construction required by RegularBuilder.createBranches.
/// Implementations should delegate to the same Java-compatible RNG adapter.
pub trait RegularBuilderRandom {
    fn choose_branchable_index(&mut self, length: usize) -> usize;
    fn choose_connection_count(&mut self, chances: &[f32]) -> i32;
    fn random_int(&mut self, upper_exclusive: i32) -> i32;
    fn create_connection_room(&mut self, maze: bool) -> (Room, RegularRoomDescriptor);
    fn random_branch_angle(&mut self, from_room: RoomId) -> f32;
    fn choose_width_on_tie(&mut self) -> bool;
    fn sample_dimensions(&mut self, room: RoomId) -> (i32, i32);
}

fn descriptor_copy(
    descriptors: &[RegularRoomDescriptor],
    id: RoomId,
) -> Option<RegularRoomDescriptor> {
    descriptors.iter().find(|room| room.id == id).copied()
}

fn place_with_random<R: RegularBuilderRandom>(
    graph: &mut RoomGraph,
    from: RoomId,
    to: RoomId,
    limits: RoomSizeLimits,
    random: &RefCell<&mut R>,
) -> Result<f32, RegularBuilderError> {
    let angle = random.borrow_mut().random_branch_angle(from);
    let tie_random = || random.borrow_mut().choose_width_on_tie();
    let dimension_random = || random.borrow_mut().sample_dimensions(to);
    place_room(graph, from, to, limits, angle, tie_random, dimension_random)
        .map_err(RegularBuilderError::Placement)
}

fn rollback_branch(
    graph: &mut RoomGraph,
    rooms: &mut Vec<RoomId>,
    descriptors: &mut Vec<RegularRoomDescriptor>,
    branch_connectors: &[RoomId],
) {
    for &id in branch_connectors {
        graph.remove_room(id);
        rooms.retain(|&room_id| room_id != id);
        descriptors.retain(|descriptor| descriptor.id != id);
    }
}

/// Port of RegularBuilder.createBranches with exact callback draw boundaries.
///
/// A failed connector placement receives three placement attempts; a failed
/// target placement receives ten. Any failed branch rolls back its temporary
/// connector rooms. The legacy retry guard returns false after more than 100
/// failed branch attempts.
pub fn create_regular_branches<R: RegularBuilderRandom>(
    graph: &mut RoomGraph,
    rooms: &mut Vec<RoomId>,
    branchable: &mut Vec<RoomId>,
    rooms_to_branch: &[RoomId],
    original_connection_chances: &[f32],
    descriptors: &mut Vec<RegularRoomDescriptor>,
    random: &mut R,
) -> Result<bool, RegularBuilderError> {
    let random = RefCell::new(random);
    let mut connection_chances = original_connection_chances.to_vec();
    let mut failed_branch_attempts = 0_usize;
    let mut room_index = 0_usize;

    while room_index < rooms_to_branch.len() {
        if failed_branch_attempts > 100 {
            return Ok(false);
        }

        let target_id = rooms_to_branch[room_index];
        let target = descriptor_copy(descriptors, target_id)
            .ok_or(RegularBuilderError::MissingRoom(target_id))?;

        let current_id = loop {
            if branchable.is_empty() {
                return Err(RegularBuilderError::BranchableEmpty);
            }
            let selected = random
                .borrow_mut()
                .choose_branchable_index(branchable.len());
            if selected >= branchable.len() {
                return Err(RegularBuilderError::RandomIndexOutOfBounds {
                    index: selected,
                    length: branchable.len(),
                });
            }
            let candidate_id = branchable[selected];
            let candidate = descriptor_copy(descriptors, candidate_id)
                .ok_or(RegularBuilderError::MissingRoom(candidate_id))?;
            if target.is_secret && candidate.is_connection_room {
                continue;
            }
            break candidate_id;
        };

        let mut connection_count = random
            .borrow_mut()
            .choose_connection_count(&connection_chances);
        if connection_count == -1 {
            connection_chances.clone_from_slice(original_connection_chances);
            connection_count = random
                .borrow_mut()
                .choose_connection_count(&connection_chances);
        }
        if connection_count < 0 || connection_count as usize >= connection_chances.len() {
            return Err(RegularBuilderError::InvalidChanceIndex(connection_count));
        }
        connection_chances[connection_count as usize] -= 1.0;
        let desired_connectors = connection_count as usize;

        let mut branch_connectors = Vec::with_capacity(desired_connectors);
        let mut current_id = current_id;
        let mut connectors_placed = true;
        for _ in 0..desired_connectors {
            let (connection_room, connection_descriptor) = random
                .borrow_mut()
                .create_connection_room(target.is_secret);
            if connection_room.id != connection_descriptor.id
                || !connection_descriptor.is_connection_room
                || descriptor_copy(descriptors, connection_room.id).is_some()
            {
                return Err(RegularBuilderError::ConnectionRoomDescriptorMismatch);
            }
            let connection_id = connection_room.id;
            if !graph.add_room(connection_room) {
                return Err(RegularBuilderError::DuplicateRoom(connection_id));
            }
            descriptors.push(connection_descriptor);

            let mut connected = false;
            for _ in 0..3 {
                let result = place_with_random(
                    graph,
                    current_id,
                    connection_id,
                    connection_descriptor.placement_limits,
                    &random,
                )?;
                if result != -1.0 {
                    connected = true;
                    break;
                }
            }

            if !connected {
                graph.remove_room(connection_id);
                descriptors.retain(|descriptor| descriptor.id != connection_id);
                rollback_branch(graph, rooms, descriptors, &branch_connectors);
                branch_connectors.clear();
                connectors_placed = false;
                break;
            }

            rooms.push(connection_id);
            branch_connectors.push(connection_id);
            current_id = connection_id;
        }

        if !connectors_placed || branch_connectors.len() != desired_connectors {
            failed_branch_attempts += 1;
            continue;
        }

        let mut target_placed = false;
        for _ in 0..10 {
            let result = place_with_random(
                graph,
                current_id,
                target_id,
                target.placement_limits,
                &random,
            )?;
            if result != -1.0 {
                target_placed = true;
                break;
            }
        }

        if !target_placed {
            graph.clear_connections(target_id);
            rollback_branch(graph, rooms, descriptors, &branch_connectors);
            failed_branch_attempts += 1;
            continue;
        }

        for connector_id in &branch_connectors {
            if random.borrow_mut().random_int(3) <= 1 {
                branchable.push(*connector_id);
            }
        }

        if target.max_connections > 1 && random.borrow_mut().random_int(3) == 0 {
            if target.is_standard {
                for _ in 0..target.connection_weight {
                    branchable.push(target_id);
                }
            } else {
                branchable.push(target_id);
            }
        }

        room_index += 1;
    }

    Ok(true)
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::room_layout::{Room, RoomBounds};

    fn insert_room(graph: &mut RoomGraph, id: RoomId, entrance: bool, exit: bool) {
        let mut room = Room::new(id, RoomBounds::new(10, 10, 20, 20));
        room.is_entrance = entrance;
        room.is_exit = exit;
        assert!(graph.add_room(room));
    }

    fn descriptor(
        id: RoomId,
        shop: bool,
        max_connections: i32,
        standard: bool,
        size_factor: i32,
        connection_weight: usize,
    ) -> RegularRoomDescriptor {
        RegularRoomDescriptor {
            id,
            is_shop: shop,
            max_connections,
            is_standard: standard,
            size_factor,
            connection_weight,
            is_secret: false,
            is_connection_room: false,
            placement_limits: RoomSizeLimits::new(1, 64, 1, 64),
        }
    }

    #[test]
    fn setup_resets_bounds_and_classifies_rooms_in_legacy_priority_order() {
        let mut graph = RoomGraph::new();
        insert_room(&mut graph, 1, true, false);
        insert_room(&mut graph, 2, false, true);
        insert_room(&mut graph, 3, false, false);
        insert_room(&mut graph, 4, false, false);
        insert_room(&mut graph, 5, false, false);
        let descriptors = [
            descriptor(1, true, 1, false, 1, 1),
            descriptor(2, false, 2, false, 1, 1),
            descriptor(3, true, 1, false, 1, 1),
            descriptor(4, false, 4, true, 2, 4),
            descriptor(5, false, 1, false, 1, 1),
        ];

        let result = setup_regular_builder(
            &mut graph,
            &descriptors,
            0.0,
            &[0.0, 0.0, 0.0, 1.0],
            |_| {},
            |_| 0,
        )
        .unwrap();

        assert_eq!(result.entrance, Some(1));
        assert_eq!(result.exit, Some(2));
        assert_eq!(result.shop, Some(3));
        assert_eq!(result.multi_connections, vec![4]);
        assert_eq!(result.single_connections, vec![5]);
        for room in graph.rooms() {
            assert_eq!(room.bounds, RoomBounds::default());
        }
    }

    #[test]
    fn weighting_appends_duplicates_before_first_shuffle_then_deduplicates() {
        let mut graph = RoomGraph::new();
        insert_room(&mut graph, 1, false, false);
        insert_room(&mut graph, 2, false, false);
        let descriptors = [
            descriptor(1, false, 2, true, 1, 2),
            descriptor(2, false, 2, true, 1, 3),
        ];
        let mut calls = 0;
        let mut first_input = Vec::new();

        let result = setup_regular_builder(
            &mut graph,
            &descriptors,
            0.0,
            &[1.0],
            |ids| {
                calls += 1;
                if calls == 1 {
                    first_input = ids.to_vec();
                    ids.reverse();
                }
            },
            |_| 0,
        )
        .unwrap();

        assert_eq!(calls, 2);
        assert_eq!(first_input, vec![1, 2, 1, 2, 2]);
        assert_eq!(result.multi_connections, vec![2, 1]);
    }

    #[test]
    fn second_shuffle_controls_main_path_order_after_stable_deduplication() {
        let mut graph = RoomGraph::new();
        for id in 1..=3 {
            insert_room(&mut graph, id, false, false);
        }
        let descriptors = [
            descriptor(1, false, 2, false, 1, 1),
            descriptor(2, false, 2, false, 1, 1),
            descriptor(3, false, 2, false, 1, 1),
        ];
        let mut calls = 0;

        let result = setup_regular_builder(
            &mut graph,
            &descriptors,
            1.0,
            &[0.0],
            |ids| {
                calls += 1;
                if calls == 2 {
                    ids.reverse();
                }
            },
            |_| 0,
        )
        .unwrap();

        assert_eq!(calls, 2);
        assert_eq!(result.main_path_rooms, vec![3, 2, 1]);
        assert!(result.multi_connections.is_empty());
    }

    #[test]
    fn standard_room_size_factor_consumes_multiple_path_slots() {
        let mut graph = RoomGraph::new();
        for id in 1..=3 {
            insert_room(&mut graph, id, false, false);
        }
        let descriptors = [
            descriptor(1, false, 2, true, 2, 4),
            descriptor(2, false, 2, true, 3, 9),
            descriptor(3, false, 2, false, 1, 1),
        ];

        let result = setup_regular_builder(
            &mut graph,
            &descriptors,
            0.8,
            &[1.0],
            |ids| {
                ids.sort_unstable();
            },
            |_| 0,
        )
        .unwrap();

        assert_eq!(result.main_path_rooms, vec![1]);
        assert_eq!(result.multi_connections, vec![2, 3]);
    }

    #[test]
    fn chance_selector_is_called_once_after_both_shuffles_even_when_empty() {
        let mut graph = RoomGraph::new();
        insert_room(&mut graph, 1, true, false);
        let descriptors = [descriptor(1, false, 1, false, 1, 1)];
        let mut shuffle_calls = 0;
        let mut chance_calls = 0;

        let result = setup_regular_builder(
            &mut graph,
            &descriptors,
            0.25,
            &[0.0, 0.0, 1.0],
            |_| shuffle_calls += 1,
            |weights| {
                chance_calls += 1;
                assert_eq!(weights, &[0.0, 0.0, 1.0]);
                -1
            },
        )
        .unwrap();

        assert_eq!(shuffle_calls, 2);
        assert_eq!(chance_calls, 1);
        assert!(result.main_path_rooms.is_empty());
        assert!(result.multi_connections.is_empty());
    }

    #[test]
    fn duplicate_or_missing_room_descriptors_are_rejected() {
        let mut graph = RoomGraph::new();
        insert_room(&mut graph, 1, false, false);
        let duplicate = [
            descriptor(1, false, 2, false, 1, 1),
            descriptor(1, false, 2, false, 1, 1),
        ];
        assert_eq!(
            setup_regular_builder(&mut graph, &duplicate, 0.25, &[], |_| {}, |_| 0),
            Err(RegularBuilderError::DuplicateRoom(1))
        );
        assert_eq!(
            setup_regular_builder(
                &mut graph,
                &[descriptor(9, false, 2, false, 1, 1)],
                0.25,
                &[],
                |_| {},
                |_| 0
            ),
            Err(RegularBuilderError::MissingRoom(9))
        );
    }
}
