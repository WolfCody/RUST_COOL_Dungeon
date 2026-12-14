//! Authoritative first-person hitscan queries against vertical enemy hitboxes.
//!
//! The renderer may supply the nearest wall distance, but this module alone
//! chooses the gameplay target. Distances are measured in world units.

use crate::ray::{AimRay, RayError, Vec3};

/// A finite vertical cylinder used for an enemy's gameplay hit volume.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CylinderHitbox {
    pub target_id: u64,
    pub center: Vec3,
    pub radius: f32,
    pub half_height: f32,
}

/// The nearest target intersected by an authoritative aim ray.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HitscanHit {
    pub target_id: u64,
    pub distance: f32,
    pub point: Vec3,
}

/// Invalid input to an authoritative hitscan query.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitscanError {
    NonFiniteRay,
    ZeroDirection,
    InvalidMaximumDistance,
    InvalidOcclusionDistance,
    InvalidHitbox { target_id: u64 },
}

/// Resolves the closest hit before the nearest blocking wall.
///
/// occlusion_distance is the first wall distance returned by the world
/// raycaster. A target at the same distance as a wall is occluded. Hitboxes
/// are vertical cylinders with flat top and bottom caps; AimRay direction
/// is normalized here so distances remain world-space units.
pub fn resolve_hitscan(
    ray: AimRay,
    targets: &[CylinderHitbox],
    max_distance: f32,
    occlusion_distance: Option<f32>,
) -> Result<Option<HitscanHit>, HitscanError> {
    resolve_hitscan_excluding(ray, targets, max_distance, occlusion_distance, 0)
}

/// Allow collision callers to exclude an owner without copying the target list.
pub(crate) fn resolve_hitscan_excluding(
    ray: AimRay,
    targets: &[CylinderHitbox],
    max_distance: f32,
    occlusion_distance: Option<f32>,
    source_id: u64,
) -> Result<Option<HitscanHit>, HitscanError> {
    if !ray.origin.x.is_finite() || !ray.origin.y.is_finite() || !ray.origin.z.is_finite() {
        return Err(HitscanError::NonFiniteRay);
    }
    if !max_distance.is_finite() || max_distance <= 0.0 {
        return Err(HitscanError::InvalidMaximumDistance);
    }
    if occlusion_distance.is_some_and(|distance| !distance.is_finite() || distance <= 0.0) {
        return Err(HitscanError::InvalidOcclusionDistance);
    }

    let direction = ray.direction.normalized().map_err(|error| match error {
        RayError::NonFiniteInput => HitscanError::NonFiniteRay,
        RayError::ZeroDirection => HitscanError::ZeroDirection,
    })?;
    let ray = AimRay {
        origin: ray.origin,
        direction,
    };

    let mut nearest: Option<HitscanHit> = None;
    for target in targets {
        if source_id != 0 && target.target_id == source_id {
            continue;
        }
        if !valid_hitbox(*target) {
            return Err(HitscanError::InvalidHitbox {
                target_id: target.target_id,
            });
        }

        let Some(distance) = intersect_cylinder(ray, *target) else {
            continue;
        };
        if distance > max_distance
            || occlusion_distance.is_some_and(|wall_distance| distance >= wall_distance)
        {
            continue;
        }

        let hit = HitscanHit {
            target_id: target.target_id,
            distance,
            point: Vec3::new(
                ray.origin.x + direction.x * distance,
                ray.origin.y + direction.y * distance,
                ray.origin.z + direction.z * distance,
            ),
        };
        let replace = match nearest {
            None => true,
            Some(current) => match hit.distance.total_cmp(&current.distance) {
                core::cmp::Ordering::Less => true,
                core::cmp::Ordering::Equal => hit.target_id < current.target_id,
                core::cmp::Ordering::Greater => false,
            },
        };
        if replace {
            nearest = Some(hit);
        }
    }

    Ok(nearest)
}

fn valid_hitbox(hitbox: CylinderHitbox) -> bool {
    hitbox.center.x.is_finite()
        && hitbox.center.y.is_finite()
        && hitbox.center.z.is_finite()
        && hitbox.radius.is_finite()
        && hitbox.radius > 0.0
        && hitbox.half_height.is_finite()
        && hitbox.half_height > 0.0
}

