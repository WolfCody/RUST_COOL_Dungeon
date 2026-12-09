use crate::GridPos;

/// Screen-space point in logical pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ScreenPoint {
    pub x: f32,
    pub y: f32,
}

/// Fixed oblique projection. It changes presentation only; gameplay stays on
/// integer grid coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IsoProjection {
    pub origin: ScreenPoint,
    pub tile_width: f32,
    pub tile_height: f32,
    pub elevation_step: f32,
}

impl IsoProjection {
    pub fn new(
        origin: ScreenPoint,
        tile_width: f32,
        tile_height: f32,
        elevation_step: f32,
    ) -> Option<Self> {
        let values = [origin.x, origin.y, tile_width, tile_height, elevation_step];
        if values.iter().any(|v| !v.is_finite()) || tile_width <= 0.0 || tile_height <= 0.0 {
            return None;
        }
        Some(Self {
            origin,
            tile_width,
            tile_height,
            elevation_step,
        })
    }

    pub fn project(&self, cell: GridPos, elevation: f32) -> ScreenPoint {
        let x = cell.x as f32;
        let y = cell.y as f32;
        ScreenPoint {
            x: self.origin.x + (x - y) * self.tile_width * 0.5,
            y: self.origin.y + (x + y) * self.tile_height * 0.5 - elevation * self.elevation_step,
        }
    }

    /// Invert the ground plane. Elevation is intentionally supplied by the
    /// caller after picking the visible surface; this avoids guessing height.
    pub fn unproject_ground(&self, point: ScreenPoint) -> Option<(f32, f32)> {
        if !point.x.is_finite() || !point.y.is_finite() {
            return None;
        }
        let sx = (point.x - self.origin.x) / (self.tile_width * 0.5);
        let sy = (point.y - self.origin.y) / (self.tile_height * 0.5);
        Some(((sx + sy) * 0.5, (sy - sx) * 0.5))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn camera() -> IsoProjection {
        IsoProjection::new(ScreenPoint { x: 100.0, y: 50.0 }, 64.0, 32.0, 12.0).unwrap()
    }

    #[test]
    fn projection_maps_grid_origin_to_camera_origin() {
        assert_eq!(
            camera().project(GridPos::new(0, 0), 0.0),
            ScreenPoint { x: 100.0, y: 50.0 }
        );
    }

    #[test]
    fn projection_and_inverse_round_trip_ground_coordinates() {
        let camera = camera();
        let source = GridPos::new(7, 3);
        let screen = camera.project(source, 0.0);
        let (x, y) = camera.unproject_ground(screen).unwrap();
        assert!((x - 7.0).abs() < 0.0001);
        assert!((y - 3.0).abs() < 0.0001);
    }

    #[test]
    fn elevation_changes_only_screen_height() {
        let camera = camera();
        let ground = camera.project(GridPos::new(2, 4), 0.0);
        let raised = camera.project(GridPos::new(2, 4), 2.0);
        assert_eq!(ground.x, raised.x);
        assert_eq!(ground.y - raised.y, 24.0);
    }

    #[test]
    fn invalid_projection_dimensions_are_rejected() {
        assert!(IsoProjection::new(ScreenPoint::default(), 0.0, 32.0, 8.0).is_none());
    }
}
