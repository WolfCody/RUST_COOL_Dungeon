// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.GamesInProgress;
import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.Talent;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Mob;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Rat;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.shatteredpixel.shatteredpixeldungeon.items.Item;
import com.shatteredpixel.shatteredpixeldungeon.items.scrolls.exotic.ScrollOfMetamorphosis;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;
import com.shatteredpixel.shatteredpixeldungeon.windows.WndOptions;
import com.watabou.noosa.Game;

import static com.shatteredpixel.shatteredpixeldungeon.scenes.FpsCampaignDialogueTest.*;

public final class FpsMetamorphosisTest {
    private static void step(RustFpsBridge bridge) {
        bridge.step(0.05f, 0, 0, 0, 0, 0, false, false, false,
                false, false, 5, 1, new float[0]);
    }

    private static void chooseFirst(RustFpsScene scene) throws Exception {
        WndOptions picker = window(scene, WndOptions.class);
        picker.hide();
        method(picker.getClass(), "onSelect", int.class).invoke(picker, 0);
        drain();
    }

    private static void resume(RustFpsScene scene) throws Exception {
        var update = method(RustFpsScene.class, "updateCampaignDialogue");
        update.invoke(scene);
        update.invoke(scene);
        check(Game.scene() == scene && !RustFpsScene.isCampaignDialogueOpen(), "did not resume 3D");
    }

    private static void verifySpriteLessVision() {
        var hero = Dungeon.hero;
        var sources = FpsMetamorphosis.sources(hero, 1);
        check(!sources.isEmpty(), "missing class tier two");
        var replaced = sources.get(0);
        hero.talents.get(1).put(replaced, 1);
        FpsMetamorphosis.Choice vision = null;
        for (int attempt = 0; attempt < 64 && vision == null; attempt++) {
            com.watabou.utils.Random.pushGenerator(attempt);
            try {
                vision = FpsMetamorphosis.choices(hero, 1, replaced).stream()
                        .filter(choice -> choice.to == Talent.HEIGHTENED_SENSES
                                || choice.to == Talent.DIVINE_SENSE)
                        .findFirst().orElse(null);
            } finally {
                com.watabou.utils.Random.popGenerator();
            }
        }
        check(vision != null, "missing reachable vision talent");
        var rat = new Rat();
        rat.pos = hero.pos + 1;
        Dungeon.level.mobs.add(rat);
        hero.fieldOfView = null; // 2D Hero.act has not supplied its alias in this FPS fixture.
        check(vision.apply(hero) && Dungeon.level.heroFOV[hero.pos] && hero.fieldOfView == null,
                "vision mutation did not observe without invoking legacy target logic");
    }

    public static void main(String[] args) throws Exception {
        boot(args[0]);
        SPDSettings.wolfLive(true);
        initFloor(1, 23L);
        for (Mob mob : Dungeon.level.mobs.toArray(new Mob[0])) mob.destroy();
        Dungeon.level.mobs.clear();
        var hero = Dungeon.hero;
        hero.lvl = 4;
        var sourceTalent = FpsMetamorphosis.sources(hero, 0).get(0);
        hero.talents.get(0).put(sourceTalent, 2);
        var pack = hero.belongings.backpack;
        var scroll = new ScrollOfMetamorphosis();
        scroll.quantity(2);
        check(scroll.collect(pack) && !scroll.isKnown(), "missing unknown scroll fixture");
        var floor = FpsLevelSnapshot.captureCurrentFloor();
        int slot = GamesInProgress.curSlot;
        try (var bridge = new RustFpsBridge(floor)) {
            RustFpsScene scene = attachFps(floor, bridge);
            field(RustFpsScene.class, "live").setBoolean(scene, true);
            var use = method(RustFpsScene.class, "useTacticalItem", Item.class);
            var finish = method(RustFpsScene.class, "finishTacticalScroll");
            var token = field(RustFpsScene.class, "tacticalScrollToken");
            step(bridge);

            use.invoke(scene, scroll);
            check(RustFpsScene.isCampaignDialogueOpen(), "picker did not pause");
            chooseFirst(scene);
            chooseFirst(scene);
            close(scene, window(scene, WndOptions.class));
            check(token.getLong(scene) == 0 && scroll.quantity() == 2 && !scroll.isKnown(),
                    "cancel reserved, revealed or debited scroll");

            use.invoke(scene, scroll);
            chooseFirst(scene);
            chooseFirst(scene);
            chooseFirst(scene);
            resume(scene);
            long stale = token.getLong(scene);
            check(stale > 0, "picker did not reserve");
            hero.talents.get(0).put(sourceTalent, 1);
            for (int i = 0; i < 35; i++) { step(bridge); finish.invoke(scene); }
            check(scroll.quantity() == 2 && !scroll.isKnown() && hero.metamorphedTalents.isEmpty(),
                    "stale portrait choice changed campaign");
            hero.talents.get(0).put(sourceTalent, 2);

            use.invoke(scene, scroll);
            chooseFirst(scene);
            chooseFirst(scene);
            chooseFirst(scene);
            resume(scene);
            check(token.getLong(scene) > stale, "corrected selection did not reserve");
            for (int i = 0; i < 8; i++) {
                step(bridge);
                finish.invoke(scene);
                check(scroll.quantity() == 2 && hero.metamorphedTalents.isEmpty(), "applied before rune");
            }
            for (int i = 0; i < 28; i++) { step(bridge); finish.invoke(scene); }
            finish.invoke(scene);
            check(scroll.quantity() == 1 && scroll.isKnown() && token.getLong(scene) == 0,
                    "committed receipt not revealed/debited exactly once");
            Dungeon.saveAll();
        }
        var targetTalent = hero.metamorphedTalents.get(sourceTalent);
        check(targetTalent != null && hero.pointsInTalent(targetTalent) == 2 && hero.pointsInTalent(sourceTalent) == 0,
                "campaign talent did not transfer its points");
        Dungeon.loadGame(slot, false);
        check(Dungeon.hero.metamorphedTalents.get(sourceTalent) == targetTalent
                        && Dungeon.hero.pointsInTalent(targetTalent) == 2,
                "actual save failed to restore the metamorph");
        Dungeon.level = Dungeon.loadLevel(slot);
        verifySpriteLessVision();
        System.out.println("PASS 3D Metamorphosis modal, stale/cancel, marker, exact debit and campaign save");
    }
}