fn intersect_cylinder(ray: AimRay, hitbox: CylinderHitbox) -> Option<f32> {
    // Use f64 for intersection math to avoid overflowing intermediate
    // quadratic terms when a valid f32 world coordinate is large.
    let ox = f64::from(ray.origin.x) - f64::from(hitbox.center.x);
    let oy = f64::from(ray.origin.y) - f64::from(hitbox.center.y);
    let oz = f64::from(ray.origin.z);
    let dx = f64::from(ray.direction.x);
    let dy = f64::from(ray.direction.y);
    let dz = f64::from(ray.direction.z);
    let radius = f64::from(hitbox.radius);
    let bottom = f64::from(hitbox.center.z) - f64::from(hitbox.half_height);
    let top = f64::from(hitbox.center.z) + f64::from(hitbox.half_height);

    let radial_squared = ox * ox + oy * oy;
    let radius_squared = radius * radius;
    if radial_squared <= radius_squared && oz >= bottom && oz <= top {
        return Some(0.0);
    }

    let mut nearest: Option<f64> = None;

    // Intersections with the curved side of the cylinder.
    let horizontal_a = dx * dx + dy * dy;
    if horizontal_a > 0.0 {
        let b = 2.0 * (ox * dx + oy * dy);
        let c = radial_squared - radius_squared;
        let discriminant = b * b - 4.0 * horizontal_a * c;
        if discriminant >= 0.0 {
            let root = discriminant.sqrt();
            let denominator = 2.0 * horizontal_a;
            for distance in [(-b - root) / denominator, (-b + root) / denominator] {
                let height = oz + distance * dz;
                if distance >= 0.0 && height >= bottom && height <= top {
                    include_nearer(distance, &mut nearest);
                }
            }
        }
    }

    // Flat cylinder caps also matter for steep and vertical aim rays.
    if dz != 0.0 {
        for cap in [bottom, top] {
            let distance = (cap - oz) / dz;
            if distance < 0.0 {
                continue;
            }
            let x = ox + distance * dx;
            let y = oy + distance * dy;
            if x * x + y * y <= radius_squared {
                include_nearer(distance, &mut nearest);
            }
        }
    }

    nearest.map(|distance| distance as f32)
}

fn include_nearer(candidate: f64, nearest: &mut Option<f64>) {
    if !candidate.is_finite() {
        return;
    }
    match nearest {
        Some(current) if *current <= candidate => {}
        _ => *nearest = Some(candidate),
    }
}

impl core::fmt::Display for HitscanError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::NonFiniteRay => f.write_str("hitscan ray contains a non-finite value"),
            Self::ZeroDirection => f.write_str("hitscan direction cannot be zero"),
            Self::InvalidMaximumDistance => {
                f.write_str("hitscan maximum distance must be finite and positive")
            }
            Self::InvalidOcclusionDistance => {
                f.write_str("wall occlusion distance must be finite and positive")
            }
            Self::InvalidHitbox { target_id } => {
                write!(f, "target {target_id} has an invalid cylindrical hitbox")
            }
        }
    }
}

impl std::error::Error for HitscanError {}

#[cfg(test)]
mod tests {
    use super::*;

    fn ray(origin: Vec3, direction: Vec3) -> AimRay {
        AimRay { origin, direction }
    }

    fn target(target_id: u64, y: f32) -> CylinderHitbox {
        CylinderHitbox {
            target_id,
            center: Vec3::new(0.0, y, 0.8),
            radius: 0.4,
            half_height: 0.5,
        }
    }

    #[test]
    fn resolves_the_nearest_target_in_world_distance() {
        let aim = ray(Vec3::new(0.0, 1.0, 0.8), Vec3::new(0.0, 8.0, 0.0));
        let targets = [target(20, 5.0), target(10, 3.0)];
        let hit = resolve_hitscan(aim, &targets, 20.0, None).unwrap().unwrap();

        assert_eq!(hit.target_id, 10);
        assert!((hit.distance - 1.6).abs() < 0.0001);
        assert!((hit.point.y - 2.6).abs() < 0.0001);
    }

