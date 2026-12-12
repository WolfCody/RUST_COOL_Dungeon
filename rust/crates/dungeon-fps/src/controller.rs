//! Continuous first-person movement and look input on a horizontal collision grid.

use crate::ray::{AimRay, RayError, Vec3};
use core::f32::consts::{FRAC_PI_2, TAU};
use dungeon_core::terrain_height::HeightField;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

impl Vec2 {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    pub fn length(self) -> f32 {
        (self.x * self.x + self.y * self.y).sqrt()
    }

    fn scaled(self, scale: f32) -> Self {
        Self::new(self.x * scale, self.y * scale)
    }

    fn plus(self, other: Self) -> Self {
        Self::new(self.x + other.x, self.y + other.y)
    }

    fn minus(self, other: Self) -> Self {
        Self::new(self.x - other.x, self.y - other.y)
    }
}

/** Shared forward direction: yaw zero is +Y, positive yaw turns toward +X. */
fn forward_direction(yaw_radians: f32) -> Vec2 {
    let (sin_yaw, cos_yaw) = yaw_radians.sin_cos();
    Vec2::new(sin_yaw, cos_yaw)
}

/**
 * Resolve the first grid cell touched by a ray from the player.
 *
 * A fixed look-ahead distance can still land inside the player's current cell
 * when the player stands near its centre. Grid DDA instead selects the first
 * cell boundary crossed by the actual forward ray, including diagonal corners.
 * Yaw zero faces +Y and positive yaw turns toward +X.
 */
pub fn facing_cell(position: Vec2, yaw_radians: f32, width: usize, height: usize) -> Option<i32> {
    if !position.x.is_finite()
        || !position.y.is_finite()
        || !yaw_radians.is_finite()
        || width == 0
        || height == 0
        || width > i32::MAX as usize
        || height > i32::MAX as usize
        || position.x < 0.0
        || position.y < 0.0
        || position.x >= width as f32
        || position.y >= height as f32
    {
        return None;
    }

    let area = width.checked_mul(height)?;
    if area > i32::MAX as usize {
        return None;
    }

    let forward = forward_direction(yaw_radians);
    let mut x = position.x.floor() as i64;
    let mut y = position.y.floor() as i64;
    let step_x = if forward.x > 0.0 {
        1_i64
    } else if forward.x < 0.0 {
        -1_i64
    } else {
        0
    };
    let step_y = if forward.y > 0.0 {
        1_i64
    } else if forward.y < 0.0 {
        -1_i64
    } else {
        0
    };

    let boundary_x = if step_x > 0 { x as f32 + 1.0 } else { x as f32 };
    let boundary_y = if step_y > 0 { y as f32 + 1.0 } else { y as f32 };
    let max_x = if step_x == 0 {
        f32::INFINITY
    } else {
        (boundary_x - position.x) / forward.x
    };
    let max_y = if step_y == 0 {
        f32::INFINITY
    } else {
        (boundary_y - position.y) / forward.y
    };

    if max_x < 0.0 || max_y < 0.0 {
        return None;
    }

    // Exact corner crossings should select the diagonal cell, not depend on
    // floating-point noise in sin/cos around 45-degree angles.
    if (max_x - max_y).abs() <= 1.0e-6 {
        x += step_x;
        y += step_y;
    } else if max_x < max_y {
        x += step_x;
    } else {
        y += step_y;
    }
    if x < 0 || y < 0 || x >= width as i64 || y >= height as i64 {
        return None;
    }

    let cell = (y as usize).checked_mul(width)?.checked_add(x as usize)?;
    (cell < area).then_some(cell as i32)
}

/// Collision map for continuous movement. Solid cells and cells outside the
/// map are treated as walls. World units use one unit per grid cell.
#[derive(Debug, Clone, Copy)]
pub struct GridCollision<'a> {
    width: usize,
    height: usize,
    solid: &'a [bool],
    height_field: Option<&'a HeightField>,
    ballistica_solid: Option<&'a [bool]>,
    passable: Option<&'a [bool]>,
    avoid: Option<&'a [bool]>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CollisionError {
    EmptyMap,
    CellCountMismatch { expected: usize, actual: usize },
    HeightFieldMismatch,
}

impl<'a> GridCollision<'a> {
    pub fn new(width: usize, height: usize, solid: &'a [bool]) -> Result<Self, CollisionError> {
        if width == 0 || height == 0 {
            return Err(CollisionError::EmptyMap);
        }
        let expected = width.checked_mul(height).ok_or(CollisionError::EmptyMap)?;
        if solid.len() != expected {
            return Err(CollisionError::CellCountMismatch {
                expected,
                actual: solid.len(),
            });
        }
        Ok(Self {
            width,
            height,
            solid,
            height_field: None,
            ballistica_solid: None,
            passable: None,
            avoid: None,
        })
    }

