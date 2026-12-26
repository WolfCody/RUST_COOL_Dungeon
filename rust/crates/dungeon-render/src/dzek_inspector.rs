//! Developer-only detached orbit and free-flight camera and full source avatar mesh.
//! No simulation, player position or gameplay aim is changed.
use dungeon_core::terrain_height::HeightField;
use std::sync::OnceLock;

pub const LEGACY_FRAME_FLOATS: usize = 22;
pub const FRAME_FLOATS: usize = LEGACY_FRAME_FLOATS + 1;
const FLIGHT_SPEED: f32 = 2.4;
const MAX_FRAME_SECONDS: f32 = 0.064;
const STRIDE: usize = 12;
const TRIANGLES: usize = 7318;
#[cfg(test)]
const BODY: &[u8; 8 + TRIANGLES * 30] = include_bytes!("../assets/models/black_Wolf_Dzek/body.bin");
const BODY_SCALE: f32 = 0.52;
static VERTICES: OnceLock<Vec<f32>> = OnceLock::new();

/// A separate immutable GPU mesh, decoded lazily on the first DEV inspection.
pub fn body_vertices() -> &'static [f32] {
    VERTICES.get_or_init(|| {
        let mut out = Vec::with_capacity(TRIANGLES * 3 * STRIDE);
        for triangle in crate::packed_mesh::BODY.triangles() {
            let mut positions = [[0.; 3]; 3];
            let mut uv = [[0.; 2]; 3];
            for (i, v) in triangle.into_iter().enumerate() {
                for axis in 0..3 {
                    positions[i][axis] =
                        f32::from(i16::from_le_bytes([v[axis * 2], v[axis * 2 + 1]])) / 8192.;
                }
                uv[i] = [
                    -1. - f32::from(u16::from_le_bytes([v[6], v[7]])) / 65535.,
                    f32::from(u16::from_le_bytes([v[8], v[9]])) / 65535.,
                ];
            }
            let a: [f32; 3] = std::array::from_fn(|i| positions[1][i] - positions[0][i]);
            let b: [f32; 3] = std::array::from_fn(|i| positions[2][i] - positions[0][i]);
            let mut normal = [
                a[1] * b[2] - a[2] * b[1],
                a[2] * b[0] - a[0] * b[2],
                a[0] * b[1] - a[1] * b[0],
            ];
            let length = normal.iter().map(|x| x * x).sum::<f32>().sqrt();
            if length <= 1e-8 {
                normal = [0., 0., 1.];
            } else {
                normal.iter_mut().for_each(|x| *x /= length);
            }
            for i in 0..3 {
                out.extend_from_slice(&positions[i]);
                out.extend_from_slice(&normal);
                out.extend_from_slice(&uv[i]);
                out.extend_from_slice(&[1. / 3.2, 1. / 3.2, 1. / 3.2, 1.]);
            }
        }
        out
    })
}

#[derive(Debug, Clone, Copy)]
pub struct DzekInspector {
    angle: f32,
    elevation: f32,
    radius: f32,
    studio: bool,
    flight: Option<[f32; 5]>,
}

impl DzekInspector {
    pub fn new(player_yaw: f32) -> Self {
        Self {
            angle: player_yaw,
            elevation: 0.12,
            radius: 1.35,
            studio: false,
            flight: None,
        }
    }

    /// Normalized touch movement, discrete zoom and model-only switch.
    pub fn command(&mut self, action: i32, dx: f32, dy: f32) -> bool {
        if !dx.is_finite() || !dy.is_finite() {
            return false;
        }
        match action {
            1 => {
                self.angle =
                    (self.angle + dx.clamp(-1., 1.) * 5.0).rem_euclid(core::f32::consts::TAU);
                self.elevation = (self.elevation + dy.clamp(-1., 1.) * 2.2).clamp(-0.18, 0.85);
            }
            2 => self.radius = (self.radius + dx.clamp(-1., 1.) * 0.27).clamp(0.82, 2.5),
            3 => self.studio = !self.studio,
            _ => return false,
        }
        true
    }

    /// Toggle while retaining the last orbit settings, or snap the current
    /// mode back to its starting view. The displayed avatar never follows.
    pub fn switch_view(
        &mut self,
        reset: bool,
        player: [f32; 3],
        yaw: f32,
        terrain: &HeightField,
        solid: &[bool],
    ) {
        let fly = self.flight.is_some();
        if reset {
            *self = Self {
                studio: self.studio,
                ..Self::new(yaw)
            };
        } else {
            self.flight = None;
        }
        if fly == reset {
            let frame = self.frame(player, yaw, terrain, solid);
            let mut camera = [frame[0], frame[1], frame[2], frame[3], frame[4]];
            // Orbit switches to a dark studio if the corridor is too tight.
            // Start above the avatar instead of placing a world camera beyond
            // the wall that forced that fallback.
            if frame[21] > 0.5 && !self.studio {
                camera = [player[0], player[1], player[2] + 1.18, frame[3], -1.0];
            }
            self.flight = Some(camera);
        }
    }

