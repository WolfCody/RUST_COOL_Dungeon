// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.levels.painters;

import com.shatteredpixel.shatteredpixeldungeon.levels.Level;
import com.shatteredpixel.shatteredpixeldungeon.levels.Terrain;
import com.shatteredpixel.shatteredpixeldungeon.levels.rooms.Room;
import com.shatteredpixel.shatteredpixeldungeon.levels.traps.*;
import com.watabou.utils.PathFinder;
import com.watabou.utils.Point;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustLibrary;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashSet;
import java.util.concurrent.ConcurrentHashMap;

/** Rust owns the ordered candidate pools and placement loop; only game-object
 * factories, RNG stream access, and trap/UI callbacks cross back into Java. */
final class TrapPainter {
    private static volatile boolean available = true;
    private static final HashSet<Class<?>> builtins = new HashSet<Class<?>>(Arrays.asList(
        AlarmTrap.class, BlazingTrap.class, BurningTrap.class, ChillingTrap.class, ConfusionTrap.class,
        CorrosionTrap.class, CursingTrap.class, DisarmingTrap.class, DisintegrationTrap.class, DistortionTrap.class,
        FlashingTrap.class, FlockTrap.class, FrostTrap.class, GatewayTrap.class, GeyserTrap.class,
        GrimTrap.class, GrippingTrap.class, GuardianTrap.class, OozeTrap.class, PitfallTrap.class,
        PoisonDartTrap.class, RockfallTrap.class, ShockingTrap.class, StormTrap.class, SummoningTrap.class,
        TeleportationTrap.class, ToxicTrap.class, WarpingTrap.class, WeakeningTrap.class, WornDartTrap.class));
    private static final ConcurrentHashMap<Class<?>, Boolean> roomDefaults = new ConcurrentHashMap<>();
    private static final ThreadLocal<Buffer> buffers = new ThreadLocal<Buffer>() {
        @Override protected Buffer initialValue() { return new Buffer(); }
    };
    private static final class Buffer {
        int[] cells = new int[0];
        boolean busy;
    }

    // Public callback names are kept by R8. They never own a native handle.
    interface Bridge {
        float begin(int capped);
        boolean started();
        float unit();
        int select(int kind, int allCount, int openCount);
        void place(int pos, boolean reveal);
    }

    private static native boolean nativePaint(int width, int height, int mode,
        int[] cells, int count, int[] map, int[] flags, boolean[] passable, int[] circle,
        int empty, int passableFlag, int requested, boolean extra, float[] weights, Bridge bridge);

    private static boolean compatible(Level l, Class<?>[] types, float[] weights) {
        if (!available || types == null || weights == null || types.length != weights.length
                || !GrassPainter.defaultLevel(l) || l.map == null || l.passable == null
                || l.map.length != l.length() || l.passable.length != l.length()) return false;
        // A custom trap may change the painter configuration or the global
        // neighbour table during its callbacks. Keep those classes on Java.
        for (Class<?> type : types) if (!builtins.contains(type)) return false;
        try {
            return l.getClass().getMethod("setTrap", Trap.class, int.class).getDeclaringClass() == Level.class;
        } catch (NoSuchMethodException | SecurityException ignored) {
            return false;
        }
    }

    private static boolean defaultRoom(Room room) {
        if (room == null) return false;
        Class<?> type = room.getClass();
        Boolean result = roomDefaults.get(type);
        if (result == null) {
            try {
                result = type.getMethod("canPlaceTrap", Point.class).getDeclaringClass() == Room.class;
            } catch (NoSuchMethodException | SecurityException ignored) {
                result = false;
            }
            roomDefaults.putIfAbsent(type, result);
        }
        return result;
    }

    static boolean tryRooms(Level l, ArrayList<Room> rooms, int count, Class<?>[] types,
                            float[] weights, Bridge bridge) {
        if (!compatible(l, types, weights) || rooms == null || rooms.getClass() != ArrayList.class
                || rooms.size() > Integer.MAX_VALUE / 4) return false;
        for (Room room : rooms) if (!defaultRoom(room)) return false;
        Buffer b = buffers.get();
        if (b.busy) return false;
        b.busy = true;
        try {
            int size = rooms.size() * 4;
            if (b.cells.length < size) b.cells = new int[size];
            int i = 0;
            for (Room room : rooms) {
                b.cells[i++] = room.left; b.cells[i++] = room.top;
                b.cells[i++] = room.right; b.cells[i++] = room.bottom;
            }
            return paint(l, b, rooms.isEmpty() ? 0 : 1, size, count, weights, bridge);
        } finally {
            b.busy = false;
        }
    }

    // Hooks and the map eligibility test have already been evaluated exactly
    // once; pass the ordered list (including duplicates) without re-filtering.
    static boolean tryCells(Level l, ArrayList<Integer> cells, int count, Class<?>[] types,
                            float[] weights, Bridge bridge) {
        if (!compatible(l, types, weights)) return false;
        Buffer b = buffers.get();
        if (b.busy) return false;
        b.busy = true;
        try {
            int size = cells.size();
            if (b.cells.length < size) b.cells = new int[size];
            for (int i = 0; i < size; i++) b.cells[i] = cells.get(i);
            return paint(l, b, 2, size, count, weights, bridge);
        } finally {
            b.busy = false;
        }
    }

    private static boolean paint(Level l, Buffer b, int mode, int size, int count,
                                 float[] weights, Bridge bridge) {
        try {
            RustLibrary.ensureLoaded();
            return nativePaint(l.width(), l.height(), mode, b.cells, size, l.map,
                    Terrain.flags, l.passable, PathFinder.CIRCLE4, Terrain.EMPTY, Terrain.PASSABLE,
                    count, l.feeling == Level.Feeling.TRAPS, weights, bridge);
        } catch (UnsatisfiedLinkError ignored) {
            if (bridge.started()) throw ignored;
            available = false;
            return false;
        }
    }
}
