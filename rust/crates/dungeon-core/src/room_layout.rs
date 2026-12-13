// SPDX-License-Identifier: GPL-3.0-or-later
//
// Adapted from Shattered Pixel Dungeon Room.java and Door.java.
// Pixel Dungeon Copyright (C) 2012-2015 Oleg Dolya.
// Shattered Pixel Dungeon portions Copyright (C) 2014-2026 Evan Debenham.

//! Platform-independent room geometry and connection graph.
//!
//! Logical room coordinates are integer grid coordinates. Bounds preserve the
//! legacy Room contract: right and bottom are inclusive, while the shared
//! Rect operations use coordinate differences. Rendering, painting and
//! Bundle I/O stay in the application adapter.

use crate::geometry::PointI;

/// Stable identifier for a room in a generated floor.
pub type RoomId = u32;

/// One of the four room sides, or the aggregate connection count.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RoomDirection {
    All,
    Left,
    Top,
    Right,
    Bottom,
}

impl RoomDirection {
    const fn opposite(self) -> Self {
        match self {
            Self::All => Self::All,
            Self::Left => Self::Right,
            Self::Top => Self::Bottom,
            Self::Right => Self::Left,
            Self::Bottom => Self::Top,
        }
    }
}

/// Inclusive room bounds, matching Room's override of Rect width and height.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct RoomBounds {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl RoomBounds {
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    /// Inclusive width: Java Room.width() is Rect.width() + 1.
    pub const fn width(self) -> i32 {
        self.right.wrapping_sub(self.left).wrapping_add(1)
    }

    /// Inclusive height: Java Room.height() is Rect.height() + 1.
    pub const fn height(self) -> i32 {
        self.bottom.wrapping_sub(self.top).wrapping_add(1)
    }

    /// Parent Rect width uses coordinate differences without the Room +1.
    pub const fn rect_width(self) -> i32 {
        self.right.wrapping_sub(self.left)
    }

    /// Parent Rect height uses coordinate differences without the Room +1.
    pub const fn rect_height(self) -> i32 {
        self.bottom.wrapping_sub(self.top)
    }

    /// Preserve the parent Rect empty check (right <= left or bottom <= top).
    pub const fn is_empty(self) -> bool {
        self.rect_width() <= 0 || self.rect_height() <= 0
    }

    pub const fn intersection(self, other: Self) -> Self {
        Self::new(
            if self.left > other.left {
                self.left
            } else {
                other.left
            },
            if self.top > other.top {
                self.top
            } else {
                other.top
            },
            if self.right < other.right {
                self.right
            } else {
                other.right
            },
            if self.bottom < other.bottom {
                self.bottom
            } else {
                other.bottom
            },
        )
    }

    /// Legacy Room.addNeigbour requires a shared edge with at least one
    /// non-corner point. Overlapping interiors and corner contacts do not count.
    pub const fn shares_neighbour_edge(self, other: Self) -> bool {
        let intersection = self.intersection(other);
        (intersection.rect_width() == 0 && intersection.rect_height() >= 2)
            || (intersection.rect_height() == 0 && intersection.rect_width() >= 2)
    }

    /// Room.inside excludes the one-tile perimeter.
    pub const fn inside(self, point: PointI) -> bool {
        point.x > self.left && point.y > self.top && point.x < self.right && point.y < self.bottom
    }

    /// Room.canConnect(Point) accepts exactly one edge, never a corner.
    pub const fn can_connect_at(self, point: PointI) -> bool {
        (point.x == self.left || point.x == self.right)
            != (point.y == self.top || point.y == self.bottom)
    }

    /// Values written by the legacy Room.storeInBundle method, in key order.
    pub const fn legacy_bundle_values(self) -> [i32; 4] {
        [self.left, self.top, self.right, self.bottom]
    }

    /// Rebuild room bounds from legacy left/top/right/bottom Bundle values.
    pub const fn from_legacy_bundle(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self::new(left, top, right, bottom)
    }
}

