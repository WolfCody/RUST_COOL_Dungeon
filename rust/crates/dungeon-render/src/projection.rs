// SPDX-License-Identifier: GPL-3.0-or-later
//! Oblique projection, inverse ground-plane mapping, and stable draw ordering.

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ScreenPoint {
    pub x: f32,
    pub y: f32,
}

impl ScreenPoint {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct GridPoint3 {
    pub x: f32,
    pub y: f32,
    pub elevation: f32,
}

impl GridPoint3 {
    pub const fn new(x: f32, y: f32, elevation: f32) -> Self {
        Self { x, y, elevation }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProjectionConfig {
    pub origin: ScreenPoint,
    pub tile_width: f32,
    pub tile_height: f32,
    pub elevation_pixels: f32,
}

impl ProjectionConfig {
    pub fn new(
        origin: ScreenPoint,
        tile_width: f32,
        tile_height: f32,
        elevation_pixels: f32,
    ) -> Result<Self, ProjectionError> {
        if !origin.x.is_finite()
            || !origin.y.is_finite()
            || !tile_width.is_finite()
            || !tile_height.is_finite()
            || !elevation_pixels.is_finite()
        {
            return Err(ProjectionError::NonFiniteCoordinate);
        }
        if tile_width <= 0.0 || tile_height <= 0.0 || elevation_pixels < 0.0 {
            return Err(ProjectionError::InvalidDimensions);
        }
        Ok(Self {
            origin,
            tile_width,
            tile_height,
            elevation_pixels,
        })
    }

    /// Fixed oblique projection; logical tile coordinates remain unchanged.
    pub fn project(self, point: GridPoint3) -> Result<ScreenPoint, ProjectionError> {
        if !point.x.is_finite() || !point.y.is_finite() || !point.elevation.is_finite() {
            return Err(ProjectionError::NonFiniteCoordinate);
        }
        Ok(ScreenPoint {
            x: self.origin.x + (point.x - point.y) * self.tile_width / 2.0,
            y: self.origin.y + (point.x + point.y) * self.tile_height / 2.0
                - point.elevation * self.elevation_pixels,
        })
    }

    pub fn unproject_ground(self, screen: ScreenPoint) -> Result<GridPoint3, ProjectionError> {
        self.unproject_at_elevation(screen, 0.0)
    }

    /// Invert a screen position when the visual elevation is known.
    pub fn unproject_at_elevation(
        self,
        screen: ScreenPoint,
        elevation: f32,
    ) -> Result<GridPoint3, ProjectionError> {
        if !screen.x.is_finite() || !screen.y.is_finite() || !elevation.is_finite() {
            return Err(ProjectionError::NonFiniteCoordinate);
        }
        let horizontal = (screen.x - self.origin.x) / (self.tile_width / 2.0);
        let vertical = (screen.y - self.origin.y + elevation * self.elevation_pixels)
            / (self.tile_height / 2.0);
        Ok(GridPoint3::new(
            (horizontal + vertical) / 2.0,
            (vertical - horizontal) / 2.0,
            elevation,
        ))
    }
}

/// Totally ordered depth key: projected foot Y, explicit layer, stable ID.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct DepthKey {
    projected_foot_y_millipixels: i64,
    layer_priority: i16,
    stable_entity_id: u64,
}

impl DepthKey {
    pub fn new(
        projected_foot_y: f32,
        layer_priority: i16,
        stable_entity_id: u64,
    ) -> Result<Self, ProjectionError> {
        if !projected_foot_y.is_finite() {
            return Err(ProjectionError::NonFiniteCoordinate);
        }
        let value = (f64::from(projected_foot_y) * 1_000.0).round();
        if value < i64::MIN as f64 || value > i64::MAX as f64 {
            return Err(ProjectionError::DepthKeyOutOfRange);
        }
        Ok(Self {
            projected_foot_y_millipixels: value as i64,
            layer_priority,
            stable_entity_id,
        })
    }
}

pub fn sort_depth_keys(keys: &mut [DepthKey]) {
    keys.sort_unstable();
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectionError {
    InvalidDimensions,
    NonFiniteCoordinate,
    DepthKeyOutOfRange,
}

impl core::fmt::Display for ProjectionError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::InvalidDimensions => {
                f.write_str("tile dimensions must be positive and elevation non-negative")
            }
            Self::NonFiniteCoordinate => {
                f.write_str("projection input contains a non-finite value")
            }
            Self::DepthKeyOutOfRange => {
                f.write_str("projected depth is outside the supported sorting range")
            }
        }
    }
}
impl std::error::Error for ProjectionError {}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> ProjectionConfig {
        ProjectionConfig::new(ScreenPoint::new(100.0, 40.0), 64.0, 32.0, 12.0).unwrap()
    }

    #[test]
    fn projects_grid_coordinates() {
        assert_eq!(
            config().project(GridPoint3::new(2.0, 1.0, 0.0)).unwrap(),
            ScreenPoint::new(132.0, 88.0)
        );
    }

    #[test]
    fn inverse_projection_round_trips_ground_positions() {
        let point = GridPoint3::new(3.25, 1.75, 0.0);
        let screen = config().project(point).unwrap();
        let result = config().unproject_ground(screen).unwrap();
        assert!((result.x - point.x).abs() < 0.0001);
        assert!((result.y - point.y).abs() < 0.0001);
    }

    #[test]
    fn inverse_projection_handles_elevation() {
        let point = GridPoint3::new(2.0, 3.0, 2.0);
        let screen = config().project(point).unwrap();
        let result = config()
            .unproject_at_elevation(screen, point.elevation)
            .unwrap();
        assert!((result.x - point.x).abs() < 0.0001);
        assert!((result.y - point.y).abs() < 0.0001);
    }

    #[test]
    fn depth_order_has_stable_tie_breakers() {
        let mut keys = [
            DepthKey::new(80.0, 1, 9).unwrap(),
            DepthKey::new(40.0, 1, 4).unwrap(),
            DepthKey::new(80.0, 0, 7).unwrap(),
            DepthKey::new(80.0, 1, 2).unwrap(),
        ];
        sort_depth_keys(&mut keys);
        assert_eq!(
            keys,
            [
                DepthKey::new(40.0, 1, 4).unwrap(),
                DepthKey::new(80.0, 0, 7).unwrap(),
                DepthKey::new(80.0, 1, 2).unwrap(),
                DepthKey::new(80.0, 1, 9).unwrap(),
            ]
        );
    }

    #[test]
    fn rejects_invalid_dimensions_and_non_finite_points() {
        assert_eq!(
            ProjectionConfig::new(ScreenPoint::default(), 0.0, 32.0, 12.0),
            Err(ProjectionError::InvalidDimensions)
        );
        assert_eq!(
            config().project(GridPoint3::new(f32::NAN, 0.0, 0.0)),
            Err(ProjectionError::NonFiniteCoordinate)
        );
    }

    #[test]
    fn rejects_non_finite_depth() {
        assert_eq!(
            DepthKey::new(f32::INFINITY, 0, 0),
            Err(ProjectionError::NonFiniteCoordinate)
        );
    }
}
