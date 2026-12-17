// SPDX-License-Identifier: GPL-3.0-or-later
// Adapted from MobSpawner.java, Shaman.java and Elemental.java.
// Copyright (C) 2012-2015 Oleg Dolya
// Copyright (C) 2014-2026 Evan Debenham

//! Ordered campaign enemy rosters. Java maps stable IDs to its existing Mob
//! classes, including the publicly mutable rare-alternative table.

use crate::rng::JavaRandom;

pub const CAPACITY: usize = 9;
pub const ALT: i32 = 0x100;

#[repr(i32)]
#[derive(Clone, Copy)]
enum Mob {
    Rat = 0,
    Snake,
    Gnoll,
    Swarm,
    Crab,
    Slime,
    Skeleton,
    Thief,
    Dm100,
    Guard,
    Necromancer,
    Bat,
    Brute,
    Shaman,
    Spinner,
    Dm200,
    Ghoul,
    Elemental,
    Warlock,
    Monk,
    Golem,
    Succubus,
    Eye,
    Scorpio,
    RedShaman,
    BlueShaman,
    PurpleShaman,
    FireElemental,
    FrostElemental,
    ShockElemental,
    ChaosElemental,
}

use Mob::*;

fn base(depth: i32) -> &'static [Mob] {
    match depth {
        2 => &[Rat, Rat, Snake, Gnoll, Gnoll],
        3 => &[Rat, Snake, Gnoll, Gnoll, Gnoll, Swarm, Crab],
        4 | 5 => &[Gnoll, Swarm, Crab, Crab, Slime, Slime],
        6 => &[Skeleton, Skeleton, Skeleton, Thief, Swarm],
        7 => &[Skeleton, Skeleton, Skeleton, Thief, Dm100, Guard],
        8 => &[
            Skeleton,
            Skeleton,
            Thief,
            Dm100,
            Dm100,
            Guard,
            Guard,
            Necromancer,
        ],
        9 | 10 => &[
            Skeleton,
            Thief,
            Dm100,
            Dm100,
            Guard,
            Guard,
            Necromancer,
            Necromancer,
        ],
        11 => &[Bat, Bat, Bat, Brute, Shaman],
        12 => &[Bat, Bat, Brute, Brute, Shaman, Spinner],
        13 => &[Bat, Brute, Brute, Shaman, Shaman, Spinner, Spinner, Dm200],
        14 | 15 => &[Bat, Brute, Shaman, Shaman, Spinner, Spinner, Dm200, Dm200],
        16 => &[Ghoul, Ghoul, Ghoul, Elemental, Warlock],
        17 => &[Ghoul, Elemental, Elemental, Warlock, Monk],
        18 => &[Ghoul, Elemental, Warlock, Warlock, Monk, Monk, Golem],
        19 | 20 => &[Elemental, Warlock, Warlock, Monk, Monk, Golem, Golem, Golem],
        21 => &[Succubus, Succubus, Eye],
        22 => &[Succubus, Eye],
        23 => &[Succubus, Eye, Eye, Scorpio],
        24..=26 => &[Succubus, Eye, Eye, Scorpio, Scorpio, Scorpio],
        _ => &[Rat, Rat, Rat, Snake],
    }
}

fn variant(roll: f32, first: Mob, second: Mob, third: Mob) -> Mob {
    if roll < 0.4 {
        first
    } else if roll < 0.8 {
        second
    } else {
        third
    }
}

/// Entry IDs plus a flag recording whether the rare-alternative roll passed.
/// The adapter resolves that flag against Java's public mutable RARE_ALTS map.
/// No allocations: the maximum roster (including the extra rare spawn) is nine.
pub fn rotation(
    depth: i32,
    multiplier: f32,
    rng: &mut JavaRandom,
    out: &mut [i32; CAPACITY],
) -> usize {
    let chance = (1.0_f32 / 50.0) * multiplier;
    let mut count = 0;
    for &mob in base(depth) {
        out[count] = match mob {
            Shaman => variant(rng.next_f32(), RedShaman, BlueShaman, PurpleShaman),
            Elemental => {
                if rng.next_f32() < chance {
                    ChaosElemental
                } else {
                    variant(
                        rng.next_f32(),
                        FireElemental,
                        FrostElemental,
                        ShockElemental,
                    )
                }
            }
            _ => mob,
        } as i32;
        count += 1;
    }
    let rare = match depth {
        4 => Some(Thief),
        9 => Some(Bat),
        14 => Some(Ghoul),
        19 => Some(Succubus),
        _ => None,
    };
    if let Some(mob) = rare {
        if rng.next_f32() < 0.025 {
            out[count] = mob as i32;
            count += 1;
        }
    }
    for mob in &mut out[..count] {
        // The legacy code rolls even for mobs without an alternative.
        if rng.next_f32() < chance {
            *mob |= ALT;
        }
    }
    // Collections.shuffle(ArrayList, Random) iterates backwards, including
    // non-power-of-two nextInt rejection sampling.
    for remaining in (2..=count).rev() {
        let other = rng.next_i32_bound(remaining as i32) as usize;
        out.swap(remaining - 1, other);
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_rosters_fit_and_flags_travel_with_their_mobs() {
        for depth in -2..=30 {
            for seed in 0..512 {
                let mut out = [-1; CAPACITY];
                let n = rotation(depth, 50.0, &mut JavaRandom::new(seed), &mut out);
                assert!(n >= base(depth).len() && n <= CAPACITY);
                assert!(out[..n]
                    .iter()
                    .all(|&id| id & ALT != 0 && id & !ALT <= ChaosElemental as i32));
                assert!(out[n..].iter().all(|&id| id == -1));
            }
        }
    }

    #[test]
    fn rare_and_variant_rng_order_is_stable() {
        let mut rng = JavaRandom::new(182);
        let mut out = [0; CAPACITY];
        let n = rotation(1, 0.0, &mut rng, &mut out);
        let mut expected = JavaRandom::new(182);
        let mut ids = [Rat as i32, Rat as i32, Rat as i32, Snake as i32];
        for _ in 0..4 {
            expected.next_f32();
        }
        for remaining in (2..=4).rev() {
            ids.swap(
                remaining - 1,
                expected.next_i32_bound(remaining as i32) as usize,
            );
        }
        assert_eq!(&out[..n], &ids);
        assert_eq!(rng, expected);
    }
}