/// Enumerate neighbouring room pairs in the original Builder traversal order.
/// Existing graph links are applied separately by the caller.
pub fn neighbour_pairs(bounds: &[RoomBounds]) -> impl Iterator<Item = (usize, usize)> + '_ {
    bounds.iter().enumerate().flat_map(move |(left, room)| {
        bounds
            .iter()
            .enumerate()
            .skip(left + 1)
            .filter_map(move |(right, other)| {
                room.shares_neighbour_edge(*other).then_some((left, right))
            })
    })
}

/// Door variants retain the declaration order of Room.Door.Type in Java.
#[derive(Clone, Copy, Debug, Default, Eq, Ord, PartialEq, PartialOrd)]
#[repr(u8)]
pub enum DoorType {
    #[default]
    Empty = 0,
    Tunnel = 1,
    Water = 2,
    Regular = 3,
    Unlocked = 4,
    Hidden = 5,
    Barricade = 6,
    Locked = 7,
    Crystal = 8,
    Wall = 9,
}

impl DoorType {
    pub const fn legacy_name(self) -> &'static str {
        match self {
            Self::Empty => "EMPTY",
            Self::Tunnel => "TUNNEL",
            Self::Water => "WATER",
            Self::Regular => "REGULAR",
            Self::Unlocked => "UNLOCKED",
            Self::Hidden => "HIDDEN",
            Self::Barricade => "BARRICADE",
            Self::Locked => "LOCKED",
            Self::Crystal => "CRYSTAL",
            Self::Wall => "WALL",
        }
    }

    pub const fn is_path_traversable(self) -> bool {
        matches!(
            self,
            Self::Empty | Self::Tunnel | Self::Regular | Self::Unlocked
        )
    }
}

/// Logical doorway state. Type changes are monotonic until explicitly unlocked.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Door {
    pub position: PointI,
    pub door_type: DoorType,
    pub type_locked: bool,
}

impl Door {
    pub const fn new(position: PointI) -> Self {
        Self {
            position,
            door_type: DoorType::Empty,
            type_locked: false,
        }
    }

    pub fn lock_type_changes(&mut self, lock: bool) {
        self.type_locked = lock;
    }

    /// Mirrors Java enum compareTo: lower/equal-ranked types cannot replace a
    /// higher-ranked type, and a locked type cannot be changed at all.
    pub fn set_type(&mut self, door_type: DoorType) {
        if !self.type_locked && door_type > self.door_type {
            self.door_type = door_type;
        }
    }

    /// Values stored by the legacy Door.storeInBundle implementation.
    pub const fn legacy_bundle_values(self) -> (i32, i32, &'static str, bool) {
        (
            self.position.x,
            self.position.y,
            self.door_type.legacy_name(),
            self.type_locked,
        )
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct RoomConnection {
    room_id: RoomId,
    door: Option<Door>,
}

/// A room's logical identity, inclusive bounds and ordered graph links.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Room {
    pub id: RoomId,
    pub bounds: RoomBounds,
    pub is_entrance: bool,
    pub is_exit: bool,
    pub distance: i32,
    pub price: i32,
    neighbours: Vec<RoomId>,
    connections: Vec<RoomConnection>,
}

impl Room {
    pub fn new(id: RoomId, bounds: RoomBounds) -> Self {
        Self {
            id,
            bounds,
            is_entrance: false,
            is_exit: false,
            distance: 0,
            price: 1,
            neighbours: Vec::new(),
            connections: Vec::new(),
        }
    }

    pub fn neighbours(&self) -> &[RoomId] {
        &self.neighbours
    }

    pub fn connected_rooms(&self) -> impl Iterator<Item = RoomId> + '_ {
        self.connections.iter().map(|connection| connection.room_id)
    }

    pub fn has_neighbour(&self, other: RoomId) -> bool {
        self.neighbours.contains(&other)
    }

    pub fn is_connected_to(&self, other: RoomId) -> bool {
        self.connections
            .iter()
            .any(|connection| connection.room_id == other)
    }

    pub fn door_to(&self, other: RoomId) -> Option<Door> {
        self.connections
            .iter()
            .find(|connection| connection.room_id == other)
            .and_then(|connection| connection.door)
    }
}