    #[test]
    fn equal_distance_hits_use_target_id_as_a_stable_tie_breaker() {
        let aim = ray(Vec3::new(0.0, 1.0, 0.8), Vec3::new(0.0, 1.0, 0.0));
        let targets = [target(30, 3.0), target(12, 3.0)];
        let hit = resolve_hitscan(aim, &targets, 10.0, None).unwrap().unwrap();

        assert_eq!(hit.target_id, 12);
    }

    #[test]
    fn wall_occludes_targets_at_or_behind_its_distance() {
        let aim = ray(Vec3::new(0.0, 1.0, 0.8), Vec3::new(0.0, 1.0, 0.0));
        let targets = [target(1, 3.0)];

        assert!(resolve_hitscan(aim, &targets, 10.0, Some(1.5))
            .unwrap()
            .is_none());
        assert!(resolve_hitscan(aim, &targets, 10.0, Some(1.6))
            .unwrap()
            .is_none());
        assert_eq!(
            resolve_hitscan(aim, &targets, 10.0, Some(2.0))
                .unwrap()
                .unwrap()
                .target_id,
            1
        );
    }

    #[test]
    fn maximum_distance_is_enforced_before_returning_a_hit() {
        let aim = ray(Vec3::new(0.0, 1.0, 0.8), Vec3::new(0.0, 1.0, 0.0));
        assert!(resolve_hitscan(aim, &[target(1, 3.0)], 1.5, None)
            .unwrap()
            .is_none());
        assert!(resolve_hitscan(aim, &[target(1, 3.0)], 1.6, None)
            .unwrap()
            .is_some());
    }

    #[test]
    fn finite_height_prevents_hits_above_or_below_the_target() {
        let above = ray(Vec3::new(0.0, 1.0, 2.0), Vec3::new(0.0, 1.0, 0.0));
        let below = ray(Vec3::new(0.0, 1.0, -1.0), Vec3::new(0.0, 1.0, 0.0));
        let hitboxes = [target(1, 3.0)];

        assert!(resolve_hitscan(above, &hitboxes, 10.0, None)
            .unwrap()
            .is_none());
        assert!(resolve_hitscan(below, &hitboxes, 10.0, None)
            .unwrap()
            .is_none());
    }

    #[test]
    fn vertical_rays_intersect_the_flat_caps_of_a_target() {
        let aim = ray(Vec3::new(0.0, 3.0, 3.0), Vec3::new(0.0, 0.0, -2.0));
        let hit = resolve_hitscan(aim, &[target(7, 3.0)], 10.0, None)
            .unwrap()
            .unwrap();

        assert_eq!(hit.target_id, 7);
        assert!((hit.distance - 1.7).abs() < 0.0001);
        assert!((hit.point.z - 1.3).abs() < 0.0001);
    }

    #[test]
    fn starting_inside_a_hitbox_returns_an_immediate_hit() {
        let aim = ray(Vec3::new(0.0, 3.0, 0.8), Vec3::new(1.0, 0.0, 0.0));
        let hit = resolve_hitscan(aim, &[target(5, 3.0)], 10.0, None)
            .unwrap()
            .unwrap();

        assert_eq!(hit.distance, 0.0);
    }

    #[test]
    fn rejects_invalid_ray_distance_occlusion_and_hitbox_values() {
        let valid_ray = ray(Vec3::new(0.0, 1.0, 0.8), Vec3::new(0.0, 1.0, 0.0));
        assert_eq!(
            resolve_hitscan(valid_ray, &[], f32::NAN, None),
            Err(HitscanError::InvalidMaximumDistance)
        );
        assert_eq!(
            resolve_hitscan(valid_ray, &[], 10.0, Some(0.0)),
            Err(HitscanError::InvalidOcclusionDistance)
        );
        assert_eq!(
            resolve_hitscan(ray(Vec3::default(), Vec3::default()), &[], 10.0, None),
            Err(HitscanError::ZeroDirection)
        );
        let invalid = CylinderHitbox {
            radius: 0.0,
            ..target(9, 3.0)
        };
        assert_eq!(
            resolve_hitscan(valid_ray, &[invalid], 10.0, None),
            Err(HitscanError::InvalidHitbox { target_id: 9 })
        );
    }
}
