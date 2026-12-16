// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.levels.features;

import com.shatteredpixel.shatteredpixeldungeon.levels.rooms.Room;
import com.shatteredpixel.shatteredpixeldungeon.levels.rooms.connection.MazeConnectionRoom;
import com.watabou.utils.Random;
import com.watabou.utils.Rect;
import java.lang.reflect.Field;
import java.util.Arrays;
import java.util.ArrayList;

public final class MazeParityTest {
    private static final Rect CROP = new Rect(2, 3, 17, 15);

    private static void check(boolean ok, String why) {
        if (!ok) throw new AssertionError(why);
    }

    private static void prelude(int n) {
        Random.Float();
        Random.Long();
        Random.shuffle(new ArrayList<>(Arrays.asList(1, 2, 3, 4, 5)));
        for (int i = 0; i < n; i++) Random.Int(1073741825); // frequent rejections
        Random.pushGenerator(5);
        Random.Int();
        Random.popGenerator();
    }

    public static void main(String[] args) throws Exception {
        Field available = Maze.class.getDeclaredField("available");
        available.setAccessible(true);
        java.util.Random inputs = new java.util.Random(712);
        for (int n = 0; n < 240; n++) {
            long seed = n == 0 ? Long.MIN_VALUE : n == 1 ? Long.MAX_VALUE : inputs.nextLong();
            Maze.allowDiagonals = (n & 1) == 0;
            int w = 3 + inputs.nextInt(24), h = 3 + inputs.nextInt(24);
            MazeConnectionRoom room = new MazeConnectionRoom();
            room.set(5, 4, 5+w-1, 4+h-1);
            room.connected.put(new MazeConnectionRoom(), new Room.Door(5, 5));
            room.connected.put(new MazeConnectionRoom(), new Room.Door(5+w-1, 4+h-2));
            int[] terrain = new int[23*17];
            for (int i = 0; i < terrain.length; i++) terrain[i] = inputs.nextInt(5);
            terrain[2+3*23] = 4;
            boolean[][] old = new boolean[w][h], fresh = new boolean[w][h];
            for (int x = 0; x < w; x++) for (int y = 0; y < h; y++)
                old[x][y] = fresh[x][y] = x == 0 || y == 0 || inputs.nextInt(8) == 0;

            boolean[][] copy = Arrays.stream(fresh).map(boolean[]::clone).toArray(boolean[][]::new);
            available.setBoolean(null, false);
            Random.pushGenerator(seed);
            prelude(n);
            boolean[][] expectedRoom = Maze.generate(room);
            long checkpoint = Random.Long();
            boolean[][] expectedTerrain = Maze.generate(CROP, terrain, 23, 4);
            Maze.generate(old);
            long tail = Random.Long();
            Random.popGenerator();

            available.setBoolean(null, true);
            Random.pushGenerator(seed);
            prelude(n);
            boolean[][] actualRoom = new boolean[w][h];
            check(Maze.tryGenerate(actualRoom, new int[]{0,1,w-1,h-2}, null,0,0,0,0), "room JNI");
            check(Arrays.deepEquals(expectedRoom, actualRoom), "room " + n);
            check(Random.Long() == checkpoint, "room RNG " + n);
            boolean[][] actualTerrain = new boolean[CROP.width()][CROP.height()];
            check(Maze.tryGenerate(actualTerrain,null,terrain,2,3,23,4), "terrain JNI");
            check(Arrays.deepEquals(expectedTerrain, actualTerrain), "terrain " + n);
            check(Maze.tryGenerate(fresh,null,null,0,0,0,0), "mask JNI");
            check(Arrays.deepEquals(old, fresh), "mask " + n);
            check(Random.Long() == tail, "following draw " + n);
            Random.popGenerator();

            Random.pushGenerator(seed);
            prelude(n);
            check(Arrays.deepEquals(expectedRoom, Maze.generate(room)), "room dispatch");
            check(Random.Long() == checkpoint, "dispatch RNG");
            check(Arrays.deepEquals(expectedTerrain, Maze.generate(CROP, terrain, 23, 4)), "crop dispatch");
            check(Maze.generate(copy) == copy && Arrays.deepEquals(old,copy), "in-place dispatch");
            check(Random.Long() == tail && available.getBoolean(null), "dispatch tail");
            Random.popGenerator();
        }
        for (boolean enabled : new boolean[]{false, true}) {
            available.setBoolean(null,enabled);
            boolean[][] blank = new boolean[4][2];
            check(Maze.generate(blank) == blank && !blank[0][0], "blank mask");
            boolean[][] bounded = Maze.generate(new Rect(0, 0, 9, 7));
            check(bounded.length == 10 && bounded[0].length == 8 && bounded[0][0], "default perimeter");
            check(Maze.generate(0,0).length == 0,"empty dimensions");
        }
        Random.pushGenerator(17);
        long first = Random.Long();
        Random.popGenerator();
        Random.pushGenerator(17);
        check(!Maze.tryGenerate(new boolean[3][2], new int[]{3,1},null,0,0,0,0), "bad door");
        check(Maze.tryGenerate(new boolean[3][2],null,null,0,0,0,0), "empty");
        check(Random.Long() == first, "rejected and empty requests must not consume random draws");
        Random.popGenerator();
        System.out.println("Maze parity: 720 masks and matching nested RNG streams");
    }
}