/// A deterministic, ID-addressed room graph.
///
/// Vec-backed links preserve the insertion order of the original LinkedHashMap
/// and ArrayList collections. IDs replace Java object identity at the Rust
/// boundary; the adapter is responsible for assigning stable IDs.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct RoomGraph {
    rooms: Vec<Room>,
}

impl RoomGraph {
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a room unless its stable ID already exists.
    pub fn add_room(&mut self, room: Room) -> bool {
        if self.index_of(room.id).is_some() {
            return false;
        }
        self.rooms.push(room);
        true
    }

    pub fn rooms(&self) -> &[Room] {
        &self.rooms
    }

    pub fn room(&self, id: RoomId) -> Option<&Room> {
        self.index_of(id).map(|index| &self.rooms[index])
    }

    pub fn room_mut(&mut self, id: RoomId) -> Option<&mut Room> {
        self.index_of(id).map(|index| &mut self.rooms[index])
    }

    fn index_of(&self, id: RoomId) -> Option<usize> {
        self.rooms.iter().position(|room| room.id == id)
    }

    pub const fn max_connections(direction: RoomDirection) -> usize {
        match direction {
            RoomDirection::All => 16,
            RoomDirection::Left
            | RoomDirection::Top
            | RoomDirection::Right
            | RoomDirection::Bottom => 4,
        }
    }

    pub fn current_connections(&self, room_id: RoomId, direction: RoomDirection) -> usize {
        let Some(room) = self.room(room_id) else {
            return 0;
        };
        if direction == RoomDirection::All {
            return room.connections.len();
        }

        room.connections
            .iter()
            .filter(|connection| {
                let Some(other) = self.room(connection.room_id) else {
                    return false;
                };
                let intersection = room.bounds.intersection(other.bounds);
                match direction {
                    RoomDirection::All => true,
                    RoomDirection::Left => {
                        intersection.rect_width() == 0 && intersection.left == room.bounds.left
                    }
                    RoomDirection::Top => {
                        intersection.rect_height() == 0 && intersection.top == room.bounds.top
                    }
                    RoomDirection::Right => {
                        intersection.rect_width() == 0 && intersection.right == room.bounds.right
                    }
                    RoomDirection::Bottom => {
                        intersection.rect_height() == 0 && intersection.bottom == room.bounds.bottom
                    }
                }
            })
            .count()
    }

    pub fn remaining_connections(&self, room_id: RoomId, direction: RoomDirection) -> usize {
        if self.current_connections(room_id, RoomDirection::All)
            >= Self::max_connections(RoomDirection::All)
        {
            0
        } else {
            Self::max_connections(direction)
                .saturating_sub(self.current_connections(room_id, direction))
        }
    }

    pub fn can_connect_direction(&self, room_id: RoomId, direction: RoomDirection) -> bool {
        self.remaining_connections(room_id, direction) > 0
    }

    /// Add a reciprocal neighbour relationship using Room.addNeigbour rules.
    pub fn add_neighbour(&mut self, room_id: RoomId, other_id: RoomId) -> bool {
        let (Some(index), Some(other_index)) = (self.index_of(room_id), self.index_of(other_id))
        else {
            return false;
        };
        if index == other_index {
            return false;
        }

        if self.rooms[index].neighbours.contains(&other_id) {
            return true;
        }

        if !self.rooms[index]
            .bounds
            .shares_neighbour_edge(self.rooms[other_index].bounds)
        {
            return false;
        }

        self.rooms[index].neighbours.push(other_id);
        self.rooms[other_index].neighbours.push(room_id);
        true
    }

