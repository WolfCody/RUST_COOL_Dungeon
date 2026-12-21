// SPDX-License-Identifier: GPL-3.0-or-later
use dungeon_core::mob_ai::{MobAlignment, TargetPolicy};
use jni::{
    objects::{JByteArray, JClass},
    sys::{jboolean, jint},
    JNIEnv,
};
use std::cell::RefCell;

thread_local! {static FACTS: RefCell<Vec<i8>> = const {RefCell::new(Vec::new())};}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_actors_mobs_MobTargets_nativeShortlist(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    team: jint,
    amok: jboolean,
    intelligent: jboolean,
    rows: JByteArray<'_>,
    size: jint,
) -> jboolean {
    let alignment = match team {
        0 => MobAlignment::Neutral,
        1 => MobAlignment::Enemy,
        2 => MobAlignment::Ally,
        _ => return 0,
    };
    if rows.is_null()
        || !(1..=1_048_576).contains(&size)
        || !matches!(env.get_array_length(&rows),Ok(n) if n>=size)
    {
        return 0;
    }
    let policy = TargetPolicy {
        alignment,
        amok: amok != 0,
        intelligent: intelligent != 0,
    };
    FACTS.with(|slot| {
        let Ok(mut facts) = slot.try_borrow_mut() else {
            return 0;
        };
        facts.resize(size as usize, 0);
        if env.get_byte_array_region(&rows, 0, &mut facts).is_err() {
            return 0;
        }
        policy.shortlist(&mut facts);
        env.set_byte_array_region(&rows, 0, &facts).is_ok() as jboolean
    })
}
