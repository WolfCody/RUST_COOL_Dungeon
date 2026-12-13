//! Deterministic generation rules extracted from the legacy RegularLevel.
//!
//! Random values are supplied by adapters so Java RNG call order remains explicit.
//! These rules operate on logical cells and do not depend on rendering/platform APIs.

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct RegularRoomCounts {
    pub standard: usize,
    pub special: usize,
    pub secret: usize,
}

pub fn regular_room_counts(
    standard: usize,
    special: usize,
    secret: usize,
    large: bool,
    secret_feeling: bool,
) -> RegularRoomCounts {
    let standard = if large {
        standard.saturating_mul(3).saturating_add(1) / 2
    } else {
        standard
    };
    RegularRoomCounts {
        standard,
        special: special.saturating_add(usize::from(large)),
        secret: secret.saturating_add(usize::from(secret_feeling)),
    }
}

/// The callback is invoked exactly once only when depth is greater than one.
pub fn regular_mob_limit(
    depth: i32,
    amulet_obtained: bool,
    large: bool,
    random_roll: impl FnOnce() -> i32,
) -> i32 {
    if depth <= 1 {
        return if amulet_obtained { 10 } else { 0 };
    }
    let mobs = 3 + depth % 5 + random_roll();
    if large {
        ((mobs as f32) * 1.33_f32).ceil() as i32
    } else {
        mobs
    }
}

