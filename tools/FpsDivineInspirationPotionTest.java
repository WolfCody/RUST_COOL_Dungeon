// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.HeroSubClass;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.Talent;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Mob;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.shatteredpixel.shatteredpixeldungeon.items.Item;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.exotic.PotionOfDivineInspiration;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.exotic.PotionOfDivineInspiration.DivineInspirationTracker;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;
import com.shatteredpixel.shatteredpixeldungeon.windows.WndOptions;
import com.watabou.noosa.Game;
import com.watabou.utils.Bundle;

import static com.shatteredpixel.shatteredpixeldungeon.scenes.FpsCampaignDialogueTest.*;

public final class FpsDivineInspirationPotionTest {
    private static final float[] NO_ROLLS = {};

    private static void step(RustFpsBridge bridge) {
        bridge.step(0.05f, 0, 0, 0, 0, 0, false, false, false,
                false, false, 5, 1, NO_ROLLS);
    }

    private static void select(RustFpsScene scene, WndOptions picker, int index) throws Exception {
        picker.hide();
        method(picker.getClass(), "onSelect", int.class).invoke(picker, index);
        drain();
        var update = method(RustFpsScene.class, "updateCampaignDialogue");
        update.invoke(scene);
        update.invoke(scene);
        check(Game.scene() == scene && !RustFpsScene.isCampaignDialogueOpen(), "did not resume 3D");
    }

    public static void main(String[] args) throws Exception {
        boot(args[0]);
        SPDSettings.wolfLive(true);
        initFloor(1, 23L);
        for (Mob mob : Dungeon.level.mobs.toArray(new Mob[0])) mob.destroy();
        Dungeon.level.mobs.clear();
        var hero = Dungeon.hero;
        var pack = hero.belongings.backpack;
        hero.lvl = 4;
        int before = hero.talentPointsAvailable(1);
        PotionOfDivineInspiration potion = new PotionOfDivineInspiration();
        potion.quantity(3);
        check(potion.collect(pack) && !potion.isKnown(), "unknown potion fixture");
        var floor = FpsLevelSnapshot.captureCurrentFloor();
        try (var bridge = new RustFpsBridge(floor)) {
            RustFpsScene scene = attachFps(floor, bridge);
            field(RustFpsScene.class, "live").setBoolean(scene, true);
            var use = method(RustFpsScene.class, "useTacticalItem", Item.class);
            var finish = method(RustFpsScene.class, "finishTacticalScroll");
            var validate = method(RustFpsScene.class, "validateTacticalScroll");
            var tokenField = field(RustFpsScene.class, "tacticalScrollToken");
            step(bridge);
            int code = FpsExoticPotionCatalog.DIVINE_INSPIRATION;
            check(bridge.reserveExoticDrink(code, 1, 3) == 0, "untargeted drink bypassed picker");

            use.invoke(scene, potion);
            check(RustFpsScene.isCampaignDialogueOpen(), "picker did not pause 3D");
            close(scene, window(scene, WndOptions.class));
            check(tokenField.getLong(scene) == 0 && potion.quantity() == 3 && !potion.isKnown(),
                    "cancel revealed or debited unidentified potion");

            use.invoke(scene, potion);
            select(scene, window(scene, WndOptions.class), 0);
            long canceled = tokenField.getLong(scene);
            check(canceled > 0, "rank selection did not reserve a cast");
            potion.detachAll(pack);
            validate.invoke(scene);
            check(tokenField.getLong(scene) == 0 && bridge.tacticalScroll(canceled, 0) < 0,
                    "lost source was not canceled");
            check(potion.collect(pack) && potion.quantity() == 3, "canceled cast debited the source");

            use.invoke(scene, potion);
            select(scene, window(scene, WndOptions.class), 0);
            long token = tokenField.getLong(scene);
            check(token > canceled && !bridge.claimDivineInspiration(token, 1, 0),
                    "native reward claim before contact");
            for (int i = 0; i < 9; i++) {
                step(bridge);
                finish.invoke(scene);
                check(hero.talentPointsAvailable(1) == before && potion.quantity() == 3,
                        "bonus or debit before animation marker");
            }
            for (int i = 0; i < 25; i++) {
                step(bridge);
                finish.invoke(scene);
            }
            check(tokenField.getLong(scene) == 0 && hero.talentPointsAvailable(1) == before + 2
                    && potion.quantity() == 2 && potion.isKnown(), "first cast did not commit exactly once");
            check(!bridge.claimDivineInspiration(token, 1, 0), "receipt was replayable");

            use.invoke(scene, potion);
            WndOptions picker = window(scene, WndOptions.class);
            var enabled = method(picker.getClass(), "enabled", int.class);
            check(!(boolean)enabled.invoke(picker, 0) && (boolean)enabled.invoke(picker, 3),
                    "duplicate rank is available or future rank cannot be chosen");
            select(scene, picker, 0);
            check(tokenField.getLong(scene) == 0 && potion.quantity() == 2, "disabled rank accepted");

            use.invoke(scene, potion);
            select(scene, window(scene, WndOptions.class), 3);
            long future = tokenField.getLong(scene);
            // Another original campaign action marks that rank before the animation completes.
            DivineInspirationTracker tracker = hero.buff(DivineInspirationTracker.class);
            tracker.setBoosted(4);
            for (int i = 0; i < 30; i++) {
                step(bridge);
                finish.invoke(scene);
            }
            check(future > token && tokenField.getLong(scene) == 0 && potion.quantity() == 2,
                    "stale rank choice spent another potion");

            use.invoke(scene, potion);
            select(scene, window(scene, WndOptions.class), 2);
            for (int i = 0; i < 30; i++) {
                step(bridge);
                finish.invoke(scene);
            }
            check(tracker.isBoosted(3) && hero.bonusTalentPoints(3) == 0 && potion.quantity() == 1,
                    "locked rank did not save a future award");
            Bundle saved = new Bundle();
            tracker.storeInBundle(saved);
            var restored = new DivineInspirationTracker();
            restored.restoreFromBundle(saved);
            tracker.detach();
            check(restored.attachTo(hero), "original campaign tracker did not restore");
            check(hero.bonusTalentPoints(1) == 2 && restored.isBoosted(3) && restored.isBoosted(4)
                    && !restored.isBoosted(2), "wrong ranks in original campaign save");
            hero.subClass = HeroSubClass.ASSASSIN;
            hero.lvl = Talent.tierLevelThresholds[3];
            check(hero.bonusTalentPoints(3) == 2, "saved tier did not unlock its points");
            restored.setBoosted(2);
            use.invoke(scene, potion);
            check(!RustFpsScene.isCampaignDialogueOpen() && pack.contains(potion) && potion.quantity() == 1,
                    "all four tiers established but potion still accepted");
        }
        System.out.println("FPS Divine Inspiration: in-scene picker, cancellation, marker, exact debit, saved tiers OK");
    }
}
