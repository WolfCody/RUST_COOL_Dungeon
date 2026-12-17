// SPDX-License-Identifier: GPL-3.0-or-later
use dungeon_core::{
    loot_deck::{self, Deck, Refill},
    rng::JavaRandom,
};
use jni::{
    objects::{JClass, JFloatArray, JIntArray},
    sys::{jboolean, jlong},
    JNIEnv,
};
use std::cell::RefCell;
#[derive(Default)]
struct Buffers {
    current: Vec<f32>,
    first: Vec<f32>,
    second: Vec<f32>,
}
thread_local! {static BUFFERS:RefCell<Buffers>=RefCell::new(Buffers::default());}

fn read(env: &JNIEnv<'_>, a: &JFloatArray<'_>, out: &mut Vec<f32>) -> Option<()> {
    if a.is_null() {
        return None;
    }
    let n = env.get_array_length(a).ok()? as usize;
    out.try_reserve(n.saturating_sub(out.len())).ok()?;
    out.resize(n, 0.0);
    if n != 0 {
        env.get_float_array_region(a, 0, out).ok()?;
    }
    Some(())
}

#[allow(unsafe_code, clippy::too_many_arguments)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_items_LootDeck_nativeDraw(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    seed: jlong,
    draws_or_drops: jlong,
    scramble: jboolean,
    current: JFloatArray<'_>,
    first: JFloatArray<'_>,
    second: JFloatArray<'_>,
    using_second: jboolean,
    refill: jboolean,
    consume: jboolean,
    allow_empty: jboolean,
    output: JIntArray<'_>,
) -> jlong {
    let run = |cell: &RefCell<Buffers>| -> Option<i64> {
        if output.is_null() || env.get_array_length(&output).ok()? < 3 {
            return None;
        }
        let mut b = cell.try_borrow_mut().ok()?;
        let Buffers {
            current: weights,
            first: a,
            second: c,
        } = &mut *b;
        read(&env, &current, weights)?;
        if !first.is_null() {
            read(&env, &first, a)?;
        }
        if !second.is_null() {
            read(&env, &second, c)?;
        }
        let mut rng = if scramble != 0 {
            loot_deck::seeded_stream(seed, draws_or_drops.try_into().ok()?)
        } else {
            JavaRandom::after_draws(seed, draws_or_drops.try_into().ok()?)
        };
        let result = loot_deck::draw(
            Deck {
                current: weights,
                first: (!first.is_null()).then_some(a.as_slice()),
                second: (!second.is_null()).then_some(c.as_slice()),
                using_second: using_second != 0,
                refill: refill != 0,
                consume: consume != 0,
                allow_empty: allow_empty != 0,
            },
            &mut rng,
        )?;
        let index = match result.index {
            Some(i) => i32::try_from(i).ok()?,
            None => -1,
        };
        let reset = match result.refill {
            Refill::None => 0,
            Refill::First => 1,
            Refill::Second => 2,
        };
        env.set_int_array_region(
            &output,
            0,
            &[index, reset, result.remaining.to_bits() as i32],
        )
        .ok()?;
        Some(rng.resume_seed())
    };
    BUFFERS.with(run).unwrap_or(-1)
}