    /// Check whether two rooms can share a door, including point and side caps.
    pub fn can_connect_rooms(&self, room_id: RoomId, other_id: RoomId) -> bool {
        let (Some(room), Some(other)) = (self.room(room_id), self.room(other_id)) else {
            return false;
        };
        if (room.is_exit && other.is_entrance) || (room.is_entrance && other.is_exit) {
            return false;
        }

        let intersection = room.bounds.intersection(other.bounds);
        let (direction, has_shared_edge_point) =
            if intersection.rect_width() == 0 && intersection.left == room.bounds.left {
                (
                    RoomDirection::Left,
                    intersection.rect_height() > 1 && intersection.top < intersection.bottom,
                )
            } else if intersection.rect_height() == 0 && intersection.top == room.bounds.top {
                (
                    RoomDirection::Top,
                    intersection.rect_width() > 1 && intersection.left < intersection.right,
                )
            } else if intersection.rect_width() == 0 && intersection.right == room.bounds.right {
                (
                    RoomDirection::Right,
                    intersection.rect_height() > 1 && intersection.top < intersection.bottom,
                )
            } else if intersection.rect_height() == 0 && intersection.bottom == room.bounds.bottom {
                (
                    RoomDirection::Bottom,
                    intersection.rect_width() > 1 && intersection.left < intersection.right,
                )
            } else {
                return false;
            };

        has_shared_edge_point
            && self.can_connect_direction(room_id, direction)
            && self.can_connect_direction(other_id, direction.opposite())
    }

    /// Create a reciprocal connection, first preserving the Java neighbour
    /// side effect even when a later capacity check fails.
    pub fn connect(&mut self, room_id: RoomId, other_id: RoomId) -> bool {
        if self.room(room_id).is_none() || self.room(other_id).is_none() || room_id == other_id {
            return false;
        }

        let already_neighbours = self
            .room(room_id)
            .is_some_and(|room| room.has_neighbour(other_id));
        if !already_neighbours && !self.add_neighbour(room_id, other_id) {
            return false;
        }

        if self
            .room(room_id)
            .is_some_and(|room| room.is_connected_to(other_id))
            || !self.can_connect_rooms(room_id, other_id)
        {
            return false;
        }

        let (Some(index), Some(other_index)) = (self.index_of(room_id), self.index_of(other_id))
        else {
            return false;
        };
        self.rooms[index].connections.push(RoomConnection {
            room_id: other_id,
            door: None,
        });
        self.rooms[other_index].connections.push(RoomConnection {
            room_id,
            door: None,
        });
        true
    }

    /// Assign the same logical door to both sides of a reciprocal connection.
    pub fn set_door(&mut self, room_id: RoomId, other_id: RoomId, door: Door) -> bool {
        let (Some(index), Some(other_index)) = (self.index_of(room_id), self.index_of(other_id))
        else {
            return false;
        };
        let Some(connection_index) = self.rooms[index]
            .connections
            .iter()
            .position(|connection| connection.room_id == other_id)
        else {
            return false;
        };
        let Some(other_connection_index) = self.rooms[other_index]
            .connections
            .iter()
            .position(|connection| connection.room_id == room_id)
        else {
            return false;
        };

        self.rooms[index].connections[connection_index].door = Some(door);
        self.rooms[other_index].connections[other_connection_index].door = Some(door);
        true
    }

    /// Match Graph.Node.edges: only ordinary, open and tunnel doors are routes.
    /// Missing doors are omitted until the level painter assigns their state.
    pub fn traversable_edges(&self, room_id: RoomId) -> Vec<RoomId> {
        let Some(room) = self.room(room_id) else {
            return Vec::new();
        };
        room.connections
            .iter()
            .filter_map(|connection| {
                connection
                    .door
                    .filter(|door| door.door_type.is_path_traversable())
                    .map(|_| connection.room_id)
            })
            .collect()
    }

    /// Remove a room after clearing all reciprocal neighbour and connection links.
    pub fn remove_room(&mut self, room_id: RoomId) -> Option<Room> {
        let index = self.index_of(room_id)?;
        self.clear_connections(room_id);
        Some(self.rooms.remove(index))
    }