    /// Attach the same validated floor profile used by the world-mesh builder.
    pub fn with_height_field(
        width: usize,
        height: usize,
        solid: &'a [bool],
        height_field: &'a HeightField,
    ) -> Result<Self, CollisionError> {
        if height_field.width() != width || height_field.height() != height {
            return Err(CollisionError::HeightFieldMismatch);
        }
        let mut collision = Self::new(width, height, solid)?;
        collision.height_field = Some(height_field);
        Ok(collision)
    }

    /// Attach the exact legacy terrain flags used by Ballistica.
    pub fn with_ballistica_flags(
        mut self,
        ballistica_solid: &'a [bool],
        passable: &'a [bool],
        avoid: &'a [bool],
    ) -> Result<Self, CollisionError> {
        let expected = self.width * self.height;
        for flags in [ballistica_solid, passable, avoid] {
            if flags.len() != expected {
                return Err(CollisionError::CellCountMismatch {
                    expected,
                    actual: flags.len(),
                });
            }
        }
        self.ballistica_solid = Some(ballistica_solid);
        self.passable = Some(passable);
        self.avoid = Some(avoid);
        Ok(self)
    }

    pub fn width(self) -> usize {
        self.width
    }

    pub fn height(self) -> usize {
        self.height
    }

    /// Convert a world-space cell-center position to its map index.
    pub fn cell_index(self, position: Vec2) -> Option<usize> {
        if !position.x.is_finite()
            || !position.y.is_finite()
            || position.x < 0.0
            || position.y < 0.0
            || position.x >= self.width as f32
            || position.y >= self.height as f32
        {
            return None;
        }
        let x = position.x.floor() as usize;
        let y = position.y.floor() as usize;
        y.checked_mul(self.width)?.checked_add(x)
    }

    /// Match Level.adjacent: Chebyshev distance of exactly one cell.
    pub fn cells_adjacent(self, first: usize, second: usize) -> bool {
        let Some(area) = self.width.checked_mul(self.height) else {
            return false;
        };
        if first >= area || second >= area {
            return false;
        }
        let first_x = first % self.width;
        let first_y = first / self.width;
        let second_x = second % self.width;
        let second_y = second / self.width;
        first != second
            && first_x.abs_diff(second_x) <= 1
            && first_y.abs_diff(second_y) <= 1
    }

    pub fn has_ballistica_flags(self) -> bool {
        self.ballistica_solid.is_some() && self.passable.is_some() && self.avoid.is_some()
    }

    /// Return the first collision cell for the legacy MAGIC_BOLT trace.
    ///
    /// This is a clean Rust implementation of the source grid walk:
    /// STOP_SOLID + STOP_CHARS, no STOP_TARGET and no soft-solid bypass.
    /// The supplied occupied-cell list represents Actor.findChar(cell).
    pub fn ballistica_magic_bolt_collision_cell(
        self,
        from: usize,
        to: usize,
        occupied_cells: &[usize],
    ) -> Option<usize> {
        let (Some(solid), Some(passable), Some(avoid)) = (
            self.ballistica_solid,
            self.passable,
            self.avoid,
        ) else {
            return None;
        };

        let area = self.width.checked_mul(self.height)?;
        if from >= area || to >= area {
            return None;
        }

        let source_x = (from % self.width) as i64;
        let source_y = (from / self.width) as i64;
        let target_x = (to % self.width) as i64;
        let target_y = (to / self.width) as i64;
        let delta_x = (target_x - source_x).abs();
        let delta_y = (target_y - source_y).abs();
        let step_x = if source_x < target_x { 1_i64 } else { -1_i64 };
        let step_y = if source_y < target_y { 1_i64 } else { -1_i64 };
        let (step_a, step_b, distance_a, distance_b) = if delta_x > delta_y {
            (step_x, step_y * self.width as i64, delta_x, delta_y)
        } else {
            (step_y * self.width as i64, step_x, delta_y, delta_x)
        };

        let mut error = distance_a / 2;
        let mut cell = from as i64;
        let mut previous = from;

        while cell >= 0 && cell < area as i64 {
            let index = cell as usize;
            if index != from {
                let occupied = occupied_cells.contains(&index);
                // A non-passable, non-avoided tile stops at the previous
                // path cell unless a character occupies this tile.
                if !passable[index] && !avoid[index] && !occupied {
                    return Some(previous);
                }
                if solid[index] || occupied {
                    return Some(index);
                }
            }

            previous = index;
            cell += step_a;
            error += distance_b;
            if error >= distance_a {
                error -= distance_a;
                cell += step_b;
            }
        }

        Some(previous)
    }

