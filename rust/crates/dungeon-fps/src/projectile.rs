//! Rust-owned first-person projectile simulation.
//!
//! Projectiles are gameplay entities, not decorative tracers: they travel from
//! the calibrated viewmodel muzzle, collide with the dungeon and enemy volumes,
//! and only then produce damage. Speeds/distances are abstract game-balance units.

use crate::controller::GridCollision;
use crate::enemy::EnemyStatusEffect;
use crate::hitscan::{resolve_hitscan_excluding, CylinderHitbox, HitscanError};
use crate::ray::{AimRay, Vec3};
use crate::weapon::ShotEvent;

pub const MAX_ACTIVE_PROJECTILES: usize = 96;
pub const GAMEPLAY_PROJECTILE_SPEED: f32 = 42.0;
const MUZZLE_FORWARD_OFFSET: f32 = 2.05;
const MUZZLE_RIGHT_OFFSET: f32 = -0.18;
const MUZZLE_UP_OFFSET: f32 = -0.025;

/// One live projectile in world space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Projectile {
    pub id: u64,
    pub position: Vec3,
    pub direction: Vec3,
    pub travelled: f32,
    pub max_distance: f32,
    pub speed: f32,
    pub damage: u16,
    /// Zero for player-owned rounds; otherwise the stable firing actor ID.
    pub source_id: u64,
    pub(crate) can_hit_hostile: bool,
    /// Applied only when this projectile actually strikes its intended target.
    pub on_hit_status_effect: Option<EnemyStatusEffect>,
}

/// Parameters for a Rust-owned hostile projectile launch.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DirectedProjectileShot {
    pub source_id: u64,
    pub origin: Vec3,
    pub target: Vec3,
    pub damage: u16,
    pub max_distance: f32,
    pub speed: f32,
    pub on_hit_status_effect: Option<EnemyStatusEffect>,
}

/// A collision produced by a travelling projectile.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProjectileImpact {
    pub projectile_id: u64,
    /// None means the projectile struck world geometry rather than an enemy.
    pub target_id: Option<u64>,
    pub position: Vec3,
    /// Distance travelled during the final simulation substep.
    pub segment_distance: f32,
    pub damage: u16,
    pub source_id: u64,
    pub(crate) can_hit_hostile: bool,
    pub on_hit_status_effect: Option<EnemyStatusEffect>,
}

/// Errors raised by the bounded projectile simulation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectileError {
    InvalidDelta,
    InvalidShot,
    CapacityExceeded,
    Hitscan(HitscanError),
}

impl core::fmt::Display for ProjectileError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::InvalidDelta => f.write_str("projectile delta must be finite and positive"),
            Self::InvalidShot => f.write_str("projectile shot parameters are invalid"),
            Self::CapacityExceeded => f.write_str("active projectile capacity is exhausted"),
            Self::Hitscan(error) => write!(f, "projectile collision query failed: {error}"),
        }
    }
}

impl std::error::Error for ProjectileError {}

/// Owns all active player projectiles for one FPS session.
#[derive(Debug, Clone, PartialEq)]
pub struct ProjectileSystem {
    next_id: u64,
    active: Vec<Projectile>,
}

impl Default for ProjectileSystem {
    fn default() -> Self {
        Self::new()
    }
}

impl ProjectileSystem {
    pub fn new() -> Self {
        Self::with_first_id(1)
    }

    /// Create an independent projectile ID namespace for a different owner class.
    pub fn with_first_id(first_id: u64) -> Self {
        Self {
            next_id: first_id.max(1),
            active: Vec::with_capacity(MAX_ACTIVE_PROJECTILES),
        }
    }

    pub(crate) fn stage(&self, mut active: Vec<Projectile>) -> Self {
        active.clone_from(&self.active);
        Self {
            next_id: self.next_id,
            active,
        }
    }

    pub(crate) fn into_storage(self) -> Vec<Projectile> {
        self.active
    }

    pub fn active(&self) -> &[Projectile] {
        &self.active
    }

    pub fn is_empty(&self) -> bool {
        self.active.is_empty()
    }

