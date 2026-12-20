// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.levels;

import com.shatteredpixel.shatteredpixeldungeon.Assets;
import com.shatteredpixel.shatteredpixeldungeon.Statistics;
import com.shatteredpixel.shatteredpixeldungeon.items.Amulet;
import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.actors.Actor;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Buff;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.LockedFloor;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.Hero;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Mob;
import com.shatteredpixel.shatteredpixeldungeon.items.RedMoonInventory;
import com.shatteredpixel.shatteredpixeldungeon.levels.features.LevelTransition;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustLibrary;
import com.watabou.noosa.audio.Music;
import com.watabou.utils.Bundle;

/** Campaign persistence adapter for the Rust Red Moon encounter. LAB never creates this level. */
public final class RedMoonLevel extends Level {
    private static final String STATE = "red_moon_state_v1";
    private static final String VICTORY = "red_moon_victory";
    private static final String RITUAL = "red_moon_disarmed";
    private static final String WAND_RITUAL = "red_moon_wands_disarmed";
    private static final int WORDS = 32;
    private static final int[] EMPTY = new int[0];

    private int[] state = EMPTY;
    private boolean cleared;
    private boolean ritualApplied;
    private boolean wandsRemoved;

    private static native int[] nativeTerrain();
    private static native boolean nativeFreed(int[] words);

    @Override protected boolean build() {
        RustLibrary.ensureLoaded();
        int[] floor = nativeTerrain();
        if (floor == null || floor.length < 5 || (long)floor[0] * floor[1] != floor.length - 4) {
            throw new IllegalStateException("Invalid Red Moon campaign terrain");
        }
        setSize(floor[0], floor[1]);
        System.arraycopy(floor, 4, map, 0, length());
        // The live FPS snapshot also reads the direct stair fields.
        entrance = floor[2];
        exit = floor[3];
        transitions.add(new LevelTransition(this, entrance, LevelTransition.Type.REGULAR_ENTRANCE));
        transitions.add(new LevelTransition(this, exit, LevelTransition.Type.REGULAR_EXIT));
        locked = true;
        return true;
    }

    public void onArrival(Hero hero) {
        // Migrate a completed pre-epilogue checkpoint only in the active run.
        if (cleared && state.length == WORDS && Dungeon.level == this) {
            RustLibrary.ensureLoaded();
            if (nativeFreed(state)) Statistics.dzekFreed = true;
        }
        if (locked) {
            Buff.affect(hero, LockedFloor.class);
            if (ritualApplied) { RedMoonInventory.dissolve(hero); wandsRemoved = true; }
        }
    }

    /** Scene frames only deliver the Rust event. Never touch the campaign from an isolated LAB. */
    public boolean syncRitual(Hero owner, boolean active) {
        if (!active || (ritualApplied && wandsRemoved) || cleared || owner == null
                || Dungeon.hero != owner || Dungeon.level != this) return false;
        ritualApplied = true;
        RedMoonInventory.dissolve(owner);
        wandsRemoved = true;
        return true;
    }

    public static boolean ritualActive() {
        if (!(Dungeon.level instanceof RedMoonLevel) || Dungeon.hero == null
                || Dungeon.depth != Dungeon.RED_MOON_DEPTH || Dungeon.branch != 0) return false;
        RedMoonLevel court = (RedMoonLevel)Dungeon.level;
        return court.ritualApplied && !court.cleared;
    }

    public boolean defeated() { return cleared; }

    /** Read only on scene creation. The native encounter owns all opaque state words. */
    public int[] bossState() { return state.clone(); }

    public void syncBossState(int[] words, boolean defeated) {
        if (cleared) return;
        if (words != null && words.length == WORDS) {
            if (state.length == 0) state = new int[WORDS];
            System.arraycopy(words, 0, state, 0, WORDS);
        } else if (defeated) {
            state = EMPTY;
        }
        if (defeated) {
            cleared = true;
            if (Dungeon.level == this && nativeFreed(state)) Statistics.dzekFreed = true;
            if (Dungeon.level == this && Dungeon.hero != null) super.unseal();
            locked = false;
        }
    }

    /** The final native cinematic has completed. Use the existing Amulet pickup
     * flow (victory/ascension/save), rather than creating a second ending system.
     * A full bag leaves the old floor-27 reward available as a fallback. */
    public void receiveAmulet(Hero hero) {
        if (!cleared || Statistics.amuletObtained || hero == null || Dungeon.hero != hero
                || Dungeon.level != this || !hero.isAlive()
                || hero.belongings.getItem(Amulet.class) != null) return;
        new Amulet().doPickUp(hero, hero.pos);
    }

    // No legacy mob death or terrain callback may grant a victory.
    @Override public void unseal() {
        if (cleared) super.unseal();
    }

    @Override public boolean activateTransition(Hero hero, LevelTransition transition) {
        return cleared && super.activateTransition(hero, transition);
    }

    @Override public void storeInBundle(Bundle bundle) {
        super.storeInBundle(bundle);
        bundle.put(VICTORY, cleared);
        bundle.put(RITUAL, ritualApplied);
        bundle.put(WAND_RITUAL, wandsRemoved);
        if (state.length == WORDS) bundle.put(STATE, state);
    }

    @Override public void restoreFromBundle(Bundle bundle) {
        super.restoreFromBundle(bundle);
        entrance = entrance();
        exit = exit();
        int[] words = bundle.contains(STATE) ? bundle.getIntArray(STATE) : null;
        state = words != null && words.length == WORDS ? words : EMPTY;
        cleared = bundle.getBoolean(VICTORY);
        ritualApplied = bundle.getBoolean(RITUAL);
        wandsRemoved = bundle.getBoolean(WAND_RITUAL);
        locked = !cleared;
    }

    @Override public String tilesTex() { return Assets.Environment.TILES_HALLS; }
    @Override public String waterTex() { return Assets.Environment.WATER_HALLS; }
    @Override public void playLevelMusic() {
        Music.INSTANCE.play(cleared ? Assets.Music.HALLS_TENSE : Assets.Music.HALLS_BOSS_FINALE, true);
    }

    @Override protected void createItems() {}
    @Override protected void createMobs() {}
    @Override public Mob createMob() { return null; }
    @Override public boolean spawnMob(int disLimit) { return false; }
    @Override public Actor addRespawner() { return null; }
}
