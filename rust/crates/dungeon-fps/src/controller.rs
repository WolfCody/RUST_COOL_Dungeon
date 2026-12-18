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
    chasm_tiles: Option<&'a [i32]>,
    teleport_policy: Option<TeleportPolicy<'a>>,
}

/// Campaign-only exclusions for a teleport landing. Normal movement does not
/// consult these arrays (traps, special tiles and static actors remain owned
/// by the campaign).
#[derive(Clone, Copy, Debug)]
struct TeleportPolicy<'a> {
    passable: &'a [bool],
    avoid: &'a [bool],
    tiles: &'a [i32],
    occupied: &'a [usize],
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
            chasm_tiles: None,
            teleport_policy: None,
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

    /// Only the player's airborne collision reads this campaign terrain layer.
    /// Walking, enemy pathing and projectile queries keep their original masks.
    pub fn with_chasm_tiles(mut self, tiles: &'a [i32]) -> Self {
        self.chasm_tiles = (tiles.len() == self.solid.len()).then_some(tiles);
        self
    }

    /// Reuse validated campaign arrays; no new allocations or JNI transfer.
    pub fn with_teleport_policy(
        mut self,
        passable: &'a [bool],
        avoid: &'a [bool],
        tiles: &'a [i32],
        occupied: &'a [usize],
    ) -> Result<Self, CollisionError> {
        let expected = self.solid.len();
        for actual in [passable.len(), avoid.len(), tiles.len()] {
            if actual != expected {
                return Err(CollisionError::CellCountMismatch { expected, actual });
            }
        }
        self.teleport_policy = Some(TeleportPolicy {
            passable,
            avoid,
            tiles,
            occupied,
        });
        Ok(self)
    }

    pub(crate) fn is_campaign_water(self, position: Vec2) -> bool {
        const WATER_TILE: i32 = 29;
        self.cell_at(position).is_some_and(|cell| {
            self.teleport_policy
                .is_some_and(|policy| policy.tiles[cell] == WATER_TILE)
        })
    }

    fn teleport_walkable(self, cell: usize) -> bool {
        !self.solid[cell]
            && !self.is_chasm(cell)
            && self.teleport_policy.map_or(true, |p| {
                p.passable[cell] && !p.avoid[cell] && p.tiles[cell] != 0
            })
    }

    pub(crate) fn safe_mirror_position(self, position: Vec2, from: Vec2, radius: f32) -> bool {
        self.cell_at(position)
            .is_some_and(|cell| self.teleport_landing(cell))
            && self.can_traverse(from, position, radius)
            && self.can_occupy(position, radius)
    }

    // Spawn policy is stricter than pathing: allies may walk along a safe
    // corridor over stairs and other non-solid floor markers without using them.
    pub(crate) fn mirror_step(self, from: Vec2, to: Vec2, radius: f32) -> bool {
        self.cell_at(to).is_some_and(|cell| {
            self.teleport_walkable(cell)
                && self
                    .teleport_policy
                    .map_or(true, |p| !p.occupied.contains(&cell))
        }) && self.can_traverse(from, to, radius)
            && self.can_occupy(to, radius)
    }

    fn teleport_landing(self, cell: usize) -> bool {
        self.teleport_walkable(cell)
            && self.teleport_policy.map_or(true, |p| {
                // Exclude special transitions, trap appearances and interactive wells.
                !matches!(p.tiles[cell], 7 | 8 | 17 | 18 | 22 | 24 | 37)
                    && !p.occupied.contains(&cell)
            })
    }

    pub(crate) fn cell_at(self, position: Vec2) -> Option<usize> {
        if !(0.0..self.width as f32).contains(&position.x)
            || !(0.0..self.height as f32).contains(&position.y)
        {
            return None;
        }
        Some(position.y as usize * self.width + position.x as usize)
    }

    fn is_chasm(self, cell: usize) -> bool {
        let x = cell % self.width;
        let y = cell / self.width;
        // Terrain.CHASM = 0. Never enter the outer void around a level.
        x > 0
            && y > 0
            && x + 1 < self.width
            && y + 1 < self.height
            && self.chasm_tiles.is_some_and(|tiles| tiles[cell] == 0)
    }

    fn chasm_at(self, position: Vec2) -> Option<usize> {
        self.cell_at(position).filter(|&cell| self.is_chasm(cell))
    }

    fn chasm_under_capsule(self, position: Vec2, radius: f32) -> Option<usize> {
        if let Some(cell) = self.chasm_at(position) {
            return Some(cell);
        }
        // At a corner the center can reach a dry tile while the feet still
        // straddle the void. Pick an actual overlapping pit, not the dry tile.
        let mut nearest = None;
        let mut nearest_distance = radius * radius;
        for y in (position.y - radius).floor() as i32..=(position.y + radius).floor() as i32 {
            for x in (position.x - radius).floor() as i32..=(position.x + radius).floor() as i32 {
                if x < 0 || y < 0 || x as usize >= self.width || y as usize >= self.height {
                    continue;
                }
                let cell = y as usize * self.width + x as usize;
                if !self.is_chasm(cell) {
                    continue;
                }
                let dx = position.x - position.x.clamp(x as f32, x as f32 + 1.0);
                let dy = position.y - position.y.clamp(y as f32, y as f32 + 1.0);
                let distance = dx * dx + dy * dy;
                if distance < nearest_distance {
                    nearest_distance = distance;
                    nearest = Some(cell);
                }
            }
        }
        nearest
    }

    fn landing_floor(self, position: Vec2) -> Option<f32> {
        self.cell_at(position)
            .filter(|&cell| !self.solid[cell])
            .map(|_| self.floor_height_at(position).unwrap_or(0.0))
    }

    /// Minimum ceiling across the circular body, ignoring decorative basin floors.
    fn air_ceiling(self, position: Vec2, radius: f32, feet: f32, allow_chasm: bool) -> Option<f32> {
        let mut ceiling = f32::INFINITY;
        for y in (position.y - radius).floor() as i32..=(position.y + radius).floor() as i32 {
            for x in (position.x - radius).floor() as i32..=(position.x + radius).floor() as i32 {
                let dx = position.x - position.x.clamp(x as f32, x as f32 + 1.0);
                let dy = position.y - position.y.clamp(y as f32, y as f32 + 1.0);
                if dx * dx + dy * dy >= radius * radius {
                    continue;
                }
                if x < 0 || y < 0 || x as usize >= self.width || y as usize >= self.height {
                    return None;
                }
                let cell = y as usize * self.width + x as usize;
                let chasm = allow_chasm && self.is_chasm(cell);
                if self.solid[cell] && !chasm {
                    return None;
                }
                if let Some(field) = self.height_field {
                    // A stair's highest touched point on the capsule matters
                    // at the rim; the existing height sample handles orientation.
                    let sx = position.x.clamp(x as f32 + 0.0001, x as f32 + 0.9999);
                    let sy = position.y.clamp(y as f32 + 0.0001, y as f32 + 0.9999);
                    if !chasm && field.floor_at(sx, sy)?.height > feet + MAX_STEP_UP {
                        return None;
                    }
                    ceiling = ceiling.min(field.ceiling_heights()[cell]);
                }
            }
        }
        Some(ceiling)
    }

    fn can_traverse_air(
        self,
        from: Vec2,
        to: Vec2,
        radius: f32,
        feet: f32,
        head: f32,
        allow_chasm: bool,
    ) -> bool {
        let sample_count = movement_samples(from, to);
        (1..=sample_count).all(|i| {
            let t = i as f32 / sample_count as f32;
            let sample = Vec2::new(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t);
            self.air_ceiling(sample, radius, feet, allow_chasm)
                .is_some_and(|ceiling| head <= ceiling)
        })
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
        let samples = movement_samples(from, to);
        // Most short moves stay on a single flat tile. The capsule may
        // still touch a neighboring wall, so keep the occupancy check.
        if samples == 1
            && self.cell_at(from).is_some_and(|cell| {
                self.cell_at(to) == Some(cell) && field.stair_profiles()[cell].is_none()
            })
        {
            return self.can_occupy(to, radius);
        }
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
            if !(-MAX_SAFE_DROP..=MAX_STEP_UP).contains(&rise) {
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
    /// One press, consumed at the next fixed step.
    pub jump_pressed: bool,
}

const JUMP_SPEED: f32 = 4.7;
const JUMP_GRAVITY: f32 = 14.5;
const AIR_STEERING: f32 = 11.0;
const AIR_DRAG: f32 = 2.4;
const FALL_SECONDS: f32 = 0.42;

// Only slow hops have air control. A running jump carries its actual takeoff
// velocity until landing or collision; re-reading the stick must not brake it.
const HOP_AIR_SPEED: f32 = 2.6;

#[derive(Debug, Clone, Copy, PartialEq)]
struct Airborne {
    vertical_speed: f32,
    takeoff_height: f32,
    allow_chasm: bool,
    pit_limit: u8,
    carry_momentum: bool,
    pit_cells_entered: u8,
    center_pit: Option<usize>,
    fall: Option<(usize, f32)>,
}

impl Airborne {
    fn flight_exhausted(self) -> bool {
        self.pit_cells_entered > self.pit_limit
    }

    fn track_pit(&mut self, collision: GridCollision<'_>, position: Vec2) -> bool {
        if self.allow_chasm {
            let pit = collision.chasm_at(position);
            if pit.is_some() && pit != self.center_pit {
                self.pit_cells_entered += 1;
            }
            self.center_pit = pit;
        }
        !self.flight_exhausted()
    }
}

// Only the dedicated Red Moon training session installs this gesture.
// A full lateral push, neutral and second push can all be one continuous touch.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
struct LabStep {
    armed: f32,
    side: f32,
    held: bool,
    remaining: f32,
    cooldown: f32,
    velocity: Vec2,
}

impl LabStep {
    const RECOVERY: f32 = 1.15;
    const DURATION: f32 = 0.16;

    fn tick(&mut self, dt: f32, input: ControlInput, right: Vec2) -> Option<Vec2> {
        self.cooldown = (self.cooldown - dt).max(0.);
        self.armed = (self.armed - dt).max(0.);
        let x = input.move_right;
        if x.abs() < 0.28 {
            self.held = false;
        } else if !self.held && x.abs() >= 0.72 && input.move_forward.abs() <= 0.42 {
            self.held = true;
            if self.cooldown == 0. {
                if self.armed > 0. && self.side == x.signum() {
                    self.remaining = Self::DURATION;
                    self.cooldown = Self::RECOVERY;
                    self.velocity = right.scaled(x.signum() * 1.85 / Self::DURATION);
                    self.armed = 0.;
                } else {
                    self.side = x.signum();
                    self.armed = 0.31;
                }
            }
        }
        if self.remaining <= 0. {
            return None;
        }
        // Integrate a decelerating step without leaking burst speed into a jump.
        let before = self.remaining;
        self.remaining = (before - dt).max(0.);
        let weight = (before + self.remaining) / Self::DURATION * ((before - self.remaining) / dt);
        Some(self.velocity.scaled(weight))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlayerController {
    position: Vec2,
    velocity: Vec2,
    /// Smoothed elevation of the player's feet; camera and aim share this value.
    floor_height: f32,
    airborne: Option<Airborne>,
    yaw_radians: f32,
    pitch_radians: f32,
    recoil_yaw_offset: f32,
    recoil_pitch_offset: f32,
    lab_step: Option<LabStep>,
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
            airborne: None,
            yaw_radians: yaw_radians.rem_euclid(TAU),
            pitch_radians: 0.0,
            recoil_yaw_offset: 0.0,
            recoil_pitch_offset: 0.0,
            lab_step: None,
            config,
        })
    }

    pub const fn position(self) -> Vec2 {
        self.position
    }

    pub(crate) fn enable_lab_step(&mut self) {
        self.lab_step = Some(LabStep::default());
    }

    pub fn lab_step_readiness(self) -> f32 {
        self.lab_step
            .map_or(0., |d| 1. - d.cooldown / LabStep::RECOVERY)
    }

    /// Sleep interrupts horizontal movement but must not cancel a jump or fall.
    pub(crate) fn stop_ground_motion(&mut self) {
        if let Some(d) = &mut self.lab_step {
            d.remaining = 0.;
            d.armed = 0.;
        }
        if self.grounded() {
            self.velocity = Vec2::default();
        }
    }

    /// Synchronize a position changed by an authoritative legacy campaign callback.
    /// Teleports clear velocity so the next fixed step cannot carry stale momentum.
    pub fn sync_campaign_position(&mut self, position: Vec2) -> Result<(), ControllerError> {
        if !position.x.is_finite() || !position.y.is_finite() {
            return Err(ControllerError::NonFiniteInput);
        }
        self.position = position;
        self.velocity = Vec2::default();
        self.airborne = None;
        Ok(())
    }

    /// Search a bounded, four-connected neighborhood so a scroll cannot
    /// bypass locked doors or teleport into an isolated room. A deterministic
    /// per-cast hash chooses among eligible cells without a heap allocation.
    pub(crate) fn teleport_destination(
        self,
        collision: GridCollision<'_>,
        seed: u64,
        mut occupied: impl FnMut(Vec2, f32) -> bool,
    ) -> Option<(Vec2, f32)> {
        if !self.grounded() {
            return None;
        }
        const RANGE: i32 = 10;
        const SIDE: usize = (2 * RANGE + 1) as usize;
        let origin = collision.cell_at(self.position)?;
        let ox = (origin % collision.width) as i32;
        let oy = (origin / collision.width) as i32;
        let mut visited = [false; SIDE * SIDE];
        let mut queue = [(0_i32, 0_i32, 0_u8); SIDE * SIDE];
        let mut read = 0;
        let mut write = 1;
        visited[RANGE as usize * SIDE + RANGE as usize] = true;
        let mut best: Option<(u64, Vec2, f32)> = None;
        let radius = self.config.collision_radius;
        let head = self.config.eye_height + 0.25;
        while read < write {
            let (dx, dy, distance) = queue[read];
            read += 1;
            let x = ox + dx;
            let y = oy + dy;
            let cell = y as usize * collision.width + x as usize;
            let pos = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
            let floor = collision.floor_height_at(pos).unwrap_or(0.0);
            if dx * dx + dy * dy >= 9
                && collision.teleport_landing(cell)
                && collision.chasm_under_capsule(pos, radius).is_none()
                && collision
                    .air_ceiling(pos, radius, floor, false)
                    .is_some_and(|ceiling| floor + head <= ceiling)
                && !occupied(pos, radius)
            {
                // SplitMix64 avalanche prevents a spatial bias in candidate order.
                let mut score = seed
                    .wrapping_add(cell as u64)
                    .wrapping_add(0x9e3779b97f4a7c15);
                score = (score ^ (score >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
                score = (score ^ (score >> 27)).wrapping_mul(0x94d049bb133111eb);
                score ^= score >> 31;
                if best.map_or(true, |b| score < b.0) {
                    best = Some((score, pos, floor));
                }
            }
            if i32::from(distance) >= RANGE {
                continue;
            }
            for (nx, ny) in [(dx + 1, dy), (dx - 1, dy), (dx, dy + 1), (dx, dy - 1)] {
                if nx.abs() > RANGE || ny.abs() > RANGE {
                    continue;
                }
                let (tx, ty) = (ox + nx, oy + ny);
                if tx <= 0
                    || ty <= 0
                    || tx as usize + 1 >= collision.width
                    || ty as usize + 1 >= collision.height
                {
                    continue;
                }
                let index = (ny + RANGE) as usize * SIDE + (nx + RANGE) as usize;
                if visited[index] {
                    continue;
                }
                let target_cell = ty as usize * collision.width + tx as usize;
                let next = Vec2::new(tx as f32 + 0.5, ty as f32 + 0.5);
                if !collision.teleport_walkable(target_cell)
                    || !collision.can_traverse(pos, next, radius)
                {
                    continue;
                }
                // A failed edge (e.g. a high riser) does not make its
                // destination unreachable from another direction.
                visited[index] = true;
                queue[write] = (nx, ny, distance + 1);
                write += 1;
            }
        }
        best.map(|(_, pos, floor)| (pos, floor))
    }

    pub const fn velocity(self) -> Vec2 {
        self.velocity
    }

    pub const fn floor_height(self) -> f32 {
        self.floor_height
    }

    pub const fn grounded(self) -> bool {
        self.airborne.is_none()
    }

    /// Locked fall progress after the player descends below the rim.
    pub fn chasm_progress(self) -> f32 {
        self.airborne
            .and_then(|air| air.fall)
            .map_or(0.0, |(_, seconds)| (seconds / FALL_SECONDS).min(1.0))
    }

    pub fn falling_into_chasm(self) -> bool {
        self.airborne.is_some_and(|air| air.fall.is_some())
    }

    /// A persistent decision for this old floor, not a per-render-tick event.
    pub fn completed_chasm(self) -> Option<usize> {
        let (cell, seconds) = self.airborne?.fall?;
        (seconds >= FALL_SECONDS).then_some(cell)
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
        self.update_with_speed_multiplier(delta_seconds, input, collision, 1.0)
    }

    pub(crate) fn update_with_speed_multiplier(
        &mut self,
        delta_seconds: f32,
        input: ControlInput,
        collision: GridCollision<'_>,
        speed_multiplier: f32,
    ) -> Result<(), ControllerError> {
        self.update_with_levitation(delta_seconds, input, collision, speed_multiplier, false)
    }

    pub(crate) fn update_with_levitation(
        &mut self,
        delta_seconds: f32,
        input: ControlInput,
        collision: GridCollision<'_>,
        speed_multiplier: f32,
        levitating: bool,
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

        if let Some(mut air) = self.airborne {
            if let Some((cell, seconds)) = air.fall {
                let elapsed = delta_seconds.min((FALL_SECONDS - seconds).max(0.0));
                self.floor_height +=
                    air.vertical_speed * elapsed - 0.5 * JUMP_GRAVITY * elapsed * elapsed;
                air.vertical_speed -= JUMP_GRAVITY * elapsed;
                air.fall = Some((cell, (seconds + delta_seconds).min(FALL_SECONDS)));
                self.airborne = Some(air);
                return Ok(());
            }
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

        let has_input = direction_length > f32::EPSILON;
        let target_speed = if input.sprint {
            self.config.sprint_speed
        } else {
            self.config.walk_speed
        };
        let target_velocity = if has_input {
            desired_direction.scaled(target_speed * speed_multiplier)
        } else {
            Vec2::default()
        };
        let body_height = self.config.eye_height + 0.25;
        if levitating || !self.grounded() || input.jump_pressed {
            if let Some(d) = &mut self.lab_step {
                d.armed = 0.;
                d.remaining = 0.;
                d.cooldown = (d.cooldown - delta_seconds).max(0.);
                d.held = right_axis.abs() > 0.28;
            }
        }
        if levitating {
            let radius = self.config.collision_radius;
            let allow_chasm = self
                .airborne
                .map_or(collision.chasm_tiles.is_some(), |air| air.allow_chasm);
            let supporting = collision.landing_floor(self.position);
            let base = supporting.unwrap_or_else(|| {
                self.airborne
                    .map_or(self.floor_height, |air| air.takeoff_height)
            });
            let ceiling = collision
                .air_ceiling(self.position, radius, base, allow_chasm)
                .map_or(base + 0.24, |ceiling| ceiling - body_height);
            let hover = (base + 0.24).min(ceiling).max(base);
            self.floor_height = hover;
            self.velocity = move_towards(
                self.velocity,
                target_velocity,
                self.config.acceleration * delta_seconds,
            );
            self.advance_horizontal(
                delta_seconds,
                |from, to| {
                    collision.can_traverse_air(
                        from,
                        to,
                        radius,
                        hover,
                        hover + body_height,
                        allow_chasm,
                    )
                },
                |_| true,
            );
            // On expiry continue as falling air motion rather than snapping to
            // a map tile. Crossing an unsupported pit still reaches its real exit.
            self.airborne = Some(Airborne {
                vertical_speed: 0.0,
                takeoff_height: base,
                allow_chasm,
                pit_limit: u8::MAX,
                carry_momentum: false,
                pit_cells_entered: 0,
                center_pit: None,
                fall: None,
            });
            return Ok(());
        }
        if input.jump_pressed && self.grounded() {
            let radius = self.config.collision_radius;
            if collision
                .air_ceiling(self.position, radius, self.floor_height, false)
                .is_some_and(|ceiling| ceiling - self.floor_height - body_height > 0.04)
            {
                let allow_chasm = collision.chasm_tiles.is_some();
                self.airborne = Some(Airborne {
                    vertical_speed: JUMP_SPEED,
                    takeoff_height: self.floor_height,
                    allow_chasm,
                    pit_limit: self.jump_pit_limit(),
                    carry_momentum: self.velocity.length() > HOP_AIR_SPEED,
                    pit_cells_entered: 0,
                    center_pit: None,
                    fall: None,
                });
            }
        }
        if let Some(air) = self.airborne {
            if !air.carry_momentum {
                let response = if has_input { AIR_STEERING } else { AIR_DRAG };
                self.velocity =
                    move_towards(self.velocity, target_velocity, response * delta_seconds);
                let speed = self.velocity.length();
                if speed > HOP_AIR_SPEED {
                    self.velocity = self.velocity.scaled(HOP_AIR_SPEED / speed);
                }
            }
            // Air does not share the ground step-height projection. The same
            // capsule stays inside floors, ceilings and solid wall edges.
            self.advance_airborne(delta_seconds, collision, air, body_height);
            return Ok(());
        }

        let response = if has_input {
            self.config.acceleration
        } else {
            self.config.ground_friction
        };
        let step = self
            .lab_step
            .as_mut()
            .and_then(|d| d.tick(delta_seconds, input, right));
        self.velocity = match step {
            Some(v) => v.scaled(speed_multiplier.min(1.)),
            None => move_towards(self.velocity, target_velocity, response * delta_seconds),
        };
        let radius = self.config.collision_radius;
        self.advance_horizontal(
            delta_seconds,
            |from, to| collision.can_traverse(from, to, radius),
            |_| true,
        );

        if step.is_some() {
            self.velocity = Vec2::default();
        }
        if let Some(target_floor) = collision.floor_height_at(self.position) {
            let response = 1.0 - (-15.0 * delta_seconds).exp();
            self.floor_height += (target_floor - self.floor_height) * response;
        }
        Ok(())
    }

    fn jump_pit_limit(&self) -> u8 {
        // Only the velocity already built up on the ground counts. Neither a
        // sprint button press nor turning the camera on takeoff changes it.
        let speed_bonus = self.config.sprint_speed - self.config.walk_speed;
        let speed = self.velocity.length();
        if speed_bonus <= 0.0 {
            1
        } else if speed >= self.config.walk_speed + 0.85 * speed_bonus {
            3
        } else if speed >= self.config.walk_speed + 0.45 * speed_bonus {
            2
        } else {
            1
        }
    }

    fn advance_horizontal(
        &mut self,
        dt: f32,
        can_traverse: impl Fn(Vec2, Vec2) -> bool,
        mut after_step: impl FnMut(Vec2) -> bool,
    ) {
        // A whole X leg followed by a whole Y leg can route around an
        // intervening wall on a long diagonal. Keep both legs within one
        // narrowest stair tread. Standard 120 Hz ticks need only one pair.
        const MAX_LEG: f32 = 1.0 / 16.0;
        let distance = self.velocity.x.abs().max(self.velocity.y.abs()) * dt;
        if distance <= MAX_LEG {
            self.slide_step(dt, &can_traverse);
            after_step(self.position);
            return;
        }
        let steps = (distance / MAX_LEG).ceil() as usize;
        let step_dt = dt / steps as f32;
        for _ in 0..steps {
            let start = self.position;
            self.slide_step(step_dt, &can_traverse);
            if !after_step(self.position) || self.position == start {
                break;
            }
        }
    }

    fn slide_step(&mut self, dt: f32, can_traverse: &impl Fn(Vec2, Vec2) -> bool) {
        let start = self.position;
        let target = start.plus(self.velocity.scaled(dt));
        let blocked_x = target.x != start.x && !can_traverse(start, Vec2::new(target.x, start.y));
        if !blocked_x {
            self.position.x = target.x;
        }
        if target.y != start.y {
            if can_traverse(self.position, Vec2::new(self.position.x, target.y)) {
                self.position.y = target.y;
            } else {
                self.velocity.y = 0.0;
            }
        }
        // A tangent past a corner can intersect the wall on the X-only
        // probe. If Y cleared it, check the remaining leg from there before
        // discarding momentum. Both legs still use the full collision rules.
        if blocked_x {
            if self.position.y != start.y && can_traverse(self.position, target) {
                self.position.x = target.x;
            } else {
                self.velocity.x = 0.0;
            }
        }
    }

    fn advance_airborne(
        &mut self,
        dt: f32,
        collision: GridCollision<'_>,
        mut air: Airborne,
        body_height: f32,
    ) {
        let radius = self.config.collision_radius;
        let mut next_feet =
            self.floor_height + air.vertical_speed * dt - 0.5 * JUMP_GRAVITY * dt * dt;
        air.vertical_speed -= JUMP_GRAVITY * dt;

        if let Some(ceiling) =
            collision.air_ceiling(self.position, radius, self.floor_height, air.allow_chasm)
        {
            let max_feet = ceiling - body_height;
            if next_feet > max_feet {
                next_feet = max_feet;
                air.vertical_speed = air.vertical_speed.min(0.0);
            }
        }
        // Validate side geometry at the current/next height before committing
        // the step. Landing is reconciled separately at the new position.
        let check_feet = self.floor_height.max(next_feet);
        let check_head = check_feet + body_height;
        let allow_chasm = air.allow_chasm;
        if !air.flight_exhausted() {
            self.advance_horizontal(
                dt,
                |from, to| {
                    collision.can_traverse_air(
                        from,
                        to,
                        radius,
                        check_feet,
                        check_head,
                        allow_chasm,
                    )
                },
                |position| air.track_pit(collision, position),
            );
        }
        if air.flight_exhausted() {
            // Count cells across the swept path, not speed times elapsed. A
            // diagonal that enters a fourth pit cannot steer to a nearby lip.
            // Vertical movement still reaches the normal falling threshold.
            self.velocity = Vec2::default();
        }

        if air.vertical_speed <= 0.0 {
            let landing = collision.landing_floor(self.position);
            if let Some(floor) = landing {
                if next_feet <= floor {
                    let supported = collision.can_occupy(self.position, radius);
                    if !supported && air.pit_cells_entered == 0 {
                        // Preserve an ordinary hop that touched but never left
                        // its side of the rim.
                        let x = self.position.x.floor();
                        let y = self.position.y.floor();
                        let inset = (radius + 0.001).min(0.5);
                        self.position.x = self.position.x.clamp(x + inset, x + 1.0 - inset);
                        self.position.y = self.position.y.clamp(y + inset, y + 1.0 - inset);
                    }
                    if supported || air.pit_cells_entered == 0 {
                        self.floor_height =
                            collision.floor_height_at(self.position).unwrap_or(floor);
                        self.airborne = None;
                        return;
                    }
                }
            }
            // If the center reached the bank, allow roughly one more fixed
            // sweep to find real support instead of warping onto the tile.
            let lip_tolerance = if landing.is_some() { 0.12 } else { 0.08 };
            if air.allow_chasm && next_feet <= air.takeoff_height - lip_tolerance {
                if let Some(cell) = collision.chasm_under_capsule(self.position, radius) {
                    // Commit below the lip unless the whole capsule has made
                    // the far bank. No snap across the corner, and the
                    // campaign still receives an actual pit cell once.
                    air.fall = Some((cell, 0.0));
                    self.velocity = Vec2::default();
                }
            }
        }
        self.floor_height = next_feet;
        self.airborne = Some(air);
    }
}

const MAX_STEP_UP: f32 = 0.22;
const MAX_SAFE_DROP: f32 = 0.35;

fn movement_samples(from: Vec2, to: Vec2) -> usize {
    let dx = to.x - from.x;
    let dy = to.y - from.y;
    // The controller sweeps one axis at a time. Only general grid queries
    // need a Euclidean length.
    let distance = if dx == 0.0 || dy == 0.0 {
        dx.abs().max(dy.abs())
    } else {
        dx.hypot(dy)
    };
    (distance / 0.05).ceil().max(1.0) as usize
}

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

    fn jump_tick(
        player: &mut PlayerController,
        grid: GridCollision<'_>,
        press: bool,
        forward: f32,
    ) {
        player
            .update(
                1.0 / 120.0,
                ControlInput {
                    move_forward: forward,
                    jump_pressed: press,
                    ..ControlInput::default()
                },
                grid,
            )
            .unwrap();
    }

    #[test]
    fn jump_raises_authoritative_eye_and_ignores_a_second_airborne_press() {
        let solid = [false; 49];
        let grid = GridCollision::new(7, 7, &solid).unwrap();
        let mut player =
            PlayerController::new(Vec2::new(3.5, 3.5), 0.0, ControllerConfig::default()).unwrap();
        let eye = player.aim_ray().unwrap().origin.z;
        jump_tick(&mut player, grid, true, 0.0);
        assert!(!player.grounded());
        assert!(player.aim_ray().unwrap().origin.z > eye);
        let mut apex = 0.0_f32;
        for i in 0..120 {
            jump_tick(&mut player, grid, i == 5, 0.0);
            apex = apex.max(player.floor_height());
        }
        assert!((0.70..0.81).contains(&apex));
        assert!(player.grounded());
        assert_eq!(player.aim_ray().unwrap().origin.z, eye);
    }

    #[test]
    fn levitation_crosses_a_wide_pit_and_expiry_over_it_falls_normally() {
        let mut solid = [false; 84];
        let mut types = [1; 84];
        for y in 3..8 {
            for x in 1..6 {
                solid[y * 7 + x] = true;
                types[y * 7 + x] = 0;
            }
        }
        let grid = GridCollision::new(7, 12, &solid)
            .unwrap()
            .with_chasm_tiles(&types);
        let controls = ControlInput {
            move_forward: 1.0,
            ..ControlInput::default()
        };
        let mut crossed =
            PlayerController::new(Vec2::new(3.5, 2.5), 0.0, ControllerConfig::default()).unwrap();
        let mut expired = crossed;
        for _ in 0..300 {
            crossed
                .update_with_levitation(1.0 / 120.0, controls, grid, 1.0, true)
                .unwrap();
            if crossed.position().y > 8.5 {
                break;
            }
        }
        assert!(crossed.position().y > 8.5 && !crossed.falling_into_chasm());
        for _ in 0..180 {
            expired
                .update_with_levitation(1.0 / 120.0, controls, grid, 1.0, true)
                .unwrap();
            if expired.position().y > 4.0 {
                break;
            }
        }
        assert!(grid.chasm_at(expired.position()).is_some());
        for _ in 0..180 {
            expired
                .update(1.0 / 120.0, ControlInput::default(), grid)
                .unwrap();
        }
        assert!(expired.completed_chasm().is_some());
    }

    #[test]
    fn jump_clears_a_narrow_gap_and_a_wider_chasm_commits_once() {
        for rows in [1, 2, 6] {
            let mut solid = [false; 84];
            let mut types = [1; 84];
            for y in 3..3 + rows {
                for x in 1..6 {
                    solid[y * 7 + x] = true;
                    types[y * 7 + x] = 0;
                }
            }
            let grid = GridCollision::new(7, 12, &solid)
                .unwrap()
                .with_chasm_tiles(&types);
            let mut player =
                PlayerController::new(Vec2::new(3.5, 2.5), 0.0, ControllerConfig::default())
                    .unwrap();
            for _ in 0..120 {
                jump_tick(&mut player, grid, false, 1.0);
            }
            assert!(player.position().y < 3.0 && player.grounded());
            jump_tick(&mut player, grid, true, 1.0);
            let mut over_pit = false;
            for _ in 0..110 {
                jump_tick(&mut player, grid, false, 1.0);
                over_pit |= grid.chasm_at(player.position()).is_some();
                if player.falling_into_chasm() {
                    break;
                }
            }
            assert!(over_pit);
            if rows == 1 {
                assert!(player.grounded() && player.position().y > 4.4, "{player:?}");
                assert_eq!(player.completed_chasm(), None);
            } else {
                let committed = player.position();
                let cell = grid.chasm_at(committed).unwrap();
                assert_eq!(player.completed_chasm(), None);
                for _ in 0..20 {
                    jump_tick(&mut player, grid, true, -1.0);
                }
                assert!((0.34..0.45).contains(&player.chasm_progress()));
                assert_eq!(player.completed_chasm(), None);
                for _ in 0..75 {
                    jump_tick(&mut player, grid, true, -1.0);
                }
                assert_eq!(player.position(), committed);
                assert_eq!(player.completed_chasm(), Some(cell));
                let floor = player.floor_height();
                jump_tick(&mut player, grid, false, 0.0);
                assert_eq!(player.floor_height(), floor);
            }
        }
    }

    #[test]
    fn actual_run_up_sets_the_one_two_and_three_cell_limits() {
        for (forward, sprint, limit) in [(1.0, false, 1), (0.88, true, 2), (1.0, true, 3)] {
            for rows in [1, 2, 3, 4] {
                let mut solid = [false; 84];
                let mut tiles = [1; 84];
                for y in 5..5 + rows {
                    for x in 1..6 {
                        solid[y * 7 + x] = true;
                        tiles[y * 7 + x] = 0;
                    }
                }
                let field = HeightField::flat(7, 12, 0.0, 2.8).unwrap();
                let grid = GridCollision::with_height_field(7, 12, &solid, &field)
                    .unwrap()
                    .with_chasm_tiles(&tiles);
                let config = ControllerConfig::default();
                let mut player = PlayerController::new(Vec2::new(3.5, 2.5), 0.0, config).unwrap();
                let input = ControlInput {
                    move_forward: forward,
                    sprint,
                    ..ControlInput::default()
                };
                for _ in 0..160 {
                    if player.position().y >= 4.46 {
                        break;
                    }
                    player.update(1.0 / 120.0, input, grid).unwrap();
                }
                assert!((4.46..4.78).contains(&player.position().y));
                player
                    .update(
                        1.0 / 120.0,
                        ControlInput {
                            jump_pressed: true,
                            ..input
                        },
                        grid,
                    )
                    .unwrap();
                assert_eq!(player.airborne.unwrap().pit_limit, limit);
                for _ in 0..145 {
                    player.update(1.0 / 120.0, input, grid).unwrap();
                    if player.grounded() || player.falling_into_chasm() {
                        break;
                    }
                }
                if rows <= limit as usize {
                    assert!(player.grounded(), "{rows} at {limit}: {player:?}");
                    assert!(player.position().y >= (5 + rows) as f32 + config.collision_radius);
                    assert!(grid.can_occupy(player.position(), config.collision_radius));
                    assert_eq!(player.completed_chasm(), None);
                } else {
                    assert!(player.falling_into_chasm(), "{rows} at {limit}: {player:?}");
                    for _ in 0..60 {
                        // The inherited fall does not respond to steering or another jump.
                        player
                            .update(
                                1.0 / 120.0,
                                ControlInput {
                                    move_forward: -1.0,
                                    jump_pressed: true,
                                    ..input
                                },
                                grid,
                            )
                            .unwrap();
                    }
                    assert_eq!(player.completed_chasm(), grid.chasm_at(player.position()));
                    assert!(player.completed_chasm().is_some());
                }
            }
        }
    }

    #[test]
    fn jumps_preserve_takeoff_velocity_when_input_is_released_or_view_turns() {
        let width = 12;
        let solid = [false; 144];
        let grid = GridCollision::new(width, width, &solid).unwrap();
        let config = ControllerConfig::default();
        for (speed, limit) in [(config.walk_speed, 1), (5.6, 2), (config.sprint_speed, 3)] {
            let start = Vec2::new(5.5, 3.5);
            let mut player = PlayerController::new(start, 0.0, config).unwrap();
            let takeoff_velocity = Vec2::new(0.0, speed);
            player.velocity = takeoff_velocity;
            let dt = 1.0 / 120.0;
            player
                .update(
                    dt,
                    ControlInput {
                        jump_pressed: true,
                        look_delta_x: 225.0,
                        ..ControlInput::default()
                    },
                    grid,
                )
                .unwrap();
            assert_eq!(player.airborne.unwrap().pit_limit, limit);
            assert_eq!(player.velocity(), takeoff_velocity);
            for _ in 0..100 {
                if player.grounded() {
                    break;
                }
                player.update(dt, ControlInput::default(), grid).unwrap();
                assert_eq!(player.velocity(), takeoff_velocity);
            }
            assert!(player.grounded());
            assert_eq!(player.position().x, start.x);
            let expected_distance = speed * 2.0 * JUMP_SPEED / JUMP_GRAVITY;
            assert!((player.position().y - start.y - expected_distance).abs() < speed * dt);
        }
    }

    #[test]
    fn sprint_pressed_at_takeoff_or_while_airborne_does_not_create_momentum() {
        let mut solid = [false; 84];
        let mut tiles = [1; 84];
        for y in 5..7 {
            for x in 1..6 {
                solid[y * 7 + x] = true;
                tiles[y * 7 + x] = 0;
            }
        }
        let grid = GridCollision::new(7, 12, &solid)
            .unwrap()
            .with_chasm_tiles(&tiles);
        for velocity in [
            Vec2::default(),
            Vec2::new(0.0, ControllerConfig::default().walk_speed),
        ] {
            let input = ControlInput {
                move_forward: 1.0,
                sprint: true,
                ..ControlInput::default()
            };
            let mut player =
                PlayerController::new(Vec2::new(3.5, 4.71), 0.0, ControllerConfig::default())
                    .unwrap();
            player.velocity = velocity;
            player
                .update(
                    1.0 / 120.0,
                    ControlInput {
                        jump_pressed: true,
                        ..input
                    },
                    grid,
                )
                .unwrap();
            for _ in 0..120 {
                assert_eq!(player.airborne.unwrap().pit_limit, 1);
                player.update(1.0 / 120.0, input, grid).unwrap();
                if player.falling_into_chasm() {
                    break;
                }
            }
            assert!(player.falling_into_chasm());
        }
    }

    #[test]
    fn diagonal_sprint_checks_the_fourth_pit_even_across_a_large_step() {
        for tick_seconds in [1.0 / 120.0, 0.6] {
            let mut solid = [false; 100];
            let mut tiles = [1; 100];
            for y in 4..8 {
                for x in 5..8 {
                    solid[y * 10 + x] = true;
                    tiles[y * 10 + x] = 0;
                }
            }
            let grid = GridCollision::new(10, 10, &solid)
                .unwrap()
                .with_chasm_tiles(&tiles);
            let yaw = core::f32::consts::FRAC_PI_4;
            let config = ControllerConfig::default();
            let mut player = PlayerController::new(Vec2::new(4.69, 4.42), yaw, config).unwrap();
            player.velocity = forward_direction(yaw).scaled(config.sprint_speed);
            let input = ControlInput {
                move_forward: 1.0,
                sprint: true,
                ..ControlInput::default()
            };
            player
                .update(
                    tick_seconds,
                    ControlInput {
                        jump_pressed: true,
                        ..input
                    },
                    grid,
                )
                .unwrap();
            for _ in 0..120 {
                player.update(1.0 / 120.0, input, grid).unwrap();
                if player.falling_into_chasm() {
                    break;
                }
            }
            assert!(player.falling_into_chasm(), "{player:?}");
            assert_eq!(player.airborne.unwrap().pit_cells_entered, 4);
            assert_eq!(grid.chasm_at(player.position()), Some(66));
        }
    }

    #[test]
    fn sprint_cannot_land_on_a_too_early_rim_or_through_a_far_wall() {
        for far_wall in [false, true] {
            let mut solid = [false; 84];
            let mut tiles = [1; 84];
            for y in 5..8 {
                for x in 1..6 {
                    solid[y * 7 + x] = true;
                    tiles[y * 7 + x] = 0;
                }
            }
            if far_wall {
                solid[8 * 7 + 3] = true;
            }
            let field = HeightField::flat(7, 12, 0.0, 2.8).unwrap();
            let grid = GridCollision::with_height_field(7, 12, &solid, &field)
                .unwrap()
                .with_chasm_tiles(&tiles);
            let config = ControllerConfig::default();
            let start = if far_wall { 4.5 } else { 3.72 };
            let mut player = PlayerController::new(Vec2::new(3.5, start), 0.0, config).unwrap();
            player.velocity = Vec2::new(0.0, config.sprint_speed);
            for tick in 0..120 {
                player
                    .update(
                        1.0 / 120.0,
                        ControlInput {
                            move_forward: 1.0,
                            sprint: true,
                            jump_pressed: tick == 0,
                            ..ControlInput::default()
                        },
                        grid,
                    )
                    .unwrap();
                if player.grounded() || player.falling_into_chasm() {
                    break;
                }
                assert!(player.velocity().length() <= config.sprint_speed + 0.0001);
            }
            assert!(player.falling_into_chasm(), "{player:?}");
            assert!(player.position().y < 8.0 + config.collision_radius);
            assert!(grid
                .chasm_under_capsule(player.position(), config.collision_radius)
                .is_some());
        }
    }

    #[test]
    fn jump_cannot_cross_a_wall_or_pierce_a_low_ceiling() {
        let mut solid = [false; 49];
        solid[4 * 7 + 3] = true;
        let field = HeightField::new(7, 7, vec![0.0; 49], vec![1.03; 49], vec![None; 49]).unwrap();
        let grid = GridCollision::with_height_field(7, 7, &solid, &field).unwrap();
        let mut player =
            PlayerController::new(Vec2::new(3.5, 3.5), 0.0, ControllerConfig::default()).unwrap();
        jump_tick(&mut player, grid, true, 1.0);
        for _ in 0..32 {
            jump_tick(&mut player, grid, false, 1.0);
            assert!(player.floor_height() <= 0.231 && player.position().y < 3.81);
        }
        let pos = Vec2::new(2.5, 2.5);
        player.sync_campaign_position(pos).unwrap();
        player.sync_floor_height(0.0).unwrap();
        assert!(player.grounded());
        assert_eq!(player.position(), pos);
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
    fn teleport_search_retries_cells_reachable_from_a_different_height() {
        let width = 8;
        let height = 7;
        let mut floors = vec![0.0; width * height];
        let mut solid = vec![true; width * height];
        for (x, y, floor) in [
            (2, 2, 0.2),
            (3, 2, 0.0),
            (2, 3, 0.2),
            (3, 3, 0.4),
            (4, 3, 0.4),
            (5, 3, 0.4),
        ] {
            floors[y * width + x] = floor;
            solid[y * width + x] = false;
        }
        let field = HeightField::new(width, height, floors, vec![3.0; 56], vec![None; 56]).unwrap();
        let collision = GridCollision::with_height_field(width, height, &solid, &field).unwrap();
        let origin = Vec2::new(2.5, 2.5);
        let low = Vec2::new(3.5, 2.5);
        let alternate = Vec2::new(2.5, 3.5);
        let junction = Vec2::new(3.5, 3.5);
        let landing = Vec2::new(5.5, 3.5);
        let config = ControllerConfig::default();
        assert!(collision.can_traverse(origin, low, config.collision_radius));
        assert!(!collision.can_traverse(low, junction, config.collision_radius));
        assert!(collision.can_traverse(alternate, junction, config.collision_radius));
        let player = PlayerController::new(origin, 0.0, config).unwrap();
        // The east-first queue reaches the low tile before the alternate
        // entrance. Only marking successful edges permits the junction.
        assert_eq!(
            player.teleport_destination(collision, 9, |pos, _| pos != landing),
            Some((landing, 0.4))
        );
    }

    #[test]
    fn generated_raised_passage_can_be_walked_and_sprinted_both_ways() {
        use dungeon_core::vertical_corridor::raised_corridor;

        let (width, height) = (11, 5);
        let mut tiles = vec![4; width * height];
        for x in 1..=9 {
            tiles[2 * width + x] = 1;
        }
        let patch = raised_corridor(42, 1, width, height, &tiles).unwrap();
        let mut floors = vec![0.0; tiles.len()];
        let mut ceilings = vec![2.8; tiles.len()];
        let mut stairs = vec![None; tiles.len()];
        for row in patch {
            floors[row.cell] = row.floor;
            ceilings[row.cell] = row.ceiling;
            stairs[row.cell] = row.stairs;
        }
        let field = HeightField::new(width, height, floors, ceilings, stairs).unwrap();
        let solid: Vec<_> = tiles.iter().map(|&tile| tile == 4).collect();
        let collision = GridCollision::with_height_field(width, height, &solid, &field).unwrap();
        for sprint in [false, true] {
            for (from, to, direction) in [(1.5, 9.3, 1.0), (9.5, 1.7, -1.0)] {
                let mut player =
                    PlayerController::new(Vec2::new(from, 2.5), 0.0, ControllerConfig::default())
                        .unwrap();
                let mut peak = 0.0_f32;
                for _ in 0..1200 {
                    player
                        .update(
                            1.0 / 120.0,
                            ControlInput {
                                move_right: direction,
                                sprint,
                                ..ControlInput::default()
                            },
                            collision,
                        )
                        .unwrap();
                    peak = peak.max(player.floor_height());
                    assert!(player.grounded());
                    if (player.position().x - to) * direction >= 0.0 {
                        break;
                    }
                }
                assert!((player.position().x - to) * direction >= 0.0);
                assert!(peak > 0.57 && peak <= 0.601);
                assert!(player.floor_height() < 0.15);
            }
        }
    }

    #[test]
    fn wide_hall_stairs_allow_sideways_motion_at_equal_height() {
        use dungeon_core::vertical_corridor::raised_corridor;

        let (width, height) = (11, 7);
        let mut tiles = vec![4; width * height];
        for y in 1..=5 {
            for x in 1..=9 {
                tiles[y * width + x] = 1;
            }
        }
        let patch = raised_corridor(42, 1, width, height, &tiles).unwrap();
        assert_eq!(patch.len(), 35);
        let mut floors = vec![0.0; tiles.len()];
        let mut ceilings = vec![2.8; tiles.len()];
        let mut stairs = vec![None; tiles.len()];
        for row in patch {
            floors[row.cell] = row.floor;
            ceilings[row.cell] = row.ceiling;
            stairs[row.cell] = row.stairs;
        }
        let field = HeightField::new(width, height, floors, ceilings, stairs).unwrap();
        let solid: Vec<_> = tiles.iter().map(|&tile| tile == 4).collect();
        let collision = GridCollision::with_height_field(width, height, &solid, &field).unwrap();
        for x in [2.1, 2.4, 2.7, 3.5, 7.5, 8.4] {
            assert!(collision.can_traverse(Vec2::new(x, 1.5), Vec2::new(x, 5.5), 0.22));
            assert!(collision.can_traverse(Vec2::new(x, 5.5), Vec2::new(x, 1.5), 0.22));
        }
        for y in [1.5, 3.5, 5.5] {
            assert!(collision.can_traverse(Vec2::new(1.5, y), Vec2::new(9.5, y), 0.22));
            assert!(collision.can_traverse(Vec2::new(9.5, y), Vec2::new(1.5, y), 0.22));
        }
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
    fn lab_step_requires_two_matching_pushes_respects_walls_and_keeps_aim() {
        let mut map = open_map();
        let start =
            PlayerController::new(Vec2::new(10., 10.), 0., ControllerConfig::default()).unwrap();
        let run = |mut p: PlayerController, grid: &[bool], side: f32| {
            for x in [1., 0., side].into_iter().chain([0.; 20]) {
                p.update(
                    1. / 120.,
                    ControlInput {
                        move_right: x,
                        ..ControlInput::default()
                    },
                    collision(grid),
                )
                .unwrap();
            }
            p
        };
        assert!((run(start, &map, 1.).position.x - 10.).abs() < 0.1);
        let mut lab = start;
        lab.enable_lab_step();
        assert_eq!(run(lab, &map, -1.).lab_step_readiness(), 1.);
        let end = run(lab, &map, 1.);
        assert!((end.position.x - 11.85).abs() < 0.03);
        assert_eq!(end.yaw_radians(), 0.);
        assert!(end.lab_step_readiness() < 0.2);
        assert!((run(end, &map, 1.).position.x - end.position.x).abs() < 0.1);
        for y in 0..20 {
            map[y * 20 + 11] = true;
        }
        assert!(run(lab, &map, 1.).position.x < 11.);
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
    fn sprinting_past_a_clear_corner_preserves_ground_and_air_momentum() {
        let mut map = open_map();
        map[11 * 20 + 11] = true;
        let field = HeightField::flat(20, 20, 0.0, 2.8).unwrap();
        let grid = GridCollision::with_height_field(20, 20, &map, &field).unwrap();
        let empty = open_map();
        let clear = GridCollision::with_height_field(20, 20, &empty, &field).unwrap();

        // The line x + y = 21.68 passes 0.226 cells from (11, 11), just
        // outside the capsule radius. Neither direction should snag.
        for (start, sign) in [
            (Vec2::new(9.84, 11.84), 1.0),
            (Vec2::new(11.84, 9.84), -1.0),
        ] {
            for jump in [false, true] {
                let mut player =
                    PlayerController::new(start, 0.0, ControllerConfig::default()).unwrap();
                let mut reference = player;
                for tick in 0..60 {
                    let input = ControlInput {
                        move_forward: -sign,
                        move_right: sign,
                        sprint: true,
                        jump_pressed: jump && tick == 30,
                        ..ControlInput::default()
                    };
                    player.update(1.0 / 120.0, input, grid).unwrap();
                    reference.update(1.0 / 120.0, input, clear).unwrap();
                    assert!(grid.can_occupy(reference.position(), player.config.collision_radius));
                    assert_eq!(
                        player.position(),
                        reference.position(),
                        "tick {tick}, jump {jump}"
                    );
                    assert_eq!(player.velocity(), reference.velocity());
                }
            }
        }
    }

    #[test]
    fn long_diagonal_cannot_cut_through_a_blocked_midpoint() {
        let mut map = open_map();
        map[11 * 20 + 11] = true;
        let field = HeightField::flat(20, 20, 0.0, 2.8).unwrap();
        let start = Vec2::new(10.5, 12.5);
        for grid in [
            collision(&map),
            GridCollision::with_height_field(20, 20, &map, &field).unwrap(),
        ] {
            let mut player =
                PlayerController::new(start, 0.0, ControllerConfig::default()).unwrap();
            player
                .update(
                    0.5,
                    ControlInput {
                        move_forward: -1.0,
                        move_right: 1.0,
                        sprint: true,
                        ..ControlInput::default()
                    },
                    grid,
                )
                .unwrap();
            assert!(grid.can_occupy(player.position(), player.config.collision_radius));
            assert!(player.position().x < 11.0 || player.position().y > 12.0);
        }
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