    /// Remove every neighbour and connection on this room and reciprocally.
    pub fn clear_connections(&mut self, room_id: RoomId) -> bool {
        let Some(index) = self.index_of(room_id) else {
            return false;
        };
        let neighbours = self.rooms[index].neighbours.clone();
        let connected: Vec<_> = self.rooms[index]
            .connections
            .iter()
            .map(|connection| connection.room_id)
            .collect();

        for other_id in neighbours {
            if let Some(other) = self.room_mut(other_id) {
                other.neighbours.retain(|&id| id != room_id);
            }
        }
        for other_id in connected {
            if let Some(other) = self.room_mut(other_id) {
                other
                    .connections
                    .retain(|connection| connection.room_id != room_id);
            }
        }

        self.rooms[index].neighbours.clear();
        self.rooms[index].connections.clear();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn room(id: RoomId, bounds: RoomBounds) -> Room {
        Room::new(id, bounds)
    }

    #[test]
    fn room_bounds_keep_inclusive_dimensions_and_legacy_bundle_order() {
        let bounds = RoomBounds::new(2, 3, 8, 9);
        assert_eq!(bounds.width(), 7);
        assert_eq!(bounds.height(), 7);
        assert_eq!(bounds.legacy_bundle_values(), [2, 3, 8, 9]);
        assert_eq!(RoomBounds::from_legacy_bundle(2, 3, 8, 9), bounds);
    }

    #[test]
    fn room_inside_excludes_the_perimeter_and_outside_cells() {
        let bounds = RoomBounds::new(2, 3, 8, 9);
        assert!(bounds.inside(PointI::new(3, 4)));
        assert!(!bounds.inside(PointI::new(2, 4)));
        assert!(!bounds.inside(PointI::new(8, 9)));
        assert!(!bounds.inside(PointI::new(9, 4)));
    }

    #[test]
    fn connect_points_accept_edges_but_reject_corners_and_inner_points() {
        let bounds = RoomBounds::new(2, 3, 8, 9);
        assert!(bounds.can_connect_at(PointI::new(2, 6)));
        assert!(bounds.can_connect_at(PointI::new(5, 3)));
        assert!(!bounds.can_connect_at(PointI::new(2, 3)));
        assert!(!bounds.can_connect_at(PointI::new(5, 6)));
    }

    #[test]
    fn neighbour_requires_a_shared_edge_with_two_coordinate_units() {
        let mut graph = RoomGraph::new();
        graph.add_room(room(1, RoomBounds::new(0, 0, 4, 4)));
        graph.add_room(room(2, RoomBounds::new(4, 1, 8, 3)));
        graph.add_room(room(3, RoomBounds::new(4, 4, 8, 8)));

        assert!(graph.add_neighbour(1, 2));
        assert!(graph.room(1).unwrap().has_neighbour(2));
        assert!(graph.room(2).unwrap().has_neighbour(1));
        assert!(!graph.add_neighbour(1, 3));
    }

    #[test]
    fn connect_is_bidirectional_and_respects_entrance_exit_exclusion() {
        let mut graph = RoomGraph::new();
        let mut entrance = room(1, RoomBounds::new(0, 0, 4, 4));
        entrance.is_entrance = true;
        let mut exit = room(2, RoomBounds::new(4, 1, 8, 3));
        exit.is_exit = true;
        graph.add_room(entrance);
        graph.add_room(exit);

        assert!(!graph.connect(1, 2));
        assert!(graph.room(1).unwrap().has_neighbour(2));
        assert!(!graph.room(1).unwrap().is_connected_to(2));
        assert!(!graph.room(2).unwrap().is_connected_to(1));
    }

    #[test]
    fn connection_count_is_limited_per_side_to_four() {
        let mut graph = RoomGraph::new();
        graph.add_room(room(0, RoomBounds::new(0, 0, 10, 20)));
        for index in 0..5 {
            let top = (index as i32) * 4;
            graph.add_room(room(index + 1, RoomBounds::new(10, top, 14, top + 3)));
        }

        for id in 1..=4 {
            assert!(graph.connect(0, id));
        }
        assert!(!graph.connect(0, 5));
        assert_eq!(graph.current_connections(0, RoomDirection::Right), 4);
        assert!(!graph.can_connect_direction(0, RoomDirection::Right));
    }

    #[test]
    fn a_connection_requires_an_interior_point_on_both_room_edges() {
        let mut graph = RoomGraph::new();
        graph.add_room(room(1, RoomBounds::new(0, 0, 4, 4)));
        graph.add_room(room(2, RoomBounds::new(4, 0, 8, 1)));
        assert!(!graph.can_connect_rooms(1, 2));
    }

    #[test]
    fn duplicate_room_ids_are_rejected_and_link_order_is_stable() {
        let mut graph = RoomGraph::new();
        graph.add_room(room(1, RoomBounds::new(0, 0, 4, 8)));
        graph.add_room(room(2, RoomBounds::new(4, 1, 8, 3)));
        graph.add_room(room(3, RoomBounds::new(4, 5, 8, 7)));

        assert!(!graph.add_room(room(1, RoomBounds::new(100, 100, 104, 104))));
        assert!(graph.connect(1, 2));
        assert!(graph.connect(1, 3));
        assert_eq!(
            graph.room(1).unwrap().connected_rooms().collect::<Vec<_>>(),
            vec![2, 3]
        );
    }

    #[test]
    fn remove_room_clears_reciprocal_links_and_allows_id_reuse() {
        let mut graph = RoomGraph::new();
        graph.add_room(room(1, RoomBounds::new(0, 0, 4, 8)));
        graph.add_room(room(2, RoomBounds::new(4, 1, 8, 3)));
        assert!(graph.connect(1, 2));

        let removed = graph.remove_room(1).unwrap();
        assert_eq!(removed.id, 1);
        assert!(graph.room(1).is_none());
        assert!(graph.room(2).unwrap().neighbours().is_empty());
        assert!(graph.room(2).unwrap().connected_rooms().next().is_none());
        assert!(graph.add_room(room(1, RoomBounds::default())));
    }

    #[test]
    fn clear_connections_removes_reciprocal_links_and_neighbours() {
        let mut graph = RoomGraph::new();
        graph.add_room(room(1, RoomBounds::new(0, 0, 4, 8)));
        graph.add_room(room(2, RoomBounds::new(4, 1, 8, 3)));
        assert!(graph.connect(1, 2));

        assert!(graph.clear_connections(1));
        assert!(graph.room(1).unwrap().neighbours().is_empty());
        assert!(graph.room(1).unwrap().connected_rooms().next().is_none());
        assert!(graph.room(2).unwrap().neighbours().is_empty());
        assert!(graph.room(2).unwrap().connected_rooms().next().is_none());
    }

    #[test]
    fn door_types_only_advance_unless_type_changes_are_unlocked() {
        let mut door = Door::new(PointI::new(4, 2));
        door.set_type(DoorType::Hidden);
        door.set_type(DoorType::Regular);
        assert_eq!(door.door_type, DoorType::Hidden);

        door.lock_type_changes(true);
        door.set_type(DoorType::Wall);
        assert_eq!(door.door_type, DoorType::Hidden);

        door.lock_type_changes(false);
        door.set_type(DoorType::Wall);
        assert_eq!(door.door_type, DoorType::Wall);
        assert_eq!(door.legacy_bundle_values(), (4, 2, "WALL", false));
    }

    #[test]
    fn path_edges_include_only_legacy_traversable_door_types() {
        let mut graph = RoomGraph::new();
        graph.add_room(room(1, RoomBounds::new(0, 0, 4, 12)));
        for index in 0..4 {
            let top = (index as i32) * 3;
            graph.add_room(room(index + 2, RoomBounds::new(4, top, 8, top + 2)));
            assert!(graph.connect(1, index + 2));
        }

        let pathable = [
            DoorType::Empty,
            DoorType::Tunnel,
            DoorType::Regular,
            DoorType::Unlocked,
        ];
        for (index, door_type) in pathable.into_iter().enumerate() {
            assert!(graph.set_door(
                1,
                index as RoomId + 2,
                Door {
                    position: PointI::new(4, index as i32 * 3 + 1),
                    door_type,
                    type_locked: false,
                }
            ));
        }
        assert_eq!(graph.traversable_edges(1), vec![2, 3, 4, 5]);

        assert!(graph.set_door(
            1,
            5,
            Door {
                position: PointI::new(4, 10),
                door_type: DoorType::Wall,
                type_locked: false,
            }
        ));
        assert_eq!(graph.traversable_edges(1), vec![2, 3, 4]);
    }
}
