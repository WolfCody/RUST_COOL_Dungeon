// SPDX-License-Identifier: GPL-3.0-or-later
//! Shared floor-elevation sampling for FPS movement and 3D world geometry.
//!
//! This module deliberately contains no renderer or controller dependencies.
//! Both gameplay collision and mesh generation can consume the same validated
//! per-cell stair profile so that visible treads match the walkable surface.

/// Direction in which a staircase rises across its tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StairDirection {
    /// Elevation increases toward the cell's positive X edge.
    PositiveX,
    /// Elevation increases toward the cell's negative X edge.
    NegativeX,
    /// Elevation increases toward the cell's positive Y edge.
    PositiveY,
    /// Elevation increases toward the cell's negative Y edge.
    NegativeY,
}

/// A stepped elevation profile contained within one grid cell.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StairProfile {
    pub direction: StairDirection,
    pub step_count: u8,
    pub rise_per_step: f32,
}

impl StairProfile {
    /// Five-tread prototype used by the supplied stair design guide.
    pub const fn five_steps(direction: StairDirection) -> Self {
        Self {
            direction,
            step_count: 5,
            rise_per_step: 0.2,
        }
    }

    pub fn total_rise(self) -> f32 {
        self.step_count as f32 * self.rise_per_step
    }

    fn validate(self) -> Result<(), HeightFieldError> {
        if !(1..=16).contains(&self.step_count)
            || !self.rise_per_step.is_finite()
            || self.rise_per_step <= 0.0
        {
            return Err(HeightFieldError::InvalidStairProfile);
        }
        Ok(())
    }
}

/// The sampled walkable surface under a continuous world-space position.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FloorSample {
    pub height: f32,
    pub cell_x: usize,
    pub cell_y: usize,
    /// Zero-based tread index when the sample is inside a staircase.
    pub stair_step: Option<u8>,
}

/// Immutable, validated floor/ceiling and optional stair metadata for a grid.
#[derive(Debug, Clone, PartialEq)]
pub struct HeightField {
    width: usize,
    height: usize,
    floor_heights: Vec<f32>,
    ceiling_heights: Vec<f32>,
    stair_profiles: Vec<Option<StairProfile>>,
}

impl HeightField {
    pub fn new(
        width: usize,
        height: usize,
        floor_heights: Vec<f32>,
        ceiling_heights: Vec<f32>,
        stair_profiles: Vec<Option<StairProfile>>,
    ) -> Result<Self, HeightFieldError> {
        if width == 0 || height == 0 {
            return Err(HeightFieldError::EmptyMap);
        }
        let area = width
            .checked_mul(height)
            .ok_or(HeightFieldError::DimensionsOverflow)?;
        if floor_heights.len() != area
            || ceiling_heights.len() != area
            || stair_profiles.len() != area
        {
            return Err(HeightFieldError::CellCountMismatch);
        }

        for index in 0..area {
            let floor = floor_heights[index];
            let ceiling = ceiling_heights[index];
            if !floor.is_finite() || !ceiling.is_finite() {
                return Err(HeightFieldError::NonFiniteHeight);
            }
            if ceiling <= floor {
                return Err(HeightFieldError::InvalidHeightRange);
            }
            if let Some(profile) = stair_profiles[index] {
                profile.validate()?;
                if floor + profile.total_rise() >= ceiling {
                    return Err(HeightFieldError::StairExceedsCeiling);
                }
            }
        }

        Ok(Self {
            width,
            height,
            floor_heights,
            ceiling_heights,
            stair_profiles,
        })
    }

    pub fn flat(
        width: usize,
        height: usize,
        floor_height: f32,
        ceiling_height: f32,
    ) -> Result<Self, HeightFieldError> {
        let area = width
            .checked_mul(height)
            .ok_or(HeightFieldError::DimensionsOverflow)?;
        Self::new(
            width,
            height,
            vec![floor_height; area],
            vec![ceiling_height; area],
            vec![None; area],
        )
    }

    pub const fn width(&self) -> usize {
        self.width
    }

    pub const fn height(&self) -> usize {
        self.height
    }

    pub fn floor_heights(&self) -> &[f32] {
        &self.floor_heights
    }

    pub fn ceiling_heights(&self) -> &[f32] {
        &self.ceiling_heights
    }

    pub fn stair_profiles(&self) -> &[Option<StairProfile>] {
        &self.stair_profiles
    }

