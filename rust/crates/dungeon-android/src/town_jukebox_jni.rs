// SPDX-License-Identifier: GPL-3.0-or-later
use dungeon_core::town_jukebox::{DeviceMix, Playlist, Speaker};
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

// The top bit marks an active stream even on an initial zero-time step.
const STREAM_ACTIVE: u64 = 1 << 63;

#[allow(unsafe_code, clippy::too_many_arguments)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_TownJukebox_nativeStepMix(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    width: jint,
    height: jint,
    x: jfloat,
    y: jfloat,
    yaw: jfloat,
    volume: jint,
    driving: jboolean,
    elapsed: jfloat,
    previous: jlong,
) -> jlong {
    let previous = previous as u64;
    let mix = match previous & STREAM_ACTIVE {
        0 => DeviceMix::default(),
        _ => DeviceMix {
            gain: f32::from_bits(((previous & !STREAM_ACTIVE) >> 32) as u32),
            pan: f32::from_bits(previous as u32),
            audible: true,
        },
    };
    let spatial = Speaker::new(width as usize, height as usize)
        .map_or((0.0, 0.0), |speaker| speaker.mix(x, y, yaw));
    let next = mix.step(spatial, volume, driving != 0, elapsed);
    if !next.audible {
        return 0;
    }
    (STREAM_ACTIVE | (u64::from(next.gain.to_bits()) << 32) | u64::from(next.pan.to_bits()))
        as jlong
}
