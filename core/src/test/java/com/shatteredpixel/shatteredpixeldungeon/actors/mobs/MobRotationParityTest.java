// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.actors.mobs;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.Hero;
import com.shatteredpixel.shatteredpixeldungeon.items.trinkets.RatSkull;
import com.watabou.utils.Random;

import java.lang.reflect.Field;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;

public final class MobRotationParityTest {
    private static void check(boolean ok, String message) {
        if (!ok) throw new AssertionError(message);
    }

    private static final class CustomSkull extends RatSkull {
        @Override public int buffedLvl() { return 99; }
    }

    public static void main(String[] args) throws Exception {
        Field available = MobRotation.class.getDeclaredField("available");
        available.setAccessible(true);
        HashMap<Class<? extends Mob>, Class<? extends Mob>> originals =
                new HashMap<>(MobSpawner.RARE_ALTS);
        int comparisons = 0;
        HashSet<Class<? extends Mob>> seen = new HashSet<>();
        for (int level : new int[]{-1, 0, 3, 48}) {
            Dungeon.hero = level == -1 ? null : new Hero();
            if (level != -1) {
                RatSkull skull = new RatSkull();
                skull.level(level);
                Dungeon.hero.belongings.backpack.items.add(skull);
            }
            for (boolean custom : new boolean[]{false, true}) {
                MobSpawner.RARE_ALTS.clear();
                MobSpawner.RARE_ALTS.putAll(originals);
                if (custom) {
                    MobSpawner.RARE_ALTS.remove(Rat.class);
                    MobSpawner.RARE_ALTS.put(Shaman.RedShaman.class, Rat.class);
                    MobSpawner.RARE_ALTS.put(Elemental.FireElemental.class, Snake.class);
                    MobSpawner.RARE_ALTS.put(Warlock.class, null);
                }
                for (int depth = -2; depth <= 29; depth++) {
                    for (int seed = 0; seed < 96; seed++) {
                        available.setBoolean(null, false);
                        Random.pushGenerator(834719L + seed);
                        Random.Int(17);
                        ArrayList<Class<? extends Mob>> expected = MobSpawner.getMobRotation(depth);
                        long tail = Random.Long();
                        Random.popGenerator();

                        available.setBoolean(null, true);
                        Random.pushGenerator(834719L + seed);
                        Random.Int(17);
                        ArrayList<Class<? extends Mob>> actual = MobRotation.tryRotation(depth);
                        check(actual != null && expected.equals(actual),
                                "depth " + depth + " skull " + level + " seed " + seed + " expected " + expected + " actual " + actual);
                        check(Random.Long() == tail, "RNG tail");
                        Random.popGenerator();
                        seen.addAll(actual);
                        comparisons++;
                    }
                }
            }
        }
        MobSpawner.RARE_ALTS.clear();
        MobSpawner.RARE_ALTS.putAll(originals);
        check(seen.contains(Elemental.ChaosElemental.class), "chaos coverage");
        Dungeon.hero = new Hero();
        Dungeon.hero.belongings.backpack.items.add(new CustomSkull());
        Random.pushGenerator(110);
        check(MobRotation.tryRotation(16) == null, "custom skull must fallback");
        long tail = Random.Long();
        Random.popGenerator();
        Random.pushGenerator(110);
        check(Random.Long() == tail, "rejected custom inventory consumed RNG");
        Random.popGenerator();
        Dungeon.hero = null;
        System.out.println("Mob rotations: " + comparisons + " ordered class lists, nested RNG tails, custom alternatives and fallback OK");
    }
}
