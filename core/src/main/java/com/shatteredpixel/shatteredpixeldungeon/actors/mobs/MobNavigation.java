// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.actors.mobs;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.actors.Actor;
import com.shatteredpixel.shatteredpixeldungeon.actors.Char;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Amok;
import com.shatteredpixel.shatteredpixeldungeon.levels.Level;
import com.shatteredpixel.shatteredpixeldungeon.levels.Terrain;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustLibrary;
import com.watabou.utils.PathFinder;

import java.util.concurrent.ConcurrentHashMap;

/** Per-thread transfer arrays for a single actor tick. Consume the plan before move(). */
final class MobNavigation {
    private static final ConcurrentHashMap<Class<?>, Integer> policies = new ConcurrentHashMap<>();
    private static final ThreadLocal<MobNavigation> local = new ThreadLocal<>();
    private static volatile boolean available = true;
    private int[] actors;
    private int[] transfer;

    private static native boolean nativePlan(int w, int h, int pos, int target, int state,
            int pathLength, int[] transfer, boolean[] pass, boolean[] avoid, boolean[] open,
            boolean[] visible, int[] actors, boolean flying, boolean amok, boolean large,
            int policy, int aiTarget, int[] terrain, int crystal, int[] distance);

    // A mod's override must still run on both masks. Resolve once per class.
    private static int policy(Class<?> type) {
        Integer cached = policies.get(type);
        if (cached != null) return cached;
        int id = 0;
        try {
            Class<?> owner = type.getMethod("modifyPassable", boolean[].class).getDeclaringClass();
            if (owner == Char.class) id = 1;
            else if (owner == CrystalWisp.class) id = 2;
            else if (owner == CrystalGuardian.class) id = 3;
        } catch (NoSuchMethodException | SecurityException ignored) {
            // Unknown hook. Leave the original caller in charge.
        }
        policies.put(type, id);
        return id;
    }

    static int[] tryPlan(Mob mob, int target, int state, PathFinder.Path path) {
        if (!available || mob.fieldOfView == null) return null;
        int policy = policy(mob.getClass());
        if (policy == 0) return null;
        Level level = Dungeon.level;
        MobNavigation work = local.get();
        if (work == null) {
            work = new MobNavigation();
            local.set(work);
        }
        int count = path == null ? -1 : path.size();
        int capacity = Math.max(count, level.length());
        if (capacity > Integer.MAX_VALUE - 3) return null;
        if (work.transfer == null || work.transfer.length < capacity + 3) {
            work.transfer = new int[capacity + 3];
        }
        if (path != null) {
            int i = 2;
            for (int cell : path) work.transfer[i++] = cell;
        }
        work.actors = Actor.copyCharPositions(work.actors);
        try {
            RustLibrary.ensureLoaded();
            if (nativePlan(level.width(), level.height(), mob.pos, target, state,
                    count, work.transfer, level.passable, level.avoid, level.openSpace,
                    mob.fieldOfView, work.actors, mob.flying, mob.buff(Amok.class) != null,
                    Char.hasProp(mob, Char.Property.LARGE), policy, mob.target, level.map,
                    Terrain.MINE_CRYSTAL, PathFinder.distance)) {
                return work.transfer;
            }
        } catch (UnsatisfiedLinkError missing) {
            available = false;
        }
        return null;
    }
}
