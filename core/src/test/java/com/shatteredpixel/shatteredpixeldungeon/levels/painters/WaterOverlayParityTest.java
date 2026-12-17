// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.levels.painters;

import com.shatteredpixel.shatteredpixeldungeon.levels.Level;
import com.shatteredpixel.shatteredpixeldungeon.levels.PrisonLevel;
import com.shatteredpixel.shatteredpixeldungeon.levels.Terrain;
import com.shatteredpixel.shatteredpixeldungeon.levels.rooms.Room;
import com.shatteredpixel.shatteredpixeldungeon.levels.rooms.standard.CaveRoom;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustLibrary;
import com.watabou.noosa.Game;
import com.watabou.utils.Point;
import com.watabou.utils.Random;

import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.util.ArrayList;
import java.util.Arrays;

public final class WaterOverlayParityTest {
    private static final class Painter extends RegularPainter {
        @Override protected void decorate(Level l, ArrayList<Room> rooms) { }
        void run(Level l, ArrayList<Room> rooms) { paintWater(l, rooms); }
    }
    private static void check(boolean ok, String reason, int n) {
        if (!ok) throw new AssertionError(reason + " at " + n);
    }
    private static Level level(int w, int h) {
        Level l = new PrisonLevel();
        l.setSize(w, h);
        return l;
    }

    public static void main(String[] args) throws Exception {
        Game.version = "test";
        RustLibrary.ensureLoaded();
        Field enabled = WaterPainter.class.getDeclaredField("available");
        enabled.setAccessible(true);
        Method nativePaint = WaterPainter.class.getDeclaredMethod("nativePaint", int.class, int.class,
                int.class, int[].class, int.class, boolean[].class, int[].class, int.class, int.class);
        nativePaint.setAccessible(true);
        java.util.Random input = new java.util.Random(211);
        Painter painter = new Painter();
        int mixed = 0;
        for (int f = 0; f < 720; f++) {
            int w = 11 + input.nextInt(25), h = 11 + input.nextInt(25);
            Level l = level(w, h);
            for (int i = 0; i < l.length(); i++) {
                l.map[i] = input.nextInt(4) == 0 ? Terrain.WALL : Terrain.EMPTY;
            }
            final int[] hooks = {0, 0};
            ArrayList<Room> rooms = new ArrayList<>();
            if (f % 4 != 0) {
                Room a = new CaveRoom(), b = new CaveRoom();
                a.set(1, 1, w/2, h/2);
                b.set(2, 2, w-2, h-2);
                rooms.add(a);
                if (f % 2 == 1) {
                    Room custom = new CaveRoom() {
                        @Override public boolean canPlaceWater(Point p) {
                            hooks[0]++;
                            // Observe previous rooms' water before deciding.
                            if (l.map[l.pointToCell(p)] == Terrain.WATER) hooks[1]++;
                            if (p.x == 2 && p.y == 2) l.map[w+1] = Terrain.EMPTY;
                            return Random.Float() < .55f;
                        }
                    };
                    custom.set(2, 2, w/2+1, h/2+1);
                    rooms.add(custom);
                    rooms.add(b);
                    rooms.add(custom);
                    mixed++;
                } else {
                    rooms.add(b);
                }
            }
            int[] initial = l.map.clone();
            long seed = input.nextLong();
            painter.setWater(.02f + input.nextFloat() * .85f, input.nextInt(4));
            enabled.setBoolean(null, false);
            Random.pushGenerator(seed);
            painter.run(l, rooms);
            int[] expected = l.map.clone(), count = hooks.clone();
            long tail = Random.Long();
            Random.popGenerator();
            enabled.setBoolean(null, true);
            l.map = initial.clone();
            Arrays.fill(hooks, 0);
            Random.pushGenerator(seed);
            painter.run(l, rooms);
            check(Random.Long() == tail, "water RNG", f);
            Random.popGenerator();
            check(Arrays.equals(expected, l.map), "terrain", f);
            check(Arrays.equals(hooks, count), "hook count and observed map", f);
            check(enabled.getBoolean(null), "JNI symbol", f);

            // Verify the native entry directly instead of allowing silent fallback.
            boolean[] lake = new boolean[l.length()];
            for (int i = 0; i < lake.length; i++) lake[i] = input.nextBoolean();
            l.map = initial.clone();
            int[] desired = initial.clone();
            for (int i = 0; i < desired.length; i++)
                if (lake[i] && desired[i] == Terrain.EMPTY) desired[i] = Terrain.WATER;
            check((Boolean) nativePaint.invoke(null, w, h, 1, new int[]{0,0,w-1,h-1}, 4,
                    lake, l.map, Terrain.EMPTY, Terrain.WATER), "native rectangle entry", f);
            check(Arrays.equals(desired, l.map), "direct terrain", f);
        }
        Level l = level(10,10);
        boolean[] lake = new boolean[l.length()];
        Arrays.fill(lake, true);
        Arrays.fill(l.map, Terrain.EMPTY);
        int[] initial = l.map.clone();
        check(!(Boolean) nativePaint.invoke(null, 10, 10, 2, new int[]{1,100}, 2,
                lake, l.map, Terrain.EMPTY, Terrain.WATER), "invalid input", 720);
        check(Arrays.equals(initial, l.map), "atomic failure", 720);
        System.out.println("Water overlay: 720 painter fixtures (" + mixed
                + " mixed custom hooks), direct masks, RNG and atomic fallback");
    }
}
