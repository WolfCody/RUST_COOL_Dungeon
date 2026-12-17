// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.levels.painters;

import com.shatteredpixel.shatteredpixeldungeon.items.Heap;
import com.shatteredpixel.shatteredpixeldungeon.items.Item;
import com.shatteredpixel.shatteredpixeldungeon.items.quest.DarkGold;
import com.shatteredpixel.shatteredpixeldungeon.levels.Level;
import com.shatteredpixel.shatteredpixeldungeon.levels.rooms.Room;
import com.shatteredpixel.shatteredpixeldungeon.levels.rooms.quest.MineSecretRoom;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustLibrary;
import com.watabou.utils.PathFinder;
import com.watabou.utils.Point;
import com.watabou.utils.Random;
import com.watabou.utils.Rect;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.concurrent.ConcurrentHashMap;

final class MineGold {
    private static volatile boolean available = true;
    private static final ConcurrentHashMap<Class<?>, Boolean> defaults = new ConcurrentHashMap<>();

    private static final class Buffer {
        int[] bounds = new int[0], result = new int[1];
        Room[] source = new Room[0];
        boolean busy;
    }

    private static final ThreadLocal<Buffer> buffers = new ThreadLocal<Buffer>() {
        @Override protected Buffer initialValue() { return new Buffer(); }
    };

    private MineGold() {}

    private static native long nativePlace(long seed, long draws, int width, int budget,
                                         int[] map, int[] bounds, int count, int[] result);

    private static boolean compatible(Level level, ArrayList<Room> rooms) {
        if (!available || rooms == null || rooms.getClass() != ArrayList.class
                || rooms.size() > Integer.MAX_VALUE / 5 || level.map == null
                || level.heaps == null || !GrassPainter.defaultLevel(level)
                || level.length() != level.map.length) return false;
        int[] offsets = PathFinder.NEIGHBOURS4;
        int w = level.width();
        if (offsets == null || offsets.length != 4 || offsets[0] != -w || offsets[1] != -1
                || offsets[2] != 1 || offsets[3] != w) return false;
        try {
            if (level.getClass().getMethod("insideMap", int.class).getDeclaringClass() != Level.class
                    || level.getClass().getMethod("cellToPoint", int.class).getDeclaringClass() != Level.class) return false;
            for (Room room : rooms) {
                if (room == null) return false;
                if (room instanceof MineSecretRoom) continue;
                Class<?> type = room.getClass();
                Boolean regular = defaults.get(type);
                if (regular == null) {
                    regular = type.getMethod("getPoints").getDeclaringClass() == Rect.class
                            && type.getMethod("inside", Point.class).getDeclaringClass() == Room.class;
                    defaults.putIfAbsent(type, regular);
                }
                if (!regular) return false;
            }
        } catch (NoSuchMethodException | SecurityException ignored) {
            return false;
        }
        return true;
    }

    // Return the signed remaining count, or null before publication. The public
    // list must keep its identity and the exact final order, including duplicates.
    static Integer place(Level level, ArrayList<Room> rooms, int budget) {
        if (!compatible(level, rooms)) return null;
        Buffer b = buffers.get();
        if (b.busy) return null;
        int count = rooms.size();
        if (b.source.length < count) {
            b.source = new Room[count];
            b.bounds = new int[5 * count];
            b.result = new int[count + 1];
        }
        b.busy = true;
        try {
            for (Heap heap : level.heaps.valueList()) {
                for (Item item : heap.items) {
                    if (item instanceof DarkGold) {
                        if (item.getClass() != DarkGold.class) return null;
                        budget -= item.quantity();
                    }
                }
            }
            for (int i = 0; i < count; i++) {
                Room r = rooms.get(i);
                b.source[i] = r;
                b.bounds[5*i] = r.left;
                b.bounds[5*i+1] = r.top;
                b.bounds[5*i+2] = r.right;
                b.bounds[5*i+3] = r.bottom;
                b.bounds[5*i+4] = r instanceof MineSecretRoom ? 1 : 0;
            }
            final int target = budget;
            try {
                RustLibrary.ensureLoaded();
                if (!Random.runNativeBatch((seed, draws) -> nativePlace(seed, draws,
                        level.width(), target, level.map, b.bounds, count, b.result))) return null;
            } catch (UnsatisfiedLinkError | NoClassDefFoundError missing) {
                available = false;
                return null;
            }
            for (int i = 0; i < count; i++) rooms.set(i, b.source[b.result[i+1]]);
            return b.result[0];
        } finally {
            Arrays.fill(b.source, 0, count, null);
            b.busy = false;
        }
    }
}
