// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Mob;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.shatteredpixel.shatteredpixeldungeon.items.Item;
import com.shatteredpixel.shatteredpixeldungeon.items.scrolls.exotic.ScrollOfChallenge;
import com.shatteredpixel.shatteredpixeldungeon.levels.Level;
import com.shatteredpixel.shatteredpixeldungeon.mechanics.ShadowCaster;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;
import com.watabou.noosa.Game;
import com.watabou.utils.BArray;
import com.watabou.utils.Bundle;
import com.watabou.utils.PathFinder;

import java.util.Arrays;

import static com.shatteredpixel.shatteredpixeldungeon.scenes.FpsCampaignDialogueTest.*;

public final class FpsChallengeTest {
    private static void step(RustFpsBridge bridge) {
        bridge.step(0.05f, 0, 0, 0, 0, 0, false, false, false, false, false, 5, 1, new float[0]);
    }

    private static void checkFootprint(RustFpsBridge bridge) {
        var level = Dungeon.level;
        int origin = Dungeon.hero.pos;
        boolean[] visible = new boolean[level.length()];
        var p = level.cellToPoint(origin);
        ShadowCaster.castShadow(p.x, p.y, level.width(), visible, level.losBlocking, 8);
        int count = 0;
        for (boolean cell : visible) if (cell) count++;
        int distance = count < 30 ? 1 : count < 100 ? 2 : 3;
        PathFinder.buildDistanceMap(origin, BArray.or(level.passable, level.avoid, null), distance);
        var data = bridge.challengeSnapshot();
        check(data != null && data.length >= 2, "missing Rust arena");
        int index = 1;
        for (int i = 0; i < level.length(); ++i) {
            if (PathFinder.distance[i] != Integer.MAX_VALUE) {
                check(index < data.length && data[index++] == i, "arena does not match original at cell " + i);
            }
        }
        check(index == data.length, "extra Rust arena cells");
        var vertices = bridge.challengeMesh();
        check(vertices.length % 42 == 0 && vertices.length > 0, "arena boundary missing");
        for (float value : vertices) check(Float.isFinite(value), "non-finite arena geometry");
    }

    public static void main(String[] args) throws Exception {
        boot(args[0]);
        initFloor(3, 612);
        SPDSettings.wolfLive(true);
        for (Mob mob : Dungeon.level.mobs.toArray(new Mob[0])) mob.destroy();
        Dungeon.level.mobs.clear();
        var hero = Dungeon.hero;
        hero.HT = hero.HP = 100;
        var scroll = new ScrollOfChallenge();
        scroll.quantity(2);
        check(scroll.collect(hero.belongings.backpack), "cannot collect Challenge");
        var snapshot = FpsLevelSnapshot.captureCurrentFloor();
        try (RustFpsBridge bridge = new RustFpsBridge(snapshot)) {
            var fps = attachFps(snapshot, bridge);
            GameScene.endActorThread();
            field(RustFpsScene.class, "live").setBoolean(fps, true);
            var token = field(RustFpsScene.class, "tacticalScrollToken");
            var use = method(RustFpsScene.class, "useTacticalItem", Item.class);
            var finish = method(RustFpsScene.class, "finishTacticalScroll");
            step(bridge);
            use.invoke(fps, scroll);
            long reserved = token.getLong(fps);
            check(reserved > 0, "could not reserve Challenge");
            for (int n = 0; n < 4; n++) { step(bridge); finish.invoke(fps); }
            check(scroll.quantity() == 2 && !scroll.isKnown() && bridge.challengeSeconds() == 0f,
                    "scroll had an effect before the marker");
            bridge.tacticalScroll(reserved, 2);
            finish.invoke(fps);
            for (int n = 0; n < 30; n++) { step(bridge); finish.invoke(fps); }
            check(scroll.quantity() == 2 && !scroll.isKnown() && bridge.challengeSnapshot() == null,
                    "cancelled scroll was consumed or created an arena");

            use.invoke(fps, scroll);
            long stale = token.getLong(fps);
            check(stale > 0, "could not reserve second cast");
            scroll.quantity(1); // exact reservation no longer matches owned stock
            for (int n = 0; n < 30; n++) { step(bridge); finish.invoke(fps); }
            check(scroll.quantity() == 1 && !scroll.isKnown() && bridge.challengeSnapshot() == null,
                    "stale reservation changed the arena");
            scroll.quantity(2);

            use.invoke(fps, scroll);
            long successful = token.getLong(fps);
            check(successful > 0, "could not reserve third cast");
            for (int n = 0; n < 28; n++) { step(bridge); finish.invoke(fps); }
            finish.invoke(fps);
            check(scroll.quantity() == 1 && scroll.isKnown()
                            && bridge.challengeSeconds() > 98 && bridge.challengeSeconds() < 100,
                    "Challenge did not commit, reveal and tick exactly once");
            check(!bridge.confirmChallenge(successful, Dungeon.level.losBlocking), "duplicate receipt");
            check(Game.scene() == fps && !Game.switchingScene() && hero.buff(ScrollOfChallenge.ChallengeArena.class) == null,
                    "Challenge invoked classic scene or actor");
            checkFootprint(bridge);

            int hp = hero.HP;
            hero.damage(30, new Object());
            check(hero.HP == hp - 20, "original environmental damage did not get 0.67×");
            Bundle bundle = new Bundle();
            hero.storeInBundle(bundle);
            int[] saved = bundle.getIntArray("wolf_challenge_arena_v1");
            check(saved != null && saved[0] == 3 && saved[1] == Dungeon.branch, "same-floor save missing");
            var packet = bridge.challengeSnapshot();
            try (var restored = new RustFpsBridge(FpsLevelSnapshot.captureCurrentFloor())) {
                check(restored.restoreChallenge(Arrays.copyOfRange(saved, 2, saved.length)),
                        "could not restore same-floor arena");
                check(Arrays.equals(packet, restored.challengeSnapshot()), "round trip changed timer or footprint");
            }

            Level level = Dungeon.level;
            int outside = -1;
            for (int i = 0; i < level.length(); ++i) {
                if (!level.solid[i] && !level.pit[i] && level.passable[i]
                        && Arrays.binarySearch(packet, 1, packet.length, i) < 0) {
                    outside = i;
                    break;
                }
            }
            check(outside >= 0, "missing outside cell");
            hero.pos = outside;
            hp = hero.HP;
            hero.damage(30, new Object());
            check(hero.HP == hp - 30, "arena protected damage outside its footprint");
            method(RustFpsScene.class, "syncCampaignChangesToRust", float.class, float.class).invoke(
                    fps, outside % level.width() + 0.5f, outside / level.width() + 0.5f);
            for (int n = 0; n < 4; n++) step(bridge);
            check(bridge.challengeSnapshot() == null && bridge.challengeMesh().length == 0,
                    "arena survived departure from its footprint");
            Level.beforeTransition();
            check(hero.fpsChallengeArena() == null, "floor transfer retained the old arena");
        } finally {
            GameScene.endActorThread();
        }
        System.out.println("PASS 3D Challenge exact receipt, native arena parity, mitigation, save and exit");
    }
}