    /// Returns the walkable floor elevation under a world-space position.
    pub fn floor_height_at(self, position: Vec2) -> Option<f32> {
        self.height_field
            .and_then(|field| field.floor_at(position.x, position.y))
            .map(|sample| sample.height)
    }

    /// Find the first world obstruction along a 3D projectile segment.
    ///
    /// Solid grid cells stop projectiles only while the ray is between that
    /// cell's floor and ceiling. The same height field used for movement and
    /// stairs therefore also clips projectile travel against floors/ceilings.
    pub fn projectile_obstruction_distance(self, ray: AimRay, max_distance: f32) -> Option<f32> {
        if !max_distance.is_finite() || max_distance <= 0.0 {
            return None;
        }
        let direction = ray.direction.normalized().ok()?;
        if !ray.origin.x.is_finite() || !ray.origin.y.is_finite() || !ray.origin.z.is_finite() {
            return None;
        }

        const SAMPLE_STEP: f32 = 0.035;
        let sample_count = (max_distance / SAMPLE_STEP).ceil().max(1.0) as usize;
        for sample_index in 0..=sample_count {
            let distance = (sample_index as f32 * SAMPLE_STEP).min(max_distance);
            let x = ray.origin.x + direction.x * distance;
            let y = ray.origin.y + direction.y * distance;
            let z = ray.origin.z + direction.z * distance;
            let cell_x = x.floor() as i64;
            let cell_y = y.floor() as i64;
            if cell_x < 0
                || cell_y < 0
                || cell_x >= self.width as i64
                || cell_y >= self.height as i64
            {
                return Some(distance);
            }
            let cell = cell_y as usize * self.width + cell_x as usize;
            if let Some(field) = self.height_field {
                let Some(floor) = field.floor_heights().get(cell).copied() else {
                    return Some(distance);
                };
                let Some(ceiling) = field.ceiling_heights().get(cell).copied() else {
                    return Some(distance);
                };
                if self.solid[cell] {
                    // Low solid cells may be passed over when the ray is above
                    // their ceiling, matching the full-height world ray query.
                    if z >= floor - 0.005 && z <= ceiling + 0.005 {
                        return Some(distance);
                    }
                } else if z <= floor + 0.005 || z >= ceiling - 0.005 {
                    return Some(distance);
                }
            } else if self.solid[cell] || z < 0.0 {
                return Some(distance);
            }
        }
        None
    }

    /// Check a short movement segment without skipping a staircase riser.
    /// Horizontal wall sliding remains the responsibility of can_occupy.
    pub fn can_traverse(self, from: Vec2, to: Vec2, radius: f32) -> bool {
        let Some(field) = self.height_field else {
            return self.can_occupy(to, radius);
        };
        let distance = (to.x - from.x).hypot(to.y - from.y);
        let samples = (distance / 0.05).ceil().max(1.0) as usize;
        let Some(mut previous_floor) = field.floor_at(from.x, from.y).map(|sample| sample.height)
        else {
            return false;
        };

        for sample_index in 1..=samples {
            let alpha = sample_index as f32 / samples as f32;
            let position = Vec2::new(
                from.x + (to.x - from.x) * alpha,
                from.y + (to.y - from.y) * alpha,
            );
            if !self.can_occupy(position, radius) {
                return false;
            }
            let Some(current_floor) = field
                .floor_at(position.x, position.y)
                .map(|sample| sample.height)
            else {
                return false;
            };
            let rise = current_floor - previous_floor;
            if rise > MAX_STEP_UP || rise < -MAX_SAFE_DROP {
                return false;
            }
            previous_floor = current_floor;
        }
        true
    }

    /// Returns the horizontal cell count in the collision snapshot.
    pub const fn width(self) -> usize {
        self.width
    }

    /// Returns the vertical cell count in the collision snapshot.
    pub const fn height(self) -> usize {
        self.height
    }

