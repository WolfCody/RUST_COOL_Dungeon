// SPDX-License-Identifier: GPL-3.0-or-later
//! Wolf Haven bottle transactions and the Howling Wolf's 3D darts game.
//! The campaign owns stacks and coins; the scene holds a round only while open.

use dungeon_core::surface_town::{surface_car_row, WIDTH};
use dungeon_fps::runtime::FpsRuntime;
use jni::{
    objects::{JClass, JFloatArray},
    sys::{jboolean, jfloat, jint},
    JNIEnv,
};

fn bottle(strength: i32) -> Option<(i32, i32)> {
    match strength {
        1 => Some((10, 35 * 120)),
        2 => Some((20, 25 * 120)),
        _ => None,
    }
}

// The campaign applies this balance only after Item.collect has succeeded.
// No input from the current effect: buying and drinking are independent.
fn purchase_balance(strength: i32, gold: i32, stored: i32) -> i32 {
    let Some((price, _)) = bottle(strength) else {
        return -1;
    };
    if gold < price || !(0..i32::MAX).contains(&stored) {
        return -1;
    }
    gold - price
}

const MAX_STACK_TICKS: i32 = 70 * 120;

fn stack_drink(incoming: i32, strength: i32, ticks: i32) -> i32 {
    let Some((_, dose)) = bottle(incoming) else {
        return 0;
    };
    let cap = i32::from(FpsRuntime::MAX_TAVERN_IMPAIRMENT);
    if ticks == 0 {
        return (incoming << 16) | dose;
    }
    if !(1..=cap).contains(&strength) || !(1..=MAX_STACK_TICKS).contains(&ticks) {
        return 0;
    }
    let level = (strength + incoming).min(cap);
    let duration = (ticks + dose / 2).min(MAX_STACK_TICKS);
    if level == strength && duration == ticks {
        0
    } else {
        (level << 16) | duration
    }
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_items_TavernBottle_nativeStackDrink(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    incoming: jint,
    strength: jint,
    ticks: jint,
) -> jint {
    stack_drink(incoming, strength, ticks)
}

fn drink_duration(strength: i32, remaining: i32) -> i32 {
    if remaining == 0 {
        bottle(strength).map_or(0, |(_, ticks)| ticks)
    } else {
        0
    }
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_items_TavernBottle_nativePrice(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    strength: jint,
) -> jint {
    bottle(strength).map_or(-1, |(price, _)| price)
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_items_TavernBottle_nativeBalance(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    strength: jint,
    gold: jint,
    stored: jint,
) -> jint {
    purchase_balance(strength, gold, stored)
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_items_TavernBottle_nativeDrinkTicks(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    strength: jint,
    remaining: jint,
) -> jint {
    drink_duration(strength, remaining)
}

fn remaining_ticks(strength: i32, ticks: i32, steps: i32) -> i32 {
    let maximum = if (1..=i32::from(FpsRuntime::MAX_TAVERN_IMPAIRMENT)).contains(&strength) {
        MAX_STACK_TICKS
    } else {
        0
    };
    (ticks.clamp(0, maximum) - steps.clamp(0, MAX_STACK_TICKS)).max(0)
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_items_TavernBottle_nativeRemaining(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    strength: jint,
    ticks: jint,
    steps: jint,
) -> jint {
    remaining_ticks(strength, ticks, steps)
}

pub(crate) fn at_board(width: i32, height: i32, player: i32, wall: i32) -> bool {
    if surface_car_row(width as usize, height as usize).is_none() {
        return false;
    }
    // The board hangs on the south wall at x=18, one row further south in
    // expanded taverns. Only the player looking out from inside can play.
    let width = WIDTH as i32;
    (wall == 16 * width + 18 || wall == 17 * width + 18) && player == wall - width
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_scenes_TavernDarts_nativeAtBoard(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    width: jint,
    height: jint,
    player: jint,
    wall: jint,
) -> jboolean {
    at_board(width, height, player, wall) as jboolean
}

const SECTORS: [u8; 20] = [
    20, 1, 18, 4, 13, 6, 10, 15, 2, 17, 3, 19, 7, 16, 8, 11, 14, 9, 12, 5,
];
// Fractions of the outer double, using the board in world_mesh.rs.
const RADII: [f32; 6] = [
    0.025 / 0.35,
    0.055 / 0.35,
    0.17 / 0.35,
    0.20 / 0.35,
    0.32 / 0.35,
    1.0,
];

fn score(x: f32, y: f32) -> u8 {
    let r = x.hypot(y);
    if !r.is_finite() || r > RADII[5] {
        return 0;
    }
    if r <= RADII[0] {
        return 50;
    }
    if r <= RADII[1] {
        return 25;
    }
    let clockwise = x.atan2(y) / std::f32::consts::TAU;
    let index = ((clockwise * 20.0).round() as i32).rem_euclid(20) as usize;
    let multiplier = if (RADII[2]..=RADII[3]).contains(&r) {
        3
    } else if r >= RADII[4] {
        2
    } else {
        1
    };
    SECTORS[index] * multiplier
}

// A bounded modal state: phase, streak, total gold, last score,
// sight X/Y, shot target X/Y, phase time, 3D flight XYZ, roll, gold event,
// then immutable sector/ring data. Only phase 2 → result can emit gold.
const FRAME: usize = 41;
const FLIGHT: f32 = 0.43;
const SWEEP_PERIOD: f32 = 1.6;
const BULL: f32 = 0.031;
fn advance(state: &mut [f32; FRAME], dt: f32, press: bool) {
    state[13] = 0.0;
    if !dt.is_finite() || dt < 0.0 || state[..13].iter().any(|v| !v.is_finite()) {
        return;
    }
    let delta = dt.min(0.1);
    let phase = state[0] as u8;
    if !matches!(phase, 0..=4) || !(0.0..=7.0).contains(&state[1]) {
        return;
    }
    if press {
        match phase {
            0 => {
                state[0] = 1.0;
                state[8] = 0.0;
                state[5] = 1.12;
                return;
            }
            1 => {
                state[0] = 2.0;
                state[6] = state[4];
                state[7] = state[5];
                state[8] = 0.0;
                state[9..13].copy_from_slice(&[0.58, -0.65, 2.2, 0.0]);
                return;
            }
            3 => {
                state[0] = 0.0;
                state[8] = 0.0;
                state[4] = -1.12;
                state[5] = 0.0;
                return;
            }
            // At seven bulls the set is over until the player leaves.
            _ => {}
        }
    }
    match phase {
        0 | 1 => {
            state[8] = (state[8] + delta).rem_euclid(SWEEP_PERIOD);
            let speed = std::f32::consts::TAU / SWEEP_PERIOD;
            let sweep = 1.12 * (state[8] * speed).cos();
            if phase == 0 {
                state[4] = -sweep;
            } else {
                state[5] = sweep;
            }
        }
        2 => {
            state[8] = (state[8] + delta).min(FLIGHT);
            let t = state[8] / FLIGHT;
            state[9] = 0.58 + (state[6] - 0.58) * t;
            state[10] = -0.65 + (state[7] + 0.65) * t + 0.58 * t * (1.0 - t);
            // Misses embed in the rim or the wooden mounting plate, not in air.
            let impact_radius = state[6].hypot(state[7]);
            let depth = if impact_radius <= 1.0 {
                0.025
            } else if impact_radius <= 1.2 {
                -0.015
            } else {
                -0.072
            };
            state[11] = 2.2 * (1.0 - t) + depth;
            state[12] = t * 900.0;
            if state[8] >= FLIGHT {
                state[3] = f32::from(score(state[6], state[7]));
                if state[6].hypot(state[7]) <= BULL && state[1] < 7.0 {
                    let gold = 1u8 << state[1] as u32;
                    state[13] = f32::from(gold);
                    state[2] += state[13];
                    state[1] += 1.0;
                } else {
                    state[1] = 0.0;
                }
                state[0] = if state[1] == 7.0 { 4.0 } else { 3.0 };
            }
        }
        _ => {}
    }
    for (dst, value) in state[14..34].iter_mut().zip(SECTORS) {
        *dst = f32::from(value);
    }
    state[34..40].copy_from_slice(&RADII);
    state[40] = BULL;
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_scenes_TavernDarts_nativeAdvance(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    output: JFloatArray<'_>,
    seconds: jfloat,
    press: jboolean,
) {
    let mut frame = [0.0; FRAME];
    if env.get_array_length(&output).ok() == Some(FRAME as i32)
        && env.get_float_array_region(&output, 0, &mut frame).is_ok()
    {
        advance(&mut frame, seconds, press != 0);
        let _ = env.set_float_array_region(&output, 0, &frame);
    }
}

/// High word: die face, low word: new balance. Zero rejects without a debit.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_actors_mobs_npcs_TownServices_nativeDice(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    seed: i64,
    round: i64,
    gold: jint,
    choice: jint,
) -> i64 {
    dungeon_core::surface_town::dice_round(seed, round, gold, choice)
        .map_or(0, |(face, balance)| {
            (i64::from(face) << 32) | i64::from(balance)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buying_reserve_bottles_does_not_overwrite_an_active_drink() {
        let active = drink_duration(1, 0);
        assert_eq!(active, 4200);
        let mut gold = 50;
        for stored in 0..2 {
            gold = purchase_balance(2, gold, stored);
            assert_eq!(drink_duration(2, active), 0);
        }
        assert_eq!(gold, 10);
        assert_eq!(purchase_balance(2, gold, 2), -1);
        assert_eq!(purchase_balance(1, gold, 0), 0);
        assert_eq!(purchase_balance(1, gold, i32::MAX), -1);
        assert_eq!(purchase_balance(0, gold, 0), -1);
        assert_eq!(drink_duration(2, 0), 3000);
        assert_eq!(drink_duration(3, 0), 0);
        assert_eq!(remaining_ticks(2, 99999, 0), MAX_STACK_TICKS);
        assert_eq!(remaining_ticks(1, 28, 100), 0);
        assert_eq!(remaining_ticks(1, 4, 8), 0);
        assert_eq!(remaining_ticks(0, 42, 0), 0);
    }

    #[test]
    fn drinks_stack_strength_and_duration_without_spending_a_dose_at_both_caps() {
        let ale = stack_drink(1, 0, 0);
        assert_eq!((ale >> 16, ale & 0xffff), (1, 4200));
        let mixed = stack_drink(2, ale >> 16, (ale & 0xffff) - 120);
        assert_eq!((mixed >> 16, mixed & 0xffff), (3, 5580));
        let same = stack_drink(2, 2, 3000);
        assert_eq!((same >> 16, same & 0xffff), (4, 4500));
        assert_eq!(
            stack_drink(1, 4, MAX_STACK_TICKS - 1),
            (4 << 16) | MAX_STACK_TICKS
        );
        assert_eq!(stack_drink(2, 4, MAX_STACK_TICKS), 0);
        assert_eq!(stack_drink(7, 0, 0), 0);
        assert_eq!(remaining_ticks(4, 8400, 120), 8280);
    }

    #[test]
    fn board_only_from_tavern_interior_and_known_maps() {
        use dungeon_core::surface_town::{HEIGHT, LEGACY_HEIGHT, LEGACY_INN_HEIGHT};
        for height in [LEGACY_HEIGHT, LEGACY_INN_HEIGHT, HEIGHT] {
            let height = height as i32;
            for row in [16, 17] {
                let wall = row * 25 + 18;
                assert!(at_board(25, height, wall - 25, wall));
                assert!(!at_board(25, height, wall + 25, wall));
                assert!(!at_board(25, height, wall - 24, wall + 1));
                assert!(!at_board(23, height, wall - 25, wall));
            }
        }
        assert!(!at_board(25, 37, 418, 443));
    }

    #[test]
    fn board_rings_sector_order_and_misses() {
        assert_eq!(score(0.0, 0.0), 50);
        assert_eq!(score(0.1, 0.0), 25);
        assert_eq!(score(0.0, 0.5), 60);
        assert_eq!(score(0.0, -0.95), 6);
        assert_eq!(score(0.25, 0.0), 6);
        assert_eq!(score(-0.25, 0.0), 11);
        assert_eq!(score(0.8, 0.8), 0);
        assert_eq!(score(f32::NAN, 0.0), 0);
    }

    fn launch(frame: &mut [f32; FRAME], x: f32, y: f32) {
        frame[4] = x;
        advance(frame, 0.0, true);
        assert_eq!(frame[0], 1.0);
        frame[5] = y;
        advance(frame, 0.0, true);
        assert_eq!(frame[0], 2.0);
        assert_eq!(frame[13], 0.0);
    }

    fn finish(frame: &mut [f32; FRAME]) -> f32 {
        for _ in 0..4 {
            advance(frame, 0.1, true);
            assert_eq!(frame[13], 0.0);
        }
        advance(frame, 0.1, false);
        frame[13]
    }

    #[test]
    fn flight_credits_once_and_seven_bulls_end_the_set() {
        let mut frame = [0.0; FRAME];
        for i in 0..7 {
            launch(&mut frame, 0.0, 0.0);
            assert_eq!(finish(&mut frame), f32::from(1u8 << i));
            assert_eq!(frame[1], (i + 1) as f32);
            advance(&mut frame, 0.1, true);
            assert_eq!(frame[13], 0.0);
        }
        assert_eq!(frame[0], 4.0);
        assert_eq!(frame[2], 127.0);
        assert_eq!(frame[11], 0.025);
        advance(&mut frame, 1.0, true);
        assert_eq!(frame[2], 127.0);
    }

    #[test]
    fn displayed_sights_can_hit_a_bull_at_common_fixed_frame_rates() {
        for hz in [20, 24, 25, 30, 45, 50, 60, 90, 100, 120, 144] {
            let mut frame = [0.0; FRAME];
            let dt = 1.0 / hz as f32;
            advance(&mut frame, 0.0, false);
            for axis in 4..=5 {
                for _ in 0..hz * 2 {
                    if frame[axis].abs() <= BULL * 0.707 {
                        break;
                    }
                    advance(&mut frame, dt, false);
                }
                assert!(frame[axis].abs() <= BULL * 0.707, "{hz}Hz axis {axis}");
                advance(&mut frame, 0.0, true);
            }
            assert_eq!(finish(&mut frame), 1.0, "{hz}Hz");
        }
    }

    #[test]
    fn outer_part_of_regular_bull_resets_reward_and_keeps_score() {
        let mut frame = [0.0; FRAME];
        launch(&mut frame, 0.0, 0.0);
        assert_eq!(finish(&mut frame), 1.0);
        advance(&mut frame, 0.0, true);
        launch(&mut frame, BULL * 2.0, 0.0);
        assert_eq!(finish(&mut frame), 0.0);
        assert_eq!(frame[1], 0.0);
        assert_eq!(frame[3], 50.0);
        advance(&mut frame, 0.0, true);
        launch(&mut frame, 0.0, 0.0);
        assert_eq!(finish(&mut frame), 1.0);
    }
}
