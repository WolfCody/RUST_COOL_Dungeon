// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.actors.mobs;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.actors.Actor;
import com.shatteredpixel.shatteredpixeldungeon.actors.Char;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Amok;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.Hero;
import com.shatteredpixel.shatteredpixeldungeon.levels.Level;
import com.shatteredpixel.shatteredpixeldungeon.levels.SewerLevel;
import com.shatteredpixel.shatteredpixeldungeon.levels.Terrain;
import com.watabou.noosa.Game;
import com.watabou.utils.PathFinder;

import java.lang.reflect.Field;
import java.util.Arrays;
import java.util.Random;

public final class MobNavigationTest {
    private static final Random input = new Random(34712);
    private static int checks;

    private static class Probe extends Rat {
        int step = -1;
        @Override public void move(int dest, boolean travelling) { step = dest; }
        void large() { properties.add(Property.LARGE); }
    }

    private static final class Custom extends Probe {
        int hooks;
        @Override public boolean[] modifyPassable(boolean[] mask) {
            hooks++;
            Arrays.fill(mask, false);
            return mask;
        }
    }

    private static void check(boolean ok, String what) {
        if (!ok) throw new AssertionError(what + " case " + checks);
    }

    private static int cell(Level l) {
        return 1 + input.nextInt(l.width()-2) + (1 + input.nextInt(l.height()-2)) * l.width();
    }

    private static void verifyCache(int[] expected, PathFinder.Path result) {
        check((result == null ? -1 : result.size()) == expected[1], "cache length");
        int i = 2;
        if (result != null) for (int v : result) check(v == expected[i++], "cache cell");
    }

    public static void main(String[] args) throws Exception {
        Game.version = "test";
        Dungeon.hero = new Hero();
        Field path = Char.class.getDeclaredField("path");
        path.setAccessible(true);
        for (int n = 0; n < 250; n++) {
            Actor.clear();
            Level level = Dungeon.level = new SewerLevel();
            level.setSize(6 + input.nextInt(38), 6 + input.nextInt(29));
            for (int i = 0; i < level.length(); i++) {
                level.passable[i] = input.nextInt(3) != 0;
                level.openSpace[i] = input.nextBoolean();
                level.avoid[i] = input.nextInt(4) == 0;
                level.map[i] = input.nextInt(6) == 0 ? Terrain.MINE_CRYSTAL : Terrain.EMPTY;
            }
            for (int i = 0; i < n % 42; i++) {
                Rat other = new Rat();
                other.pos = cell(level);
                Actor.add(other);
            }
            Probe giant = new Probe();
            giant.large();
            for (Mob mob : new Mob[]{new Probe(), giant, new CrystalWisp(), new CrystalGuardian()}) {
                mob.pos = cell(level);
                mob.fieldOfView = new boolean[level.length()];
                for (int i = 0; i < level.length(); i++) mob.fieldOfView[i] = input.nextBoolean();
                mob.flying = n % 3 == 0;
                if (n % 5 == 0) mob.add(new Amok());
                Actor.add(mob);
                for (int state = 0; state < 4; state++, checks++) {
                    mob.state = state == 0 ? mob.HUNTING : state == 1 ? mob.INVESTIGATING
                            : state == 2 ? mob.WANDERING : mob.FLEEING;
                    int target;
                    do { target = cell(level); } while (target == mob.pos);
                    mob.target = n % 7 == 0 ? -1 : n % 3 == 0 ? cell(level) : target;
                    PathFinder.Path cache = null;
                    if (n % 4 != 0) {
                        cache = new PathFinder.Path();
                        if (n % 4 >= 2) {
                            cache.add(mob.pos+1);
                            cache.add(n % 4 == 2 ? target : cell(level));
                        }
                    }
                    path.set(mob, cache);
                    Arrays.fill(PathFinder.distance, -42);
                    int[] expected = mob.legacyCloserPlan(target, state);
                    int[] distances = PathFinder.distance.clone();
                    Arrays.fill(PathFinder.distance, -42);
                    int[] plan = MobNavigation.tryPlan(mob, target, state, cache);
                    check(plan != null, "unexpected fallback");
                    check(Arrays.equals(expected, Arrays.copyOf(plan, expected.length)), "step or route");
                    check(Arrays.equals(distances, PathFinder.distance), "guardian distance map");
                    if (mob instanceof Probe) {
                        Probe probe = (Probe) mob;
                        probe.step = -1;
                        check(probe.getCloser(target) == (expected[0] >= 0), "dispatch");
                        check(probe.step == expected[0], "move callback");
                        verifyCache(expected, (PathFinder.Path) path.get(mob));
                    }
                }
            }
        }
        Custom custom = new Custom();
        custom.pos = Dungeon.level.width()+1;
        custom.fieldOfView = new boolean[Dungeon.level.length()];
        int target = custom.pos+2;
        check(MobNavigation.tryPlan(custom, target, 3, null) == null, "custom policy");
        custom.rooted = true;
        check(!custom.getCloser(target) && custom.hooks == 0, "rooted");
        custom.rooted = false;
        check(!custom.getCloser(0) && !custom.getCloser(custom.pos), "invalid targets");
        custom.getCloser(target);
        check(custom.hooks == 2, "mod hook count");
        System.out.println("Mob navigation: " + checks + " plans, cache entries and distance maps");
    }
}