    /// Spawn one or more projectiles from the weapon muzzle.
    ///
    /// The muzzle offset is a presentation/gameplay socket calibration, not
    /// real-world firearm data. The shot direction converges toward the camera
    /// aim point at medium range so the visible barrel origin and hit corridor
    /// agree without pretending the muzzle is located at the camera centre.
    #[allow(clippy::too_many_arguments)]
    pub fn spawn_shot(
        &mut self,
        aim_ray: AimRay,
        shot: ShotEvent,
        damage: u16,
        max_distance: f32,
        wall_distance: Option<f32>,
        aim_target_distance: Option<f32>,
        muzzle_position: Option<Vec3>,
    ) -> Result<(), ProjectileError> {
        if damage == 0
            || !max_distance.is_finite()
            || max_distance <= 0.0
            || wall_distance.is_some_and(|distance| !distance.is_finite() || distance <= 0.0)
            || aim_target_distance.is_some_and(|distance| !distance.is_finite() || distance <= 0.0)
            || !shot.spread_radians.is_finite()
            || shot.spread_radians < 0.0
            || shot.spread_radians > 0.5
        {
            return Err(ProjectileError::InvalidShot);
        }

        let forward = aim_ray
            .direction
            .normalized()
            .map_err(|_| ProjectileError::InvalidShot)?;
        let mut right = Vec3::new(forward.y, -forward.x, 0.0)
            .normalized()
            .unwrap_or(Vec3::new(1.0, 0.0, 0.0));
        if !right.x.is_finite() || !right.y.is_finite() || !right.z.is_finite() {
            right = Vec3::new(1.0, 0.0, 0.0);
        }
        let up = cross(right, forward)
            .normalized()
            .map_err(|_| ProjectileError::InvalidShot)?;

        let muzzle_forward = wall_distance
            .map(|distance| MUZZLE_FORWARD_OFFSET.min((distance - 0.035).max(0.0)))
            .unwrap_or(MUZZLE_FORWARD_OFFSET);
        let fallback_muzzle = add(
            add(
                add(aim_ray.origin, scale(forward, muzzle_forward)),
                scale(right, MUZZLE_RIGHT_OFFSET),
            ),
            scale(up, MUZZLE_UP_OFFSET),
        );
        let muzzle = muzzle_position.unwrap_or(fallback_muzzle);
        if !muzzle.x.is_finite() || !muzzle.y.is_finite() || !muzzle.z.is_finite() {
            return Err(ProjectileError::InvalidShot);
        }

        // Converge the muzzle-origin trajectory on the reticle at the first
        // visible enemy surface. In an empty corridor, use the wall or range.
        // Account for the muzzle already being forward of the camera, so a
        // nearby target never makes the convergence point fall behind it.
        let muzzle_forward_projection = (muzzle.x - aim_ray.origin.x) * forward.x
            + (muzzle.y - aim_ray.origin.y) * forward.y
            + (muzzle.z - aim_ray.origin.z) * forward.z;
        let convergence_distance = aim_target_distance
            .or(wall_distance)
            .unwrap_or(max_distance)
            .max(muzzle_forward_projection.max(0.0) + 0.035);
        let aim_point = add(aim_ray.origin, scale(forward, convergence_distance));
        let convergence_direction = sub(aim_point, muzzle)
            .normalized()
            .map_err(|_| ProjectileError::InvalidShot)?;

        let pellet_count = usize::from(shot.pellet_count.max(1));
        if self.active.len().saturating_add(pellet_count) > MAX_ACTIVE_PROJECTILES {
            return Err(ProjectileError::CapacityExceeded);
        }

        let spread_right = Vec3::new(convergence_direction.y, -convergence_direction.x, 0.0)
            .normalized()
            .unwrap_or(right);
        let spread_up = cross(spread_right, convergence_direction)
            .normalized()
            .unwrap_or(up);

        for pellet in 0..pellet_count {
            let (offset_right, offset_up) = if pellet_count == 1 || shot.spread_radians <= 0.0 {
                (0.0, 0.0)
            } else {
                // Deterministic sunflower pattern keeps repeated shots stable.
                let fraction = (pellet as f32 + 0.5) / pellet_count as f32;
                let radius = shot.spread_radians * fraction.sqrt();
                let angle = pellet as f32 * 2.399_963_1;
                (radius * angle.cos(), radius * angle.sin())
            };
            let direction = add(
                add(convergence_direction, scale(spread_right, offset_right)),
                scale(spread_up, offset_up),
            )
            .normalized()
            .map_err(|_| ProjectileError::InvalidShot)?;

            let id = self.next_id;
            self.next_id = self.next_id.wrapping_add(1).max(1);
            self.active.push(Projectile {
                id,
                position: muzzle,
                direction,
                travelled: 0.0,
                max_distance,
                speed: GAMEPLAY_PROJECTILE_SPEED,
                damage,
                source_id: 0,
                can_hit_hostile: false,
                on_hit_status_effect: None,
            });
        }

        Ok(())
    }

