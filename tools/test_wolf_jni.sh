#!/usr/bin/env bash
# Linux host integration check. Use the shipped Java native declarations
# and buffer constants without bringing LibGDX or an EGL context into CI.
set -euo pipefail
repo="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
utils=core/src/main/java/com/shatteredpixel/shatteredpixeldungeon/utils
{
    echo 'package com.shatteredpixel.shatteredpixeldungeon.utils;'
    echo 'final class RustFpsBridge {'
    sed -n '/public static final int ENEMY_COUNT =/,/public static final int STATE_FLOATS =/p
            /public static final int PLAYER_X =/p
            /public static final int PLAYER_Y =/p
            /public static final int PLAYER_YAW =/p
            /public static final int MAGAZINE =/p
            /public static final int RESERVE_AMMO =/p
            /public static final int RELOADING =/p
            /public static final int RELOAD_PROGRESS =/,/public static final int BLADE_HEAVY =/p
            /public static final int MUZZLE_FLASH =/p
            /public static final int GPU_VERTEX_STRIDE =/p
            /public static final int GPU_VIEWMODEL_METADATA_FLOATS =/p
            /private static native long nativeCreateV2(/,/float\[\] profile);/p
            /public static final int VEHICLE_CRATE_COUNT =/,/VEHICLE_TOP_SPEED =/p
            /private static native boolean nativeBeginSurfaceVehicle(/,/private static native void nativeEndSurfaceVehicle(/p
            /private static native int nativeCampaignLift(/p
            /private static native int nativeThrowAllowance(/p
            /private static native int nativeReserveThrow(/p
            /private static native boolean nativeConfirmThrow(/p
            /private static native int nativeThrowStatus(/p
            /private static native boolean nativeClawLayout(/,/float\[\] output);/p
            /private static native int nativeClawTouch(/p
            /private static native long nativeClawStick(/p
            /private static native int nativeWolfHealthMesh(/p
            /private static native long nativeWolfHealthStyle(/p
            /private static native int nativeTacticalWheelChoice(/p
            /private static native long nativeTacticalUse(/,/int targetQuantity);/p
            /public static native int nativeThrowModel(/p
            /private static native boolean nativeShelfOverlay(/p
            /private static native int nativeCopySceneFx(/p
            /private static native int\[\] nativeCampaignLoadout(/p
            /private static native boolean nativeRestoreCampaignLoadout(/p
            /private static native boolean nativeSetBlackWolfDzek(/p
            /private static native boolean nativeDzekInspect(/p
            /private static native boolean nativeDzekFly(/,/float\[\] frame);/p
            /private static native float\[\] nativeDzekBody(/p
            /private static native boolean nativeResetClock(/p
            /private static native void nativeDestroy(/p' "$utils/RustFpsBridge.java" |
        sed 's/private static native/static native/'
    echo '}'
} > "$work/RustFpsBridge.java"
javac --release 11 -d "$work" "$work/RustFpsBridge.java" "$utils/FpsRenderStats.java" \
    "$utils/RustTitleBridge.java" "$utils/RustLibrary.java" tools/WolfJniTest.java
cargo build --locked --manifest-path rust/Cargo.toml -p dungeon-android --lib
java -Xcheck:jni -cp "$work" com.shatteredpixel.shatteredpixeldungeon.utils.WolfJniTest \
    "$(realpath "${CARGO_TARGET_DIR:-rust/target}/debug/libdungeon_android.so")"
