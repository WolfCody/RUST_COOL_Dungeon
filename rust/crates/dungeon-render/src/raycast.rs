// SPDX-License-Identifier: GPL-3.0-or-later
//! Grid DDA wall raycasting for the Android first-person pseudo-3D renderer.
//!
//! World cells are unit squares. Ray directions are normalized internally, so
//! returned distances are expressed in world units and can be compared across
//! screen columns. A miss means the ray reached the map boundary or exceeded
//! its configured maximum distance.

#[derive(Debug, Clone, Copy)]
pub struct GridRaycaster<'a> {
    width: usize,
    height: usize,
    solid: &'a [bool],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RaySide {
    /// The ray crossed a vertical grid boundary.
    Vertical,
    /// The ray crossed a horizontal grid boundary.
    Horizontal,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WallHit {
    pub cell_x: usize,
    pub cell_y: usize,
    /// Euclidean distance from the ray origin to the wall intersection.
    pub distance: f32,
    pub side: RaySide,
    /// Fractional coordinate along the hit wall, in the half-open range [0, 1).
    pub texture_u: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RaycastError {
    EmptyMap,
    DimensionsTooLarge,
    CellCountMismatch { expected: usize, actual: usize },
    NonFiniteInput,
    InvalidDirection,
    InvalidMaximumDistance,
    OriginOutsideMap,
    OriginInsideSolid,
}

impl<'a> GridRaycaster<'a> {
    pub fn new(
        width: usize,
        height: usize,
        solid: &'a [bool],
    ) -> Result<Self, RaycastError> {
        if width == 0 || height == 0 {
            return Err(RaycastError::EmptyMap);
        }
        if width > i32::MAX as usize || height > i32::MAX as usize {
            return Err(RaycastError::DimensionsTooLarge);
        }
        let expected = width
            .checked_mul(height)
            .ok_or(RaycastError::DimensionsTooLarge)?;
        if solid.len() != expected {
            return Err(RaycastError::CellCountMismatch {
                expected,
                actual: solid.len(),
            });
        }
        Ok(Self {
            width,
            height,
            solid,
        })
    }

    /// Cast one ray and return the first solid cell, if one is reached.
    ///
    /// `origin` is measured in grid/world units. `direction` may be any
    /// non-zero vector; it is normalized before traversal. `max_distance`
    /// is a positive world-space distance.
    pub fn cast(
        self,
        origin: [f32; 2],
        direction: [f32; 2],
        max_distance: f32,
    ) -> Result<Option<WallHit>, RaycastError> {
        if !origin[0].is_finite()
            || !origin[1].is_finite()
            || !direction[0].is_finite()
            || !direction[1].is_finite()
            || !max_distance.is_finite()
        {
            return Err(RaycastError::NonFiniteInput);
        }
        if max_distance <= 0.0 {
            return Err(RaycastError::InvalidMaximumDistance);
        }
        if origin[0] < 0.0
            || origin[1] < 0.0
            || origin[0] >= self.width as f32
            || origin[1] >= self.height as f32
        {
            return Err(RaycastError::OriginOutsideMap);
        }

        let direction_length = direction[0].hypot(direction[1]);
        if !direction_length.is_finite() || direction_length <= f32::EPSILON {
            return Err(RaycastError::InvalidDirection);
        }
        let dir_x = direction[0] / direction_length;
        let dir_y = direction[1] / direction_length;

        let mut cell_x = origin[0].floor() as i32;
        let mut cell_y = origin[1].floor() as i32;
        let start_index = cell_y as usize * self.width + cell_x as usize;
        if self.solid[start_index] {
            return Err(RaycastError::OriginInsideSolid);
        }

        let step_x = if dir_x < 0.0 { -1 } else { 1 };
        let step_y = if dir_y < 0.0 { -1 } else { 1 };

        let delta_x = if dir_x != 0.0 {
            1.0 / dir_x.abs()
        } else {
            f32::INFINITY
        };
        let delta_y = if dir_y != 0.0 {
            1.0 / dir_y.abs()
        } else {
            f32::INFINITY
        };

        let mut side_x = if dir_x < 0.0 {
            (origin[0] - cell_x as f32) * delta_x
        } else {
            (cell_x as f32 + 1.0 - origin[0]) * delta_x
        };
        let mut side_y = if dir_y < 0.0 {
            (origin[1] - cell_y as f32) * delta_y
        } else {
            (cell_y as f32 + 1.0 - origin[1]) * delta_y
        };

        loop {
            let (distance, side) = if side_x < side_y {
                let distance = side_x;
                cell_x += step_x;
                side_x += delta_x;
                (distance, RaySide::Vertical)
            } else {
                let distance = side_y;
                cell_y += step_y;
                side_y += delta_y;
                (distance, RaySide::Horizontal)
            };

            if !distance.is_finite() || distance > max_distance {
                return Ok(None);
            }
            if cell_x < 0
                || cell_y < 0
                || cell_x >= self.width as i32
                || cell_y >= self.height as i32
            {
                return Ok(None);
            }

            let index = cell_y as usize * self.width + cell_x as usize;
            if self.solid[index] {
                let wall_coordinate = match side {
                    RaySide::Vertical => origin[1] + dir_y * distance,
                    RaySide::Horizontal => origin[0] + dir_x * distance,
                };
                return Ok(Some(WallHit {
                    cell_x: cell_x as usize,
                    cell_y: cell_y as usize,
                    distance,
                    side,
                    texture_u: wall_coordinate.rem_euclid(1.0),
                }));
            }
        }
    }
}

impl core::fmt::Display for RaycastError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::EmptyMap => f.write_str("raycast map dimensions must be non-zero"),
            Self::DimensionsTooLarge => {
                f.write_str("raycast map dimensions exceed the supported grid range")
            }
            Self::CellCountMismatch { expected, actual } => write!(
                f,
                "raycast map needs {expected} cells but received {actual}"
            ),
            Self::NonFiniteInput => f.write_str("raycast input contains a non-finite value"),
            Self::InvalidDirection => f.write_str("ray direction must be non-zero"),
            Self::InvalidMaximumDistance => {
                f.write_str("maximum ray distance must be positive")
            }
            Self::OriginOutsideMap => f.write_str("ray origin is outside the map"),
            Self::OriginInsideSolid => f.write_str("ray origin starts inside a solid cell"),
        }
    }
}

