// SPDX-License-Identifier: GPL-3.0-or-later
//! Deterministic first-person camera pose and presentation configuration.
//!
//! This module contains camera math only. It does not read gameplay state,
//! process combat input, or issue graphics API calls. Android renderers may
//! consume the resulting pose and presentation settings.

use core::f32::consts::{PI, TAU};

/// Three-dimensional vector used by the camera basis.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vec3 {
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }

    fn add(self, rhs: Self) -> Self {
        Self::new(self.x + rhs.x, self.y + rhs.y, self.z + rhs.z)
    }

    fn scale(self, amount: f32) -> Self {
        Self::new(self.x * amount, self.y * amount, self.z * amount)
    }

    fn cross(self, rhs: Self) -> Self {
        Self::new(
            self.y * rhs.z - self.z * rhs.y,
            self.z * rhs.x - self.x * rhs.z,
            self.x * rhs.y - self.y * rhs.x,
        )
    }

    fn normalized(self) -> Option<Self> {
        let length_squared = self.x * self.x + self.y * self.y + self.z * self.z;
        if !length_squared.is_finite() || length_squared <= f32::EPSILON {
            return None;
        }
        Some(self.scale(length_squared.sqrt().recip()))
    }
}

/// Camera position and continuous yaw/pitch angles, in world units and radians.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraPose {
    pub position: Vec3,
    pub yaw_radians: f32,
    pub pitch_radians: f32,
}

impl CameraPose {
    pub fn new(
        position: Vec3,
        yaw_radians: f32,
        pitch_radians: f32,
        pitch_limit_radians: f32,
    ) -> Result<Self, CameraError> {
        if !position.is_finite()
            || !yaw_radians.is_finite()
            || !pitch_radians.is_finite()
            || !pitch_limit_radians.is_finite()
        {
            return Err(CameraError::NonFiniteInput);
        }
        if !(0.0..(PI / 2.0)).contains(&pitch_limit_radians) {
            return Err(CameraError::InvalidConfiguration);
        }
        Ok(Self {
            position,
            yaw_radians: wrap_angle(yaw_radians),
            pitch_radians: pitch_radians.clamp(-pitch_limit_radians, pitch_limit_radians),
        })
    }

    /// Returns an orthonormal forward/right/up basis for a right-handed world.
    pub fn basis(self) -> CameraBasis {
        let (sin_yaw, cos_yaw) = self.yaw_radians.sin_cos();
        let (sin_pitch, cos_pitch) = self.pitch_radians.sin_cos();
        // Match the FPS controller and hitscan convention: yaw zero faces +Y,
        // +X is camera-right, and +Z is world-up. The right x forward cross
        // product is intentional; forward x right would invert the camera up axis.
        let forward = Vec3::new(sin_yaw * cos_pitch, cos_yaw * cos_pitch, sin_pitch);
        let right = Vec3::new(cos_yaw, -sin_yaw, 0.0);
        let up = right
            .cross(forward)
            .normalized()
            .unwrap_or(Vec3::new(0.0, 0.0, 1.0));
        CameraBasis { forward, right, up }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraBasis {
    pub forward: Vec3,
    pub right: Vec3,
    pub up: Vec3,
}

/// Camera parameters shared with the platform renderer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraConfig {
    /// Vertical field of view in degrees.
    pub vertical_fov_degrees: f32,
    /// Positive near clipping distance in world units.
    pub near_clip: f32,
    /// Maximum absolute pitch in radians.
    pub pitch_limit_radians: f32,
    /// Exponential response rate for render-pose interpolation.
    pub interpolation_rate: f32,
}

impl Default for CameraConfig {
    fn default() -> Self {
        Self {
            vertical_fov_degrees: 90.0,
            near_clip: 0.05,
            pitch_limit_radians: 88.0_f32.to_radians(),
            interpolation_rate: 14.0,
        }
    }
}

impl CameraConfig {
    pub fn validate(self) -> Result<Self, CameraError> {
        if !self.vertical_fov_degrees.is_finite()
            || !self.near_clip.is_finite()
            || !self.pitch_limit_radians.is_finite()
            || !self.interpolation_rate.is_finite()
        {
            return Err(CameraError::NonFiniteInput);
        }
        if !(30.0..=120.0).contains(&self.vertical_fov_degrees)
            || self.near_clip <= 0.0
            || !(0.0..(PI / 2.0)).contains(&self.pitch_limit_radians)
            || self.interpolation_rate < 0.0
        {
            return Err(CameraError::InvalidConfiguration);
        }
        Ok(self)
    }
}

/// Optional body-worn-camera presentation controls.
/// Values are normalized and intentionally kept separate from camera geometry.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraEffects {
    /// Subtle edge darkening, in the range 0..=1.
    pub vignette: f32,
    /// Sensor grain intensity, in the range 0..=1.
    pub sensor_grain: f32,
    /// Barrel/fisheye lens distortion amount, in the range -1..=1.
    pub lens_distortion: f32,
    /// Exposure adaptation speed in inverse seconds.
    pub exposure_response: f32,
    /// Chromatic edge fringing intensity, in the range 0..=1.
    pub chromatic_aberration: f32,
    /// Horizontal sensor/codec line intensity, in the range 0..=1.
    pub scanline_strength: f32,
    /// Enables all optional presentation effects when true.
    pub enabled: bool,
}