    pub fn can_occupy(self, center: Vec2, radius: f32) -> bool {
        if !center.x.is_finite() || !center.y.is_finite() || !radius.is_finite() || radius <= 0.0 {
            return false;
        }

        let min_x = (center.x - radius).floor() as i32;
        let max_x = (center.x + radius).floor() as i32;
        let min_y = (center.y - radius).floor() as i32;
        let max_y = (center.y + radius).floor() as i32;

        for cell_y in min_y..=max_y {
            for cell_x in min_x..=max_x {
                if cell_x < 0
                    || cell_y < 0
                    || cell_x >= self.width as i32
                    || cell_y >= self.height as i32
                {
                    return false;
                }
                let index = cell_y as usize * self.width + cell_x as usize;
                if !self.solid[index] {
                    continue;
                }
                let nearest_x = center.x.clamp(cell_x as f32, cell_x as f32 + 1.0);
                let nearest_y = center.y.clamp(cell_y as f32, cell_y as f32 + 1.0);
                let dx = center.x - nearest_x;
                let dy = center.y - nearest_y;
                if dx * dx + dy * dy < radius * radius {
                    return false;
                }
            }
        }
        true
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ControllerConfig {
    pub look_sensitivity: f32,
    pub invert_y: bool,
    pub max_pitch_radians: f32,
    pub walk_speed: f32,
    pub sprint_speed: f32,
    pub acceleration: f32,
    pub ground_friction: f32,
    pub collision_radius: f32,
    pub eye_height: f32,
}

impl Default for ControllerConfig {
    fn default() -> Self {
        Self {
            look_sensitivity: 0.0040,
            invert_y: false,
            max_pitch_radians: 1.45,
            walk_speed: 4.5,
            sprint_speed: 6.5,
            acceleration: 24.0,
            ground_friction: 18.0,
            collision_radius: 0.22,
            // Chest-mounted bodycam height; the GLES camera uses the same value.
            eye_height: 0.55,
        }
    }
}

impl ControllerConfig {
    fn validate(self) -> Result<(), ControllerError> {
        let positive = [
            self.look_sensitivity,
            self.max_pitch_radians,
            self.walk_speed,
            self.sprint_speed,
            self.acceleration,
            self.ground_friction,
            self.collision_radius,
            self.eye_height,
        ];
        if positive
            .iter()
            .any(|value| !value.is_finite() || *value <= 0.0)
            || self.max_pitch_radians >= FRAC_PI_2
            || self.sprint_speed < self.walk_speed
        {
            return Err(ControllerError::InvalidConfiguration);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ControlInput {
    /// Forward/backward axis in [-1, 1].
    pub move_forward: f32,
    /// Right/left axis in [-1, 1].
    pub move_right: f32,
    pub sprint: bool,
    pub look_delta_x: f32,
    pub look_delta_y: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlayerController {
    position: Vec2,
    velocity: Vec2,
    /// Smoothed elevation of the player's feet; camera and aim share this value.
    floor_height: f32,
    yaw_radians: f32,
    pitch_radians: f32,
    recoil_yaw_offset: f32,
    recoil_pitch_offset: f32,
    config: ControllerConfig,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControllerError {
    InvalidConfiguration,
    InvalidDelta,
    NonFiniteInput,
    AimRay(RayError),
}

impl PlayerController {
    pub fn new(
        position: Vec2,
        yaw_radians: f32,
        config: ControllerConfig,
    ) -> Result<Self, ControllerError> {
        config.validate()?;
        if !position.x.is_finite() || !position.y.is_finite() || !yaw_radians.is_finite() {
            return Err(ControllerError::NonFiniteInput);
        }
        Ok(Self {
            position,
            velocity: Vec2::default(),
            floor_height: 0.0,
            yaw_radians: yaw_radians.rem_euclid(TAU),
            pitch_radians: 0.0,
            recoil_yaw_offset: 0.0,
            recoil_pitch_offset: 0.0,
            config,
        })
    }

    pub const fn position(self) -> Vec2 {
        self.position
    }

    /// Synchronize a position changed by an authoritative legacy campaign callback.
    /// Teleports clear velocity so the next fixed step cannot carry stale momentum.
    pub fn sync_campaign_position(&mut self, position: Vec2) -> Result<(), ControllerError> {
        if !position.x.is_finite() || !position.y.is_finite() {
            return Err(ControllerError::NonFiniteInput);
        }
        self.position = position;
        self.velocity = Vec2::default();
        Ok(())
    }

    pub const fn velocity(self) -> Vec2 {
        self.velocity
    }

    pub const fn floor_height(self) -> f32 {
        self.floor_height
    }

    /// Set the initial floor after spawning or synchronizing to a campaign floor.
    pub fn sync_floor_height(&mut self, floor_height: f32) -> Result<(), ControllerError> {
        if !floor_height.is_finite() {
            return Err(ControllerError::NonFiniteInput);
        }
        self.floor_height = floor_height;
        Ok(())
    }

    /// Effective yaw includes the decaying lateral impulse from the weapon.
    pub fn yaw_radians(self) -> f32 {
        (self.yaw_radians + self.recoil_yaw_offset).rem_euclid(TAU)
    }

    /// Effective pitch includes the upward weapon impulse.
    pub fn pitch_radians(self) -> f32 {
        (self.pitch_radians + self.recoil_pitch_offset).clamp(
            -self.config.max_pitch_radians,
            self.config.max_pitch_radians,
        )
    }

    /// Apply the same decaying impulse to the view direction and authoritative aim ray.
    pub fn apply_recoil_impulse(
        &mut self,
        pitch_radians: f32,
        yaw_radians: f32,
    ) -> Result<(), ControllerError> {
        if !pitch_radians.is_finite() || !yaw_radians.is_finite() {
            return Err(ControllerError::NonFiniteInput);
        }
        self.recoil_pitch_offset = (self.recoil_pitch_offset + pitch_radians).clamp(-0.22, 0.42);
        self.recoil_yaw_offset = (self.recoil_yaw_offset + yaw_radians).clamp(-0.12, 0.12);
        Ok(())
    }

    pub fn aim_ray(self) -> Result<AimRay, ControllerError> {
        AimRay::from_angles(
            Vec3::new(
                self.position.x,
                self.position.y,
                self.floor_height + self.config.eye_height,
            ),
            self.yaw_radians(),
            self.pitch_radians(),
        )
        .map_err(ControllerError::AimRay)
    }

    /// Predict the aim ray after one fixed controller step without mutating
    /// the live player. World queries can use this exact ray before the
    /// transaction, then pass their obstruction result into FpsRuntime::step.
    pub fn preview_aim_ray(
        self,
        delta_seconds: f32,
        input: ControlInput,
        collision: GridCollision<'_>,
    ) -> Result<AimRay, ControllerError> {
        let mut preview = self;
        preview.update(delta_seconds, input, collision)?;
        preview.aim_ray()
    }

    /// Apply a small camera-space weapon impulse without changing movement.
    /// Positive pitch lifts the muzzle; yaw is wrapped to one revolution.
    pub fn apply_recoil(
        &mut self,
        pitch_delta: f32,
        yaw_delta: f32,
    ) -> Result<(), ControllerError> {
        if !pitch_delta.is_finite() || !yaw_delta.is_finite() {
            return Err(ControllerError::NonFiniteInput);
        }
        self.pitch_radians = (self.pitch_radians + pitch_delta).clamp(
            -self.config.max_pitch_radians,
            self.config.max_pitch_radians,
        );
        self.yaw_radians = (self.yaw_radians + yaw_delta).rem_euclid(TAU);
        Ok(())
    }

    /// Advance continuous movement and view using one fixed simulation step.
    /// Collision resolves X and Y independently, allowing the player to slide
    /// along walls rather than becoming stuck on a diagonal corner.
    pub fn update(
        &mut self,
        delta_seconds: f32,
        input: ControlInput,
        collision: GridCollision<'_>,
    ) -> Result<(), ControllerError> {
        if !delta_seconds.is_finite() || delta_seconds <= 0.0 {
            return Err(ControllerError::InvalidDelta);
        }
        if !input.move_forward.is_finite()
            || !input.move_right.is_finite()
            || !input.look_delta_x.is_finite()
            || !input.look_delta_y.is_finite()
        {
            return Err(ControllerError::NonFiniteInput);
        }

        // Exponential settling is independent of render frame rate at the fixed-step rate.
        self.recoil_pitch_offset *= (-6.5 * delta_seconds).exp();
        self.recoil_yaw_offset *= (-9.0 * delta_seconds).exp();

        self.yaw_radians =
            (self.yaw_radians + input.look_delta_x * self.config.look_sensitivity).rem_euclid(TAU);
        let vertical_look = if self.config.invert_y {
            input.look_delta_y
        } else {
            -input.look_delta_y
        };
        self.pitch_radians = (self.pitch_radians + vertical_look * self.config.look_sensitivity)
            .clamp(
                -self.config.max_pitch_radians,
                self.config.max_pitch_radians,
            );

        let forward_axis = input.move_forward.clamp(-1.0, 1.0);
        let right_axis = input.move_right.clamp(-1.0, 1.0);
        let effective_yaw = self.yaw_radians();
        let forward = forward_direction(effective_yaw);
        let right = Vec2::new(forward.y, -forward.x);
        let mut desired_direction = forward.scaled(forward_axis).plus(right.scaled(right_axis));
        let direction_length = desired_direction.length();
        if direction_length > 1.0 {
            desired_direction = desired_direction.scaled(1.0 / direction_length);
        }

        let has_input = desired_direction.length() > f32::EPSILON;
        let target_speed = if input.sprint {
            self.config.sprint_speed
        } else {
            self.config.walk_speed
        };
        let target_velocity = if has_input {
            desired_direction.scaled(target_speed)
        } else {
            Vec2::default()
        };
        let acceleration = if has_input {
            self.config.acceleration
        } else {
            self.config.ground_friction
        };
        self.velocity = move_towards(self.velocity, target_velocity, acceleration * delta_seconds);

        let next_x = Vec2::new(
            self.position.x + self.velocity.x * delta_seconds,
            self.position.y,
        );
        if collision.can_traverse(self.position, next_x, self.config.collision_radius) {
            self.position.x = next_x.x;
        } else {
            self.velocity.x = 0.0;
        }

        let next_y = Vec2::new(
            self.position.x,
            self.position.y + self.velocity.y * delta_seconds,
        );
        if collision.can_traverse(self.position, next_y, self.config.collision_radius) {
            self.position.y = next_y.y;
        } else {
            self.velocity.y = 0.0;
        }

        if let Some(target_floor) = collision.floor_height_at(self.position) {
            let response = 1.0 - (-15.0 * delta_seconds).exp();
            self.floor_height += (target_floor - self.floor_height) * response;
        }
        Ok(())
    }
}

const MAX_STEP_UP: f32 = 0.22;
const MAX_SAFE_DROP: f32 = 0.35;

fn move_towards(current: Vec2, target: Vec2, max_delta: f32) -> Vec2 {
    let difference = target.minus(current);
    let distance = difference.length();
    if distance <= max_delta || distance <= f32::EPSILON {
        target
    } else {
        current.plus(difference.scaled(max_delta / distance))
    }
}

impl core::fmt::Display for CollisionError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::EmptyMap => f.write_str("collision map dimensions must be non-zero"),
            Self::CellCountMismatch { expected, actual } => {
                write!(f, "collision map has {actual} cells; expected {expected}")
            }
            Self::HeightFieldMismatch => {
                f.write_str("height field dimensions do not match the collision map")
            }
        }
    }
}

impl std::error::Error for CollisionError {}

impl core::fmt::Display for ControllerError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::InvalidConfiguration => {
                f.write_str("invalid first-person controller configuration")
            }
            Self::InvalidDelta => f.write_str("controller delta must be finite and positive"),
            Self::NonFiniteInput => f.write_str("controller input contains a non-finite value"),
            Self::AimRay(error) => write!(f, "could not create aim ray: {error}"),
        }
    }
}

impl std::error::Error for ControllerError {}

#[cfg(test)]
mod tests {
    use super::*;