    /// Spawn a world-space projectile from an enemy toward a target snapshot.
    /// It advances and resolves collisions on subsequent fixed simulation steps.
    pub fn spawn_directed(&mut self, shot: DirectedProjectileShot) -> Result<(), ProjectileError> {
        self.spawn_directed_with_hostile_damage(shot, false)
    }

    pub(crate) fn spawn_directed_with_hostile_damage(
        &mut self,
        shot: DirectedProjectileShot,
        can_hit_hostile: bool,
    ) -> Result<(), ProjectileError> {
        let DirectedProjectileShot {
            source_id,
            origin,
            target,
            damage,
            max_distance,
            speed,
            on_hit_status_effect,
        } = shot;
        let over_capacity = self.active.len() >= MAX_ACTIVE_PROJECTILES;
        if over_capacity
            || source_id == 0
            || damage == 0
            || !max_distance.is_finite()
            || max_distance <= 0.0
            || !speed.is_finite()
            || speed <= 0.0
            || !origin.x.is_finite()
            || !origin.y.is_finite()
            || !origin.z.is_finite()
            || !target.x.is_finite()
            || !target.y.is_finite()
            || !target.z.is_finite()
        {
            return Err(if over_capacity {
                ProjectileError::CapacityExceeded
            } else {
                ProjectileError::InvalidShot
            });
        }

        let offset = sub(target, origin);
        let distance = offset.length();
        let direction = offset
            .normalized()
            .map_err(|_| ProjectileError::InvalidShot)?;
        if !distance.is_finite() || distance <= f32::EPSILON {
            return Err(ProjectileError::InvalidShot);
        }

        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1).max(1);
        self.active.push(Projectile {
            id,
            position: origin,
            direction,
            travelled: 0.0,
            max_distance: max_distance.min(distance),
            speed,
            damage,
            source_id,
            can_hit_hostile,
            on_hit_status_effect,
        });
        Ok(())
    }

    /// Advance all active projectiles and return their first world/target impacts.
    pub fn advance(
        &mut self,
        delta_seconds: f32,
        targets: &[CylinderHitbox],
        collision: GridCollision<'_>,
    ) -> Result<Vec<ProjectileImpact>, ProjectileError> {
        if !delta_seconds.is_finite() || delta_seconds <= 0.0 {
            return Err(ProjectileError::InvalidDelta);
        }

        let mut impacts = Vec::new();
        // Compact in place. The write cursor never overtakes the read cursor,
        // preserving both spawn order and the allocation across simulation ticks.
        let mut survivors = 0;
        for index in 0..self.active.len() {
            let mut projectile = self.active[index];
            let remaining = (projectile.max_distance - projectile.travelled).max(0.0);
            let segment_distance = (projectile.speed * delta_seconds).min(remaining);
            if segment_distance <= f32::EPSILON {
                continue;
            }

            let ray = AimRay {
                origin: projectile.position,
                direction: projectile.direction,
            };
            let wall_distance = collision.projectile_obstruction_distance(ray, segment_distance);
            if wall_distance.is_some_and(|distance| distance <= f32::EPSILON) {
                impacts.push(ProjectileImpact {
                    projectile_id: projectile.id,
                    target_id: None,
                    position: projectile.position,
                    segment_distance: 0.0,
                    damage: 0,
                    source_id: projectile.source_id,
                    can_hit_hostile: projectile.can_hit_hostile,
                    on_hit_status_effect: None,
                });
                continue;
            }
            let hit = match resolve_hitscan_excluding(
                ray,
                targets,
                segment_distance,
                wall_distance,
                projectile.source_id,
            ) {
                Ok(hit) => hit,
                Err(error) => {
                    // Preserve the old drain-on-error contract on the staged copy.
                    self.active.clear();
                    return Err(ProjectileError::Hitscan(error));
                }
            };
            if let Some(hit) = hit {
                impacts.push(ProjectileImpact {
                    projectile_id: projectile.id,
                    target_id: Some(hit.target_id),
                    position: hit.point,
                    segment_distance: hit.distance,
                    damage: projectile.damage,
                    source_id: projectile.source_id,
                    can_hit_hostile: projectile.can_hit_hostile,
                    on_hit_status_effect: projectile.on_hit_status_effect,
                });
                continue;
            }

            if let Some(distance) = wall_distance {
                impacts.push(ProjectileImpact {
                    projectile_id: projectile.id,
                    target_id: None,
                    position: add(projectile.position, scale(projectile.direction, distance)),
                    segment_distance: distance,
                    damage: 0,
                    source_id: projectile.source_id,
                    can_hit_hostile: projectile.can_hit_hostile,
                    on_hit_status_effect: None,
                });
                continue;
            }

            projectile.position = add(
                projectile.position,
                scale(projectile.direction, segment_distance),
            );
            projectile.travelled += segment_distance;
            if projectile.travelled + f32::EPSILON < projectile.max_distance {
                self.active[survivors] = projectile;
                survivors += 1;
            }
        }

        self.active.truncate(survivors);
        Ok(impacts)
    }
}

