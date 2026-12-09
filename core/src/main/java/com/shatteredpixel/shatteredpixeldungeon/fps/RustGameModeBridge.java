package com.shatteredpixel.shatteredpixeldungeon.fps;

import com.shatteredpixel.shatteredpixeldungeon.utils.RustLibrary;

/**
 * UI adapter for the Rust-owned active game-mode state.
 * All mode validation and selection are performed by Rust.
 */
public final class RustGameModeBridge {

    public static final int MODE_DUNGEON = 0;
    public static final int MODE_FPS = 1;

    private RustGameModeBridge() {
    }

    public static boolean enterFpsMode() {
        RustLibrary.ensureLoaded();
        return nativeSetMode(MODE_FPS);
    }

    public static boolean leaveFpsMode() {
        RustLibrary.ensureLoaded();
        return nativeSetMode(MODE_DUNGEON);
    }

    public static int currentMode() {
        RustLibrary.ensureLoaded();
        return nativeCurrentMode();
    }

    private static native boolean nativeSetMode(int mode);

    private static native int nativeCurrentMode();
}