    pub fn floor_at(&self, world_x: f32, world_y: f32) -> Option<FloorSample> {
        if !world_x.is_finite() || !world_y.is_finite() || world_x < 0.0 || world_y < 0.0 {
            return None;
        }
        let cell_x = world_x.floor() as usize;
        let cell_y = world_y.floor() as usize;
        if cell_x >= self.width || cell_y >= self.height {
            return None;
        }
        let index = cell_y * self.width + cell_x;
        let base_height = self.floor_heights[index];
        let Some(profile) = self.stair_profiles[index] else {
            return Some(FloorSample {
                height: base_height,
                cell_x,
                cell_y,
                stair_step: None,
            });
        };

        let local_x = world_x - cell_x as f32;
        let local_y = world_y - cell_y as f32;
        let progress = match profile.direction {
            StairDirection::PositiveX => local_x,
            StairDirection::NegativeX => 1.0 - local_x,
            StairDirection::PositiveY => local_y,
            StairDirection::NegativeY => 1.0 - local_y,
        }
        .clamp(0.0, 1.0);
        let step = ((progress * profile.step_count as f32).floor() as u8)
            .min(profile.step_count - 1);
        Some(FloorSample {
            height: base_height + (step as f32 + 1.0) * profile.rise_per_step,
            cell_x,
            cell_y,
            stair_step: Some(step),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeightFieldError {
    EmptyMap,
    DimensionsOverflow,
    CellCountMismatch,
    NonFiniteHeight,
    InvalidHeightRange,
    InvalidStairProfile,
    StairExceedsCeiling,
}

impl core::fmt::Display for HeightFieldError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::EmptyMap => f.write_str("height field dimensions must be non-zero"),
            Self::DimensionsOverflow => f.write_str("height field dimensions overflow"),
            Self::CellCountMismatch => {
                f.write_str("height field arrays must contain exactly width * height entries")
            }
            Self::NonFiniteHeight => f.write_str("height field contains a non-finite elevation"),
            Self::InvalidHeightRange => {
                f.write_str("each cell ceiling must be higher than its floor")
            }
            Self::InvalidStairProfile => {
                f.write_str("stair profile must have 1..=16 steps and a positive finite rise")
            }
            Self::StairExceedsCeiling => {
                f.write_str("staircase top must remain below the cell ceiling")
            }
        }
    }
}

impl std::error::Error for HeightFieldError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flat_field_samples_floor_and_rejects_out_of_bounds_positions() {
        let field = HeightField::flat(2, 3, 0.25, 2.8).unwrap();
        let sample = field.floor_at(1.4, 2.6).unwrap();
        assert_eq!(sample.height, 0.25);
        assert_eq!((sample.cell_x, sample.cell_y), (1, 2));
        assert_eq!(sample.stair_step, None);
        assert!(field.floor_at(-0.01, 0.5).is_none());
        assert!(field.floor_at(2.0, 0.5).is_none());
        assert!(field.floor_at(f32::NAN, 0.5).is_none());
        assert!(field.floor_at(0.5, f32::INFINITY).is_none());
    }

    #[test]
    fn five_step_stair_returns_expected_height_for_each_strip() {
        let field = HeightField::new(
            1,
            1,
            vec![0.0],
            vec![2.8],
            vec![Some(StairProfile::five_steps(StairDirection::PositiveX))],
        )
        .unwrap();

        for step in 0..5 {
            let x = (step as f32 + 0.5) / 5.0;
            let sample = field.floor_at(x, 0.5).unwrap();
            assert_eq!(sample.stair_step, Some(step));
            assert!((sample.height - (step as f32 + 1.0) * 0.2).abs() < 0.0001);
        }
    }

    #[test]
    fn stair_direction_reverses_the_tread_order() {
        let field = HeightField::new(
            1,
            1,
            vec![0.0],
            vec![2.8],
            vec![Some(StairProfile::five_steps(StairDirection::NegativeY))],
        )
        .unwrap();

        let low_edge = field.floor_at(0.5, 0.95).unwrap();
        let high_edge = field.floor_at(0.5, 0.05).unwrap();
        assert_eq!(low_edge.stair_step, Some(0));
        assert_eq!(high_edge.stair_step, Some(4));
        assert!((low_edge.height - 0.2).abs() < 0.0001);
        assert!((high_edge.height - 1.0).abs() < 0.0001);
    }

    #[test]
    fn rejects_mismatched_arrays_and_non_finite_or_inverted_heights() {
        assert_eq!(
            HeightField::new(2, 1, vec![0.0], vec![2.8], vec![None]),
            Err(HeightFieldError::CellCountMismatch)
        );
        assert_eq!(
            HeightField::flat(1, 1, f32::NAN, 2.8),
            Err(HeightFieldError::NonFiniteHeight)
        );
        assert_eq!(
            HeightField::flat(1, 1, 2.8, 2.8),
            Err(HeightFieldError::InvalidHeightRange)
        );
    }

    #[test]
    fn rejects_invalid_stair_profiles_and_ceiling_intersection() {
        let invalid = StairProfile {
            direction: StairDirection::PositiveX,
            step_count: 0,
            rise_per_step: 0.2,
        };
        assert_eq!(
            HeightField::new(1, 1, vec![0.0], vec![2.8], vec![Some(invalid)]),
            Err(HeightFieldError::InvalidStairProfile)
        );

        let too_tall = StairProfile {
            direction: StairDirection::PositiveX,
            step_count: 5,
            rise_per_step: 0.6,
        };
        assert_eq!(
            HeightField::new(1, 1, vec![0.0], vec![2.8], vec![Some(too_tall)]),
            Err(HeightFieldError::StairExceedsCeiling)
        );
    }
}
