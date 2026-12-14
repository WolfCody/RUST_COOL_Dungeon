// SPDX-License-Identifier: GPL-3.0-or-later
//! Wolf Haven bottle transactions and the Howling Wolf's three-dart game.
//! The campaign owns stacks and coins; the scene holds a round only while open.

use dungeon_core::surface_town::{surface_car_row, WIDTH};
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
    let maximum = drink_duration(strength, 0);
    (ticks.clamp(0, maximum) - steps.clamp(0, 8)).max(0)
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

fn at_board(width: i32, height: i32, player: i32, wall: i32) -> bool {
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

// Private, transient scene buffer. 0 phase (horizontal, vertical, complete),
// 1 number thrown, 2 total, 3 last score, 4..6 sight, 6..12 impacts, 12 time,
// 13..33 sector labels, 33..39 ring radii. No campaign rewards or state.
const FRAME: usize = 39;
fn advance(state: &mut [f32; FRAME], dt: f32, press: bool) {
    if !dt.is_finite() || dt < 0.0 || state[..13].iter().any(|v| !v.is_finite()) {
        return;
    }
    let thrown = state[1] as usize;
    if thrown >= 3 {
        if !press {
            return;
        }
        state[..13].fill(0.0);
    } else if press {
        // Sample the last displayed sight, not a future frame after a long tap.
        state[12] = 0.0;
        if state[0] == 0.0 {
            state[0] = 1.0;
        } else {
            let hit = score(state[4], state[5]);
            state[6 + 2 * thrown] = state[4];
            state[7 + 2 * thrown] = state[5];
            state[3] = f32::from(hit);
            state[2] += state[3];
            state[1] += 1.0;
            if thrown == 2 {
                state[0] = 2.0;
                return;
            }
            state[0] = 0.0;
        }
    }
    state[12] = (state[12] + dt.min(0.1)).rem_euclid(2.0);
    let sweep = (state[12] * std::f32::consts::PI).cos() * 1.06;
    if state[0] == 0.0 {
        state[4] = -sweep;
        state[5] = 0.0;
    } else {
        state[5] = sweep;
    }
    for (dst, value) in state[13..33].iter_mut().zip(SECTORS) {
        *dst = f32::from(value);
    }
    state[33..].copy_from_slice(&RADII);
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
        assert_eq!(remaining_ticks(2, 99999, 0), 3000);
        assert_eq!(remaining_ticks(1, 28, 100), 20);
        assert_eq!(remaining_ticks(1, 4, 8), 0);
        assert_eq!(remaining_ticks(0, 42, 0), 0);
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

    #[test]
    fn three_throws_lock_each_axis_and_restart_without_carrying_hits() {
        for hz in [60, 90, 120] {
            let mut frame = [0.0; FRAME];
            for n in 1..=3 {
                for _ in 0..hz / 2 {
                    advance(&mut frame, 1.0 / hz as f32, false);
                }
                advance(&mut frame, 0.0, true);
                assert_eq!(frame[0], 1.0);
                let locked = frame[4];
                for _ in 0..hz / 2 {
                    advance(&mut frame, 1.0 / hz as f32, false);
                }
                assert_eq!(frame[4], locked);
                advance(&mut frame, 0.0, true);
                assert_eq!(frame[2], 50.0 * n as f32);
            }
            assert_eq!(frame[0], 2.0);
            let done = frame;
            advance(&mut frame, 0.02, false);
            assert_eq!(done, frame);
            advance(&mut frame, 0.0, true);
            assert_eq!(&frame[..4], &[0.0; 4]);
        }
    }
}