    fn open_map() -> Vec<bool> {
        vec![false; 20 * 20]
    }

    fn collision(map: &[bool]) -> GridCollision<'_> {
        GridCollision::new(20, 20, map).unwrap()
    }

    #[test]
    fn facing_cell_uses_the_same_yaw_convention_as_player_movement() {
        let position = Vec2::new(4.5, 4.5);

        assert_eq!(facing_cell(position, 0.0, 10, 10), Some(54));
        assert_eq!(
            facing_cell(position, core::f32::consts::FRAC_PI_2, 10, 10),
            Some(45)
        );
        assert_eq!(
            facing_cell(position, core::f32::consts::PI, 10, 10),
            Some(34)
        );
        assert_eq!(
            facing_cell(position, 3.0 * core::f32::consts::FRAC_PI_2, 10, 10),
            Some(43)
        );
        assert_eq!(
            facing_cell(position, core::f32::consts::FRAC_PI_4, 10, 10),
            Some(55)
        );
    }

    #[test]
    fn facing_cell_selects_the_first_adjacent_cell_even_near_cell_center() {
        // A fixed 0.8-unit probe would still be in cell (4, 4) here.
        assert_eq!(facing_cell(Vec2::new(4.1, 4.5), 0.0, 10, 10), Some(54));
        assert_eq!(
            facing_cell(Vec2::new(4.5, 4.1), core::f32::consts::FRAC_PI_2, 10, 10),
            Some(45)
        );
        // A diagonal ray that reaches the corner first selects the diagonal tile.
        assert_eq!(
            facing_cell(Vec2::new(4.5, 4.5), core::f32::consts::FRAC_PI_4, 10, 10),
            Some(55)
        );
    }

