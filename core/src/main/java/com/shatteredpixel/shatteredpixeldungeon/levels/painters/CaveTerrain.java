// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.levels.painters;

import com.shatteredpixel.shatteredpixeldungeon.levels.Level;
import com.shatteredpixel.shatteredpixeldungeon.levels.Terrain;
import com.shatteredpixel.shatteredpixeldungeon.levels.rooms.Room;
import com.shatteredpixel.shatteredpixeldungeon.levels.rooms.quest.BlacksmithRoom;
import com.shatteredpixel.shatteredpixeldungeon.levels.rooms.standard.StandardRoom;
import com.shatteredpixel.shatteredpixeldungeon.tiles.DungeonTileSheet;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustLibrary;
import com.watabou.utils.Random;
import com.watabou.utils.Rect;
import com.watabou.utils.SparseArray;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.LinkedHashMap;
import java.util.concurrent.ConcurrentHashMap;

final class CaveTerrain {
    private static volatile boolean available = true;
    private static final ConcurrentHashMap<Class<?>, Boolean> defaults = new ConcurrentHashMap<>();
    private static final ThreadLocal<int[]> scratch = new ThreadLocal<int[]>() {
        @Override protected int[] initialValue() { return new int[128]; }
    };

    private CaveTerrain() {}

    private static native long nativeDecorate(long seed, long draws, int width, int[] map,
            int[] rooms, int used, int[] flags, boolean gold, long floors);

    private static boolean regularDimensions(Room room) {
        Class<?> type = room.getClass();
        Boolean regular = defaults.get(type);
        if (regular == null) {
            try {
                regular = type.getMethod("width").getDeclaringClass() == Room.class
                        && type.getMethod("height").getDeclaringClass() == Room.class
                        && type.getMethod("square").getDeclaringClass() == Rect.class;
            } catch (NoSuchMethodException | SecurityException ignored) {
                regular = false;
            }
            defaults.putIfAbsent(type, regular);
        }
        return regular;
    }

    static boolean paint(Level level, ArrayList<Room> rooms, boolean gold) {
        if (!available || rooms == null || rooms.getClass() != ArrayList.class
                || !GrassPainter.defaultLevel(level) || level.map == null
                || level.map.length != level.length() || level.traps == null
                || level.traps.getClass() != SparseArray.class) return false;
        try {
            if (level.getClass().getMethod("cellToPoint", int.class).getDeclaringClass() != Level.class)
                return false;
        } catch (NoSuchMethodException | SecurityException ignored) {
            return false;
        }
        int[] data = scratch.get();
        int used = 0;
        for (Room r : rooms) {
            if (!(r instanceof StandardRoom) || r instanceof BlacksmithRoom) continue;
            if (!regularDimensions(r) || r.connected == null || r.connected.getClass() != LinkedHashMap.class)
                return false;
            long needed = used + 5L + 2L*r.connected.size();
            if (needed > Integer.MAX_VALUE) return false;
            if (needed > data.length) {
                data = Arrays.copyOf(data, Math.max((int) needed, data.length * 2));
                scratch.set(data);
            }
            data[used++] = r.left;
            data[used++] = r.top;
            data[used++] = r.right;
            data[used++] = r.bottom;
            int count = used++;
            for (Room.Door door : r.connected.values()) {
                if (door != null) {
                    data[used++] = door.x;
                    data[used++] = door.y;
                }
            }
            data[count] = (used - count - 1) / 2;
        }
        // The tile lookup is public and mutable. Snapshot it at the pass boundary.
        long floors = 0;
        if (gold) {
            if (DungeonTileSheet.directVisuals == null
                    || DungeonTileSheet.directVisuals.getClass() != SparseArray.class) return false;
            for (int tile = 0; tile < Long.SIZE; tile++) {
                if (DungeonTileSheet.floorTile(tile)) floors |= 1L << tile;
            }
        }
        return run(level, data, used, gold, floors);
    }

    private static boolean run(Level level, int[] data, int used, boolean gold, long floors) {
        try {
            RustLibrary.ensureLoaded();
            if (!Random.runNativeBatch((seed, draws) -> nativeDecorate(seed, draws, level.width(),
                    level.map, data, used, Terrain.flags, gold, floors))) return false;
        } catch (UnsatisfiedLinkError | NoClassDefFoundError missing) {
            available = false;
            return false;
        }
        for (int i = 1; i <= data[0]; i++) level.traps.remove(data[i]);
        return true;
    }
}
