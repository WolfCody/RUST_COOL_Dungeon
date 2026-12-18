// SPDX-License-Identifier: GPL-3.0-or-later
//! Cleared boss exits double as optional waygates until the Amulet is obtained.
//! Never infer victory from the arena being unlocked: that is also true before aggro.
use super::*;

fn destination(depth: i32, branch: i32, flags: i32, anchor: i32, sealed: bool) -> i32 {
    if sealed || branch != 0 {
        return -1;
    }
    let boss = if depth == 0 { anchor } else { depth };
    if !matches!(boss, 5 | 10 | 15 | 20) || flags & (1 << (boss / 5 - 1)) == 0 {
        return -1;
    }
    if depth == 0 {
        boss
    } else {
        0
    }
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeWaygate(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    depth: jint,
    branch: jint,
    flags: jint,
    anchor: jint,
    sealed: jboolean,
) -> jint {
    destination(depth, branch, flags, anchor, sealed != 0)
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeGateFx(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    x: jfloat,
    y: jfloat,
    z: jfloat,
    time: jfloat,
    out: JFloatArray<'_>,
) -> jint {
    let mut data = [0.; dungeon_render::moon_fx::GATE_FLOATS];
    let len = dungeon_render::moon_fx::gate([x, y, z], time, &mut data);
    if len > 0
        && env.get_array_length(&out).ok() == Some(data.len() as i32)
        && env.set_float_array_region(&out, 0, &data[..len]).is_ok()
    {
        len as jint
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_completed_arenas_link_and_amulet_closes_both_ends() {
        for d in [5, 10, 15, 20] {
            let bit = 1 << (d / 5 - 1);
            assert_eq!(destination(d, 0, bit, 0, false), 0);
            assert_eq!(destination(d, 0, !bit, d, false), -1);
            assert_eq!(destination(0, 0, bit, d, false), d);
            assert_eq!(destination(d, 0, bit, 0, true), -1);
            assert_eq!(destination(0, 0, bit, d, true), -1);
            assert_eq!(destination(d, 1, bit, d, false), -1);
        }
        for d in [i32::MIN, -1, 0, 1, 6, 25, 26, i32::MAX] {
            assert_eq!(destination(d, 0, 15, 0, false), -1);
            assert_eq!(destination(0, 0, 15, d, false), -1);
        }
    }
}
