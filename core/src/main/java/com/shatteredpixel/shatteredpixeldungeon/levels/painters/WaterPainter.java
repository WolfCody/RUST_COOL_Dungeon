// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.levels.painters;

import com.shatteredpixel.shatteredpixeldungeon.levels.Level;
import com.shatteredpixel.shatteredpixeldungeon.levels.Terrain;
import com.shatteredpixel.shatteredpixeldungeon.levels.rooms.Room;
import com.watabou.utils.Point;

import java.util.ArrayList;
import java.util.ListIterator;
import java.util.concurrent.ConcurrentHashMap;

/** Ordered water layer batches. Overridden room eligibility remains a Java hook. */
final class WaterPainter {
    private static volatile boolean available = true;
    private static final ConcurrentHashMap<Class<?>, Boolean> defaults = new ConcurrentHashMap<>();
    private static final ThreadLocal<Buffer> buffers = new ThreadLocal<Buffer>() {
        @Override protected Buffer initialValue() { return new Buffer(); }
    };
    private static final class Buffer {
        int[] cells = new int[0];
        boolean busy;
    }
    private static native boolean nativePaint(int width, int height, int mode,
            int[] cells, int count, boolean[] lake, int[] map, int empty, int water);

    private static boolean defaultRoom(Room room) {
        if (room == null) return false;
        Class<?> type = room.getClass();
        Boolean result = defaults.get(type);
        if (result == null) {
            try {
                result = type.getMethod("canPlaceWater", Point.class).getDeclaringClass() == Room.class;
            } catch (NoSuchMethodException | SecurityException ignored) {
                result = false;
            }
            defaults.putIfAbsent(type, result);
        }
        return result;
    }

    private static boolean apply(Level l, boolean[] lake, Buffer b, int mode, int count) {
        if (mode != 0 && count == 0) return true;
        if (!available || l.map == null || l.map.length != l.length() || lake.length != l.length()
                || (long) l.width() * l.height() != l.length()) return false;
        try {
            return nativePaint(l.width(), l.height(), mode, b.cells, count, lake, l.map,
                    Terrain.EMPTY, Terrain.WATER);
        } catch (UnsatisfiedLinkError ignored) {
            available = false;
            return false;
        }
    }

    private static void applyJava(Level l, boolean[] lake, ArrayList<Point> points) {
        for (Point p : points) {
            int i = l.pointToCell(p);
            if (lake[i] && l.map[i] == Terrain.EMPTY) l.map[i] = Terrain.WATER;
        }
    }

    static boolean tryPaint(Level l, ArrayList<Room> rooms, boolean[] lake) {
        if (!available || rooms == null || rooms.getClass() != ArrayList.class
                || !GrassPainter.defaultLevel(l) || rooms.size() > Integer.MAX_VALUE / 4) return false;
        for (Room room : rooms) if (room == null) return false;
        Buffer b = buffers.get();
        if (b.busy) return false;
        b.busy = true;
        try {
            if (rooms.isEmpty()) return apply(l, lake, b, 0, 0);
            ListIterator<Room> iterator = rooms.listIterator();
            while (iterator.hasNext()) {
                int start = iterator.nextIndex();
                Room room = iterator.next();
                if (defaultRoom(room)) {
                    while (iterator.hasNext()) {
                        if (!defaultRoom(iterator.next())) {
                            iterator.previous();
                            break;
                        }
                    }
                    int end = iterator.nextIndex();
                    int count = (end - start) * 4;
                    if (b.cells.length < count) b.cells = new int[count];
                    int j = 0;
                    for (int r = start; r < end; r++) {
                        Room item = rooms.get(r);
                        b.cells[j++] = item.left;
                        b.cells[j++] = item.top;
                        b.cells[j++] = item.right;
                        b.cells[j++] = item.bottom;
                    }
                    if (!apply(l, lake, b, 1, count)) {
                        for (int r = start; r < end; r++) applyJava(l, lake, rooms.get(r).waterPlaceablePoints());
                    }
                } else {
                    // Flush every previous rectangle batch before invoking a
                    // virtual hook: it may observe the map and consume RNG.
                    ArrayList<Point> points = room.waterPlaceablePoints();
                    int count = points.size();
                    if (b.cells.length < count) b.cells = new int[count];
                    for (int j = 0; j < count; j++) b.cells[j] = l.pointToCell(points.get(j));
                    if (!apply(l, lake, b, 2, count)) applyJava(l, lake, points);
                }
            }
            return true;
        } finally {
            b.busy = false;
        }
    }
}
