// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.Challenges;
import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Barrier;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.shatteredpixel.shatteredpixeldungeon.items.Item;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.exotic.PotionOfShielding;
import com.shatteredpixel.shatteredpixeldungeon.levels.traps.DisintegrationTrap;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;
import java.util.Arrays;
import static com.shatteredpixel.shatteredpixeldungeon.scenes.FpsCampaignDialogueTest.*;

public final class FpsShieldingPotionTest {
    private static void test(boolean challenge) throws Exception {
        initFloor(2, 641);
        Dungeon.challenges = challenge ? Challenges.NO_HEALING : 0;
        var hero = Dungeon.hero;
        hero.HP = hero.HT = 100;
        var snapshot = FpsLevelSnapshot.captureCurrentFloor();
        SPDSettings.wolfLive(true);
        try (var bridge = new RustFpsBridge(snapshot)) {
            var fps = attachFps(snapshot, bridge);
            field(RustFpsScene.class, "live").setBoolean(fps, true);
            GameScene.endActorThread();
            var potion = new PotionOfShielding();
            potion.quantity(2);
            check(potion.collect(hero.belongings.backpack), "test needs two potions");
            var use = method(RustFpsScene.class, "useTacticalItem", Item.class);
            var finish = method(RustFpsScene.class, "finishTacticalScroll");
            var token = field(RustFpsScene.class, "tacticalScrollToken");
            use.invoke(fps, potion);
            long canceled = token.getLong(fps);
            check(canceled > 0 && bridge.tacticalScroll(canceled, 2) == 1, "cancel rejected");
            finish.invoke(fps);
            check(potion.quantity() == 2 && hero.buff(Barrier.class) == null, "cancel spent potion");
            use.invoke(fps, potion);
            long committed = token.getLong(fps);
            check(committed > canceled && !bridge.confirmShielding(committed, challenge, hero.lvl),
                    "applied before animation marker");
            for (int i = 0; i < 16; i++) {
                bridge.step(0.05f, 0, 0, 0, 0, 0, false, false, false, false, false, 0, 1f,
                        snapshot.captureCurrentEnemyAttackRollMultipliers());
                finish.invoke(fps);
            }
            check(potion.quantity() == 1 && !bridge.confirmShielding(committed, challenge, hero.lvl),
                    "potion receipt did not debit exactly once");
            if (challenge) {
                check(hero.buff(Barrier.class) == null
                      && bridge.realtimeStatus()[RustFpsBridge.BARRIER_SAVE_WORD] == 0
                      && bridge.state()[RustFpsBridge.REALTIME_POISON_SECONDS] > 0f,
                        "NO_HEALING issued a shield");
                return;
            }
            check(hero.HP == hero.HT && hero.buff(Barrier.class).shielding() == 70,
                    "original max-HP scaling not applied");
            hero.damage(10, new DisintegrationTrap());
            Barrier mirror = hero.buff(Barrier.class);
            check(hero.HP == 100 && mirror.shielding() == 60, "legacy trap did not use the mirrored shield");
            method(RustFpsScene.class, "importCampaignBarrier").invoke(fps);
            check(bridge.state()[RustFpsBridge.BARRIER_POINTS] == 60, "trap damage not imported");
            long[] saved = bridge.realtimeStatus();
            try (RustFpsBridge next = new RustFpsBridge(FpsLevelSnapshot.captureCurrentFloor())) {
                check(next.restoreRealtimeStatus(Arrays.copyOf(saved, RustFpsBridge.BARRIER_SAVE_WORD)),
                        "prior Arcane Armor snapshot rejected");
                check(next.restoreRealtimeStatus(saved) && next.state()[RustFpsBridge.BARRIER_POINTS] == 60,
                        "barrier did not survive a recreated session");
            }
            method(RustFpsScene.class, "returnBarrierTo2D").invoke(fps);
            check(hero.buff(Barrier.class).shielding() == 60 && bridge.state()[RustFpsBridge.BARRIER_POINTS] == 0,
                    "mode handoff lost or duplicated shield");
        } finally {
            field(RustFpsScene.class, "activeCampaignScene").set(null, null);
            Dungeon.challenges = 0;
        }
    }

    public static void main(String[] args) throws Exception {
        boot(args[0]);
        test(false);
        test(true);
        System.out.println("PASS Shielding typed receipt, exact debit, legacy damage, save prefix, handoff and NO_HEALING");
    }
}
