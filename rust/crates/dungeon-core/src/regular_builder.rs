// SPDX-License-Identifier: GPL-3.0-or-later
//
// Adapted from Shattered Pixel Dungeon RegularBuilder.java.
// Pixel Dungeon Copyright (C) 2012-2015 Oleg Dolya.
// Shattered Pixel Dungeon portions Copyright (C) 2014-2026 Evan Debenham.

//! Rendering-independent room classification and main-path selection.
//! Random shuffling and weighted selection are injected so the game adapter
//! can preserve Java RNG state and the exact call sequence.

use crate::room_layout::{RoomGraph, RoomId};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RegularRoomDescriptor {
    pub id: RoomId,
    pub is_shop: bool,
    pub max_connections: i32,
    pub is_standard: bool,
    pub size_factor: i32,
    pub connection_weight: usize,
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
}

impl core::fmt::Display for RegularBuilderError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::MissingRoom(id) => write!(f, "room {id} is not present in the graph"),
            Self::DuplicateRoom(id) => write!(f, "room {id} has more than one descriptor"),
        }
    }
}

impl std::error::Error for RegularBuilderError {}

fn descriptor(
    descriptors: &[RegularRoomDescriptor],
    id: RoomId,
) -> Option<&RegularRoomDescriptor> {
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
        let room_descriptor = descriptor(descriptors, id)
            .expect("every classified room has a descriptor");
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

    let base_path_count =
        (setup.multi_connections.len() as f32 * path_length) as i32;
    let jitter = choose_chances(path_length_jitter_chances);
    let mut rooms_on_main_path = base_path_count.wrapping_add(jitter);

    while rooms_on_main_path > 0 && !setup.multi_connections.is_empty() {
        let id = setup.multi_connections.remove(0);
        let room_descriptor = descriptor(descriptors, id)
            .expect("every selected room has a descriptor");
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