impl std::error::Error for RaycastError {}

#[cfg(test)]
mod tests {
    use super::*;

    fn bordered_room() -> Vec<bool> {
        let width = 5;
        let height = 5;
        let mut solid = vec![false; width * height];
        for x in 0..width {
            solid[x] = true;
            solid[(height - 1) * width + x] = true;
        }
        for y in 0..height {
            solid[y * width] = true;
            solid[y * width + width - 1] = true;
        }
        solid
    }

    #[test]
    fn east_ray_returns_first_wall_and_texture_coordinate() {
        let solid = bordered_room();
        let raycaster = GridRaycaster::new(5, 5, &solid).unwrap();
        let hit = raycaster
            .cast([2.5, 2.5], [4.0, 0.0], 10.0)
            .unwrap()
            .unwrap();
        assert_eq!((hit.cell_x, hit.cell_y), (4, 2));
        assert_eq!(hit.side, RaySide::Vertical);
        assert!((hit.distance - 1.5).abs() < 0.0001);
        assert!((hit.texture_u - 0.5).abs() < 0.0001);
    }

    #[test]
    fn positive_y_ray_returns_horizontal_wall() {
        let solid = bordered_room();
        let raycaster = GridRaycaster::new(5, 5, &solid).unwrap();
        let hit = raycaster
            .cast([2.25, 2.5], [0.0, 1.0], 10.0)
            .unwrap()
            .unwrap();
        assert_eq!((hit.cell_x, hit.cell_y), (2, 4));
        assert_eq!(hit.side, RaySide::Horizontal);
        assert!((hit.distance - 1.5).abs() < 0.0001);
        assert!((hit.texture_u - 0.25).abs() < 0.0001);
    }

    #[test]
    fn returns_nearest_interior_wall_instead_of_wall_behind_it() {
        let mut solid = bordered_room();
        solid[2 * 5 + 3] = true;
        let raycaster = GridRaycaster::new(5, 5, &solid).unwrap();
        let hit = raycaster
            .cast([2.5, 2.5], [1.0, 0.0], 10.0)
            .unwrap()
            .unwrap();
        assert_eq!((hit.cell_x, hit.cell_y), (3, 2));
        assert!((hit.distance - 0.5).abs() < 0.0001);
    }

    #[test]
    fn stops_when_maximum_distance_is_reached() {
        let solid = bordered_room();
        let raycaster = GridRaycaster::new(5, 5, &solid).unwrap();
        assert_eq!(raycaster.cast([2.5, 2.5], [1.0, 0.0], 1.49), Ok(None));
    }

    #[test]
    fn returns_miss_when_ray_leaves_map_without_a_wall() {
        let solid = vec![false; 9];
        let raycaster = GridRaycaster::new(3, 3, &solid).unwrap();
        assert_eq!(raycaster.cast([1.5, 1.5], [-1.0, 0.0], 10.0), Ok(None));
    }

    #[test]
    fn westward_ray_uses_positive_world_distance() {
        let solid = bordered_room();
        let raycaster = GridRaycaster::new(5, 5, &solid).unwrap();
        let hit = raycaster
            .cast([2.5, 2.5], [-1.0, 0.0], 10.0)
            .unwrap()
            .unwrap();
        assert_eq!((hit.cell_x, hit.cell_y), (0, 2));
        assert_eq!(hit.side, RaySide::Vertical);
        assert!((hit.distance - 2.5).abs() < 0.0001);
    }

    #[test]
    fn rejects_invalid_maps_and_ray_inputs() {
        assert_eq!(
            GridRaycaster::new(0, 5, &[]).err(),
            Some(RaycastError::EmptyMap)
        );
        assert_eq!(
            GridRaycaster::new(2, 2, &[false]).err(),
            Some(RaycastError::CellCountMismatch {
                expected: 4,
                actual: 1
            })
        );
        let solid = bordered_room();
        let raycaster = GridRaycaster::new(5, 5, &solid).unwrap();
        assert_eq!(
            raycaster.cast([2.0, 2.0], [0.0, 0.0], 5.0),
            Err(RaycastError::InvalidDirection)
        );
        assert_eq!(
            raycaster.cast([2.0, 2.0], [1.0, 0.0], f32::NAN),
            Err(RaycastError::NonFiniteInput)
        );
        assert_eq!(
            raycaster.cast([2.0, 2.0], [1.0, 0.0], 0.0),
            Err(RaycastError::InvalidMaximumDistance)
        );
    }

    #[test]
    fn rejects_origins_outside_or_inside_solid_cells() {
        let solid = bordered_room();
        let raycaster = GridRaycaster::new(5, 5, &solid).unwrap();
        assert_eq!(
            raycaster.cast([-0.1, 2.5], [1.0, 0.0], 5.0),
            Err(RaycastError::OriginOutsideMap)
        );
        assert_eq!(
            raycaster.cast([0.5, 2.5], [1.0, 0.0], 5.0),
            Err(RaycastError::OriginInsideSolid)
        );
    }
}
