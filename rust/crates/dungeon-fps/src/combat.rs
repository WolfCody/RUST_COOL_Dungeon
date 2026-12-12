//! Real-time weapon-to-hit resolution for the first-person simulation.
//!
//! This module joins the weapon timer and authoritative hitscan kernels. It
//! emits a gameplay damage event but does not mutate target health; an Android
//! runtime adapter applies that event to its authoritative character state.

use crate::hitscan::{resolve_hitscan, CylinderHitbox, HitscanError, HitscanHit};
use crate::ray::{AimRay, Vec3};
use crate::weapon::{WeaponError, WeaponFrame, WeaponInput, WeaponState};

/// Gameplay-only damage and range values for one hitscan weapon.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CombatProfile {
    /// Maximum ray distance in world units.
    pub max_range: f32,
    /// Damage emitted for a confirmed target intersection.
    pub damage: u16,
}

impl CombatProfile {
    pub fn validate(self) -> Result<(), CombatError> {
        if !self.max_range.is_finite() || self.max_range <= 0.0 || self.damage == 0 {
            return Err(CombatError::InvalidProfile);
        }
        Ok(())
    }
}

/// A confirmed impact that the runtime adapter can apply to a target.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShotImpact {
    pub hit: HitscanHit,
    pub damage: u16,
}

/// One simulation-step result for a weapon and its hitscan query.
#[derive(Debug, Clone, PartialEq)]
pub struct CombatFrame {
    /// Ammo, recoil and reload state after this simulation step.
    pub weapon: WeaponFrame,
    /// Nearest confirmed impact, retained for single-ray callers and HUD feedback.
    pub impact: Option<ShotImpact>,
    /// Aggregated pellet impacts, grouped by target. A rifle shot normally has at most one.
    pub impacts: Vec<ShotImpact>,
}

/// Failure while advancing one atomic weapon-and-hitscan simulation step.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CombatError {
    InvalidProfile,
    InvalidSpreadMultiplier,
    InvalidMuzzlePosition,
    Weapon(WeaponError),
    Hitscan(HitscanError),
}

/// Advance weapon timers and resolve a hit if a shot is emitted.
///
/// Weapon state is copied and staged before advancing. If a shot produces
/// invalid ray, target or occlusion input, the original weapon state is left
/// unchanged; a malformed world snapshot must not consume ammunition. A valid
/// miss still consumes the round and returns an absent impact.
///
/// wall_distance must be the nearest blocking world hit along aim_ray,
/// measured in world units. Pass None when the ray reaches no wall.
pub fn advance_combat(
    weapon: &mut WeaponState,
    delta_seconds: f32,
    input: WeaponInput,
    aim_ray: AimRay,
    targets: &[CylinderHitbox],
    wall_distance: Option<f32>,
    profile: CombatProfile,
) -> Result<CombatFrame, CombatError> {
    advance_combat_with_spread_multiplier(
        weapon,
        delta_seconds,
        input,
        aim_ray,
        targets,
        wall_distance,
        profile,
        1.0,
    )
}