    /// Camera-only developer navigation: no collision with the game world,
    /// no gravity, and no session/player simulation. Bound the view to the
    /// floor and a small vertical margin to make accidental drags recoverable.
    pub fn fly(
        &mut self,
        seconds: f32,
        movement: [f32; 3],
        look: [f32; 2],
        player_z: f32,
        terrain: &HeightField,
    ) -> bool {
        if !seconds.is_finite()
            || !(0. ..=1.).contains(&seconds)
            || !movement.iter().chain(&look).all(|v| v.is_finite())
        {
            return false;
        }
        let Some(camera) = self.flight.as_mut() else {
            return false;
        };
        camera[3] = (camera[3] + look[0].clamp(-1., 1.) * 5.0).rem_euclid(core::f32::consts::TAU);
        camera[4] = (camera[4] - look[1].clamp(-1., 1.) * 3.6).clamp(-1.46, 1.46);
        let [forward, right, up] = movement.map(|axis| axis.clamp(-1., 1.));
        let length = (forward * forward + right * right + up * up).sqrt().max(1.);
        let speed = FLIGHT_SPEED * seconds.min(MAX_FRAME_SECONDS) / length;
        let (sin, cos) = camera[3].sin_cos();
        camera[0] = (camera[0] + (forward * sin + right * cos) * speed)
            .clamp(-0.5, terrain.width() as f32 + 0.5);
        camera[1] = (camera[1] + (forward * cos - right * sin) * speed)
            .clamp(-0.5, terrain.height() as f32 + 0.5);
        camera[2] = (camera[2] + up * speed).clamp(player_z - 2.5, player_z + 7.);
        true
    }

    /// Position camera around a stationary body, shortened against solid cells.
    /// If a corridor cannot accommodate the full avatar, isolate the preview
    /// instead of showing a wall or cutting the body at the near plane.
    pub fn frame(
        self,
        player: [f32; 3],
        yaw: f32,
        terrain: &HeightField,
        solid: &[bool],
    ) -> [f32; FRAME_FLOATS] {
        let target = [player[0], player[1], player[2] + 0.48];
        let width = terrain.width();
        let height = terrain.height();
        let (sin, cos) = self.angle.sin_cos();
        let (e, c) = self.elevation.sin_cos();
        let ray = [sin * c, cos * c, e];
        let mut radius = self.radius;
        let mut studio = self.studio;
        if !studio && self.flight.is_none() {
            // Sample a small clearance around the view ray, from character to camera.
            // Bounds and negative coordinates are always blocked.
            for i in 1..=(self.radius / 0.035).ceil() as usize {
                let d = (i as f32 * 0.035).min(self.radius);
                let x = target[0] + ray[0] * d;
                let y = target[1] + ray[1] * d;
                let z = target[2] + ray[2] * d;
                let clear = [-0.08_f32, 0.08].into_iter().all(|ox| {
                    [-0.08_f32, 0.08].into_iter().all(|oy| {
                        let Some(floor) = terrain.floor_at(x + ox, y + oy) else {
                            return false;
                        };
                        let index = floor.cell_y * width + floor.cell_x;
                        floor.cell_x < width
                            && floor.cell_y < height
                            && solid.get(index).is_some_and(|v| !v)
                            && terrain
                                .ceiling_heights()
                                .get(index)
                                .is_some_and(|ceiling| z + 0.08 < *ceiling)
                            && z - 0.08 > floor.height
                    })
                });
                if !clear {
                    radius = (d - 0.08).max(0.);
                    break;
                }
            }
            if radius < 0.82 {
                studio = true;
                radius = self.radius;
            }
        }
        let (s, c) = yaw.sin_cos();
        let mut frame = [0.; FRAME_FLOATS];
        for i in 0..3 {
            frame[i] = target[i] + ray[i] * radius;
        }
        frame[3] = (self.angle + core::f32::consts::PI).rem_euclid(core::f32::consts::TAU);
        frame[4] = -self.elevation;
        if let Some(camera) = self.flight {
            frame[..5].copy_from_slice(&camera);
            frame[22] = 1.;
        }
        // Blender source faces -Y, its character-right is -X. Camera/world
        // convention yaw zero faces +Y with right +X, so rotate 180 degrees.
        frame[5..21].copy_from_slice(&[
            -c * BODY_SCALE,
            s * BODY_SCALE,
            0.,
            0.,
            -s * BODY_SCALE,
            -c * BODY_SCALE,
            0.,
            0.,
            0.,
            0.,
            BODY_SCALE,
            0.,
            player[0],
            player[1],
            player[2],
            1.,
        ]);
        frame[21] = u8::from(studio) as f32;
        frame
    }
}

