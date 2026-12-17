// SPDX-License-Identifier: GPL-3.0-or-later

use dungeon_core::{
    caves_arena::{self, CELLS},
    patch::PatchBuffers,
    rng::JavaRandom,
};
use jni::{
    objects::{JBooleanArray, JClass, JIntArray},
    sys::{jboolean, jlong},
    JNIEnv,
};
use std::cell::RefCell;
thread_local! {static PATCH:RefCell<PatchBuffers>=RefCell::new(PatchBuffers::default());}

#[allow(unsafe_code, clippy::too_many_arguments)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_levels_CavesBossLevel_nativeBuildArena(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    seed: jlong,
    draws: jlong,
    chasm: jboolean,
    stronger: jboolean,
    terrain: JIntArray<'_>,
    route: JBooleanArray<'_>,
    flags: JIntArray<'_>,
    floors: jlong,
) -> jlong {
    let run = |cell: &RefCell<PatchBuffers>| -> Option<i64> {
        if terrain.is_null()
            || route.is_null()
            || flags.is_null()
            || env.get_array_length(&terrain).ok()? as usize != CELLS
            || env.get_array_length(&route).ok()? as usize != CELLS
            || env.get_array_length(&flags).ok()? < 40
            || env.is_same_object(&terrain, &flags).ok()?
        {
            return None;
        }
        let mut patch = cell.try_borrow_mut().ok()?;
        let mut map = [0; CELLS];
        let mut pass = [0; CELLS];
        let mut terrain_flags = [0; 40];
        env.get_int_array_region(&flags, 0, &mut terrain_flags)
            .ok()?;
        let mut rng = JavaRandom::after_draws(seed, draws.try_into().ok()?);
        caves_arena::generate(
            &mut map,
            &mut pass,
            caves_arena::ArenaConfig {
                flags: &terrain_flags,
                floors: floors as u64,
                chasm: chasm != 0,
                stronger: stronger != 0,
            },
            &mut patch,
            &mut rng,
        )?;
        env.set_boolean_array_region(&route, 0, &pass).ok()?;
        env.set_int_array_region(&terrain, 0, &map).ok()?;
        Some(rng.resume_seed())
    };
    PATCH.with(run).unwrap_or(-1)
}
