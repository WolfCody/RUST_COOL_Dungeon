// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.Statistics;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.AscensionChallenge;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Buff;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.npcs.Ghost;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.npcs.TownResident;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.shatteredpixel.shatteredpixeldungeon.items.Amulet;
import com.shatteredpixel.shatteredpixeldungeon.items.Generator;
import com.shatteredpixel.shatteredpixeldungeon.items.Item;
import com.shatteredpixel.shatteredpixeldungeon.messages.Messages;
import com.shatteredpixel.shatteredpixeldungeon.ui.RedButton;
import com.shatteredpixel.shatteredpixeldungeon.windows.WndSadGhost;
import com.shatteredpixel.shatteredpixeldungeon.windows.WndQuest;
import com.shatteredpixel.shatteredpixeldungeon.windows.WndMessage;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Mob;
import com.shatteredpixel.shatteredpixeldungeon.GamesInProgress;
import com.shatteredpixel.shatteredpixeldungeon.items.artifacts.DriedRose;
import com.shatteredpixel.shatteredpixeldungeon.levels.SurfaceTownLevel;
import com.shatteredpixel.shatteredpixeldungeon.levels.features.LevelTransition;
import com.shatteredpixel.shatteredpixeldungeon.utils.RoseQuest;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustRoseQuest;
import com.shatteredpixel.shatteredpixeldungeon.windows.WndRoseVignette;
import com.watabou.noosa.Game;
import java.lang.reflect.Method;
import java.util.Arrays;

import static com.shatteredpixel.shatteredpixeldungeon.scenes.FpsCampaignDialogueTest.*;

public final class FpsRoseQuestTest {
    private static void completeGhost() throws Exception {
        field(Ghost.Quest.class, "spawned").setBoolean(null, true);
        field(Ghost.Quest.class, "processed").setBoolean(null, true);
        Ghost.Quest.complete();
    }

    private static DriedRose rose(int level) {
        DriedRose rose = new DriedRose();
        rose.identify();
        rose.level(level);
        Dungeon.hero.belongings.backpack.items.add(rose);
        return rose;
    }

    private static boolean roseAvailableInDeck() {
        for (int i = 0; i < Generator.Category.ARTIFACT.classes.length; i++) {
            if (Generator.Category.ARTIFACT.classes[i] == DriedRose.class) {
                return Generator.Category.ARTIFACT.probs[i] > 0;
            }
        }
        return false;
    }

    private static void ghostButton() throws Exception {
        Ghost ghost = null;
        for (long seed = 1; seed < 200; seed++) {
            initFloor(2, seed);
            ghost = mob(Ghost.class);
            if (ghost != null && roseAvailableInDeck()) break;
        }
        check(ghost != null && roseAvailableInDeck(), "no original ghost/rose fixture");
        adjacent(ghost);
        FpsLevelSnapshot snapshot = FpsLevelSnapshot.captureCurrentFloor();
        Mob boss = snapshot.reservedGhostBoss;
        check(boss != null, "no original quest opponent");
        try (RustFpsBridge bridge = new RustFpsBridge(snapshot)) {
            RustFpsScene fps = attachFps(snapshot, bridge);
            turn(bridge, snapshot, ghost.pos);
            open(fps, bridge, ghost.pos);
            close(fps, window(fps, WndQuest.class));
            boss.HP = 0;
            boss.die(Dungeon.hero);
            drain();
            open(fps, bridge, ghost.pos);
            WndSadGhost reward = window(fps, WndSadGhost.class);
            RedButton request = null;
            for (var member : members(reward)) {
                if (member instanceof RedButton && Messages.get(WndSadGhost.class, "ask_rose")
                        .equals(((RedButton) member).text())) request = (RedButton) member;
            }
            check(request != null, "rose request button missing in real 3D ghost reward");
            method(request.getClass(), "onClick").invoke(request);
            DriedRose rose = Dungeon.hero.belongings.getItem(DriedRose.class);
            check(rose != null && rose.isIdentified() && !rose.cursed && rose.level() == 0,
                    "rose request didn't grant original artifact");
            check(!RoseQuest.requestRoseFromGhost(ghost, Dungeon.hero), "duplicate rose request accepted");
            window(fps, WndMessage.class).hide();
            method(WndSadGhost.class, "selectReward", Item.class).invoke(reward, Ghost.Quest.weapon);
            drain();
            check(Ghost.Quest.completed(), "asking for rose broke ordinary reward");
        } finally {
            field(RustFpsScene.class, "activeCampaignScene").set(null, null);
        }
    }

