// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.actors.mobs;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.actors.Char;
import com.shatteredpixel.shatteredpixeldungeon.actors.Char.Alignment;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustLibrary;
import java.util.Arrays;
import java.util.HashSet;

/** One batch on reacquisition only. Attack hooks may aim beams or rebuild PathFinder,
 * so their order and the original HashSet iteration must remain unchanged. */
final class MobTargets {
    private static final ThreadLocal<MobTargets> LOCAL = new ThreadLocal<>();
    private static final int ENEMY = 1, ALLY = 2, HERO = 3;
    private static final int IMMUNE = 4, PASSIVE = 8, DORMANT = 16, CHARMER = 32;

    private Char[] actors = new Char[32];
    private byte[] facts = new byte[32];

    private static native boolean nativeShortlist(int team, boolean amok, boolean intelligent,
                                                   byte[] facts, int size);

    private static int team(Alignment a) {
        return a == Alignment.ENEMY ? ENEMY : a == Alignment.ALLY ? ALLY : 0;
    }

    static HashSet<Char> visible(Mob viewer, boolean amok, Char charmer) {
        MobTargets batch = LOCAL.get();
        if (batch == null) {
            RustLibrary.ensureLoaded();
            batch = new MobTargets();
            LOCAL.set(batch);
        }
        return batch.collect(viewer, amok, charmer);
    }

    private HashSet<Char> collect(Mob viewer, boolean amok, Char charmer) {
        HashSet<Char> targets = new HashSet<>();
        int team = team(viewer.alignment);
        if (!amok && team == 0) return targets;
        int capacity = Dungeon.level.mobs.size() + 1;
        if (actors.length < capacity) {
            actors = new Char[capacity * 2];
            facts = new byte[actors.length];
        }
        int size = 0;
        try {
            for (Mob mob : Dungeon.level.mobs) {
                if (mob == viewer || mob.invisible > 0 || !viewer.fieldOfView[mob.pos]) continue;
                int flags = team(mob.alignment);
                if (!amok && team == ALLY && flags == ENEMY && mob.isInvulnerable(viewer.getClass()))
                    flags |= IMMUNE;
                if (mob.state == mob.PASSIVE) flags |= PASSIVE;
                if (mob.state == mob.SLEEPING || mob.state == mob.WANDERING) flags |= DORMANT;
                actors[size] = mob;
                facts[size++] = (byte)(flags | (mob == charmer ? CHARMER : 0));
            }
            Char hero = Dungeon.hero;
            if ((amok || team == ENEMY) && hero.invisible <= 0 && viewer.fieldOfView[hero.pos]) {
                actors[size] = hero;
                facts[size++] = (byte)(HERO | (hero == charmer ? CHARMER : 0));
            }
            if (size == 0) return targets;
            if (!nativeShortlist(team, amok, viewer.intelligentAlly, facts, size))
                throw new IllegalStateException("Invalid mob target batch");
            boolean remove = false;
            for (int i = 0; i < size; i++) {
                if (facts[i] != 0) targets.add(actors[i]);
                remove |= facts[i] == 2;
            }
            if (remove) targets.remove(charmer);
            return targets;
        } finally {
            Arrays.fill(actors, 0, size, null);
        }
    }
}
