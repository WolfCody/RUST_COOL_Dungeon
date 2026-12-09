/*
 * SPDX-License-Identifier: GPL-3.0-or-later
 *
 * Central loader and narrow JNI surface for Rust-owned gameplay decisions.
 */
package com.shatteredpixel.shatteredpixeldungeon.utils;

/**
 * Loads the Rust gameplay library and exposes Android production adapters.
 *
 * Keep platform-independent gameplay rules in dungeon-core; methods here
 * translate between Java game actors and the Rust API.
 */
public final class RustGameplay {

    static {
        System.loadLibrary("dungeon_android");
    }

    private RustGameplay() {
    }

    /**
     * Forces class initialization so the JNI library is loaded before callers
     * enter native gameplay methods.
     */
    public static void ensureLoaded() {
        // Class initialization loads the shared library.
    }

    private static native float nativeConfusionGasVertigoDuration(int volume, boolean immune);

    /**
     * Returns the Vertigo duration requested by one ConfusionGas cell, or zero
     * when the cell is empty or the character is immune.
     */
    public static float confusionGasVertigoDuration(int volume, boolean immune) {
        return nativeConfusionGasVertigoDuration(volume, immune);
    }
}
