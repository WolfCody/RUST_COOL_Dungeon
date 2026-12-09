//! Rust-owned game-mode selection state exposed to Android menu adapters.
use jni::objects::JClass;
use jni::sys::{jboolean, jint};
use jni::JNIEnv;
use std::sync::atomic::{AtomicU8, Ordering};

pub const MODE_DUNGEON: u8 = 0;
pub const MODE_FPS: u8 = 1;

static ACTIVE_MODE: AtomicU8 = AtomicU8::new(MODE_DUNGEON);

fn throw_argument(env: &mut JNIEnv<'_>, message: impl AsRef<str>) {
    let _ = env.throw_new("java/lang/IllegalArgumentException", message.as_ref());
}

/// Sets the active game mode. Scene transitions are requested by the Java UI
/// adapter only after this Rust-owned state transition succeeds.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustGameModeBridge_nativeSetMode(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    mode: jint,
) -> jboolean {
    if mode != i32::from(MODE_DUNGEON) && mode != i32::from(MODE_FPS) {
        throw_argument(&mut env, "Unknown Rust game mode");
        return 0;
    }
    ACTIVE_MODE.store(mode as u8, Ordering::Release);
    1
}

/// Returns 0 for the original Dungeon mode and 1 for the Rust FPS mode.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustGameModeBridge_nativeCurrentMode(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
) -> jint {
    i32::from(ACTIVE_MODE.load(Ordering::Acquire))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode_ids_are_stable_and_distinct() {
        assert_eq!(MODE_DUNGEON, 0);
        assert_eq!(MODE_FPS, 1);
        assert_ne!(MODE_DUNGEON, MODE_FPS);
    }

    #[test]
    fn initial_mode_is_the_existing_dungeon() {
        assert_eq!(ACTIVE_MODE.load(Ordering::Acquire), MODE_DUNGEON);
    }
}
