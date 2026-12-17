// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.levels.painters;

import com.shatteredpixel.shatteredpixeldungeon.levels.CavesLevel;
import com.shatteredpixel.shatteredpixeldungeon.levels.Level;
import com.shatteredpixel.shatteredpixeldungeon.levels.Terrain;
import com.shatteredpixel.shatteredpixeldungeon.levels.rooms.Room;
import com.shatteredpixel.shatteredpixeldungeon.levels.rooms.quest.BlacksmithRoom;
import com.shatteredpixel.shatteredpixeldungeon.levels.rooms.standard.CaveRoom;
import com.shatteredpixel.shatteredpixeldungeon.levels.traps.AlarmTrap;
import com.shatteredpixel.shatteredpixeldungeon.tiles.DungeonTileSheet;
import com.watabou.noosa.Game;
import com.watabou.utils.Random;
import com.watabou.utils.SparseArray;
import java.lang.reflect.Field;
import java.util.ArrayList;
import java.util.Arrays;

public final class CaveTerrainParityTest {
    private static final class Custom extends CavesPainter {
        int calls;
        @Override protected void generateGold(Level level, ArrayList<Room> rooms) {
            calls++;
            level.map[0] = Arrays.hashCode(level.map) ^ level.traps.size ^ Random.Int();
        }
    }

    private static void check(boolean condition, String why) {
        if (!condition) throw new AssertionError(why);
    }

    private static void reset(Level level, int[] initial) {
        System.arraycopy(initial, 0, level.map, 0, initial.length);
        level.traps = new SparseArray<>();
        for (int i = 0; i < initial.length; i++) {
            if (initial[i] == Terrain.TRAP || initial[i] == Terrain.SECRET_TRAP)
                level.traps.put(i, new AlarmTrap().set(i));
        }
    }

    public static void main(String[] args) throws Exception {
        Game.version = "test";
        Field enabled = CaveTerrain.class.getDeclaredField("available");
        enabled.setAccessible(true);
        java.util.Random input = new java.util.Random(172);
        int removed = 0;
        int[] tiles = {1,1,1,1,4,4,15,18,29,33,34,16,17,14,39};
        for (int f = 0; f < 480; f++) {
            int w = 20 + input.nextInt(16), h = 20 + input.nextInt(16);
            Level level = new CavesLevel();
            level.setSize(w, h);
            int[] map = level.map;
            for (int i = 0; i < map.length; i++) map[i] = tiles[input.nextInt(tiles.length)];
            ArrayList<Room> rooms = new ArrayList<>();
            for (int x = 1; x + 7 < w; x += 8) {
                for (int y = 1; y + 7 < h; y += 8) {
                    Room r = input.nextInt(6) == 0 ? new BlacksmithRoom() : new CaveRoom();
                    r.set(x, y, x+7, y+7);
                    rooms.add(r);
                    for (int i = 0; i < 8; i++) {
                        map[x+i+w*y] = map[x+i+w*(y+7)] = Terrain.WALL;
                        map[x+w*(y+i)] = map[x+7+w*(y+i)] = Terrain.WALL;
                    }
                    map[x+1+w*(y+1)] = Terrain.SECRET_TRAP;
                    if (input.nextBoolean()) r.connected.put(new CaveRoom(), new Room.Door(x,y+1));
                    if (input.nextBoolean()) r.connected.put(new CaveRoom(), null);
                    if (input.nextBoolean()) map[x+5+w*(y+6)] = Terrain.TRAP;
                }
            }
            Room small = new CaveRoom();
            small.set(2,2,5,5);
            rooms.add(small);
            if (f%3 == 0) rooms.add(rooms.get(0));
            if (f%4 == 0) DungeonTileSheet.directVisuals.put(50, DungeonTileSheet.directVisuals.get(Terrain.EMPTY));
            else DungeonTileSheet.directVisuals.remove(50);
            map[w] = 50;
            map[0] = Terrain.WALL;
            int[] initial = map.clone();
            long seed = input.nextLong();
            boolean gold = f % 2 == 0;
            Custom custom = new Custom();
            CavesPainter painter = gold ? new CavesPainter() : custom;
            enabled.setBoolean(null, false);
            reset(level, initial);
            int start = level.traps.size;
            Random.pushGenerator(seed);
            Random.Long();
            painter.decorate(level, rooms);
            int[] expected = map.clone();
            int[] keys = level.traps.keyArray();
            removed += start - keys.length;
            long tail = Random.Long();
            Random.popGenerator();
            enabled.setBoolean(null, true);
            for (int mode = 0; mode < 2; mode++) {
                reset(level, initial);
                Random.pushGenerator(seed);
                Random.Long();
                custom.calls = 0;
                if (mode == 0) {
                    check(CaveTerrain.paint(level, rooms, gold), "JNI rejected " + f);
                    if (!gold) custom.generateGold(level, rooms);
                } else painter.decorate(level, rooms);
                check(custom.calls == (gold ? 0 : 1), "gold callback");
                check(map == level.map && Arrays.equals(expected, map), "map " + f);
                check(Arrays.equals(keys, level.traps.keyArray()), "trap removal " + f);
                check(tail == Random.Long(), "RNG " + f);
                Random.popGenerator();
            }
        }
        check(removed > 0, "no trap removals exercised");
        System.out.println("Caves: 480 maps, " + removed + " trap removals, mutable floor visuals, doors, gold callbacks and RNG OK");
    }
}
