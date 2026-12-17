// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.levels.painters;

import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Rat;
import com.shatteredpixel.shatteredpixeldungeon.items.Heap;
import com.shatteredpixel.shatteredpixeldungeon.levels.Level;
import com.shatteredpixel.shatteredpixeldungeon.levels.PrisonLevel;
import com.shatteredpixel.shatteredpixeldungeon.levels.Terrain;
import com.shatteredpixel.shatteredpixeldungeon.levels.rooms.Room;
import com.shatteredpixel.shatteredpixeldungeon.levels.rooms.standard.CaveRoom;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustLibrary;
import com.watabou.noosa.Game;
import com.watabou.utils.Point;
import com.watabou.utils.Random;
import com.watabou.utils.SparseArray;

import java.lang.reflect.Field;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashSet;

public final class GrassOverlayParityTest {
    private static final class Painter extends RegularPainter {
        @Override protected void decorate(Level l, ArrayList<Room> rooms) { }
        void run(Level l, ArrayList<Room> rooms) { paintGrass(l, rooms); }
    }

    private static void check(boolean ok, String reason, int fixture) {
        if (!ok) throw new AssertionError(reason + " at " + fixture);
    }

    private static Level level(int w, int h) {
        Level l = new PrisonLevel();
        l.setSize(w, h);
        l.mobs = new HashSet<>();
        l.heaps = new SparseArray<>();
        return l;
    }

    private static void seed(long seed) {
        Random.pushGenerator(seed);
        Random.Int(1073741825);
        Random.Float();
    }

    public static void main(String[] args) throws Exception {
        Game.version = "test";
        RustLibrary.ensureLoaded();
        Field enabled = GrassPainter.class.getDeclaredField("available");
        enabled.setAccessible(true);
        java.util.Random input = new java.util.Random(781);
        Painter painter = new Painter();
        int direct = 0, custom = 0;
        for (int f = 0; f < 640; f++) {
            final int fixture = f;
            int w = 11 + input.nextInt(24), h = 11 + input.nextInt(24);
            Level l = level(w, h);
            for (int y = 1; y < h-1; y++) for (int x = 1; x < w-1; x++) {
                l.map[y*w+x] = input.nextInt(6) == 0 ? Terrain.WALL : Terrain.EMPTY;
            }
            Rat rat = new Rat();
            rat.pos = 3*w+3;
            l.mobs.add(rat);
            Heap heap = new Heap();
            heap.pos = 4*w+4;
            l.heaps.put(heap.pos, heap);
            l.heaps.put(5*w+5, null); // null-valued entry does not occupy the tile
            ArrayList<Room> rooms = new ArrayList<>();
            final int[] calls = {0};
            boolean customRoom = f % 4 == 1;
            if (f % 4 != 0) {
                Room a = new CaveRoom();
                a.set(1, 1, w-2, h-2);
                Room b = customRoom ? new CaveRoom() {
                    @Override public boolean canPlaceGrass(Point p) {
                        calls[0]++;
                        // Consume RNG and mutate an earlier candidate. The
                        // explicit native path must not evaluate the hook twice
                        // or re-filter the original list against the new map.
                        if (p.x == 2 && p.y == 2) l.map[w+1] = Terrain.WALL;
                        return Random.Float() < .7f;
                    }
                } : new CaveRoom();
                b.set(2, 2, w/2, h/2);
                rooms.add(a);
                rooms.add(b);
                if (f % 8 == 3) rooms.add(a); // repeated candidates keep every draw
            }
            int[] initial = l.map.clone();
            long seed = input.nextLong();
            painter.setGrass(.08f + input.nextFloat() * .75f, input.nextInt(4));
            enabled.setBoolean(null, false);
            seed(seed);
            painter.run(l, rooms);
            int[] expected = l.map.clone();
            long tail = Random.Long();
            Random.popGenerator();
            int expectedCalls = calls[0];

            enabled.setBoolean(null, true);
            l.map = initial.clone();
            calls[0] = 0;
            seed(seed);
            painter.run(l, rooms);
            check(Arrays.equals(expected, l.map), "painter terrain", fixture);
            check(Random.Long() == tail, "RNG tail", fixture);
            Random.popGenerator();
            check(calls[0] == expectedCalls, "custom hook calls", fixture);
            if (customRoom) custom++;
            else direct++;

            boolean[] mask = new boolean[l.length()];
            Arrays.fill(mask, true);
            l.map = initial.clone();
            seed(seed);
            int beforeCalls = calls[0];
            boolean accepted = GrassPainter.tryRooms(l, rooms, mask);
            check(accepted != customRoom && calls[0] == beforeCalls, "native rectangle entry", fixture);
            Random.popGenerator();
            ArrayList<Integer> eligible = new ArrayList<>(Arrays.asList(w+1, w+1, rat.pos, heap.pos));
            seed(seed);
            check(GrassPainter.tryCells(l, eligible, mask), "native explicit entry", fixture);
            Random.popGenerator();
            check(l.map[rat.pos] == Terrain.GRASS && l.map[heap.pos] == Terrain.GRASS, "occupied grass", fixture);
        }

        // Unoccupied border cells with invalid neighbours decline before any
        // write or RNG change. Occupied border cells skip neighbour reads.
        Level l = level(10, 10);
        boolean[] mask = new boolean[l.length()];
        Arrays.fill(mask, true);
        int[] before = l.map.clone();
        ArrayList<Integer> bad = new ArrayList<>(Arrays.asList(11, 0));
        seed(7);
        check(!GrassPainter.tryCells(l, bad, mask), "invalid border fallback", 640);
        long actual = Random.Long();
        Random.popGenerator();
        seed(7);
        check(Random.Long() == actual && Arrays.equals(before, l.map), "atomic fallback", 640);
        Random.popGenerator();
        l.heaps.put(0, new Heap());
        seed(8);
        check(GrassPainter.tryCells(l, bad, mask) && l.map[0] == Terrain.GRASS, "occupied border", 640);
        Random.popGenerator();
        System.out.println("Grass overlay: " + direct + " rectangle/whole-map and " + custom
                + " custom-hook fixtures, map, RNG, occupancy and fallback");
    }
}