/// The older Dzek mesh has a different origin and scale. For field
/// operators align the chest lens with the controller's neutral aim origin.
/// Scale about the soles, leaving the floor height and game camera untouched.
pub fn fit_field_body(frame: &mut [f32; FRAME_FLOATS], eye_height: f32) {
    use crate::operator::{LENS_FRONT, LENS_HEIGHT};
    if !eye_height.is_finite() || eye_height <= 0. {
        return;
    }
    let scale = eye_height / (LENS_HEIGHT * BODY_SCALE);
    for v in &mut frame[5..17] {
        *v *= scale;
    }
    frame[17] += frame[9] * LENS_FRONT;
    frame[18] += frame[10] * LENS_FRONT;
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn full_owner_body_mesh_preserves_geometry_and_atlas() {
        assert_eq!(&BODY[..4], b"DWB1");
        assert_eq!(
            u32::from_le_bytes(BODY[4..8].try_into().unwrap()) as usize,
            TRIANGLES
        );
        let body = body_vertices();
        assert_eq!(body.len(), TRIANGLES * 3 * STRIDE);
        assert!(body.iter().all(|v| v.is_finite()));
        let vertices = body.chunks_exact(STRIDE);
        assert!(vertices
            .clone()
            .all(|v| (-2.0..=-1.0).contains(&v[6]) && (0.0..=1.0).contains(&v[7])));
        assert!(vertices.clone().any(|v| v[2] > 1.8));
        assert!(vertices.clone().any(|v| v[2] < 0.02));
        assert!(vertices.clone().any(|v| v[1] > 0.25)); // tail/rear geometry retained
    }
    #[test]
    fn field_lens_meets_neutral_aim_without_moving_the_floor_or_preview_camera() {
        use crate::operator::{LENS_FRONT, LENS_HEIGHT};
        let terrain = HeightField::flat(5, 5, 0., 2.8).unwrap();
        for yaw in [0., 0.8, 1.57, std::f32::consts::PI, -1.2] {
            let pos = [2.4, 2.3, 0.32];
            let mut f = DzekInspector::new(yaw).frame(pos, yaw, &terrain, &[false; 25]);
            let before = f;
            fit_field_body(&mut f, 0.55);
            assert_eq!(f[..5], before[..5]);
            assert_eq!(f[19], pos[2]);
            for i in 0..3 {
                let centre = f[17 + i] - LENS_FRONT * f[9 + i] + LENS_HEIGHT * f[13 + i];
                assert!((centre - pos[i] - if i == 2 { 0.55 } else { 0. }).abs() < 0.00001);
            }
        }
    }
    #[test]
    fn orbit_is_finite_and_falls_back_in_a_closed_room() {
        let origin = [2.5, 2.5, 0.];
        let mut inspector = DzekInspector::new(0.);
        let open = vec![false; 25];
        let terrain = HeightField::flat(5, 5, 0., 2.8).unwrap();
        let initial = inspector.frame(origin, 0., &terrain, &open);
        assert_eq!(initial[21], 0.);
        assert_eq!(&initial[17..20], &origin);
        assert!(inspector.command(1, 0.8, 0.1));
        let rotated = inspector.frame(origin, 0., &terrain, &open);
        assert_ne!(&initial[..5], &rotated[..5]);
        assert_eq!(&initial[5..21], &rotated[5..21]);
        assert!(!inspector.command(1, f32::NAN, 0.));
        let closed = inspector.frame(origin, 0., &terrain, &[true; 25]);
        assert_eq!(closed[21], 1.);
        assert!(closed.iter().all(|v| v.is_finite()));
    }
    #[test]
    fn free_flight_translates_and_looks_without_moving_the_body() {
        let origin = [2.5, 2.5, 0.];
        let terrain = HeightField::flat(5, 5, 0., 2.8).unwrap();
        let solid = [true; 25];
        let mut camera = DzekInspector::new(0.);
        assert!(!camera.fly(0.04, [1., 0., 0.], [0.; 2], origin[2], &terrain));
        camera.switch_view(false, origin, 0., &terrain, &solid);
        let start = camera.frame(origin, 0., &terrain, &solid);
        assert_eq!(&start[21..], &[0., 1.]);
        assert!(camera.fly(0.05, [1., 1., 1.], [0.02, -0.1], origin[2], &terrain));
        let moved = camera.frame(origin, 0., &terrain, &solid);
        for axis in 0..5 {
            assert_ne!(start[axis], moved[axis], "axis {axis}");
        }
        assert_eq!(&start[5..21], &moved[5..21]);
        let delta = start[..3]
            .iter()
            .zip(&moved[..3])
            .map(|(a, b)| (b - a).powi(2))
            .sum::<f32>()
            .sqrt();
        assert!((delta - 0.05 * FLIGHT_SPEED).abs() < 1e-5);
        assert!(!camera.fly(0.05, [1., f32::NAN, 0.], [0.; 2], origin[2], &terrain));
        assert_eq!(camera.frame(origin, 0., &terrain, &solid), moved);
        for _ in 0..100 {
            assert!(camera.fly(0.8, [1., 1., 1.], [0.; 2], origin[2], &terrain));
        }
        let bounded = camera.frame(origin, 0., &terrain, &solid);
        assert_eq!(bounded[2], origin[2] + 7.);
        assert!(bounded[..2].iter().all(|v| (-0.5..=5.5).contains(v)));
        camera.switch_view(true, origin, 0., &terrain, &solid);
        assert_eq!(camera.frame(origin, 0., &terrain, &solid), start);
        camera.switch_view(false, origin, 0., &terrain, &solid);
        assert_eq!(&camera.frame(origin, 0., &terrain, &solid)[21..], &[1., 0.]);
    }
}