/// Advance weapon timers and resolve hitscan impacts with status-effect spread.
/// Invalid input leaves the weapon state unchanged.
#[allow(clippy::too_many_arguments)]
pub fn advance_combat_with_spread_multiplier(
    weapon: &mut WeaponState,
    delta_seconds: f32,
    input: WeaponInput,
    aim_ray: AimRay,
    targets: &[CylinderHitbox],
    wall_distance: Option<f32>,
    profile: CombatProfile,
    spread_multiplier: f32,
) -> Result<CombatFrame, CombatError> {
    profile.validate()?;
    if !spread_multiplier.is_finite() || spread_multiplier < 0.0 {
        return Err(CombatError::InvalidSpreadMultiplier);
    }

    let mut next_weapon = *weapon;
    let weapon_frame = next_weapon
        .advance(delta_seconds, input)
        .map_err(CombatError::Weapon)?;

    let mut impacts = Vec::<ShotImpact>::new();
    if let Some(mut shot) = weapon_frame.shot {
        shot.spread_radians = (shot.spread_radians * spread_multiplier).min(0.5);
        let direction = aim_ray
            .direction
            .normalized()
            .map_err(|_| CombatError::Hitscan(HitscanError::ZeroDirection))?;
        let right = Vec3::new(direction.y, -direction.x, 0.0)
            .normalized()
            .unwrap_or(Vec3::new(1.0, 0.0, 0.0));
        let up = Vec3::new(
            right.y * direction.z - right.z * direction.y,
            right.z * direction.x - right.x * direction.z,
            right.x * direction.y - right.y * direction.x,
        )
        .normalized()
        .unwrap_or(Vec3::new(0.0, 0.0, 1.0));

        let pellet_count = usize::from(shot.pellet_count.max(1));
        for pellet in 0..pellet_count {
            let (offset_x, offset_y) = if pellet_count == 1 || shot.spread_radians <= 0.0 {
                (0.0, 0.0)
            } else {
                // Deterministic sunflower distribution: stable, evenly spaced
                // pellet cones without introducing frame-to-frame RNG jitter.
                let fraction = (pellet as f32 + 0.5) / pellet_count as f32;
                let radius = shot.spread_radians * fraction.sqrt();
                let angle = pellet as f32 * 2.399_963_1;
                (radius * angle.cos(), radius * angle.sin())
            };
            let pellet_direction = Vec3::new(
                direction.x + right.x * offset_x + up.x * offset_y,
                direction.y + right.y * offset_x + up.y * offset_y,
                direction.z + right.z * offset_x + up.z * offset_y,
            )
            .normalized()
            .map_err(|_| CombatError::Hitscan(HitscanError::ZeroDirection))?;
            let pellet_ray = AimRay {
                origin: aim_ray.origin,
                direction: pellet_direction,
            };
            if let Some(hit) =
                resolve_hitscan(pellet_ray, targets, profile.max_range, wall_distance)
                    .map_err(CombatError::Hitscan)?
            {
                if let Some(existing) = impacts
                    .iter_mut()
                    .find(|impact| impact.hit.target_id == hit.target_id)
                {
                    existing.damage = existing.damage.saturating_add(profile.damage);
                    if hit.distance < existing.hit.distance {
                        existing.hit = hit;
                    }
                } else {
                    impacts.push(ShotImpact {
                        hit,
                        damage: profile.damage,
                    });
                }
            }
        }
        impacts.sort_by(|left, right| left.hit.distance.total_cmp(&right.hit.distance));
    }

    let impact = impacts.first().copied();
    *weapon = next_weapon;
    Ok(CombatFrame {
        weapon: weapon_frame,
        impact,
        impacts,
    })
}

impl core::fmt::Display for CombatError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::InvalidProfile => {
                f.write_str("combat profile needs a finite positive range and non-zero damage")
            }
            Self::InvalidSpreadMultiplier => {
                f.write_str("spread multiplier must be finite and non-negative")
            }
            Self::InvalidMuzzlePosition => {
                f.write_str("visual tracer muzzle position must be finite")
            }
            Self::Weapon(error) => write!(f, "weapon update failed: {error}"),
            Self::Hitscan(error) => write!(f, "hitscan resolution failed: {error}"),
        }
    }
}

impl std::error::Error for CombatError {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ray::Vec3;
    use crate::weapon::{AK47_GAMEPLAY_PROFILE, SAIGA12_GAMEPLAY_PROFILE};

    const STEP: f32 = 1.0 / 120.0;
    const PROFILE: CombatProfile = CombatProfile {
        max_range: 10.0,
        damage: 18,
    };

    fn weapon() -> WeaponState {
        WeaponState::new(AK47_GAMEPLAY_PROFILE, 3, 30).unwrap()
    }

