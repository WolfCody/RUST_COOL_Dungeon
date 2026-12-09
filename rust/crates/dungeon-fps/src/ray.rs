//! First-person camera ray math; world collision is resolved by the gameplay layer.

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

    pub fn length(self) -> f32 {
        (self.x * self.x + self.y * self.y + self.z * self.z).sqrt()
    }

    pub fn normalized(self) -> Result<Self, RayError> {
        if !self.x.is_finite() || !self.y.is_finite() || !self.z.is_finite() {
            return Err(RayError::NonFiniteInput);
        }
        let length = self.length();
        if length <= f32::EPSILON {
            return Err(RayError::ZeroDirection);
        }
        Ok(Self::new(self.x / length, self.y / length, self.z / length))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AimRay {
    pub origin: Vec3,
    pub direction: Vec3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RayError {
    NonFiniteInput,
    ZeroDirection,
}

impl AimRay {
    /// Build a unit ray from yaw and pitch in radians. Yaw zero faces +Y;
    /// positive pitch points upward along +Z.
    pub fn from_angles(origin: Vec3, yaw: f32, pitch: f32) -> Result<Self, RayError> {
        if !origin.x.is_finite()
            || !origin.y.is_finite()
            || !origin.z.is_finite()
            || !yaw.is_finite()
            || !pitch.is_finite()
        {
            return Err(RayError::NonFiniteInput);
        }
        let horizontal = pitch.cos();
        let direction = Vec3::new(
            yaw.sin() * horizontal,
            yaw.cos() * horizontal,
            pitch.sin(),
        )
        .normalized()?;
        Ok(Self { origin, direction })
    }
}

impl core::fmt::Display for RayError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::NonFiniteInput => f.write_str("aim ray contains a non-finite value"),
            Self::ZeroDirection => f.write_str("aim ray direction cannot be zero"),
        }
    }
}

impl std::error::Error for RayError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_angles_face_forward_on_positive_y() {
        let ray = AimRay::from_angles(Vec3::new(1.0, 2.0, 0.7), 0.0, 0.0).unwrap();
        assert!((ray.direction.x).abs() < 0.0001);
        assert!((ray.direction.y - 1.0).abs() < 0.0001);
        assert!((ray.direction.z).abs() < 0.0001);
    }

    #[test]
    fn pitch_changes_vertical_aim_direction() {
        let ray = AimRay::from_angles(Vec3::default(), 0.0, 0.5).unwrap();
        assert!(ray.direction.z > 0.0);
        assert!((ray.direction.length() - 1.0).abs() < 0.0001);
    }

    #[test]
    fn rejects_non_finite_camera_values() {
        assert_eq!(
            AimRay::from_angles(Vec3::default(), f32::INFINITY, 0.0),
            Err(RayError::NonFiniteInput)
        );
    }
}