    #[test]
    fn facing_cell_rejects_invalid_and_out_of_bounds_targets() {
        assert_eq!(
            facing_cell(Vec2::new(0.5, 0.5), core::f32::consts::PI, 10, 10),
            None
        );
        assert_eq!(facing_cell(Vec2::new(1.5, 1.5), f32::NAN, 10, 10), None);
        assert_eq!(
            facing_cell(Vec2::new(f32::INFINITY, 1.5), 0.0, 10, 10),
            None
        );
        assert_eq!(facing_cell(Vec2::new(1.5, 1.5), 0.0, 0, 10), None);
        assert_eq!(facing_cell(Vec2::new(1.5, 1.5), 0.0, usize::MAX, 2), None);
    }

    #[test]
    fn height_aware_collision_allows_stair_treads_but_rejects_large_drops() {
        let stairs = HeightField::new(
            4,
            1,
            vec![0.0, 0.0, 1.0, 1.0],
            vec![2.8, 2.8, 3.8, 3.8],
            vec![
                None,
                Some(dungeon_core::terrain_height::StairProfile::five_steps(
                    dungeon_core::terrain_height::StairDirection::PositiveX,
                )),
                None,
                None,
            ],
        )
        .unwrap();
        let solid = [false; 4];
        let collision = GridCollision::with_height_field(4, 1, &solid, &stairs).unwrap();
        assert!(collision.can_traverse(Vec2::new(1.05, 0.5), Vec2::new(1.95, 0.5), 0.22));
        assert!(collision.can_traverse(Vec2::new(1.95, 0.5), Vec2::new(2.5, 0.5), 0.22));

        let drop_field = HeightField::new(
            4,
            1,
            vec![0.0, 1.0, 0.0, 0.0],
            vec![2.8, 3.8, 2.8, 2.8],
            vec![None; 4],
        )
        .unwrap();
        let drop_collision = GridCollision::with_height_field(4, 1, &solid, &drop_field).unwrap();
        assert!(!drop_collision.can_traverse(Vec2::new(1.5, 0.5), Vec2::new(2.5, 0.5), 0.22));
    }

