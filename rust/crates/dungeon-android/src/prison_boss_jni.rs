use dungeon_core::prison_boss::recover_legacy_tengu_defeat;
use jni::{
    objects::JClass,
    sys::{jboolean, jint},
    JNIEnv,
};

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_levels_PrisonBossLevel_nativeRecoverLegacyDefeat(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    phase: jint,
    sealed: jboolean,
    detached_hp: jint,
) -> jboolean {
    recover_legacy_tengu_defeat(phase, sealed != 0, Some(detached_hp)).into()
}
