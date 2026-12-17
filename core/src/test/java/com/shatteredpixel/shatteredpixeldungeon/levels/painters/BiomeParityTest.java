// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.levels.painters;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.levels.Level;
import com.shatteredpixel.shatteredpixeldungeon.levels.PrisonLevel;
import com.shatteredpixel.shatteredpixeldungeon.levels.Terrain;
import com.shatteredpixel.shatteredpixeldungeon.levels.rooms.Room;
import com.shatteredpixel.shatteredpixeldungeon.levels.rooms.special.ShopRoom;
import com.shatteredpixel.shatteredpixeldungeon.levels.rooms.standard.CaveRoom;
import com.shatteredpixel.shatteredpixeldungeon.levels.rooms.standard.ChasmBridgeRoom;
import com.shatteredpixel.shatteredpixeldungeon.levels.rooms.standard.FissureRoom;
import com.watabou.noosa.Game;
import com.watabou.utils.Random;
import java.lang.reflect.Field;
import java.util.ArrayList;
import java.util.Arrays;

public final class BiomeParityTest {
    private static void check(boolean ok, String message) {
        if (!ok) throw new AssertionError(message);
    }

    public static void main(String[] args) throws Exception {
        Game.version = "test";
        Field enabled = BiomePainter.class.getDeclaredField("available");
        enabled.setAccessible(true);
        java.util.Random input = new java.util.Random(880216);
        RegularPainter[] painters = {new SewerPainter(), new PrisonPainter(), new CityPainter(), new HallsPainter()};
        int[] kinds = {1, 2, 4, 5};
        int[] tiles = {4,4,4,4,1,1,1,1,1,0,0,0,29,29,14,12,33,34,16,21,22,27,18,32,37,39};
        int[] depths = {1,16,17,18,19,20,21,22,Integer.MIN_VALUE,Integer.MAX_VALUE};
        for (int f = 0; f < 400; f++) {
            Level l = new PrisonLevel();
            int w = 8 + input.nextInt(54), h = 8 + input.nextInt(54);
            l.setSize(w, h);
            int[] original = l.map;
            for (int i = 0; i < l.length(); i++) {
                original[i] = f % 9 == 0 ? i % 40 : tiles[input.nextInt(tiles.length)];
            }
            int[] initial = original.clone();
            Dungeon.depth = depths[f % depths.length];
            ArrayList<Room> rooms = new ArrayList<>();
            if (f % 5 != 0) {
                rooms.add(new CaveRoom());
                rooms.add(new ShopRoom());
                rooms.add(new FissureRoom());
                rooms.add(new ChasmBridgeRoom());
                for (int i = 0; i < rooms.size(); i++) rooms.get(i).set(i, i, w-1, h-1);
                rooms.add(rooms.get(0));
            }
            long seed = input.nextLong();
            for (int j = 0; j < kinds.length; j++) {
                enabled.setBoolean(null, false);
                System.arraycopy(initial, 0, original, 0, initial.length);
                Random.pushGenerator(seed);
                Random.Int(1073741825);
                painters[j].decorate(l, rooms);
                int[] expected = original.clone();
                long tail = Random.Long();
                Random.popGenerator();
                enabled.setBoolean(null, true);
                for (int run = 0; run < 2; run++) {
                    System.arraycopy(initial, 0, original, 0, initial.length);
                    Random.pushGenerator(seed);
                    Random.Int(1073741825);
                    if (run == 0) check(BiomePainter.paint(kinds[j], l, rooms), "JNI rejected");
                    else painters[j].decorate(l, rooms);
                    check(l.map == original && Arrays.equals(expected, original), "map " + kinds[j] + "/" + f);
                    check(Random.Long() == tail, "RNG " + kinds[j] + "/" + f);
                    Random.popGenerator();
                }
            }
        }
        Level l = new PrisonLevel();
        l.setSize(10, 10);
        Arrays.fill(l.map, Terrain.EMPTY);
        ArrayList<Room> rooms = new ArrayList<>();
        Room bad = new CaveRoom();
        bad.set(1, 1, 11, 8);
        rooms.add(bad);
        int[] before = l.map.clone();
        Random.pushGenerator(235);
        check(!BiomePainter.paint(BiomePainter.PRISON, l, rooms), "invalid bounds");
        long tail = Random.Long();
        Random.popGenerator();
        Random.pushGenerator(235);
        check(Arrays.equals(before, l.map) && tail == Random.Long(), "non-atomic rejection");
        Random.popGenerator();
        System.out.println("Biome decoration: 1600 maps, direct JNI, live painters, RNG and atomic rejection OK");
    }
}
