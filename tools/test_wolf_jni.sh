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
    echo 'import java.nio.FloatBuffer;'
    echo 'final class RustFpsBridge {'
    # Extract complete declarations, including new/multiline signatures. A
    # hand-maintained list silently omitted several production JNI entry points.
    awk '
        /public static final (int|long|float|boolean) / || /(public|private) static native / { emit=1 }
        emit { sub(/private static native/, "static native"); print }
        emit && /;/ { emit=0 }
    ' "$utils/RustFpsBridge.java"
    echo '}'
} > "$work/RustFpsBridge.java"
javac --release 11 -d "$work" "$work/RustFpsBridge.java" "$utils/FpsRenderStats.java" \
    "$utils/RustTitleBridge.java" "$utils/RustLibrary.java" "$utils/KlykiTrail.java" tools/WolfJniTest.java
cargo build --locked --manifest-path rust/Cargo.toml -p dungeon-android --lib
java -Xcheck:jni -cp "$work" com.shatteredpixel.shatteredpixeldungeon.utils.WolfJniTest \
    "$(realpath "${CARGO_TARGET_DIR:-rust/target}/debug/libdungeon_android.so")"
