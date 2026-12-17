// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.levels;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.levels.features.LevelTransition;
import com.watabou.noosa.Game;
import com.watabou.utils.Bundle;
import com.watabou.utils.Random;

import java.util.ArrayList;
import java.util.Arrays;

public final class AmuletFloorParityTest {
    private static final class Legacy extends LastLevel {}

    private static void check(boolean ok, String message) {
        if (!ok) throw new AssertionError(message);
    }

    private static void begin(long seed, int skip) {
        Random.pushGenerator(seed);
        Random.Long();
        for (int i = 0; i < skip; i++) Random.Int(1073741825);
    }

    private static void build(LastLevel level) {
        Dungeon.level = level;
        level.transitions = new ArrayList<>();
        level.customTiles = new ArrayList<>();
        level.customWalls = new ArrayList<>();
        level.customTerrain = new ArrayList<>();
        check(level.build(), "build");
        check(level.transitions.size() == 1 && level.customTiles.size() == 2
                && level.customWalls.size() == 1 && level.viewDistance == 4, "visuals");
        Bundle save = new Bundle();
        level.transitions.get(0).storeInBundle(save);
        LevelTransition entry = new LevelTransition();
        entry.restoreFromBundle(save);
        check(entry.centerCell == 872 && entry.left == 7 && entry.right == 9
                && entry.top == 54 && entry.bottom == 56 && entry.destDepth == 25
                && entry.destBranch == Dungeon.branch
                && entry.type == LevelTransition.Type.REGULAR_ENTRANCE, "saved entry");
    }

    public static void main(String[] args) {
        Game.version = "test";
        Dungeon.depth = 26;
        java.util.Random seeds = new java.util.Random(369);
        for (int i = 0; i < 512; i++) {
            long seed = i == 0 ? Long.MIN_VALUE : i == 1 ? Long.MAX_VALUE : seeds.nextLong();
            Dungeon.branch = i % 3;
            begin(seed, i % 30);
            Legacy legacy = new Legacy();
            build(legacy);
            long tail = Random.Long();
            Random.popGenerator();

            begin(seed, i % 30);
            LastLevel current = new LastLevel();
            build(current);
            check(Arrays.equals(legacy.map, current.map) && Random.Long() == tail, "dispatch " + i);
            Random.popGenerator();

            begin(seed, i % 30);
            Arrays.fill(current.map, -1);
            check(Random.runNativeBatch((s, n) -> LastLevel.nativeTerrain(s, n, current.map)), "JNI");
            check(Arrays.equals(legacy.map, current.map) && Random.Long() == tail, "JNI " + i);
            Random.popGenerator();
        }
        int[] small = new int[1023];
        Arrays.fill(small, 123);
        check(LastLevel.nativeTerrain(0, 0, small) == -1 && small[500] == 123, "short map");
        check(LastLevel.nativeTerrain(0, -1, new int[1024]) == -1, "negative draw count");
        check(LastLevel.nativeTerrain(0, 0, null) == -1, "null map");
        System.out.println("Amulet terrain parity: 512 maps, RNG continuation, transitions and fallback OK");
    }
}
