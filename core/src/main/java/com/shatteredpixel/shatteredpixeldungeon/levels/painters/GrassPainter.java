// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.levels.painters;

import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Mob;
import com.shatteredpixel.shatteredpixeldungeon.levels.Level;
import com.shatteredpixel.shatteredpixeldungeon.levels.Terrain;
import com.shatteredpixel.shatteredpixeldungeon.levels.rooms.Room;
import com.watabou.utils.PathFinder;
import com.watabou.utils.Point;
import com.watabou.utils.Random;
import com.watabou.utils.SparseArray;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashSet;
import java.util.concurrent.ConcurrentHashMap;

/** JNI boundary for the campaign grass overlay; virtual room hooks stay in Java. */
final class GrassPainter {
    private static volatile boolean available = true;
    private static final ConcurrentHashMap<Class<?>, Boolean> roomDefaults = new ConcurrentHashMap<>();
    private static final ConcurrentHashMap<Class<?>, Boolean> levelDefaults = new ConcurrentHashMap<>();
    private static final ThreadLocal<Buffers> buffers = new ThreadLocal<Buffers>() {
        @Override protected Buffers initialValue() { return new Buffers(); }
    };

    private static final class Buffers {
        boolean[] occupied = new boolean[0];
        int[] cells = new int[0];
        boolean busy;
    }

    private static native long nativePaint(long seed, long draws, int width, int height,
            int mode, int[] cells, int count, boolean[] patch, boolean[] occupied,
            int[] neighbours, int[] map, int empty, int grass, int high);

    private static boolean defaultRoom(Room room) {
        if (room == null) return false;
        Class<?> type = room.getClass();
        Boolean result = roomDefaults.get(type);
        if (result == null) {
            try {
                result = type.getMethod("canPlaceGrass", Point.class).getDeclaringClass() == Room.class;
            } catch (NoSuchMethodException | SecurityException ignored) {
                result = false;
            }
            roomDefaults.putIfAbsent(type, result);
        }
        return result;
    }

    private static boolean defaultLevel(Level level) {
        Class<?> type = level.getClass();
        Boolean result = levelDefaults.get(type);
        if (result == null) {
            try {
                result = type.getMethod("findMob", int.class).getDeclaringClass() == Level.class
                        && type.getMethod("pointToCell", Point.class).getDeclaringClass() == Level.class
                        && type.getMethod("width").getDeclaringClass() == Level.class
                        && type.getMethod("height").getDeclaringClass() == Level.class
                        && type.getMethod("length").getDeclaringClass() == Level.class;
            } catch (NoSuchMethodException | SecurityException ignored) {
                result = false;
            }
            levelDefaults.putIfAbsent(type, result);
        }
        return result;
    }

    // No hooks have run yet. If there is any override, let the original
    // collection stage execute in its original order, including its RNG draws.
    static boolean tryRooms(Level level, ArrayList<Room> rooms, boolean[] patch) {
        if (!available || !defaultLevel(level) || rooms.size() > Integer.MAX_VALUE / 4) return false;
        for (Room room : rooms) if (!defaultRoom(room)) return false;
        Buffers b = buffers.get();
        if (b.busy) return false;
        b.busy = true;
        try {
            int count = rooms.size() * 4;
            if (b.cells.length < count) b.cells = new int[count];
            int i = 0;
            for (Room room : rooms) {
                b.cells[i++] = room.left;
                b.cells[i++] = room.top;
                b.cells[i++] = room.right;
                b.cells[i++] = room.bottom;
            }
            return paint(level, patch, rooms.isEmpty() ? 0 : 1, count, b);
        } finally {
            b.busy = false;
        }
    }

    // Room hooks and map eligibility already ran exactly once. Declining here
    // leaves both the original cells and the current RNG stream untouched.
    static boolean tryCells(Level level, ArrayList<Integer> cells, boolean[] patch) {
        if (!available || !defaultLevel(level)) return false;
        Buffers b = buffers.get();
        if (b.busy) return false;
        b.busy = true;
        try {
            int count = cells.size();
            if (b.cells.length < count) b.cells = new int[count];
            for (int i = 0; i < count; i++) b.cells[i] = cells.get(i);
            return paint(level, patch, 2, count, b);
        } finally {
            b.busy = false;
        }
    }

    private static boolean paint(Level l, boolean[] patch, int mode, int count, Buffers b) {
        int n = l.length();
        if (n <= 0 || patch.length != n || l.map == null || l.map.length != n
                || (long) l.width() * l.height() != n || PathFinder.NEIGHBOURS8 == null
                || l.mobs == null || l.mobs.getClass() != HashSet.class
                || l.heaps == null || l.heaps.getClass() != SparseArray.class) return false;
        if (b.occupied.length < n) b.occupied = new boolean[n];
        else Arrays.fill(b.occupied, 0, n, false);
        for (Mob mob : l.mobs) {
            if (mob == null) return false;
            if (mob.pos >= 0 && mob.pos < n) b.occupied[mob.pos] = true;
        }
        for (int key : l.heaps.keyArray()) {
            if (key >= 0 && key < n && l.heaps.get(key) != null) b.occupied[key] = true;
        }
        try {
            return Random.runNativeBatch((seed, draws) -> nativePaint(seed, draws,
                    l.width(), l.height(), mode, b.cells, count, patch, b.occupied, PathFinder.NEIGHBOURS8,
                    l.map, Terrain.EMPTY, Terrain.GRASS, Terrain.HIGH_GRASS));
        } catch (UnsatisfiedLinkError ignored) {
            available = false;
            return false;
        }
    }
}
