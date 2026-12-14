// SPDX-License-Identifier: GPL-3.0-or-later
//! Wolf Haven grocery. The campaign debits gold only after backpack collection.
use jni::{objects::JClass, sys::jint, JNIEnv};

fn quote(slot: i32, gold: i32) -> i32 {
    let (price, units) = match slot {
        0 => (18, 1), // grilled meat
        1 => (45, 2), // travel rations
        _ => return 0,
    };
    if gold < price {
        return 0;
    }
    (price << 8) | units
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_actors_mobs_npcs_TownServices_nativeGroceryQuote(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    action: jint,
    gold: jint,
) -> jint {
    quote(action, gold)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checkout_checks_the_whole_order_and_cannot_be_used_for_resale_profit() {
        for (slot, cost, quantity, resale) in [(0, 18, 1, 8), (1, 45, 2, 10)] {
            assert_eq!(quote(slot, cost - 1), 0);
            assert_eq!(quote(slot, i32::MIN), 0);
            let offer = quote(slot, cost);
            assert_eq!(offer, quote(slot, i32::MAX));
            assert_eq!(offer & 255, quantity);
            assert_eq!(offer >> 8, cost);
            assert!(cost > quantity * resale);
        }
        for invalid in [-1, 2, 256] {
            assert_eq!(quote(invalid, i32::MAX), 0);
        }
    }
}
