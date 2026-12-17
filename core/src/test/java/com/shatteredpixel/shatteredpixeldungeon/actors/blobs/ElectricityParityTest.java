// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.actors.blobs;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.actors.Actor;
import com.shatteredpixel.shatteredpixeldungeon.actors.Char;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Paralysis;
import com.shatteredpixel.shatteredpixeldungeon.items.Heap;
import com.shatteredpixel.shatteredpixeldungeon.items.wands.WandOfMagicMissile;
import com.shatteredpixel.shatteredpixeldungeon.levels.SewerLevel;
import com.watabou.noosa.Game;
import com.watabou.utils.Bundle;
import com.watabou.utils.Random;
import com.watabou.utils.SparseArray;

import java.lang.reflect.Field;
import java.util.Arrays;

public final class ElectricityParityTest {
    private static void check(boolean valid, String what) {
        if (!valid) throw new AssertionError(what);
    }

    private static final class Target extends Char {
        int hits, damage;
        boolean immune;
        Electricity field;
        int seedCell;

        @Override public boolean isImmune(Class effect) {
            return immune && effect == Electricity.class || super.isImmune(effect);
        }

        @Override public void damage(int amount, Object source) {
            hits++;
            damage = damage * 31 + amount;
            // A live callback may change a later cell; decay must still see it.
            if (field != null) {
                field.seed(Dungeon.level, seedCell, 2);
            }
        }
    }

    private static final class ChargeProbe extends WandOfMagicMissile {
        int calls;
        float charge;
        @Override public void gainCharge(float amount) {
            calls++;
            charge += amount;
        }
    }

    private static int[] run(Field enabled, boolean nativeMode, int w, int h, boolean[] water,
                             int[] seeds, long rng, boolean restore) throws Exception {
        enabled.setBoolean(null, nativeMode);
        Actor.clear();
        Dungeon.hero = null;
        Dungeon.depth = 12;
        Dungeon.level = new SewerLevel();
        Dungeon.level.setSize(w, h);
        Dungeon.level.water = water;
        Dungeon.level.heaps = new SparseArray<>();
        Electricity electricity = new Electricity();
        for (int i = 0; i < seeds.length; i++) {
            if (seeds[i] > 0) electricity.seed(Dungeon.level, i, seeds[i]);
        }
        // Exercise the same saved class, keys, and area reconstruction.
        if (restore) {
            Bundle bundle = new Bundle();
            electricity.storeInBundle(bundle);
            electricity = new Electricity();
            electricity.restoreFromBundle(bundle);
        }
        Target[] targets = new Target[4];
        ChargeProbe[] wands = new ChargeProbe[4];
        for (int i = 0; i < 4; i++) {
            Target ch = targets[i] = new Target();
            ch.pos = 1 + i + w;
            ch.HP = ch.HT = 100;
            ch.immune = i == 2;
            if (i == 0) {
                ch.field = electricity;
                ch.seedCell = 4 + w;
            }
            Actor.add(ch);
            Heap heap = new Heap();
            heap.pos = ch.pos;
            ChargeProbe wand = wands[i] = new ChargeProbe();
            heap.items.add(wand);
            Dungeon.level.heaps.put(ch.pos, heap);
        }
        Random.pushGenerator(rng);
        int[] result = new int[5 * (2 * w * h + 5) + 4 * 5 + 2];
        int at = 0;
        try {
            for (int tick = 0; tick < 5; tick++) {
                electricity.act();
                System.arraycopy(electricity.cur, 0, result, at, w*h);
                at += w*h;
                System.arraycopy(electricity.off, 0, result, at, w*h);
                at += w*h;
                result[at++] = electricity.volume;
                result[at++] = electricity.area.left;
                result[at++] = electricity.area.top;
                result[at++] = electricity.area.right;
                result[at++] = electricity.area.bottom;
            }
            for (int i = 0; i < 4; i++) {
                result[at++] = targets[i].hits;
                result[at++] = targets[i].damage;
                Paralysis p = targets[i].buff(Paralysis.class);
                result[at++] = p == null ? -1 : Float.floatToIntBits(p.cooldown());
                result[at++] = wands[i].calls;
                result[at++] = Float.floatToIntBits(wands[i].charge);
            }
            long tail = Random.Long();
            result[at++] = (int)tail;
            result[at] = (int)(tail >>> 32);
        } finally {
            Random.popGenerator();
            Actor.clear();
        }
        return result;
    }

