// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.actors.mobs;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.Belongings;
import com.shatteredpixel.shatteredpixeldungeon.items.trinkets.RatSkull;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustLibrary;
import com.watabou.utils.Random;

import java.util.ArrayList;

final class MobRotation {
    private static volatile boolean available = true;
    private static final int ALT = 0x100;
    // Explicit stable IDs shared with Rust. Do not derive IDs from class names
    // (R8 and mods may rename them). Base variant placeholders never escape Rust.
    private static final ArrayList<Class<? extends Mob>> TYPES = new ArrayList<>();
    static {
        java.util.Collections.addAll(TYPES,
                Rat.class, Snake.class, Gnoll.class, Swarm.class, Crab.class, Slime.class,
                Skeleton.class, Thief.class, DM100.class, Guard.class, Necromancer.class,
                Bat.class, Brute.class, Shaman.class, Spinner.class, DM200.class,
                Ghoul.class, Elemental.class, Warlock.class, Monk.class, Golem.class,
                Succubus.class, Eye.class, Scorpio.class,
                Shaman.RedShaman.class, Shaman.BlueShaman.class, Shaman.PurpleShaman.class,
                Elemental.FireElemental.class, Elemental.FrostElemental.class,
                Elemental.ShockElemental.class, Elemental.ChaosElemental.class);
    }

    private static final ThreadLocal<int[]> OUTPUT = new ThreadLocal<int[]>() {
        @Override protected int[] initialValue() { return new int[10]; }
    };

    private static native long nativeRotation(long seed, long draws, int depth,
                                              float multiplier, int[] output);

    private MobRotation() {}

    static ArrayList<Class<? extends Mob>> tryRotation(int depth) {
        if (!available) return null;
        // A standard inventory's Rat Skull multiplier is constant during this
        // operation. Unknown inventory/trinket overrides may have side effects
        // when queried repeatedly by Elemental.random(), so retain their path.
        int level = -1;
        if (Dungeon.hero != null && Dungeon.hero.belongings != null) {
            Belongings belongings = Dungeon.hero.belongings;
            if (belongings.getClass() != Belongings.class) return null;
            RatSkull skull = belongings.getItem(RatSkull.class);
            if (skull != null) {
                if (skull.getClass() != RatSkull.class) return null;
                level = skull.buffedLvl();
            }
        }
        return tryRotation(depth, RatSkull.exoticChanceMultiplier(level));
    }

    private static ArrayList<Class<? extends Mob>> tryRotation(int depth, float multiplier) {
        if (!available) return null;
        try {
            RustLibrary.ensureLoaded();
            int[] output = OUTPUT.get();
            if (!Random.runNativeBatch((seed, draws) ->
                    nativeRotation(seed, draws, depth, multiplier, output))) return null;
            ArrayList<Class<? extends Mob>> result = new ArrayList<>(output[0]);
            for (int i = 1; i <= output[0]; i++) {
                int id = output[i];
                Class<? extends Mob> mob = TYPES.get(id & ~ALT);
                if ((id & ALT) != 0) {
                    Class<? extends Mob> alt = MobSpawner.RARE_ALTS.get(mob);
                    if (alt != null) mob = alt;
                }
                result.add(mob);
            }
            return result;
        } catch (LinkageError unavailable) {
            available = false;
            return null;
        }
    }
}