impl Default for CameraEffects {
    fn default() -> Self {
        Self {
            vignette: 0.40,
            sensor_grain: 0.045,
            lens_distortion: 0.40,
            exposure_response: 2.8,
            chromatic_aberration: 0.028,
            scanline_strength: 0.035,
            enabled: true,
        }
    }
}

impl CameraEffects {
    /// Wide-angle bodycam preset: visible radial fisheye, sensor noise and edge fringing.
    pub const fn bodycam() -> Self {
        Self {
            vignette: 0.40,
            sensor_grain: 0.045,
            lens_distortion: 0.40,
            exposure_response: 2.8,
            chromatic_aberration: 0.028,
            scanline_strength: 0.035,
            enabled: true,
        }
    }

    /// Converts a linear view-column interval to its barrel-distorted screen bounds.
    /// The returned normalized coordinates remain in [0, 1] and are monotonic.
    pub fn distorted_column_bounds(
        self,
        column: usize,
        column_count: usize,
    ) -> Result<(f32, f32), CameraError> {
        let effects = self.validate()?;
        if column_count == 0 || column >= column_count {
            return Err(CameraError::InvalidConfiguration);
        }
        let map = |u: f32| {
            if !effects.enabled {
                return u;
            }
            let x = u.mul_add(2.0, -1.0);
            let warped = x * (1.0 + effects.lens_distortion * (x * x - 1.0));
            ((warped + 1.0) * 0.5).clamp(0.0, 1.0)
        };
        let left = map(column as f32 / column_count as f32);
        let right = map((column + 1) as f32 / column_count as f32);
        if !left.is_finite() || !right.is_finite() || right <= left {
            return Err(CameraError::InvalidConfiguration);
        }
        Ok((left, right))
    }

    pub fn validate(self) -> Result<Self, CameraError> {
        if !self.vignette.is_finite()
            || !self.sensor_grain.is_finite()
            || !self.lens_distortion.is_finite()
            || !self.exposure_response.is_finite()
            || !self.chromatic_aberration.is_finite()
            || !self.scanline_strength.is_finite()
        {
            return Err(CameraError::NonFiniteInput);
        }
        if !(0.0..=1.0).contains(&self.vignette)
            || !(0.0..=1.0).contains(&self.sensor_grain)
            || !(-1.0..=1.0).contains(&self.lens_distortion)
            || !(0.0..=1.0).contains(&self.chromatic_aberration)
            || !(0.0..=1.0).contains(&self.scanline_strength)
            || self.exposure_response < 0.0
        {
            return Err(CameraError::InvalidConfiguration);
        }
        Ok(self)
    }
}

/// Stateful render-pose interpolator. Gameplay remains authoritative elsewhere.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraRig {
    config: CameraConfig,
    pose: CameraPose,
}

impl CameraRig {
    pub fn new(config: CameraConfig, initial_pose: CameraPose) -> Result<Self, CameraError> {
        let config = config.validate()?;
        let pose = CameraPose::new(
            initial_pose.position,
            initial_pose.yaw_radians,
            initial_pose.pitch_radians,
            config.pitch_limit_radians,
        )?;
        Ok(Self { config, pose })
    }

    pub const fn pose(self) -> CameraPose {
        self.pose
    }

    pub const fn config(self) -> CameraConfig {
        self.config
    }

    /// Smoothly approaches a target pose using frame-rate-independent exponential decay.
    pub fn advance_towards(
        &mut self,
        target: CameraPose,
        delta_seconds: f32,
    ) -> Result<CameraPose, CameraError> {
        if !delta_seconds.is_finite() || delta_seconds < 0.0 {
            return Err(CameraError::InvalidDeltaTime);
        }
        let target = CameraPose::new(
            target.position,
            target.yaw_radians,
            target.pitch_radians,
            self.config.pitch_limit_radians,
        )?;
        let alpha = if self.config.interpolation_rate == 0.0 || delta_seconds == 0.0 {
            0.0
        } else {
            1.0 - (-self.config.interpolation_rate * delta_seconds).exp()
        };
        self.pose.position = self.pose.position.add(
            target
                .position
                .add(self.pose.position.scale(-1.0))
                .scale(alpha),
        );
        self.pose.yaw_radians = wrap_angle(
            self.pose.yaw_radians
                + shortest_angle_delta(self.pose.yaw_radians, target.yaw_radians) * alpha,
        );
        self.pose.pitch_radians += (target.pitch_radians - self.pose.pitch_radians) * alpha;
        Ok(self.pose)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CameraError {
    InvalidConfiguration,
    NonFiniteInput,
    InvalidDeltaTime,
}

impl core::fmt::Display for CameraError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::InvalidConfiguration => {
                f.write_str("camera configuration is outside supported bounds")
            }
            Self::NonFiniteInput => f.write_str("camera input contains a non-finite value"),
            Self::InvalidDeltaTime => {
                f.write_str("camera delta time must be finite and non-negative")
            }
        }
    }
}

