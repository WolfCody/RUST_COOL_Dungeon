// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.shatteredpixel.shatteredpixeldungeon.actors.Actor;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Mob;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.shatteredpixel.shatteredpixeldungeon.items.Item;
import com.shatteredpixel.shatteredpixeldungeon.items.scrolls.exotic.ScrollOfPassage;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;
import com.watabou.noosa.Game;

import java.lang.reflect.Field;
import java.lang.reflect.Method;

public final class FpsPassageTest {
    private static final float[] NO_ROLLS = {};
    private static void check(boolean value, String why) {
        if (!value) throw new AssertionError(why);
    }

    private static Field field(Class<?> type, String name) throws Exception {
        var f = type.getDeclaredField(name);
        f.setAccessible(true);
        return f;
    }

    private static Method method(String name, Class<?>... parameters) throws Exception {
        var m = RustFpsScene.class.getDeclaredMethod(name, parameters);
        m.setAccessible(true);
        return m;
    }

    private static void step(RustFpsBridge bridge, RustFpsScene fps, Method finish) throws Exception {
        bridge.step(0.05f, 0, 0, 0, 0, 0, false, false, false,
                false, false, 5, 1, NO_ROLLS);
        finish.invoke(fps);
    }

    public static void main(String[] args) throws Exception {
        FpsCatalystPickupTest.initialize(args[0]);
        SPDSettings.wolfLive(true);
        Dungeon.depth = 8;
        Dungeon.level = Dungeon.newLevel();
        Dungeon.hero.pos = Dungeon.level.entrance();
        Actor.init();
        for (Mob mob : Dungeon.level.mobs.toArray(new Mob[0])) mob.destroy();
        Dungeon.level.mobs.clear();
        ScrollOfPassage passage = new ScrollOfPassage();
        passage.quantity(2);
        check(passage.collect(Dungeon.hero.belongings.backpack), "unable to collect passage");

        RustFpsScene fps = new RustFpsScene();
        Object game = field(Game.class, "instance").get(null);
        field(Game.class, "scene").set(game, fps);
        field(Game.class, "requestedReset").setBoolean(game, false);
        field(RustFpsScene.class, "live").setBoolean(fps, true);
        field(RustFpsScene.class, "activeCampaignScene").set(null, fps);
        field(RustFpsScene.class, "loadoutOwner").set(fps, Dungeon.hero);
        FpsLevelSnapshot snapshot = FpsLevelSnapshot.captureCurrentFloor();
        field(RustFpsScene.class, "activeLevelSnapshot").set(fps, snapshot);
        Field token = field(RustFpsScene.class, "tacticalScrollToken");
        Field depth = field(RustFpsScene.class, "pendingPassageDepth");
        Method use = method("useTacticalItem", Item.class);
        Method finish = method("finishTacticalScroll");
        Method handoff = method("handoffPendingPassage");
        try (RustFpsBridge bridge = new RustFpsBridge(snapshot)) {
            field(RustFpsScene.class, "bridge").set(fps, bridge);
            int[] loadout = bridge.campaignLoadout();
            loadout[1] = RustFpsBridge.BERSERK;
            bridge.restoreCampaignLoadout(loadout);
            Dungeon.level.locked = true;
            use.invoke(fps, passage);
            long firstCast = token.getLong(fps);
            check(firstCast > 0 && bridge.tacticalScroll(firstCast, 8) == -1, "premature receipt");
            for (int i = 0; i < 8; i++) step(bridge, fps, finish);
            check(passage.quantity() == 2 && !Game.switchingScene(), "spent before the marker");
            for (int i = 0; i < 24; i++) step(bridge, fps, finish);
            check(passage.quantity() == 1 && passage.isKnown() && depth.getInt(fps) < 0,
                    "sealed floor must spend once but block the exit, as in 2D");
            check(!Game.switchingScene(), "sealed floor was bypassed");

            Dungeon.level.locked = false;
            use.invoke(fps, passage);
            check(token.getLong(fps) > firstCast, "second cast rejected");
            for (int i = 0; i < 13; i++) step(bridge, fps, finish);
            check(depth.getInt(fps) == 6 && !Dungeon.hero.belongings.backpack.contains(passage),
                    "wrong real region entry or final stack debit");
            check((boolean) handoff.invoke(fps) && Game.switchingScene()
                    && field(Game.class, "sceneClass").get(game) == InterlevelScene.class,
                    "campaign return transition was not requested");
            check(InterlevelScene.mode == InterlevelScene.Mode.RETURN && InterlevelScene.returnDepth == 6
                    && InterlevelScene.returnBranch == 0 && InterlevelScene.returnPos == -1,
                    "campaign entrance request changed");
            check(Dungeon.hero.fpsRealtimeStatus() != null
                    && java.util.Arrays.equals(Dungeon.hero.fpsCampaignLoadout(), loadout),
                    "return lost the current loadout or status state before closing");
            check(field(RustFpsScene.class, "bridge").get(fps) == null
                    && field(RustFpsScene.class, "launchFpsAfterGeneratedFloor").getBoolean(null)
                    && !(boolean) handoff.invoke(fps), "bridge did not hand off exactly once into FPS");
        }
        System.out.println("PASS 3D Passage: rune, sealed restriction, region entrance and FPS hand-off");
    }
}