fn add(left: Vec3, right: Vec3) -> Vec3 {
    Vec3::new(left.x + right.x, left.y + right.y, left.z + right.z)
}

fn sub(left: Vec3, right: Vec3) -> Vec3 {
    Vec3::new(left.x - right.x, left.y - right.y, left.z - right.z)
}

fn scale(value: Vec3, amount: f32) -> Vec3 {
    Vec3::new(value.x * amount, value.y * amount, value.z * amount)
}

fn cross(left: Vec3, right: Vec3) -> Vec3 {
    Vec3::new(
        left.y * right.z - left.z * right.y,
        left.z * right.x - left.x * right.z,
        left.x * right.y - left.y * right.x,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::controller::GridCollision;
    use crate::hitscan::{resolve_hitscan, CylinderHitbox};

    fn ray() -> AimRay {
        AimRay {
            origin: Vec3::new(5.5, 5.5, 0.55),
            direction: Vec3::new(0.0, 1.0, 0.0),
        }
    }

    fn open_map() -> Vec<bool> {
        vec![false; 20 * 20]
    }

    fn shot(pellet_count: u8, spread_radians: f32) -> ShotEvent {
        ShotEvent {
            magazine_after: 29,
            recoil_after: 0.1,
            camera_pitch_kick: 0.02,
            camera_yaw_kick: 0.0,
            pellet_count,
            spread_radians,
        }
    }

    #[test]
    fn mixed_expiration_compacts_in_spawn_order_and_keeps_storage() {
        let map = open_map();
        let collision = GridCollision::new(20, 20, &map).unwrap();
        let mut system = ProjectileSystem::new();
        let storage = system.active.as_ptr();
        for max_distance in [0.25, 4.0, 0.5, 5.0] {
            system
                .spawn_directed(DirectedProjectileShot {
                    source_id: 7,
                    origin: Vec3::new(5.5, 5.5, 0.8),
                    target: Vec3::new(5.5, 8.5, 0.8),
                    damage: 1,
                    max_distance,
                    speed: 10.0,
                    on_hit_status_effect: None,
                })
                .unwrap();
        }
        assert!(system.advance(0.1, &[], collision).unwrap().is_empty());
        assert_eq!(system.active.len(), 2);
        assert_eq!(system.active[0].id, 2);
        assert_eq!(system.active[1].id, 4);
        assert_eq!(system.active.as_ptr(), storage);
        assert!(system.advance(0.5, &[], collision).unwrap().is_empty());
        assert!(system.is_empty());
        assert_eq!(system.active.as_ptr(), storage);
    }

    #[test]
    fn enemy_projectiles_preserve_owner_and_status_and_skip_the_shooter() {
        let map = open_map();
        let collision = GridCollision::new(20, 20, &map).unwrap();
        let mut system = ProjectileSystem::with_first_id(1 << 63);
        system
            .spawn_directed(DirectedProjectileShot {
                source_id: 7,
                origin: Vec3::new(5.5, 5.5, 0.8),
                target: Vec3::new(5.5, 8.5, 0.8),
                damage: 35,
                max_distance: 8.0,
                speed: 18.0,
                on_hit_status_effect: Some(EnemyStatusEffect::Cripple),
            })
            .unwrap();
        let shooter = CylinderHitbox {
            target_id: 7,
            center: Vec3::new(5.5, 5.5, 0.8),
            radius: 0.4,
            half_height: 0.68,
        };
        let player = CylinderHitbox {
            target_id: 1,
            center: Vec3::new(5.5, 8.5, 0.8),
            radius: 0.32,
            half_height: 0.68,
        };
        let impacts = system.advance(0.2, &[shooter, player], collision).unwrap();

        assert_eq!(impacts.len(), 1);
        assert_eq!(impacts[0].target_id, Some(1));
        assert_eq!(impacts[0].source_id, 7);
        assert_eq!(impacts[0].damage, 35);
        assert_eq!(
            impacts[0].on_hit_status_effect,
            Some(EnemyStatusEffect::Cripple)
        );
    }

    #[test]
    fn enemy_projectile_wall_impact_does_not_apply_status_effect() {
        let mut map = open_map();
        map[7 * 20 + 5] = true;
        let collision = GridCollision::new(20, 20, &map).unwrap();
        let mut system = ProjectileSystem::with_first_id(1 << 63);
        system
            .spawn_directed(DirectedProjectileShot {
                source_id: 7,
                origin: Vec3::new(5.5, 5.5, 0.8),
                target: Vec3::new(5.5, 8.5, 0.8),
                damage: 35,
                max_distance: 8.0,
                speed: 18.0,
                on_hit_status_effect: Some(EnemyStatusEffect::Cripple),
            })
            .unwrap();

        let impacts = system.advance(0.2, &[], collision).unwrap();
        assert_eq!(impacts.len(), 1);
        assert_eq!(impacts[0].target_id, None);
        assert_eq!(impacts[0].source_id, 7);
        assert_eq!(impacts[0].damage, 0);
        assert_eq!(impacts[0].on_hit_status_effect, None);
    }

    #[test]
    fn shot_spawns_bounded_entities_from_a_forward_muzzle_socket() {
        let mut system = ProjectileSystem::new();
        system
            .spawn_shot(ray(), shot(1, 0.0), 18, 12.0, None, None, None)
            .unwrap();

        assert_eq!(system.active().len(), 1);
        let projectile = system.active()[0];
        assert!(projectile.position.y > ray().origin.y + 1.9);
        assert!(projectile.position.x < ray().origin.x);
        assert!(projectile.direction.y > 0.99);
    }

    #[test]
    fn muzzle_trajectory_converges_on_near_and_distant_reticle_targets() {
        let aim = ray();
        let muzzle = Vec3::new(5.18, 7.15, 0.31);

        for target_distance in [2.0_f32, 12.0_f32] {
            let mut system = ProjectileSystem::new();
            system
                .spawn_shot(
                    aim,
                    shot(1, 0.0),
                    18,
                    12.0,
                    None,
                    Some(target_distance),
                    Some(muzzle),
                )
                .unwrap();

            let projectile = system.active()[0];
            let reticle_point = add(aim.origin, scale(aim.direction, target_distance));
            let along_trajectory = {
                let delta = sub(reticle_point, muzzle);
                delta.x * projectile.direction.x
                    + delta.y * projectile.direction.y
                    + delta.z * projectile.direction.z
            };
            let closest_point = add(muzzle, scale(projectile.direction, along_trajectory));
            let miss = sub(reticle_point, closest_point);
            let miss_distance = (miss.x * miss.x + miss.y * miss.y + miss.z * miss.z).sqrt();

            assert!(
                miss_distance < 0.0001,
                "trajectory must cross the reticle at {target_distance} units; miss={miss_distance}"
            );
            assert!(along_trajectory > 0.0);
        }
    }

    #[test]
    fn a_near_camera_muzzle_can_hit_a_close_target_under_the_reticle() {
        let map = open_map();
        let collision = GridCollision::new(20, 20, &map).unwrap();
        let aim = ray();
        // Same screen-space ray as the visible muzzle, projected close to the
        // camera instead of leaving the fake foreground model several metres
        // in front of a nearby enemy.
        let muzzle = Vec3::new(5.62, 5.62, 0.55);
        let target = CylinderHitbox {
            target_id: 19,
            center: Vec3::new(5.5, 6.3, 0.8),
            radius: 0.22,
            half_height: 0.68,
        };
        let target_distance = resolve_hitscan(aim, &[target], 12.0, None)
            .unwrap()
            .unwrap()
            .distance;
        assert!(target_distance > 0.14 && target_distance < 1.0);

        let mut system = ProjectileSystem::new();
        system
            .spawn_shot(
                aim,
                shot(1, 0.0),
                18,
                12.0,
                None,
                Some(target_distance),
                Some(muzzle),
            )
            .unwrap();

        let mut impacts = Vec::new();
        for _ in 0..8 {
            impacts.extend(system.advance(1.0 / 120.0, &[target], collision).unwrap());
            if !impacts.is_empty() {
                break;
            }
        }
        assert_eq!(impacts.len(), 1);
        assert_eq!(impacts[0].target_id, Some(19));
    }

    #[test]
    fn projectiles_travel_over_time_and_damage_only_after_a_collision() {
        let map = open_map();
        let collision = GridCollision::new(20, 20, &map).unwrap();
        let mut system = ProjectileSystem::new();
        system
            .spawn_shot(ray(), shot(1, 0.0), 18, 12.0, None, None, None)
            .unwrap();
        let target = CylinderHitbox {
            target_id: 7,
            center: Vec3::new(5.5, 9.0, 0.55),
            radius: 0.35,
            half_height: 0.35,
        };

        let first = system.advance(1.0 / 120.0, &[target], collision).unwrap();
        assert!(first.is_empty());
        assert_eq!(system.active().len(), 1);
        assert!(system.active()[0].position.y > 7.4);

        let mut impacts = Vec::new();
        for _ in 0..20 {
            impacts.extend(system.advance(1.0 / 120.0, &[target], collision).unwrap());
            if !impacts.is_empty() {
                break;
            }
        }
        assert_eq!(impacts.len(), 1);
        assert_eq!(impacts[0].target_id, Some(7));
        assert_eq!(impacts[0].damage, 18);
        assert!(impacts[0].position.y >= 8.6 && impacts[0].position.y <= 9.4);
        assert!(system.is_empty());
    }

    #[test]
    fn solid_world_cells_stop_projectiles_before_targets() {
        let mut map = open_map();
        map[7 * 20 + 5] = true;
        let collision = GridCollision::new(20, 20, &map).unwrap();
        let mut system = ProjectileSystem::new();
        system
            .spawn_shot(ray(), shot(1, 0.0), 18, 12.0, Some(1.5), None, None)
            .unwrap();
        let target = CylinderHitbox {
            target_id: 7,
            center: Vec3::new(5.5, 9.0, 0.55),
            radius: 0.35,
            half_height: 0.35,
        };

        let mut impacts = Vec::new();
        for _ in 0..20 {
            impacts.extend(system.advance(1.0 / 120.0, &[target], collision).unwrap());
            if !impacts.is_empty() {
                break;
            }
        }
        assert_eq!(impacts.len(), 1);
        assert_eq!(impacts[0].target_id, None);
        assert!(impacts[0].position.y < 7.1);
    }

    #[test]
    fn projectile_spawned_inside_world_geometry_resolves_an_immediate_surface_impact() {
        let mut map = open_map();
        map[5 * 20 + 5] = true;
        let collision = GridCollision::new(20, 20, &map).unwrap();
        let muzzle = Vec3::new(5.5, 5.5, 0.55);
        let mut system = ProjectileSystem::new();
        system
            .spawn_shot(
                ray(),
                shot(1, 0.0),
                18,
                12.0,
                Some(0.001),
                None,
                Some(muzzle),
            )
            .unwrap();

        let impacts = system.advance(1.0 / 120.0, &[], collision).unwrap();
        assert_eq!(impacts.len(), 1);
        assert_eq!(impacts[0].target_id, None);
        assert_eq!(impacts[0].position, muzzle);
        assert!(system.is_empty());
    }

    #[test]
    fn shotgun_style_spread_spawns_one_entity_per_pellet() {
        let mut system = ProjectileSystem::new();
        system
            .spawn_shot(ray(), shot(8, 0.08), 18, 12.0, None, None, None)
            .unwrap();
        assert_eq!(system.active().len(), 8);
    }
}