    private static void gate() throws Exception {
        initFloor(1, 12345);
        completeGhost();
        DriedRose rose = rose(9);
        Dungeon.hero.belongings.backpack.items.add(new Amulet());
        Statistics.amuletObtained = true;
        Statistics.bossScores[4] = 5000;
        Statistics.highestAscent = 1;
        Buff.affect(Dungeon.hero, AscensionChallenge.class);
        LevelTransition surface = Dungeon.level.getTransition(LevelTransition.Type.SURFACE);
        check(surface != null, "missing original surface gate");
        Dungeon.hero.pos = surface.cell();
        check(!RoseQuest.shouldVisitWidow(Dungeon.hero, surface), "partial rose bypassed ending");
        rose.level(10);
        rose.cursed = true;
        check(!RoseQuest.shouldVisitWidow(Dungeon.hero, surface), "cursed rose bypassed ending");
        rose.cursed = false;
        check(RoseQuest.surfaceArrivalPhase(Dungeon.hero, surface) == RustRoseQuest.ASCENDED_WITH_ROSE,
                "restored rose did not unlock surface route");
        check(Dungeon.hero.roseQuestPhase() == RustRoseQuest.NOT_STARTED, "preview mutated save");
        FpsLevelSnapshot snapshot = FpsLevelSnapshot.captureCurrentFloor();
        try (RustFpsBridge bridge = new RustFpsBridge(snapshot)) {
            RustFpsScene fps = attachFps(snapshot, bridge);
            float[] attacks = new float[snapshot.enemyRefs.length];
            Arrays.fill(attacks, 1);
            bridge.step(0f, 0, 0, 0, 0, 0, false, false, false, false, false, 5, 1, attacks);
            check((boolean) method(RustFpsScene.class, "activateCampaignTransition", int.class)
                    .invoke(fps, surface.cell()), "3D surface activation failed");
            check(Dungeon.hero.roseQuestPhase() == RustRoseQuest.ASCENDED_WITH_ROSE, "phase not committed");
            check(InterlevelScene.curTransition == surface
                    && field(RustFpsScene.class, "launchFpsAfterGeneratedFloor").getBoolean(null),
                    "3D surface gate didn't route to playable Wolf Haven");
        } finally {
            field(Game.class, "requestedReset").setBoolean(game(), false);
            field(RustFpsScene.class, "activeCampaignScene").set(null, null);
            field(RustFpsScene.class, "launchFpsAfterGeneratedFloor").setBoolean(null, false);
        }
    }

