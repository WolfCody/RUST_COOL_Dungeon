// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.GamesInProgress;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.LockedFloor;
import com.shatteredpixel.shatteredpixeldungeon.items.Amulet;
import com.shatteredpixel.shatteredpixeldungeon.items.artifacts.SkeletonKey.KeyReplacementTracker;
import com.shatteredpixel.shatteredpixeldungeon.levels.LastLevel;
import com.shatteredpixel.shatteredpixeldungeon.levels.Level;
import com.shatteredpixel.shatteredpixeldungeon.levels.RedMoonLevel;
import com.shatteredpixel.shatteredpixeldungeon.levels.Terrain;
import com.shatteredpixel.shatteredpixeldungeon.levels.features.LevelTransition;
import com.watabou.utils.Bundle;

import java.util.Arrays;

import static com.shatteredpixel.shatteredpixeldungeon.scenes.FpsCampaignDialogueTest.*;

/** Exercise real on-disk campaign floor files independently of the GPU and boss AI. */
public final class FpsRedMoonFloorTest {
    private static RedMoonLevel reload() throws Exception {
        Dungeon.saveLevel(GamesInProgress.curSlot);
        Dungeon.level = Dungeon.loadLevel(GamesInProgress.curSlot);
        return (RedMoonLevel)Dungeon.level;
    }

    public static void main(String[] args) throws Exception {
        boot(args[0]);
        initFloor(26, 24751);
        RedMoonLevel court = (RedMoonLevel) Dungeon.level;
        check(Dungeon.bossLevel() && court.width() == 32 && court.height() == 30, "court dimensions");
        check(court.mobs.isEmpty() && court.heaps.size == 0 && !court.spawnMob(0), "unexpected encounter");
        for (int i = 0; i < court.length(); i++) {
            boolean edge = i % 32 == 0 || i % 32 == 31 || i < 32 || i >= 29 * 32;
            check(court.solid[i] == edge && court.passable[i] != edge, "campaign/LAB collision mismatch");
        }
        LevelTransition up = court.getTransition(LevelTransition.Type.REGULAR_ENTRANCE);
        LevelTransition down = court.getTransition(LevelTransition.Type.REGULAR_EXIT);
        check(up.destDepth == 25 && down.destDepth == 27 && court.map[up.cell()] == Terrain.ENTRANCE
                && court.map[down.cell()] == Terrain.EXIT, "stair destinations");
        court.onArrival(Dungeon.hero);
        court.unseal();
        check(!court.activateTransition(Dungeon.hero, down) && !court.activateTransition(Dungeon.hero, up)
                && court.locked && Dungeon.hero.buff(LockedFloor.class) != null, "premature escape");

        int[] state = new int[32];
        Arrays.fill(state, 854);
        court.syncBossState(state, false);
        state[0] = 42;
        court = reload();
        check(court.locked && !court.defeated() && court.bossState()[0] == 854, "resume state");
        check(court.entrance == up.cell() && court.exit == down.cell(), "restored FPS stair cells");
        court.syncBossState(state, true);
        court.syncBossState(new int[32], false);
        court = reload();
        check(!court.locked && court.defeated() && court.bossState()[0] == 42
                && Dungeon.hero.buff(LockedFloor.class) == null, "persistent victory");

        Dungeon.depth = 27;
        Level last = Dungeon.level = Dungeon.newLevel();
        check(last instanceof LastLevel && !Dungeon.bossLevel() && last.getTransition(null).destDepth == 26
                && last.heaps.get(LastLevel.AMULET_POS).peek() instanceof Amulet, "Amulet and return");
        Bundle old = new Bundle();
        int[] keys = new int[26];
        keys[25] = 7;
        old.put(KeyReplacementTracker.IRON_NEEDED, keys);
        old.put(KeyReplacementTracker.GOLDEN_NEEDED, keys);
        old.put(KeyReplacementTracker.CRYSTAL_NEEDED, keys);
        KeyReplacementTracker tracker = new KeyReplacementTracker();
        tracker.restoreFromBundle(old);
        tracker.clearDepth();
        check(tracker.ironKeysNeeded[25] == 7 && tracker.goldenKeysNeeded[26] == -1
                && tracker.crystalKeysNeeded[27] == -1, "legacy key tracker");
        Dungeon.depth = 26;
        Dungeon.level = Dungeon.loadLevel(GamesInProgress.curSlot);
        check(((RedMoonLevel)Dungeon.level).defeated() && Dungeon.level.getTransition(null).destDepth == 25,
                "return from Amulet");
        // A pre-migration slot has a serialized LastLevel at 26, with stairs leading directly to 25.
        Dungeon.level = new LastLevel();
        Dungeon.level.create();
        Dungeon.saveLevel(GamesInProgress.curSlot);
        Dungeon.level = Dungeon.loadLevel(GamesInProgress.curSlot);
        check(Dungeon.level instanceof LastLevel && !Dungeon.bossLevel()
                && Dungeon.level.getTransition(null).destDepth == 25, "legacy Amulet save");
        System.out.println("PASS Red Moon stairs, seal, disk saves, Amulet, ascent and legacy saves");
    }
}
