// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.levels;

import com.shatteredpixel.shatteredpixeldungeon.levels.features.Maze;
import com.watabou.utils.Random;
import java.lang.reflect.Field;
import java.util.Arrays;

/** Optional Linux host microbenchmark. No timing assertions or device FPS estimates. */
public final class CampaignGenerationBench {
    private static volatile int sink;

    private static long trial(boolean maze, boolean batch, int runs) throws Exception {
        Field flag = maze ? Maze.class.getDeclaredField("available")
                          : Patch.class.getDeclaredField("batchAvailable");
        flag.setAccessible(true);
        flag.setBoolean(null, batch);
        Random.pushGenerator(431);
        long start = System.nanoTime();
        int sum = 0;
        for (int n = 0; n < runs; n++) {
            sum += maze ? Arrays.deepHashCode(Maze.generate(17, 17))
                        : Arrays.hashCode(Patch.generate(48, 48, .32f, 3, true));
        }
        long elapsed = System.nanoTime() - start;
        sink = sum;
        if (batch && !flag.getBoolean(null)) throw new AssertionError("JNI unavailable");
        Random.popGenerator();
        return elapsed / runs;
    }

    public static void main(String[] args) throws Exception {
        for (boolean maze : new boolean[]{false, true}) {
            long[] legacy = new long[9], batch = new long[9];
            for (int i = -4; i < legacy.length; i++) {
                boolean batchFirst = i % 2 == 0;
                long a = trial(maze, batchFirst, 40);
                int first = sink;
                long b = trial(maze, !batchFirst, 40);
                if (first != sink) throw new AssertionError("different outputs");
                if (i >= 0) {
                    legacy[i] = batchFirst ? b : a;
                    batch[i] = batchFirst ? a : b;
                }
            }
            Arrays.sort(legacy);
            Arrays.sort(batch);
            System.out.printf("%s median ns/op %d -> %d, %.2fx%n",
                    maze ? "Maze" : "Patch", legacy[4], batch[4], (double) legacy[4] / batch[4]);
        }
    }
}
