// SPDX-License-Identifier: GPL-3.0-or-later

package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.Statistics;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.AscensionChallenge;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.Hero;
import com.shatteredpixel.shatteredpixeldungeon.items.Amulet;
import com.shatteredpixel.shatteredpixeldungeon.levels.HallsBossLevel;
import com.shatteredpixel.shatteredpixeldungeon.levels.Level;
import com.shatteredpixel.shatteredpixeldungeon.levels.features.LevelTransition;
import com.watabou.noosa.Game;

import java.lang.reflect.Field;
import java.lang.reflect.Method;

public final class FpsAscensionTest {
    private static void check(boolean result, String message) {
        if (!result) throw new AssertionError(message);
    }

    public static void main(String[] args) throws Exception {
        Game.instance = new Game(RustFpsScene.class, null);
        Field reset = Game.class.getDeclaredField("requestedReset");
        reset.setAccessible(true);
        reset.setBoolean(Game.instance, false);
        HallsBossLevel floor = new HallsBossLevel();
        floor.setSize(7, 7);
        Dungeon.level = floor;
        Dungeon.depth = 25;
        Dungeon.hero = new Hero();
        Dungeon.hero.HP = 10;
        Dungeon.hero.pos = 16;
        LevelTransition stair = new LevelTransition(floor, 16, LevelTransition.Type.REGULAR_ENTRANCE);

        RustFpsScene scene = new RustFpsScene();
        Method visible = RustFpsScene.class.getDeclaredMethod(
                "supportsDirectFpsTransition", Level.class, LevelTransition.class);
        visible.setAccessible(true);
        check(!floor.requiresAscensionConfirmation(Dungeon.hero, stair), "no Amulet should not prompt");
        check(!floor.activateConfirmedAscension(Dungeon.hero, stair), "cannot confirm without Amulet");

        Dungeon.hero.belongings.backpack.items.add(new Amulet());
        check((boolean)visible.invoke(scene, floor, stair), "3D must offer UP with Amulet");
        check(floor.requiresAscensionConfirmation(Dungeon.hero, stair), "first ascent must prompt");
        check(!Game.switchingScene(), "offering UP must not change scenes");
        check(Dungeon.hero.buff(AscensionChallenge.class) == null, "offering UP must not start ascension");

        floor.locked = true;
        check(!floor.activateConfirmedAscension(Dungeon.hero, stair), "cannot leave locked arena");
        floor.locked = false;
        Dungeon.hero.pos = 17;
        check(!floor.activateConfirmedAscension(Dungeon.hero, stair), "cannot confirm from another tile");
        check(!Game.switchingScene(), "invalid confirmation must not switch scenes");

        Dungeon.hero.pos = 16;
        check(floor.activateConfirmedAscension(Dungeon.hero, stair), "confirmed ascension must start");
        check(InterlevelScene.curTransition == stair, "must use original stair transition");
        check(InterlevelScene.mode == InterlevelScene.Mode.ASCEND && Game.switchingScene(),
                "must load the previous campaign floor");
        check(Statistics.highestAscent == 25 && Dungeon.hero.buff(AscensionChallenge.class) != null,
                "must apply original ascent state");
        check(!floor.requiresAscensionConfirmation(Dungeon.hero, stair), "already active ascent must not reprompt");
        check(!floor.activateConfirmedAscension(Dungeon.hero, stair), "stale duplicate confirmation must not replay");
        System.out.println("FPS ascension campaign rules passed");
    }
}
