// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.levels;

import com.shatteredpixel.shatteredpixeldungeon.utils.RustLibrary;
import com.watabou.utils.Random;
import java.lang.reflect.Field;
import java.util.Arrays;

public final class PatchParityTest {
    private static void check(boolean ok, String why) {
        if (!ok) throw new AssertionError(why);
    }

    private static void prepare(long seed, int count) {
        Random.pushGenerator(seed);
        Random.Float();
        Random.Long();
        for (int i = 0; i < count; ++i) Random.Int(1073741825);
    }

    public static void main(String[] args) throws Exception {
        RustLibrary.ensureLoaded();
        Field enabled = Patch.class.getDeclaredField("batchAvailable");
        enabled.setAccessible(true);
        java.util.Random input = new java.util.Random(41276);
        for (int n = 0; n < 512; ++n) {
            long seed = n == 0 ? Long.MIN_VALUE : n == 1 ? Long.MAX_VALUE : input.nextLong();
            int w = n < 2 ? 47 : input.nextInt(25);
            int h = n < 2 ? 61 : input.nextInt(28);
            float fill = n % 7 == 0 ? 0f : n % 7 == 1 ? 1f : input.nextFloat();
            int passes = input.nextInt(8) - 1;
            boolean force = input.nextBoolean();
            enabled.setBoolean(null, false);
            prepare(seed, n);
            boolean[] expected = Patch.generate(w, h, fill, passes, force);
            long tail = Random.Long();
            boolean[] next = Patch.generate(h, w, 0.55f, 3, !force);
            long last = Random.Long();
            Random.popGenerator();

            enabled.setBoolean(null, true);
            prepare(seed, n);
            boolean[] actual = new boolean[w*h];
            check(Patch.tryBatch(w, h, fill, passes, force, actual), "JNI " + n);
            check(Arrays.equals(expected, actual), "mask " + n);
            check(tail == Random.Long(), "following draw " + n);
            check(Arrays.equals(next, Patch.generate(h, w, 0.55f, 3, !force)), "dispatch " + n);
            check(last == Random.Long() && enabled.getBoolean(null), "dispatch RNG " + n);
            Random.popGenerator();
        }

        prepare(7, 3);
        long expected = Random.Long();
        Random.popGenerator();
        prepare(7, 3);
        boolean[] sentinel = {true, false, true};
        check(!Patch.tryBatch(3, 3, .5f, 2, true, sentinel), "short output");
        check(Arrays.equals(sentinel, new boolean[]{true, false, true}), "partial write");
        for (int w : new int[]{-1, Integer.MAX_VALUE}) {
            try {
                Patch.generate(w, 2, .5f, 0, false);
                throw new AssertionError("invalid dimensions");
            } catch (IllegalArgumentException correct) {
                // The original JNI entry point owns size errors.
            }
        }
        check(expected == Random.Long(), "failure consumed the stream");
        Random.popGenerator();
        System.out.println("Patch parity: 1024 masks and following RNG draws");
    }
}