    private static void spreadReference(int width, int[] cur, boolean[] water, int[] r, int cell, int strength) {
        if (cur[cell] == 0) {
            int x = cell % width, y = cell / width;
            r[0] = Math.min(r[0], x);
            r[1] = Math.min(r[1], y);
            r[2] = Math.max(r[2], x + 1);
            r[3] = Math.max(r[3], y + 1);
        }
        cur[cell] = Math.max(cur[cell], strength);
        for (int next : new int[]{cell-width, cell-1, cell+1, cell+width}) {
            if (water[next] && cur[next] < strength)
                spreadReference(width, cur, water, r, next, strength);
        }
    }

    public static void main(String[] args) throws Exception {
        Game.version = "test";
        Field enabled = Electricity.class.getDeclaredField("rustConductionAvailable");
        enabled.setAccessible(true);
        java.util.Random random = new java.util.Random(9006);
        int shocks = 0, charges = 0;
        for (int n = 0; n < 720; n++) {
            int w = 8 + random.nextInt(25), h = 8 + random.nextInt(25);
            int[] map = new int[w*h];
            boolean[] water = new boolean[map.length];
            int[] bounds = {w, h, 0, 0};
            for (int y = 1; y < h-1; y++) {
                for (int x = 1; x < w-1; x++) {
                    int cell = x + y*w;
                    water[cell] = random.nextInt(10) < (n % 3 == 0 ? 9 : 4);
                    if (random.nextInt(14) == 0 || y == 1 && x < 5) {
                        map[cell] = 1 + random.nextInt(17);
                        bounds[0] = Math.min(bounds[0], x);
                        bounds[1] = Math.min(bounds[1], y);
                        bounds[2] = Math.max(bounds[2], x+1);
                        bounds[3] = Math.max(bounds[3], y+1);
                    }
                }
            }
            int[] expected = map.clone(), expectedBounds = bounds.clone();
            for (int x = expectedBounds[0]-1; x <= expectedBounds[2]; x++) {
                for (int y = expectedBounds[1]-1; y <= expectedBounds[3]; y++) {
                    int cell = x + y*w;
                    if (expected[cell] > 0)
                        spreadReference(w, expected, water, expectedBounds, cell, expected[cell]);
                }
            }
            int[] direct = map.clone();
            check(Electricity.nativeSpread(w, direct, water, bounds), "native rejected normal field " + n);
            check(Arrays.equals(expected, direct) && Arrays.equals(bounds, expectedBounds), "spread " + n);
            long rng = random.nextLong();
            int[] java = run(enabled, false, w, h, water, map, rng, n%2 == 0);
            int[] rust = run(enabled, true, w, h, water, map, rng, n%2 == 0);
            check(Arrays.equals(java, rust), "live tick, effects, save and RNG " + n);
            shocks += java[java.length - 22];
            charges += java[java.length - 19];
        }
        // Isolated, tiny and custom fields exercise the no-op and rejection
        // routes rather than just the regular native solver.
        for (int n = 0; n < 96; n++) {
            int w = 12, h = 12;
            int[] map = new int[w*h];
            boolean[] water = new boolean[map.length];
            map[1+w] = 3 + n%4;
            if (n%3 == 1) water[2+w] = true;
            if (n%3 == 2) water[w*h-1] = true; // unreachable border water
            long rng = random.nextLong();
            check(Arrays.equals(run(enabled, false, w, h, water, map, rng, n%2 == 0),
                    run(enabled, true, w, h, water, map, rng, n%2 == 0)), "tiny/custom tick " + n);
        }
        int[] bad = new int[49], bounds = {2, 2, 3, 3};
        bad[16] = 3;
        boolean[] water = new boolean[49];
        water[1] = true;
        int[] original = bad.clone(), originalBounds = bounds.clone();
        check(!Electricity.nativeSpread(7, bad, water, bounds), "border water accepted");
        check(Arrays.equals(bad, original) && Arrays.equals(bounds, originalBounds), "rejection mutated inputs");
        check(!Electricity.nativeSpread(7, bad, new boolean[48], bounds), "wrong length accepted");
        check(shocks > 0 && charges > 0, "actor probes were not exercised");
        System.out.println("Electricity: 720 direct and 4080 live ticks, " + shocks + " shocks, " + charges
                + " wand charges (probe 0), save restoration, RNG and callback ordering OK");
    }
}
