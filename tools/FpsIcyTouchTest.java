// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Chill;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Frost;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.FrostImbue;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.shatteredpixel.shatteredpixeldungeon.items.Item;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.elixirs.ElixirOfIcyTouch;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;
import java.util.Arrays;
import static com.shatteredpixel.shatteredpixeldungeon.scenes.FpsCampaignDialogueTest.*;

public final class FpsIcyTouchTest {
    public static void main(String[] args) throws Exception {
        boot(args[0]);
        initFloor(2, 641);
        SPDSettings.wolfLive(true);
        var hero = Dungeon.hero;
        var elixir = new ElixirOfIcyTouch();
        elixir.quantity(2);
        check(elixir.collect(hero.belongings.backpack), "missing elixir");
        var floor = FpsLevelSnapshot.captureCurrentFloor();
        try (var bridge = new RustFpsBridge(floor)) {
            var fps = attachFps(floor, bridge);
            field(RustFpsScene.class, "live").setBoolean(fps, true);
            GameScene.endActorThread();
            var use = method(RustFpsScene.class, "useTacticalItem", Item.class);
            var finish = method(RustFpsScene.class, "finishTacticalScroll");
            var mirror = method(RustFpsScene.class, "mirrorIcyTouchToCampaign");
            var token = field(RustFpsScene.class, "tacticalScrollToken");
            use.invoke(fps, elixir);
            long canceled = token.getLong(fps);
            check(canceled > 0 && bridge.tacticalScroll(canceled, 2) == 1, "cancel rejected");
            finish.invoke(fps);
            check(elixir.quantity() == 2 && hero.buff(FrostImbue.class) == null, "canceled cast applied");
            use.invoke(fps, elixir);
            long casting = token.getLong(fps);
            check(casting > canceled && !bridge.icyTouchPolicy(casting, new float[floor.enemyRefs.length]),
                    "elixir confirmed before marker");
            for (int i = 0; i < 8; i++) {
                step(bridge, floor);
                finish.invoke(fps);
            }
            check(hero.buff(FrostImbue.class) == null && elixir.quantity() == 2, "early immunity");
            for (int i = 0; i < 9; i++) {
                step(bridge, floor);
                finish.invoke(fps);
                mirror.invoke(fps);
            }
            check(elixir.quantity() == 1 && hero.isImmune(Frost.class) && hero.isImmune(Chill.class),
                    "did not spend exactly one or mirror immunity; quantity=" + elixir.quantity()
                    + " remaining=" + bridge.state()[RustFpsBridge.ICY_TOUCH_SECONDS]
                    + " Frost=" + hero.isImmune(Frost.class) + " Chill=" + hero.isImmune(Chill.class));
            float remaining = bridge.state()[RustFpsBridge.ICY_TOUCH_SECONDS];
            check(remaining > 49.5f && remaining < 50f, "wrong fixed-step duration " + remaining);
            long[] saved = bridge.realtimeStatus();
            try (var next = new RustFpsBridge(floor)) {
                check(next.restoreRealtimeStatus(Arrays.copyOf(saved, RustFpsBridge.ICY_TOUCH_SAVE_WORD)),
                        "old Anti-Magic snapshot rejected");
                check(next.restoreRealtimeStatus(saved) && next.state()[RustFpsBridge.ICY_TOUCH_SECONDS] == remaining,
                        "elixir did not survive session recreation");
            }
            long[] expiring = saved.clone();
            expiring[RustFpsBridge.ICY_TOUCH_SAVE_WORD] = Double.doubleToLongBits(0.025);
            check(bridge.restoreRealtimeStatus(expiring), "short timer rejected");
            step(bridge, floor);
            mirror.invoke(fps);
            check(!hero.isImmune(Frost.class) && hero.buff(FrostImbue.class) == null,
                    "expired protection lingered in campaign");
            check(bridge.restoreRealtimeStatus(saved), "valid save rejected");
            method(RustFpsScene.class, "returnIcyTouchTo2D").invoke(fps);
            check(hero.isImmune(Frost.class) && bridge.state()[RustFpsBridge.ICY_TOUCH_SECONDS] == 0f,
                    "return to 2D lost or duplicated cold immunity");
        }
        System.out.println("PASS Icy Touch JNI: marker, cancellation, exact debit, cold immunity, save and mode handoff");
    }

    private static void step(RustFpsBridge bridge, FpsLevelSnapshot floor) {
        bridge.step(0.05f, 0, 0, 0, 0, 0, false, false, false, false, false, 0, 1f,
                floor.captureCurrentEnemyAttackRollMultipliers());
    }
}