/// weighted_roll is the selected index from Random.chances([6, 3, 1]).
pub fn regular_item_drop_count(large: bool, weighted_roll: usize) -> Option<usize> {
    if weighted_roll > 2 {
        return None;
    }
    Some(3 + weighted_roll + if large { 2 } else { 0 })
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct MobSpawnCandidate {
    pub occupied: bool,
    pub in_entrance_fov: bool,
    pub reachable_from_entrance: bool,
    pub passable: bool,
    pub solid: bool,
    pub room_accepts_character: bool,
    pub at_exit: bool,
    pub has_trap: bool,
    pub has_plant: bool,
    pub large_actor: bool,
    pub open_space: bool,
}

/// Mirrors the rejection conditions in RegularLevel.createMobs.
pub fn mob_spawn_cell_allowed(candidate: MobSpawnCandidate) -> bool {
    !candidate.occupied
        && !candidate.in_entrance_fov
        && !candidate.reachable_from_entrance
        && candidate.passable
        && !candidate.solid
        && candidate.room_accepts_character
        && !candidate.at_exit
        && !candidate.has_trap
        && !candidate.has_plant
        && (!candidate.large_actor || candidate.open_space)
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct RespawnCandidate {
    pub in_hero_fov: bool,
    pub occupied: bool,
    pub passable: bool,
    pub solid: bool,
    pub large_actor: bool,
    pub open_space: bool,
    pub room_accepts_character: bool,
    pub at_exit: bool,
}

pub fn respawn_cell_allowed(candidate: RespawnCandidate) -> bool {
    !candidate.in_hero_fov
        && !candidate.occupied
        && candidate.passable
        && !candidate.solid
        && (!candidate.large_actor || candidate.open_space)
        && candidate.room_accepts_character
        && !candidate.at_exit
}

pub fn destination_cell_allowed(passable: bool, large_actor: bool, open_space: bool) -> bool {
    passable && (!large_actor || open_space)
}

/// Java performs integer depth / 2 before converting to float.
pub fn dried_rose_petals_needed(depth: i32, already_dropped: i32) -> i32 {
    let floor_target = depth / 2;
    (((floor_target - already_dropped) as f32) / 3.0_f32).ceil() as i32
}

/// CounterBuff persists a float, including fractional counts in older saves.
/// Preserve the Java cast after addition and the strict greater-than threshold.
pub fn cached_rations_target_floor(dropped_count: f32) -> i32 {
    ((2.0 + dropped_count) as i32).wrapping_add(i32::from(dropped_count > 4.0))
}

pub fn cached_rations_drop_cap(talent_points: i32) -> i32 {
    2 + 2 * talent_points
}

/// Eligibility is independent of the random drop-cell sampling.
pub fn cached_rations_due(depth: i32, dropped_count: f32, talent_points: i32) -> bool {
    depth >= cached_rations_target_floor(dropped_count)
        && dropped_count < cached_rations_drop_cap(talent_points) as f32
}

/// Reproduces Java Math.round(float) as floor(value + 0.5).
pub fn region_lore_target_floor(
    region: i32,
    pages_found: usize,
    total_pages: usize,
) -> Option<i32> {
    if total_pages == 0 {
        return None;
    }
    let completion = pages_found as f32 / total_pages as f32;
    let rounded_progress = (3.0_f32 * completion + 0.5_f32).floor() as i32;
    Some(5 * (region - 1) + 1 + rounded_progress)
}

pub fn guide_page_drop_chance(depth: i32) -> f32 {
    0.25_f32 * (depth - 1) as f32
}

pub fn extra_spyglass_loot_count(random_float: f32, extra_loot_chance: f32) -> i32 {
    (random_float + extra_loot_chance).trunc() as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn room_counts_apply_large_and_secret_adjustments_independently() {
        assert_eq!(
            regular_room_counts(5, 2, 3, true, true),
            RegularRoomCounts {
                standard: 8,
                special: 3,
                secret: 4,
            }
        );
        assert_eq!(
            regular_room_counts(5, 2, 3, false, false),
            RegularRoomCounts {
                standard: 5,
                special: 2,
                secret: 3,
            }
        );
    }

    #[test]
    fn mob_limit_keeps_first_floor_rng_boundary() {
        let mut draws = 0;
        assert_eq!(
            regular_mob_limit(1, false, true, || {
                draws += 1;
                2
            }),
            0
        );
        assert_eq!(
            regular_mob_limit(1, true, false, || {
                draws += 1;
                2
            }),
            10
        );
        assert_eq!(draws, 0);
        assert_eq!(
            regular_mob_limit(7, false, false, || {
                draws += 1;
                2
            }),
            7
        );
        assert_eq!(draws, 1);
    }

    #[test]
    fn large_floor_mob_limit_uses_legacy_float_ceil() {
        assert_eq!(regular_mob_limit(7, false, true, || 2), 10);
        assert_eq!(regular_mob_limit(8, false, true, || 0), 8);
    }

    #[test]
    fn weighted_item_count_and_large_floor_bonus_are_preserved() {
        assert_eq!(regular_item_drop_count(false, 0), Some(3));
        assert_eq!(regular_item_drop_count(false, 1), Some(4));
        assert_eq!(regular_item_drop_count(false, 2), Some(5));
        assert_eq!(regular_item_drop_count(true, 2), Some(7));
        assert_eq!(regular_item_drop_count(false, 3), None);
    }

    #[test]
    fn mob_spawn_predicate_rejects_every_forbidden_condition() {
        let valid = MobSpawnCandidate {
            passable: true,
            room_accepts_character: true,
            ..Default::default()
        };
        assert!(mob_spawn_cell_allowed(valid));
        let rejected = [
            MobSpawnCandidate {
                occupied: true,
                ..valid
            },
            MobSpawnCandidate {
                in_entrance_fov: true,
                ..valid
            },
            MobSpawnCandidate {
                reachable_from_entrance: true,
                ..valid
            },
            MobSpawnCandidate {
                passable: false,
                ..valid
            },
            MobSpawnCandidate {
                solid: true,
                ..valid
            },
            MobSpawnCandidate {
                room_accepts_character: false,
                ..valid
            },
            MobSpawnCandidate {
                at_exit: true,
                ..valid
            },
            MobSpawnCandidate {
                has_trap: true,
                ..valid
            },
            MobSpawnCandidate {
                has_plant: true,
                ..valid
            },
            MobSpawnCandidate {
                large_actor: true,
                open_space: false,
                ..valid
            },
        ];
        assert!(rejected
            .into_iter()
            .all(|candidate| !mob_spawn_cell_allowed(candidate)));
        assert!(mob_spawn_cell_allowed(MobSpawnCandidate {
            large_actor: true,
            open_space: true,
            ..valid
        }));
    }

    #[test]
    fn respawn_and_destination_predicates_remain_distinct() {
        let valid = RespawnCandidate {
            passable: true,
            room_accepts_character: true,
            ..Default::default()
        };
        assert!(respawn_cell_allowed(valid));
        assert!(!respawn_cell_allowed(RespawnCandidate {
            in_hero_fov: true,
            ..valid
        }));
        assert!(!respawn_cell_allowed(RespawnCandidate {
            occupied: true,
            ..valid
        }));
        assert!(destination_cell_allowed(true, true, true));
        assert!(!destination_cell_allowed(true, true, false));
        assert!(destination_cell_allowed(true, false, false));
        assert!(!destination_cell_allowed(false, false, true));
    }

    #[test]
    fn rose_petals_keep_integer_depth_halving() {
        assert_eq!(dried_rose_petals_needed(5, 0), 1);
        assert_eq!(dried_rose_petals_needed(10, 0), 2);
        assert_eq!(dried_rose_petals_needed(10, 2), 1);
        assert_eq!(dried_rose_petals_needed(20, 1), 3);
    }

    #[test]
    fn cached_rations_preserve_legacy_schedule_and_cap() {
        assert_eq!(cached_rations_target_floor(0.0), 2);
        assert_eq!(cached_rations_target_floor(4.0), 6);
        assert_eq!(cached_rations_target_floor(4.5), 7);
        assert_eq!(cached_rations_target_floor(5.0), 8);
        assert!(!cached_rations_due(6, 4.5, 2));
        assert!(cached_rations_due(7, 4.5, 2));
        assert!(!cached_rations_due(10, 6.0, 2));
        assert!(!cached_rations_due(10, f32::NAN, 2));
        assert_eq!(cached_rations_drop_cap(1), 4);
        assert_eq!(cached_rations_drop_cap(2), 6);
    }

    #[test]
    fn lore_target_floor_matches_java_rounding_and_region_offset() {
        assert_eq!(region_lore_target_floor(1, 0, 3), Some(1));
        assert_eq!(region_lore_target_floor(1, 1, 3), Some(2));
        assert_eq!(region_lore_target_floor(1, 2, 3), Some(3));
        assert_eq!(region_lore_target_floor(2, 3, 3), Some(9));
        assert_eq!(region_lore_target_floor(1, 0, 0), None);
    }

    #[test]
    fn guide_page_chance_and_spyglass_truncation_match_legacy_rules() {
        assert_eq!(guide_page_drop_chance(1), 0.0);
        assert_eq!(guide_page_drop_chance(2), 0.25);
        assert_eq!(guide_page_drop_chance(5), 1.0);
        assert_eq!(extra_spyglass_loot_count(0.4, 0.7), 1);
        assert_eq!(extra_spyglass_loot_count(0.9, 0.7), 1);
    }
}
