// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Mob;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.shatteredpixel.shatteredpixeldungeon.items.Item;
import com.shatteredpixel.shatteredpixeldungeon.items.scrolls.exotic.ScrollOfAntiMagic;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.PotionOfHealing;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.MagicImmune;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Weakness;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Cripple;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.DM100;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;
import com.watabou.noosa.Game;

import java.lang.reflect.Field;
import java.lang.reflect.Method;

public final class FpsAntiMagicScrollTest {
    private static void check(boolean ok, String why) {
        if (!ok) throw new AssertionError(why);
    }

    private static Field field(Class<?> owner, String name) throws Exception {
        var f = owner.getDeclaredField(name);
        f.setAccessible(true);
        return f;
    }

    private static Method method(String name, Class<?>... args) throws Exception {
        var m = RustFpsScene.class.getDeclaredMethod(name, args);
        m.setAccessible(true);
        return m;
    }

    private static void step(RustFpsBridge bridge) {
        bridge.step(0.05f, 0, 0, 0, 0, 0, false, false, false,
                false, false, 5, 1, new float[0]);
    }


    public static void main(String[] args) throws Exception {
        FpsCatalystPickupTest.initialize(args[0]);
        SPDSettings.wolfLive(true);
        for (Mob mob : Dungeon.level.mobs.toArray(new Mob[0])) mob.destroy();
        Dungeon.level.mobs.clear();
        Dungeon.hero.HP = 2;
        check(new Weakness().attachTo(Dungeon.hero), "no legacy Weakness fixture");
        check(new Cripple().attachTo(Dungeon.hero), "no legacy Cripple fixture");
        var scroll = new ScrollOfAntiMagic();
        scroll.quantity(2);
        check(scroll.collect(Dungeon.hero.belongings.backpack), "cannot collect scroll");
        var healing = new PotionOfHealing();
        check(healing.collect(Dungeon.hero.belongings.backpack), "no healing potion fixture");
        var scene = new RustFpsScene();
        field(Game.class, "scene").set(Game.instance, scene);
        field(RustFpsScene.class, "live").setBoolean(scene, true);
        var snapshot = FpsLevelSnapshot.captureCurrentFloor();
        field(RustFpsScene.class, "activeLevelSnapshot").set(scene, snapshot);
        Field token = field(RustFpsScene.class, "tacticalScrollToken");
        Method use = method("useTacticalItem", Item.class);
        Method finish = method("finishTacticalScroll");
        Method mirror = method("mirrorAntiMagicToCampaign");
        try (RustFpsBridge bridge = new RustFpsBridge(snapshot)) {
            field(RustFpsScene.class, "bridge").set(scene, bridge);
            step(bridge);
            use.invoke(scene, scroll);
            long canceled = token.getLong(scene);
            check(canceled > 0 && bridge.tacticalScroll(canceled, 2) == 1, "cancel rejected");
            finish.invoke(scene);
            check(scroll.quantity() == 2 && Dungeon.hero.buff(Weakness.class) != null,
                    "cancellation spent scroll or cured weakness");

            use.invoke(scene, scroll);
            check(token.getLong(scene) > canceled, "second cast rejected");
            for (int n = 0; n < 8; n++) {
                step(bridge); finish.invoke(scene);
                check(scroll.quantity() == 2 && bridge.state()[RustFpsBridge.ANTI_MAGIC_SECONDS] == 0f,
                        "cast applied before rune marker");
            }
            for (int n = 0; n < 5; n++) { step(bridge); finish.invoke(scene); }
            check(scroll.quantity() == 1 && scroll.isKnown() && token.getLong(scene) == 0,
                    "receipt did not debit and reveal exactly once");
            check(Dungeon.hero.buff(MagicImmune.class) != null && Dungeon.hero.buff(Weakness.class) == null,
                    "legacy immunity/cleansing not applied");
            check(Dungeon.hero.buff(Cripple.class) != null, "physical debuff was incorrectly cleansed");
            check(Dungeon.hero.isImmune(DM100.LightningBolt.class), "campaign source not protected");
            check(!scroll.canReadForFps(Dungeon.hero) && bridge.reserveExoticScroll(7, 16, 1, null) == 0,
                    "anti-magic failed to block reading at both boundaries");
            for (int n = 0; n < 22; n++) { step(bridge); mirror.invoke(scene); } // Finish the shared rune animation.
            use.invoke(scene, healing);
            check(token.getLong(scene) != 0, "ordinary healing wrongly blocked");
            for (int n = 0; n < 15; n++) { step(bridge); finish.invoke(scene); }
            check(bridge.state()[RustFpsBridge.PLAYER_HP] > 2, "healing was not applied");

            long[] save = bridge.realtimeStatus();
            int index = RustFpsBridge.ANTI_MAGIC_SAVE_WORD;
            double seconds = Double.longBitsToDouble(save[index]);
            check(seconds > 17f, "active clock not saved");
            method("returnAntiMagicTo2D").invoke(scene);
            check(bridge.realtimeStatus()[index] == 0
                    && Math.abs(Dungeon.hero.buff(MagicImmune.class).cooldown() - seconds) < 0.002,
                    "2D handoff lost charge or double-owned it");
            method("take2DAntiMagic").invoke(scene);
            check(Math.abs(Double.longBitsToDouble(bridge.realtimeStatus()[index]) - seconds) < 0.002,
                    "3D return reset the clock");
            check(bridge.restoreRealtimeStatus(java.util.Arrays.copyOf(save, index)),
                    "previous barrier snapshot rejected");
            check(bridge.state()[RustFpsBridge.ANTI_MAGIC_SECONDS] == 0f, "legacy restore generated immunity");
            check(bridge.restoreRealtimeStatus(save), "current anti-magic snapshot rejected");
            Dungeon.hero.fpsRealtimeStatus(save.clone());
            RustFpsScene.adoptAntiMagicIn2D(Dungeon.hero);
            check(Dungeon.hero.fpsRealtimeStatus()[index] == 0, "classic scene retained stale Rust immunity");
            save[index] = Double.doubleToLongBits(0.1d);
            check(bridge.restoreRealtimeStatus(save), "expiry fixture rejected");
            for (int n = 0; n < 4; n++) { step(bridge); mirror.invoke(scene); }
            check(Dungeon.hero.buff(MagicImmune.class) == null && !Dungeon.hero.isImmune(DM100.LightningBolt.class)
                    && scroll.canReadForFps(Dungeon.hero), "expiry left campaign magic disabled");
        }
        System.out.println("PASS 3D Anti-Magic rune, debit/cancel, legacy immunity, healing, save/2D ownership and expiry");
    }
}