impl std::error::Error for CameraError {}

fn wrap_angle(angle: f32) -> f32 {
    (angle + PI).rem_euclid(TAU) - PI
}

fn shortest_angle_delta(from: f32, to: f32) -> f32 {
    wrap_angle(to - from)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pose(yaw: f32, pitch: f32) -> CameraPose {
        CameraPose::new(Vec3::default(), yaw, pitch, 88.0_f32.to_radians()).unwrap()
    }

    #[test]
    fn default_config_and_effects_are_valid() {
        assert!(CameraConfig::default().validate().is_ok());
        assert!(CameraEffects::default().validate().is_ok());
    }

    #[test]
    fn basis_is_finite_and_orthogonal() {
        let basis = pose(0.7, -0.2).basis();
        for value in [basis.forward, basis.right, basis.up] {
            assert!(value.is_finite());
        }
        let dot = |a: Vec3, b: Vec3| a.x * b.x + a.y * b.y + a.z * b.z;
        assert!(dot(basis.forward, basis.right).abs() < 0.0001);
        assert!(dot(basis.forward, basis.up).abs() < 0.0001);
        assert!(dot(basis.right, basis.up).abs() < 0.0001);
    }

    #[test]
    fn zero_yaw_basis_faces_positive_y_and_keeps_z_up() {
        let basis = pose(0.0, 0.0).basis();
        assert!(basis.forward.x.abs() < 0.0001);
        assert!((basis.forward.y - 1.0).abs() < 0.0001);
        assert!(basis.forward.z.abs() < 0.0001);
        assert!((basis.right.x - 1.0).abs() < 0.0001);
        assert!(basis.right.y.abs() < 0.0001);
        assert!(basis.right.z.abs() < 0.0001);
        assert!(basis.up.x.abs() < 0.0001);
        assert!(basis.up.y.abs() < 0.0001);
        assert!((basis.up.z - 1.0).abs() < 0.0001);
    }

    #[test]
    fn yaw_wraps_and_pitch_is_clamped() {
        let camera = pose(9.0 * PI, 2.0);
        assert!((-PI..PI).contains(&camera.yaw_radians));
        assert!((camera.pitch_radians - 88.0_f32.to_radians()).abs() < 0.0001);
    }

    #[test]
    fn interpolation_uses_shortest_yaw_path() {
        let start = pose(179.0_f32.to_radians(), 0.0);
        let target = pose(-179.0_f32.to_radians(), 0.0);
        let mut rig = CameraRig::new(CameraConfig::default(), start).unwrap();
        let updated = rig.advance_towards(target, 0.1).unwrap();
        assert!(updated.yaw_radians.abs() > 3.0);
    }

    #[test]
    fn zero_delta_time_does_not_change_pose() {
        let start = pose(0.0, 0.0);
        let mut rig = CameraRig::new(CameraConfig::default(), start).unwrap();
        assert_eq!(rig.advance_towards(pose(1.0, 0.5), 0.0).unwrap(), start);
    }

    #[test]
    fn rejects_invalid_config_effects_and_delta_time() {
        assert_eq!(
            CameraConfig {
                vertical_fov_degrees: 0.0,
                ..CameraConfig::default()
            }
            .validate(),
            Err(CameraError::InvalidConfiguration)
        );
        assert_eq!(
            CameraEffects {
                vignette: 2.0,
                ..CameraEffects::default()
            }
            .validate(),
            Err(CameraError::InvalidConfiguration)
        );
        let mut rig = CameraRig::new(CameraConfig::default(), pose(0.0, 0.0)).unwrap();
        assert_eq!(
            rig.advance_towards(pose(1.0, 0.0), f32::NAN),
            Err(CameraError::InvalidDeltaTime)
        );
    }

    #[test]
    fn bodycam_column_mapping_is_monotonic_and_preserves_frame_edges() {
        let effects = CameraEffects::bodycam();
        assert_eq!(effects.distorted_column_bounds(0, 192).unwrap().0, 0.0);
        assert_eq!(effects.distorted_column_bounds(191, 192).unwrap().1, 1.0);
        let mut previous = 0.0;
        for column in 0..192 {
            let (left, right) = effects.distorted_column_bounds(column, 192).unwrap();
            assert!(left >= previous);
            assert!(right > left);
            assert!(right <= 1.0);
            previous = right;
        }
        assert!(effects.distorted_column_bounds(192, 192).is_err());
        assert!(effects.distorted_column_bounds(0, 0).is_err());
    }

    #[test]
    fn disabled_effects_keep_a_linear_camera_projection() {
        let effects = CameraEffects {
            enabled: false,
            ..CameraEffects::bodycam()
        };
        assert_eq!(
            effects.distorted_column_bounds(24, 96).unwrap(),
            (0.25, 25.0 / 96.0)
        );
    }

    #[test]
    fn disabled_effects_remain_an_explicit_renderer_choice() {
        let effects = CameraEffects {
            enabled: false,
            ..CameraEffects::default()
        };
        assert!(!effects.validate().unwrap().enabled);
    }
}
