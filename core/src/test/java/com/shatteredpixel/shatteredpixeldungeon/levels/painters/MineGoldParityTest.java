// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.levels.painters;

import com.shatteredpixel.shatteredpixeldungeon.items.Heap;
import com.shatteredpixel.shatteredpixeldungeon.items.quest.DarkGold;
import com.shatteredpixel.shatteredpixeldungeon.levels.Level;
import com.shatteredpixel.shatteredpixeldungeon.levels.MiningLevel;
import com.shatteredpixel.shatteredpixeldungeon.levels.Terrain;
import com.shatteredpixel.shatteredpixeldungeon.levels.rooms.Room;
import com.shatteredpixel.shatteredpixeldungeon.levels.rooms.quest.MineSecretRoom;
import com.shatteredpixel.shatteredpixeldungeon.levels.rooms.standard.CaveRoom;
import com.watabou.noosa.Game;
import com.watabou.utils.Point;
import com.watabou.utils.Random;
import com.watabou.utils.SparseArray;
import java.lang.reflect.Field;
import java.util.ArrayList;
import java.util.Arrays;

public final class MineGoldParityTest {
    private static void check(boolean ok, String why) {
        if (!ok) throw new AssertionError(why);
    }

    public static void main(String[] args) throws Exception {
        Game.version = "test";
        Field enabled = MineGold.class.getDeclaredField("available");
        Field remaining = MiningLevelPainter.class.getDeclaredField("goldToAdd");
        enabled.setAccessible(true);
        remaining.setAccessible(true);
        MiningLevelPainter painter = new MiningLevelPainter();
        java.util.Random fixture = new java.util.Random(38941);
        int overshoots = 0;
        for (int f = 0; f < 600; f++) {
            Level level = new MiningLevel();
            int w = 29 + f % 7;
            level.setSize(w, 30);
            level.heaps = new SparseArray<>();
            Heap heap = new Heap();
            heap.items.add(new DarkGold().quantity(1 + f%4));
            level.heaps.put(2, heap);
            int[] map = level.map;
            Arrays.fill(map, Terrain.WALL);
            ArrayList<Room> rooms = new ArrayList<>();
            for (int x = 0; x <= 18; x += 9) {
                for (int y = 0; y <= 18; y += 9) {
                    Room room = x == 9 && y == 9 ? new MineSecretRoom() : new CaveRoom();
                    room.set(x, y, x+9, y+9);
                    rooms.add(room);
                    for (int i = x+1; i < x+9; i++) {
                        for (int j = y+1; j < y+9; j++) {
                            map[i+w*j] = fixture.nextInt(5) == 0 ? Terrain.WALL : Terrain.EMPTY;
                        }
                    }
                }
            }
            if (f%2 == 0) rooms.add(rooms.get(0));
            if (f%3 == 0) map[1+w] = Terrain.WALL_DECO;
            int[] initial = map.clone();
            int target = f % 6 == 0 ? 0 : 2 + fixture.nextInt(67);
            long seed = fixture.nextLong();
            ArrayList<Room> expected = new ArrayList<>(rooms);
            enabled.setBoolean(null, false);
            Random.pushGenerator(seed);
            Random.Int(1073741825);
            painter.setGold(target);
            painter.generateGold(level, expected);
            int[] gold = map.clone();
            int left = remaining.getInt(painter);
            if (target > 6 && left == -1) overshoots++;
            long tail = Random.Long();
            Random.popGenerator();
            enabled.setBoolean(null, true);
            for (int mode = 0; mode < 2; mode++) {
                ArrayList<Room> actual = new ArrayList<>(rooms);
                System.arraycopy(initial, 0, map, 0, map.length);
                Random.pushGenerator(seed);
                Random.Int(1073741825);
                if (mode == 0) {
                    Integer result = MineGold.place(level, actual, target);
                    check(result != null && result == left, "native budget " + f);
                } else {
                    painter.setGold(target);
                    painter.generateGold(level, actual);
                    check(remaining.getInt(painter) == left, "painter budget " + f);
                }
                check(level.map == map && Arrays.equals(gold, map), "tiles " + f);
                for (int i = 0; i < actual.size(); i++) check(actual.get(i) == expected.get(i), "room order");
                check(Random.Long() == tail, "RNG " + f);
                Random.popGenerator();
            }
        }
        check(overshoots > 0, "optional extra gold never exercised");
        Level level = new MiningLevel();
        level.setSize(9,9);
        Arrays.fill(level.map, Terrain.WALL);
        level.heaps = new SparseArray<>();
        ArrayList<Room> rooms = new ArrayList<>();
        Room room = new CaveRoom();
        room.set(1,1,7,7);
        rooms.add(room);
        // StandardRoom construction rolls a size category before the test stream.
        Room custom = new CaveRoom() {
            @Override public boolean inside(Point point) { throw new AssertionError("preflight hook"); }
        };
        Random.pushGenerator(61);
        check(MineGold.place(level, rooms, 10) == 10, "stalled mine");
        rooms.add(custom);
        check(MineGold.place(level, rooms, 1) == null, "custom room");
        long tail = Random.Long();
        Random.popGenerator();
        Random.pushGenerator(61);
        check(tail == Random.Long(), "rejection advanced RNG");
        Random.popGenerator();
        System.out.println("Mine gold: 600 map, quota, room permutation and RNG checks, " + overshoots + " vein overshoots, stall and hook rejection OK");
    }
}