    fn aim() -> AimRay {
        AimRay {
            origin: Vec3::new(0.0, 0.0, 0.8),
            direction: Vec3::new(0.0, 1.0, 0.0),
        }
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
    fn invalid_spread_multiplier_does_not_advance_weapon_state() {
        let mut gun = weapon();
        let before = gun;
        assert_eq!(
            advance_combat_with_spread_multiplier(
                &mut gun,
                STEP,
                WeaponInput { trigger_held: true },
                aim(),
                &[target(7, 3.0)],
                None,
                PROFILE,
                f32::NAN,
            ),
            Err(CombatError::InvalidSpreadMultiplier)
        );
        assert_eq!(gun, before);
    }

    #[test]
    fn fired_round_resolves_target_and_emits_damage_event() {
        let mut gun = weapon();
        let frame = advance_combat(
            &mut gun,
            STEP,
            WeaponInput { trigger_held: true },
            aim(),
            &[target(7, 3.0)],
            None,
            PROFILE,
        )
        .unwrap();

        assert!(frame.weapon.shot.is_some());
        let impact = frame.impact.unwrap();
        assert_eq!(impact.hit.target_id, 7);
        assert_eq!(impact.damage, 18);
        assert_eq!(gun.magazine(), 2);
    }

    #[test]
    fn saiga12_pellets_aggregate_damage_on_a_centered_target() {
        let mut gun = WeaponState::new(SAIGA12_GAMEPLAY_PROFILE, 8, 40).unwrap();
        let profile = CombatProfile {
            max_range: 10.0,
            damage: 5,
        };
        let frame = advance_combat(
            &mut gun,
            STEP,
            WeaponInput { trigger_held: true },
            aim(),
            &[target(11, 3.0)],
            None,
            profile,
        )
        .unwrap();

        assert_eq!(frame.weapon.shot.unwrap().pellet_count, 8);
        assert_eq!(frame.impacts.len(), 1);
        assert_eq!(frame.impacts[0].hit.target_id, 11);
        assert_eq!(frame.impacts[0].damage, 40);
        assert_eq!(frame.impact.unwrap().damage, 40);
    }

    #[test]
    fn valid_miss_consumes_ammunition_without_emitting_damage() {
        let mut gun = weapon();
        let frame = advance_combat(
            &mut gun,
            STEP,
            WeaponInput { trigger_held: true },
            aim(),
            &[target(7, 3.0)],
            Some(2.0),
            PROFILE,
        )
        .unwrap();

        assert!(frame.weapon.shot.is_some());
        assert!(frame.impact.is_none());
        assert_eq!(gun.magazine(), 2);
    }

    #[test]
    fn range_limit_is_applied_to_a_valid_shot() {
        let mut gun = weapon();
        let short_range = CombatProfile {
            max_range: 2.0,
            ..PROFILE
        };
        let frame = advance_combat(
            &mut gun,
            STEP,
            WeaponInput { trigger_held: true },
            aim(),
            &[target(7, 3.0)],
            None,
            short_range,
        )
        .unwrap();

        assert!(frame.weapon.shot.is_some());
        assert!(frame.impact.is_none());
        assert_eq!(gun.magazine(), 2);
    }

    #[test]
    fn cooldown_step_does_not_create_a_second_impact() {
        let mut gun = weapon();
        let first = advance_combat(
            &mut gun,
            STEP,
            WeaponInput { trigger_held: true },
            aim(),
            &[target(7, 3.0)],
            None,
            PROFILE,
        )
        .unwrap();
        let second = advance_combat(
            &mut gun,
            STEP,
            WeaponInput { trigger_held: true },
            aim(),
            &[target(7, 3.0)],
            None,
            PROFILE,
        )
        .unwrap();

        assert!(first.impact.is_some());
        assert!(second.weapon.shot.is_none());
        assert!(second.impact.is_none());
        assert_eq!(gun.magazine(), 2);
    }

    #[test]
    fn malformed_hit_query_rolls_back_weapon_and_ammo_state() {
        let mut gun = weapon();
        let before = gun;
        let invalid_ray = AimRay {
            origin: Vec3::default(),
            direction: Vec3::default(),
        };

        let result = advance_combat(
            &mut gun,
            STEP,
            WeaponInput { trigger_held: true },
            invalid_ray,
            &[target(7, 3.0)],
            None,
            PROFILE,
        );

        assert_eq!(
            result,
            Err(CombatError::Hitscan(HitscanError::ZeroDirection))
        );
        assert_eq!(gun, before);
    }

    #[test]
    fn no_shot_does_not_require_a_valid_aim_snapshot() {
        let mut gun = weapon();
        let frame = advance_combat(
            &mut gun,
            STEP,
            WeaponInput::default(),
            AimRay {
                origin: Vec3::default(),
                direction: Vec3::default(),
            },
            &[],
            None,
            PROFILE,
        )
        .unwrap();

        assert!(frame.weapon.shot.is_none());
        assert!(frame.impact.is_none());
        assert_eq!(gun.magazine(), 3);
    }

    #[test]
    fn invalid_combat_profile_does_not_advance_weapon_state() {
        let mut gun = weapon();
        let before = gun;
        let invalid = CombatProfile {
            max_range: f32::INFINITY,
            damage: 0,
        };

        assert_eq!(
            advance_combat(
                &mut gun,
                STEP,
                WeaponInput { trigger_held: true },
                aim(),
                &[target(7, 3.0)],
                None,
                invalid,
            ),
            Err(CombatError::InvalidProfile)
        );
        assert_eq!(gun, before);
    }

    #[test]
    fn invalid_delta_does_not_mutate_weapon_state() {
        let mut gun = weapon();
        let before = gun;
        assert!(matches!(
            advance_combat(
                &mut gun,
                0.0,
                WeaponInput { trigger_held: true },
                aim(),
                &[target(7, 3.0)],
                None,
                PROFILE,
            ),
            Err(CombatError::Weapon(WeaponError::InvalidDelta))
        ));
        assert_eq!(gun, before);
    }
}
