// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.levels;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.levels.features.LevelTransition;
import com.shatteredpixel.shatteredpixeldungeon.tiles.CustomTilemap;
import com.watabou.noosa.Game;
import com.watabou.utils.Bundle;
import com.watabou.utils.PathFinder;
import com.watabou.utils.Random;
import java.lang.reflect.Field;
import java.util.ArrayList;
import java.util.Arrays;

public final class HallsArenaParityTest {
    private static void check(boolean condition, String why) {
        if (!condition) throw new AssertionError(why);
    }
    private static class Custom extends HallsBossLevel {
        @Override public int distance(int a, int b) { return super.distance(a,b) + 10; }
    }

    private static HallsBossLevel init(boolean custom, boolean chasm) {
        HallsBossLevel level = custom ? new Custom() : new HallsBossLevel();
        level.feeling = chasm ? Level.Feeling.CHASM : Level.Feeling.NONE;
        level.transitions = new ArrayList<>();
        level.customTiles = new ArrayList<>();
        level.customTerrain = new ArrayList<>();
        level.customWalls = new ArrayList<>();
        return level;
    }

    private static final class Result {
        HallsBossLevel level;
        int[] distances;
        long rng;
        boolean valid;
    }

    private static Result run(Field enabled, boolean nativeMode, long seed, boolean custom,
                              boolean chasm, int skip) throws Exception {
        enabled.setBoolean(null, nativeMode);
        Result result = new Result();
        HallsBossLevel level = result.level = init(custom, chasm);
        Dungeon.level = level;
        Random.pushGenerator(seed);
        try {
            for (int i = 0; i < skip; i++) Random.Int();
            result.valid = level.build();
            result.rng = Random.Long();
            result.distances = PathFinder.distance.clone();
        } finally {
            Random.popGenerator();
        }
        return result;
    }

    private static void same(Result a, Result b, String why) {
        check(a.valid == b.valid, why + " reachability");
        check(a.rng == b.rng, why + " RNG");
        check(Arrays.equals(a.level.map, b.level.map), why + " map");
        check(Arrays.equals(a.level.passable, b.level.passable), why + " passability");
        check(Arrays.equals(a.distances, b.distances), why + " pathfinder side effects");
        check(a.level.entrance() == b.level.entrance() && a.level.exit() == b.level.exit(), why + " transitions");
        check(a.level.transitions.size() == 2 && b.level.transitions.size() == 2, why + " transition count");
        for (int i = 0; i < 2; i++) {
            LevelTransition x = a.level.transitions.get(i), y = b.level.transitions.get(i);
            Bundle save = new Bundle();
            y.storeInBundle(save);
            LevelTransition restored = new LevelTransition();
            restored.restoreFromBundle(save);
            check(x.centerCell == y.centerCell && x.left == y.left && x.right == y.right
                    && x.top == y.top && x.bottom == y.bottom && x.destDepth == y.destDepth
                    && x.destBranch == y.destBranch && x.type == y.type && x.destType == y.destType,
                    why + " transition bounds/destination");
            check(restored.centerCell == x.centerCell && restored.type == x.type
                    && restored.destType == x.destType && restored.destDepth == x.destDepth
                    && restored.destBranch == x.destBranch && restored.left == x.left
                    && restored.right == x.right && restored.top == x.top && restored.bottom == x.bottom,
                    why + " transition save");
        }
        check(a.level.customTiles.size() == 1 && b.level.customTiles.size() == 1
                && a.level.customWalls.size() == 1 && b.level.customWalls.size() == 1, why + " visuals count");
        CustomTilemap[] x = {a.level.customTiles.get(0), a.level.customWalls.get(0)};
        CustomTilemap[] y = {b.level.customTiles.get(0), b.level.customWalls.get(0)};
        for (int i = 0; i < 2; i++) {
            check(x[i].getClass() == y[i].getClass() && x[i].tileX == y[i].tileX
                    && x[i].tileY == y[i].tileY && x[i].tileW == y[i].tileW && x[i].tileH == y[i].tileH,
                    why + " visuals");
        }
    }

    public static void main(String[] args) throws Exception {
        Game.version = "test";
        Dungeon.depth = 25;
        Dungeon.branch = 0;
        Field enabled = HallsBossLevel.class.getDeclaredField("rustArenaAvailable");
        enabled.setAccessible(true);
        int[] original = Terrain.flags.clone();
        int valid = 0, retries = 0;
        java.util.Random seeds = new java.util.Random(5298);
        try {
            for (int i = 0; i < 640; i++) {
                long seed = seeds.nextLong();
                Dungeon.branch = i % 3;
                System.arraycopy(original, 0, Terrain.flags, 0, original.length);
                Terrain.flags[Terrain.REGION_DECO] = i%7 == 0 ? Terrain.PASSABLE : original[Terrain.REGION_DECO];
                if (i%17 == 0) Arrays.fill(Terrain.flags, 0);
                boolean chasm = i%2 == 0;
                boolean custom = i%8 == 0;
                Result java = run(enabled, false, seed, custom, chasm, i%17);
                Result rust = run(enabled, true, seed, custom, chasm, i%17);
                same(java,rust,"seed " + i);
                if (rust.valid) valid++; else retries++;
            }
        } finally {
            System.arraycopy(original, 0, Terrain.flags, 0, original.length);
        }
        // Direct JNI validation and atomic rejection before consuming RNG.
        int[] map = new int[1024], metadata = {123, 456};
        boolean[] passable = new boolean[1024];
        Arrays.fill(map, 53);
        Arrays.fill(passable, true);
        check(HallsBossLevel.nativeBuildArena(1,0,false,map,passable,new int[10],metadata) == -1,
                "invalid flag payload accepted");
        check(map[0] == 53 && map[1023] == 53 && passable[0] && passable[1023]
                && Arrays.equals(metadata,new int[]{123,456}), "invalid payload mutated outputs");
        check(HallsBossLevel.nativeBuildArena(1,0,false,map,passable,Terrain.flags,metadata)>=0,
                "direct JNI did not generate valid map");
        check(metadata[0] % 32 == 16 && metadata[1] == 304
                && map[metadata[0]] == Terrain.ENTRANCE, "direct JNI metadata");
        check(valid > 0 && retries > 0, "test did not exercise both path decisions");
        System.out.println("Halls arena: 640 seeded maps, " + valid + " accepted, " + retries
                + " retries, transitions/visuals/flags/pathfinder/RNG and custom fallback OK");
    }
}