    #[test]
    fn camera_and_aim_ray_smooth_toward_the_sampled_floor() {
        let field = HeightField::flat(20, 20, 1.0, 3.8).unwrap();
        let solid = open_map();
        let collision = GridCollision::with_height_field(20, 20, &solid, &field).unwrap();
        let mut player =
            PlayerController::new(Vec2::new(10.0, 10.0), 0.0, ControllerConfig::default()).unwrap();
        let initial = player.aim_ray().unwrap().origin.z;
        assert!((initial - 0.55).abs() < 0.0001);
        player
            .update(1.0 / 120.0, ControlInput::default(), collision)
            .unwrap();
        let after_one_step = player.aim_ray().unwrap().origin.z;
        assert!(after_one_step > initial);
        assert!(after_one_step < 1.60);
        assert!((player.floor_height() - (after_one_step - 0.55)).abs() < 0.0001);
    }

    #[test]
    fn height_field_dimensions_must_match_collision_grid() {
        let field = HeightField::flat(2, 2, 0.0, 2.8).unwrap();
        assert!(matches!(
            GridCollision::with_height_field(2, 3, &[false; 6], &field),
            Err(CollisionError::HeightFieldMismatch)
        ));
    }

    #[test]
    fn projectile_ray_can_pass_over_a_low_wall_and_still_hit_the_next_wall() {
        let width = 5;
        let height = 5;
        let mut solid = vec![false; width * height];
        solid[width + 2] = true;
        solid[2 * width + 2] = true;
        let mut ceilings = vec![2.8; width * height];
        ceilings[width + 2] = 0.8;
        let field = HeightField::new(
            width,
            height,
            vec![0.0; width * height],
            ceilings,
            vec![None; width * height],
        )
        .unwrap();
        let collision = GridCollision::with_height_field(width, height, &solid, &field).unwrap();
        let ray = AimRay {
            origin: crate::ray::Vec3::new(2.5, 0.5, 1.2),
            direction: crate::ray::Vec3::new(0.0, 1.0, 0.0),
        };

        let obstruction = collision.projectile_obstruction_distance(ray, 4.0).unwrap();
        assert!(obstruction > 1.45 && obstruction < 1.60);
    }

    #[test]
    fn mouse_look_updates_yaw_and_clamps_pitch() {
        let map = open_map();
        let mut player =
            PlayerController::new(Vec2::new(10.0, 10.0), 0.0, ControllerConfig::default()).unwrap();
        player
            .update(
                1.0 / 120.0,
                ControlInput {
                    look_delta_x: 100.0,
                    look_delta_y: -10_000.0,
                    ..ControlInput::default()
                },
                collision(&map),
            )
            .unwrap();
        assert!(player.yaw_radians() > 0.0);
        assert!((player.pitch_radians() - 1.45).abs() < 0.0001);
    }