    private static void inn() throws Exception {
        initFloor(0, 4960123L);
        SurfaceTownLevel town = (SurfaceTownLevel) Dungeon.level;
        TownResident mara = town.residentWithRole(TownResident.Role.INNKEEPER);
        check(mara != null && town.isInnHost(mara), "actual inn missing Mara");
        adjacent(mara);
        DriedRose rose = rose(9);
        completeGhost();
        FpsLevelSnapshot snapshot = FpsLevelSnapshot.captureCurrentFloor();
        try (RustFpsBridge bridge = new RustFpsBridge(snapshot)) {
            RustFpsScene fps = attachFps(snapshot, bridge);
            float[] attacks = new float[snapshot.enemyRefs.length];
            Arrays.fill(attacks, 1);
            bridge.step(0f, 0, 0, 0, 0, 0, false, false, false, false, false, 5, 1, attacks);
            turn(bridge, snapshot, mara.pos);
            Object target = method(RustFpsScene.class, "currentInteractionTarget", float[].class)
                    .invoke(fps, bridge.state());
            check(target != null && field(target.getClass(), "cell").getInt(target) == mara.pos,
                    "3D couldn't target Mara");
            check((boolean) method(RustFpsScene.class, "performFpsInteraction", target.getClass())
                    .invoke(fps, target), "3D couldn't talk to Mara");
            Method option = method(RustFpsScene.class, "innOption", int.class);
            Method use = method(RustFpsScene.class, "useInnService", int.class);
            check(TownResident.innText("story").equals(option.invoke(fps, 1)), "rose-owner story button missing");
            use.invoke(fps, 1);
            check(TownResident.innText("rose_petals").equals(field(RustFpsScene.class, "radioShopStatus").get(fps)),
                    "missing partial-rose guidance");
            check("".equals(option.invoke(fps, 1)), "finish exposed before ascent");
            check(TownResident.innText("back").equals(option.invoke(fps, 0)), "early offer exposed");
            use.invoke(fps, 0);
            rose.level(10);
            use.invoke(fps, 1);
            check(TownResident.innText("rose_ascent").equals(field(RustFpsScene.class, "radioShopStatus").get(fps)),
                    "missing ascent guidance");
            check(!mara.offerInnRose(), "could hand over before ascent");

            // A valid gate has committed the phase and the actual Amulet remains in the pack.
            Dungeon.hero.belongings.backpack.items.add(new Amulet());
            Dungeon.hero.roseQuestPhase(RustRoseQuest.ASCENDED_WITH_ROSE);
            check(TownResident.innText("offer").equals(option.invoke(fps, 0)), "eligible offer missing");
            use.invoke(fps, 0);
            check(RoseQuest.isReunited(Dungeon.hero) && !Dungeon.hero.belongings.contains(rose), "handover didn't commit");
            check(town.residentWithRole(TownResident.Role.RETURNED_GHOST) != null, "traveler wasn't added");
            WndRoseVignette vignette = window(fps, WndRoseVignette.class);
            Game.elapsed = 0.2f;
            for (int i = 0; i < 17; i++) vignette.update();
            check(field(RustFpsScene.class, "reunionVignette").get(fps) == null, "animation didn't release controls");
            check(!mara.offerInnRose(), "repeat offer consumed a second item");
            check(TownResident.innText("replay").equals(option.invoke(fps, 0)), "replay option missing");
            use.invoke(fps, 0);
            WndRoseVignette replay = window(fps, WndRoseVignette.class);
            check(replay != vignette, "replay didn't open a fresh animation");
            for (int i = 0; i < 17; i++) replay.update();
            long returned = town.mobs.stream().filter(mob -> mob instanceof TownResident
                    && ((TownResident) mob).role == TownResident.Role.RETURNED_GHOST).count();
            check(returned == 1, "replay duplicated traveler");
            check(RoseQuest.isReunited(Dungeon.hero), "replay changed completion");
        } finally {
            field(RustFpsScene.class, "activeCampaignScene").set(null, null);
        }
        // The first handover saved both the phase and the returned resident.
        Dungeon.loadGame(GamesInProgress.curSlot);
        Dungeon.level = Dungeon.loadLevel(GamesInProgress.curSlot);
        check(RoseQuest.isReunited(Dungeon.hero), "save lost completed rose phase");
        check(Dungeon.hero.belongings.getItem(DriedRose.class) == null, "save restored consumed rose");
        check(((SurfaceTownLevel)Dungeon.level).residentWithRole(TownResident.Role.RETURNED_GHOST) != null,
                "save lost returned traveler");
    }

    public static void main(String[] args) throws Exception {
        boot(args[0]);
        ghostButton();
        gate();
        inn();
        System.out.println("PASS original rose gate, 3D Mara guidance/offer, reunion animation, replay and no duplicate traveler");
    }
}
