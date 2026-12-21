// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.actors.mobs;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.actors.Char;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.Hero;
import com.shatteredpixel.shatteredpixeldungeon.levels.SewerLevel;
import com.watabou.noosa.Game;
import java.util.Arrays;
import java.util.HashSet;
import java.util.Random;

public final class MobTargetsTest {
    private static final class Probe extends Rat {
        boolean immune;
        @Override public boolean isInvulnerable(Class effect) { return immune; }

        // Independent Java oracle, preserving the old three-pass Amok fallback.
        HashSet<Char> reference(boolean amok, Char source) {
            HashSet<Char> selected = new HashSet<>();
            if (amok || alignment == Alignment.ALLY) {
                for (Mob m : Dungeon.level.mobs) {
                    if (m == this || m.alignment != Alignment.ENEMY || !fieldOfView[m.pos] || m.invisible > 0) continue;
                    if (amok || (!m.isInvulnerable(getClass()) && m.state != m.PASSIVE &&
                            (!intelligentAlly || (m.state != m.WANDERING && m.state != m.SLEEPING))))
                        selected.add(m);
                }
            }
            if (amok ? selected.isEmpty() : alignment == Alignment.ENEMY) {
                for (Mob m : Dungeon.level.mobs) {
                    if (m != this && m.alignment == Alignment.ALLY && fieldOfView[m.pos] && m.invisible <= 0)
                        selected.add(m);
                }
                if ((!amok || selected.isEmpty()) && fieldOfView[Dungeon.hero.pos] && Dungeon.hero.invisible <= 0)
                    selected.add(Dungeon.hero);
            }
            if (selected.size() > 1) selected.remove(source);
            return selected;
        }
    }

    public static void main(String[] args) {
        Game.version = "test";
        Dungeon.hero = new Hero();
        Dungeon.level = new SewerLevel();
        Dungeon.level.mobs = new HashSet<>();
        Random rng = new Random(571);
        Probe viewer = new Probe();
        viewer.fieldOfView = new boolean[100];
        Probe[] actors = new Probe[96];
        for (int i=0; i<actors.length; i++) actors[i] = new Probe();
        for (int n=0; n<3000; n++) {
            Dungeon.level.mobs.clear();
            viewer.pos = 99;
            Dungeon.level.mobs.add(viewer);
            viewer.alignment = Char.Alignment.values()[n % 3];
            viewer.intelligentAlly = n % 7 < 3;
            boolean amok = n % 4 == 0;
            Dungeon.hero.pos = 0;
            Dungeon.hero.invisible = rng.nextInt(2);
            viewer.fieldOfView[0] = rng.nextBoolean();
            Char source = n % 3 == 0 ? Dungeon.hero : null;
            int count = n % 97;
            for (int i=0; i<count; i++) {
                Probe m = actors[i];
                m.pos = i+1;
                viewer.fieldOfView[m.pos] = rng.nextInt(5) != 0;
                m.invisible = rng.nextInt(4) == 0 ? 1 : 0;
                m.alignment = Char.Alignment.values()[rng.nextInt(3)];
                m.immune = rng.nextBoolean();
                m.state = rng.nextBoolean() ? m.HUNTING : rng.nextBoolean() ? m.PASSIVE :
                        rng.nextBoolean() ? m.WANDERING : m.SLEEPING;
                Dungeon.level.mobs.add(m);
                if (n % 3 == 1 && i == count/2) source = m;
            }
            Object[] expected = viewer.reference(amok, source).toArray();
            Object[] actual = MobTargets.visible(viewer, amok, source).toArray();
            if (!Arrays.equals(expected, actual)) throw new AssertionError("Target order case " + n);
        }
        System.out.println("3000 mob target batches, including charm and HashSet order OK");
    }
}
