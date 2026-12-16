// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.levels;

import com.shatteredpixel.shatteredpixeldungeon.utils.RustLibrary;

/** Array ownership stays with Level. A missing symbol disables this bridge only. */
final class TerrainMasks {
    private static volatile boolean available = true;

    private TerrainMasks() {}

    static boolean decode(Level level) {
        if (!available) return false;
        try {
            RustLibrary.ensureLoaded();
            return nativeDecode(level.map, Terrain.flags,
                    level.passable, level.losBlocking, level.flamable, level.secret,
                    level.solid, level.avoid, level.water, level.pit);
        } catch (UnsatisfiedLinkError missing) {
            available = false;
            return false;
        }
    }

    static int cellFlags(int tile, int flags, boolean sewer) {
        if (!available) return -1;
        try {
            RustLibrary.ensureLoaded();
            return nativeCellFlags(tile, flags, sewer);
        } catch (UnsatisfiedLinkError missing) {
            available = false;
            return -1;
        }
    }

    static boolean finish(Level level, int lastRoomTop) {
        if (!available) return false;
        try {
            return nativeFinish(level.width(), level instanceof SewerLevel ? level.map : null,
                    lastRoomTop, level.passable, level.losBlocking, level.flamable,
                    level.solid, level.avoid, level.pit, level.openSpace);
        } catch (UnsatisfiedLinkError missing) {
            available = false;
            return false;
        }
    }

    static boolean updateOpen(Level level, int cell) {
        if (!available) return false;
        try {
            RustLibrary.ensureLoaded();
            return nativeOpen(level.width(), cell, level.solid, level.openSpace);
        } catch (UnsatisfiedLinkError missing) {
            available = false;
            return false;
        }
    }

    static boolean discover(Level level, int lastRoomTop) {
        if (!available) return false;
        try {
            RustLibrary.ensureLoaded();
            return nativeDiscover(level.width(), level.map, lastRoomTop, level.discoverable, level.visited);
        } catch (UnsatisfiedLinkError missing) {
            available = false;
            return false;
        }
    }

    static boolean lastCell(Level level, int roomTop, int cell) {
        if (!available) return false;
        try {
            int change = nativeLastCell(level.width(), level.length(), roomTop, cell, level.pit[cell]);
            if (change < 0) return false;
            if ((change & 1) != 0) {
                level.passable[cell] = level.avoid[cell] = false;
                level.solid[cell] = true;
            }
            if ((change & 2) != 0) level.discoverable[cell] = false;
            if ((change & 4) != 0) level.visited[cell] = true;
            return true;
        } catch (UnsatisfiedLinkError missing) {
            available = false;
            return false;
        }
    }

    private static native boolean nativeDecode(int[] map, int[] flags,
            boolean[] pass, boolean[] los, boolean[] fire, boolean[] secret,
            boolean[] solid, boolean[] avoid, boolean[] water, boolean[] pit);
    private static native int nativeCellFlags(int tile, int flags, boolean sewer);
    private static native boolean nativeFinish(int width, int[] sewerMap, int lastRoomTop,
            boolean[] pass, boolean[] los, boolean[] fire, boolean[] solid,
            boolean[] avoid, boolean[] pit, boolean[] open);
    private static native boolean nativeOpen(int width, int cell, boolean[] solid, boolean[] open);
    private static native boolean nativeDiscover(int width, int[] map, int lastRoomTop,
            boolean[] discoverable, boolean[] visited);
    private static native int nativeLastCell(int width, int length, int roomTop, int cell, boolean pit);
}
