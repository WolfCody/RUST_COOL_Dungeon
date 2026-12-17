// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.items;

import com.shatteredpixel.shatteredpixeldungeon.items.Generator.Category;
import com.watabou.utils.Bundle;
import com.watabou.utils.Random;

import java.util.Arrays;
import java.util.LinkedHashMap;
import java.util.HashMap;
import java.lang.reflect.Field;

public final class LootDeckParityTest {
    private static void check(boolean condition, String message) {
        if (!condition) throw new AssertionError(message);
    }

    private static int legacy(Category cat, boolean artifact) {
        boolean seeded = cat.seed != null && cat.defaultProbs != null;
        if (seeded) {
            Random.pushGenerator(cat.seed);
            for (int i = 0; i < cat.dropped; i++) Random.Long();
        }
        int index = Random.chances(cat.probs);
        if (!artifact && index == -1) {
            Generator.reset(cat);
            index = Random.chances(cat.probs);
        }
        if (index >= 0) cat.probs[index]--;
        if (seeded) {
            Random.popGenerator();
            cat.dropped++;
        }
        return index;
    }

    private static final class State {
        final float[] current, first, second;
        final Long seed;
        final int dropped;
        final boolean usingSecond;

        State(Category cat) {
            current = cat.probs.clone();
            first = cat.defaultProbs.clone();
            second = cat.defaultProbs2 == null ? null : cat.defaultProbs2.clone();
            seed = cat.seed;
            dropped = cat.dropped;
            usingSecond = cat.using2ndProbs;
        }

        void restore(Category cat) {
            cat.probs = current.clone();
            cat.defaultProbs = first.clone();
            cat.defaultProbs2 = second == null ? null : second.clone();
            cat.seed = seed;
            cat.dropped = dropped;
            cat.using2ndProbs = usingSecond;
        }

        void compare(Category cat, String label) {
            check(Arrays.equals(current, cat.probs), label + " weights");
            check(Arrays.equals(first, cat.defaultProbs), label + " first weights");
            check(Arrays.equals(second, cat.defaultProbs2), label + " second weights");
            check(dropped == cat.dropped && usingSecond == cat.using2ndProbs
                    && java.util.Objects.equals(seed, cat.seed), label + " saved fields");
        }
    }

    private static void compareDecks() {
        java.util.Random fixture = new java.util.Random(566032);
        Category[] categories = {Category.POTION, Category.SEED, Category.ARTIFACT, Category.WEP_T1};
        for (Category cat : categories) {
            State initial = new State(cat);
            for (int example = 0; example < 256; example++) {
                initial.restore(cat);
                boolean artifact = cat == Category.ARTIFACT;
                cat.seed = example % 3 == 0 ? null : fixture.nextLong();
                cat.dropped = example < 4 ? -1 : example % 7 == 0 ? 10_000 : fixture.nextInt(120);
                cat.using2ndProbs = (example & 1) != 0;
                for (int i = 0; i < cat.probs.length; i++) {
                    cat.probs[i] = example % 4 == 0 ? 0 : fixture.nextInt(8) * 0.5f - 1;
                }
                State before = new State(cat);
                long seed = fixture.nextLong();
                Random.pushGenerator(seed);
                Random.Int(17);
                float[] previous = cat.probs;
                int expected = legacy(cat, artifact);
                boolean keptAlias = previous == cat.probs;
                State after = new State(cat);
                long tail = Random.Long();
                Random.popGenerator();

                before.restore(cat);
                previous = cat.probs;
                Random.pushGenerator(seed);
                Random.Int(17);
                int actual = LootDeck.tryDraw(cat, artifact);
                check(actual == expected, cat + " draw " + example + ": " + actual + " != " + expected);
                check((previous == cat.probs) == keptAlias, "array identity");
                after.compare(cat, cat + " fixture " + example);
                check(Random.Long() == tail, "outer RNG");
                Random.popGenerator();
            }
            initial.restore(cat);
        }
    }

    private static void compareGeneral() {
        for (int example = 0; example < 256; example++) {
            boolean first = (example & 1) == 0;
            HashMap<Category, Float> current = new LinkedHashMap<>();
            for (Category cat : Category.values()) {
                current.put(cat, example % 3 == 0 ? 0 : Math.max(0,
                        (first ? cat.firstProb : cat.secondProb) - example % 4));
            }
            Random.pushGenerator(example);
            Category expected = Random.chances(current);
            boolean refill = expected == null;
            HashMap<Category, Float> reset = new LinkedHashMap<>();
            for (Category cat : Category.values()) reset.put(cat, first ? cat.secondProb : cat.firstProb);
            if (refill) expected = Random.chances(reset);
            float remaining = (refill ? reset : current).get(expected) - 1;
            long tail = Random.Long();
            Random.popGenerator();
            Random.pushGenerator(example);
            LootDeck.General actual = LootDeck.tryGeneral(current, first);
            check(actual != null && actual.category == expected && actual.reset == refill
                    && actual.remaining == remaining, "general deck " + example);
            check(Random.Long() == tail, "general RNG");
            Random.popGenerator();
        }
    }

    // Exercise the public factory, the original serialization keys and the
    // continuation of existing seeded runs, not just the native transition.
    private static String sequence(boolean nativeEnabled, Field enabled, Bundle initial) throws Exception {
        enabled.setBoolean(null, nativeEnabled);
        Random.pushGenerator(4718);
        Generator.restoreFromBundle(initial);
        StringBuilder result = new StringBuilder();
        for (int i = 0; i < 96; i++) {
            result.append(Generator.random(Category.SEED).getClass().getName()).append(';');
        }
        // Exhaust the artifact deck through the same public entry point used
        // by campaign drops; later calls return null without refilling.
        for (int i = 0; i < 24; i++) {
            Item artifact = Generator.randomArtifact();
            result.append(artifact == null ? "empty" : artifact.getClass().getName()).append(';');
        }
        Bundle save = new Bundle();
        Generator.storeInBundle(save);
        result.append(save).append(';').append(Random.Long());
        Random.popGenerator();
        return result.toString();
    }

    private static void rejection() {
        Category cat = Category.POTION;
        State initial = new State(cat);
        cat.seed = null;
        cat.probs[0] = Float.NaN;
        Random.pushGenerator(8);
        check(LootDeck.tryDraw(cat, false) == LootDeck.FALLBACK, "invalid weights");
        long tail = Random.Long();
        Random.popGenerator();
        Random.pushGenerator(8);
        check(Random.Long() == tail, "rejection consumed RNG");
        Random.popGenerator();
        initial.restore(cat);
    }

    public static void main(String[] args) throws Exception {
        compareDecks();
        compareGeneral();
        rejection();
        Field enabled = LootDeck.class.getDeclaredField("available");
        enabled.setAccessible(true);
        Random.pushGenerator(732);
        Generator.fullReset();
        Bundle initial = new Bundle();
        Generator.storeInBundle(initial);
        Random.popGenerator();
        check(sequence(false, enabled, initial).equals(sequence(true, enabled, initial)),
                "public factory / legacy save continuation");
        System.out.println("Loot decks: 1,024 category fixtures, 256 general fixtures, rejection and seeded save continuation OK");
    }
}