    #[test]
    fn recoil_impulse_moves_shared_aim_ray_and_springs_back() {
        let map = open_map();
        let mut player =
            PlayerController::new(Vec2::new(10.0, 10.0), 0.0, ControllerConfig::default()).unwrap();
        let baseline = player.aim_ray().unwrap().direction;
        player.apply_recoil_impulse(0.08, 0.018).unwrap();
        let kicked = player.aim_ray().unwrap().direction;
        assert!(kicked.z > baseline.z);
        assert!(player.yaw_radians() > 0.0);

        for _ in 0..120 {
            player
                .update(1.0 / 120.0, ControlInput::default(), collision(&map))
                .unwrap();
        }
        let settled = player.aim_ray().unwrap().direction;
        assert!(settled.z < kicked.z);
        assert!(player.pitch_radians().abs() < 0.002);
        assert!(player.yaw_radians() < 0.002 || player.yaw_radians() > TAU - 0.002);
    }

    #[test]
    fn diagonal_movement_is_not_faster_than_straight_movement() {
        let map = open_map();
        let mut straight =
            PlayerController::new(Vec2::new(10.0, 10.0), 0.0, ControllerConfig::default()).unwrap();
        let mut diagonal = straight;
        for _ in 0..120 {
            straight
                .update(
                    1.0 / 120.0,
                    ControlInput {
                        move_forward: 1.0,
                        ..ControlInput::default()
                    },
                    collision(&map),
                )
                .unwrap();
            diagonal
                .update(
                    1.0 / 120.0,
                    ControlInput {
                        move_forward: 1.0,
                        move_right: 1.0,
                        ..ControlInput::default()
                    },
                    collision(&map),
                )
                .unwrap();
        }
        assert!(diagonal.velocity().length() <= straight.velocity().length() + 0.001);
    }

    #[test]
    fn player_slides_along_wall_and_does_not_cross_it() {
        let mut map = open_map();
        for y in 0..20 {
            map[y * 20 + 11] = true;
        }
        let mut player =
            PlayerController::new(Vec2::new(10.0, 5.0), 0.0, ControllerConfig::default()).unwrap();
        for _ in 0..120 {
            player
                .update(
                    1.0 / 120.0,
                    ControlInput {
                        move_forward: 1.0,
                        move_right: 0.5,
                        ..ControlInput::default()
                    },
                    collision(&map),
                )
                .unwrap();
        }
        assert!(player.position().x < 11.0);
        assert!(player.position().y > 5.0);
    }

    #[test]
    fn recoil_changes_aim_angles_without_changing_player_position() {
        let mut player =
            PlayerController::new(Vec2::new(10.0, 10.0), 0.0, ControllerConfig::default()).unwrap();
        let position = player.position();
        player.apply_recoil(0.08, 0.025).unwrap();
        assert!((player.pitch_radians() - 0.08).abs() < 0.0001);
        assert!((player.yaw_radians() - 0.025).abs() < 0.0001);
        assert_eq!(player.position(), position);
        assert!(player.apply_recoil(f32::NAN, 0.0).is_err());
    }

    #[test]
    fn preview_aim_ray_matches_the_next_authoritative_controller_step() {
        let map = open_map();
        let collision = collision(&map);
        let mut player =
            PlayerController::new(Vec2::new(10.0, 10.0), 0.35, ControllerConfig::default())
                .unwrap();
        let controls = ControlInput {
            move_forward: 0.6,
            move_right: -0.2,
            look_delta_x: 38.0,
            look_delta_y: -12.0,
            ..ControlInput::default()
        };
        let predicted = player
            .preview_aim_ray(1.0 / 120.0, controls, collision)
            .unwrap();

        player.update(1.0 / 120.0, controls, collision).unwrap();
        assert_eq!(player.aim_ray().unwrap(), predicted);
    }

    #[test]
    fn aiming_ray_uses_current_mouse_look() {
        let map = open_map();
        let mut player =
            PlayerController::new(Vec2::new(10.0, 10.0), 0.0, ControllerConfig::default()).unwrap();
        player
            .update(
                1.0 / 120.0,
                ControlInput {
                    look_delta_x: 200.0,
                    ..ControlInput::default()
                },
                collision(&map),
            )
            .unwrap();
        let ray = player.aim_ray().unwrap();
        assert!(ray.direction.x > 0.0);
        assert!((ray.direction.length() - 1.0).abs() < 0.0001);
    }

    #[test]
    fn rejects_invalid_controller_values() {
        let map = open_map();
        let mut player =
            PlayerController::new(Vec2::new(10.0, 10.0), 0.0, ControllerConfig::default()).unwrap();
        assert_eq!(
            player.update(0.0, ControlInput::default(), collision(&map)),
            Err(ControllerError::InvalidDelta)
        );
    }
}
