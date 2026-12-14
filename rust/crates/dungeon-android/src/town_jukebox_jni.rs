// SPDX-License-Identifier: GPL-3.0-or-later
use dungeon_core::town_jukebox::{Playlist, Speaker};
use jni::{
    objects::JClass,
    sys::{jboolean, jfloat, jint, jlong},
    JNIEnv,
};

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_TownJukebox_nativeCell(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    width: jint,
    height: jint,
    wall: jboolean,
) -> jint {
    Speaker::new(width as usize, height as usize).map_or(-1, |s| {
        if wall == 0 {
            s.cell as jint
        } else {
            s.wall() as jint
        }
    })
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_TownJukebox_nativeReachable(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    width: jint,
    height: jint,
    selected: jint,
    hero: jint,
) -> jboolean {
    u8::from(
        hero >= 0
            && hero / width.max(1) < height
            && Speaker::new(width as usize, height as usize)
                .is_some_and(|s| s.reachable(selected as usize, hero as usize)),
    )
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_TownJukebox_nativePlaylist(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    saved: jint,
    action: jint,
) -> jint {
    let mut playlist = Playlist::from_saved(saved);
    match action {
        1 => playlist.toggle(),
        2 => playlist.advance(),
        3 => return playlist.track() as jint,
        4 => return i32::from(playlist.playing()),
        _ => {}
    }
    playlist.saved()
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_TownJukebox_nativeMix(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    width: jint,
    height: jint,
    x: jfloat,
    y: jfloat,
    yaw: jfloat,
) -> jlong {
    let (gain, pan) = Speaker::new(width as usize, height as usize)
        .map_or((0.0, 0.0), |speaker| speaker.mix(x, y, yaw));
    ((u64::from(gain.to_bits()) << 32) | u64::from(pan.to_bits())) as jlong
}
