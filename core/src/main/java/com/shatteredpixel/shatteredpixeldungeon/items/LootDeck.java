// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.items;

import com.shatteredpixel.shatteredpixeldungeon.items.Generator.Category;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustLibrary;
import com.watabou.utils.Random;

import java.util.HashMap;

/** Native deck transition; the public Category arrays remain the save format. */
final class LootDeck {
    static final int FALLBACK = Integer.MIN_VALUE;
    private static volatile boolean available = true;
    private static final Category[] CATEGORIES = Category.values();

    private static final class Buffer {
        final int[] meta = new int[3];
        final float[] current = new float[CATEGORIES.length];
        final float[] refill = new float[CATEGORIES.length];
        boolean busy;
    }

    private static final ThreadLocal<Buffer> BUFFERS = new ThreadLocal<Buffer>() {
        @Override protected Buffer initialValue() { return new Buffer(); }
    };

    private LootDeck() {}

    private static native long nativeDraw(long seed, long drawsOrDrops, boolean scramble,
                                          float[] current, float[] first, float[] second,
                                          boolean usingSecond, boolean refill,
                                          boolean consume, boolean allowEmpty, int[] output);

    /** Returns the selected class index, -1 for exhausted artifacts, or FALLBACK. */
    static int tryDraw(Category cat, boolean artifact) {
        if (!available || cat.classes == null || cat.probs == null || cat.defaultProbs == null
                || cat.classes.length != cat.probs.length) {
            return FALLBACK;
        }
        Buffer b = BUFFERS.get();
        if (b.busy) return FALLBACK;
        b.busy = true;
        try {
            RustLibrary.ensureLoaded();
            boolean seeded = cat.seed != null;
            boolean ok = seeded
                    ? nativeDraw(cat.seed, cat.dropped, true, cat.probs,
                        cat.defaultProbs, cat.defaultProbs2, cat.using2ndProbs,
                        !artifact, true, artifact, b.meta) >= 0
                    : Random.runNativeBatch((seed, draws) -> nativeDraw(seed, draws, false,
                        cat.probs, cat.defaultProbs, cat.defaultProbs2, cat.using2ndProbs,
                        !artifact, true, artifact, b.meta));
            if (!ok) return FALLBACK;
            int index = b.meta[0];
            // Replacement on refill, mutation otherwise: existing array aliases
            // and old save fields must have exactly the same semantics.
            if (b.meta[1] != 0) {
                boolean second = b.meta[1] == 2;
                cat.probs = (second ? cat.defaultProbs2 : cat.defaultProbs).clone();
                if (cat.defaultProbs2 != null) cat.using2ndProbs = second;
            }
            if (index >= 0) cat.probs[index] = Float.intBitsToFloat(b.meta[2]);
            if (seeded) cat.dropped++;
            return index;
        } catch (LinkageError unavailable) {
            available = false;
            return FALLBACK;
        } finally {
            b.busy = false;
        }
    }

    static final class General {
        final Category category;
        final boolean reset;
        final float remaining;

        General(int[] meta) {
            category = CATEGORIES[meta[0]];
            reset = meta[1] != 0;
            remaining = Float.intBitsToFloat(meta[2]);
        }
    }

    // The map implementation has different behavior for nonintegral modded
    // weights (including multiplication rounding up to the sum for subnormals).
    private static boolean wholeWeight(float weight) {
        return weight >= 0 && weight <= 16777216 && weight == (int) weight;
    }

    static General tryGeneral(HashMap<Category, Float> probs, boolean usingFirst) {
        if (!available || probs.size() != CATEGORIES.length) return null;
        Buffer b = BUFFERS.get();
        if (b.busy) return null;
        b.busy = true;
        try {
            // Random.chances(Map) differs from its array counterpart for negative
            // weights and uses map iteration order. Nonstandard maps stay Java.
            int i = 0;
            for (Category cat : probs.keySet()) {
                if (cat != CATEGORIES[i]) return null;
                Float current = probs.get(cat);
                float refill = usingFirst ? cat.secondProb : cat.firstProb;
                if (current == null || !wholeWeight(current) || !wholeWeight(refill)) return null;
                b.current[i] = current;
                b.refill[i++] = refill;
            }
            RustLibrary.ensureLoaded();
            if (!Random.runNativeBatch((seed, draws) -> nativeDraw(seed, draws, false,
                    b.current, b.refill, null, false, true, true, false, b.meta))) {
                return null;
            }
            return new General(b.meta);
        } catch (LinkageError unavailable) {
            available = false;
            return null;
        } finally {
            b.busy = false;
        }
    }
}
