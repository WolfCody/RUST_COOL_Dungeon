// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.levels.painters;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.levels.Level;
import com.shatteredpixel.shatteredpixeldungeon.levels.Terrain;
import com.shatteredpixel.shatteredpixeldungeon.levels.rooms.Room;
import com.shatteredpixel.shatteredpixeldungeon.levels.rooms.special.SpecialRoom;
import com.shatteredpixel.shatteredpixeldungeon.levels.rooms.standard.ChasmBridgeRoom;
import com.shatteredpixel.shatteredpixeldungeon.levels.rooms.standard.FissureRoom;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustLibrary;
import com.watabou.utils.PathFinder;
import com.watabou.utils.Random;

import java.util.ArrayList;

/** Single map transfer per region pass. The map object itself stays live. */
final class BiomePainter {
    static final int SEWER = 1, PRISON = 2, CITY = 4, HALLS = 5;
    private static volatile boolean available = true;
    private static final int[] EMPTY = new int[0];
    private static final ThreadLocal<int[]> ROOMS = new ThreadLocal<int[]>() {
        @Override protected int[] initialValue() { return EMPTY; }
    };

    private BiomePainter() {}

    private static native long nativeDecorate(long seed, long draws, int kind, int width,
                                            int depth, int[] terrain, int[] data, int count);

    private static boolean standardOffsets(int w) {
        int[] a = PathFinder.NEIGHBOURS8;
        return a != null && a.length == 8 && a[0] == -w-1 && a[1] == -w && a[2] == -w+1
                && a[3] == -1 && a[4] == 1 && a[5] == w-1 && a[6] == w && a[7] == w+1;
    }

    static boolean paint(int kind, Level level, ArrayList<Room> rooms) {
        if (!available || level.map == null || level.map.length != level.length()) return false;
        int w = level.width();
        if (kind == HALLS) {
            if (!standardOffsets(w)) return false;
            return run(kind, w, level.map, Terrain.flags, Terrain.flags.length);
        }
        if (kind != PRISON) return run(kind, w, level.map, EMPTY, 0);
        if (rooms == null || rooms.size() > Integer.MAX_VALUE / 5) return false;
        int[] data = ROOMS.get();
        if (data.length < rooms.size() * 5) {
            data = new int[rooms.size() * 5];
            ROOMS.set(data);
        }
        int used = 0;
        for (Room room : rooms) {
            if (room instanceof SpecialRoom) continue;
            if (room == null) return false;
            data[used++] = room.left;
            data[used++] = room.top;
            data[used++] = room.right;
            data[used++] = room.bottom;
            data[used++] = room instanceof FissureRoom ? 1 : room instanceof ChasmBridgeRoom ? 2 : 0;
        }
        return run(kind, w, level.map, data, used);
    }

    private static boolean run(int kind, int w, int[] map, int[] data, int used) {
        try {
            RustLibrary.ensureLoaded();
            return Random.runNativeBatch((seed, draws) ->
                    nativeDecorate(seed, draws, kind, w, Dungeon.depth, map, data, used));
        } catch (UnsatisfiedLinkError | NoClassDefFoundError missing) {
            available = false;
            return false;
        }
    }
}
