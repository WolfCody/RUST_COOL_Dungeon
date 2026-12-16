// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Mob;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.shatteredpixel.shatteredpixeldungeon.items.Item;
import com.shatteredpixel.shatteredpixeldungeon.items.armor.ClothArmor;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.exotic.PotionOfMastery;
import com.shatteredpixel.shatteredpixeldungeon.items.weapon.SpiritBow;
import com.shatteredpixel.shatteredpixeldungeon.items.weapon.melee.Shortsword;
import com.watabou.utils.Bundle;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;
import com.watabou.noosa.Game;

import java.lang.reflect.Field;
import java.lang.reflect.Method;

public final class FpsMasteryPotionTest {
    private static final float[] NO_ROLLS = {};
    private static void check(boolean ok, String why) {
        if (!ok) throw new AssertionError(why);
    }

    private static Field field(Class<?> type, String name) throws Exception {
        var f = type.getDeclaredField(name);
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
                false, false, 5, 1, NO_ROLLS);
    }

    public static void main(String[] args) throws Exception {
        FpsCatalystPickupTest.initialize(args[0]);
        SPDSettings.wolfLive(true);
        for (Mob mob : Dungeon.level.mobs.toArray(new Mob[0])) mob.destroy();
        Dungeon.level.mobs.clear();
        var pack = Dungeon.hero.belongings.backpack;
        Shortsword sword = new Shortsword();
        ClothArmor armor = new ClothArmor();
        SpiritBow bow = new SpiritBow();
        PotionOfMastery potion = new PotionOfMastery();
        potion.quantity(2);
        check(sword.collect(pack) && armor.collect(pack) && bow.collect(pack) && potion.collect(pack),
                "missing test weapon, armor or potion");

        RustFpsScene scene = new RustFpsScene();
        field(Game.class, "scene").set(field(Game.class, "instance").get(null), scene);
        field(RustFpsScene.class, "live").setBoolean(scene, true);
        FpsLevelSnapshot floor = FpsLevelSnapshot.captureCurrentFloor();
        field(RustFpsScene.class, "activeLevelSnapshot").set(scene, floor);
        Field token = field(RustFpsScene.class, "tacticalScrollToken");
        Field ready = field(RustFpsScene.class, "tacticalScrollSource");
        Method use = method("useTacticalItem", Item.class);
        Method finish = method("finishTacticalScroll");
        Method validate = method("validateTacticalScroll");

        try (RustFpsBridge bridge = new RustFpsBridge(floor)) {
            field(RustFpsScene.class, "bridge").set(scene, bridge);
            step(bridge);
            check(bridge.reserveExoticDrink(FpsExoticPotionCatalog.MASTERY, 3, 1) == 0,
                    "Mastery accepted without a target");
            check(bridge.reserveTargetedExoticDrink(1, 3, 1) == 0,
                    "Stamina accepted in targeted Mastery path");
            Method closePack = method("setInventoryOpen", boolean.class);
            use.invoke(scene, potion);
            check(ready.get(scene) == potion && token.getLong(scene) == 0, "no mastery target selection");
            use.invoke(scene, bow);
            check(ready.get(scene) == potion && token.getLong(scene) == 0 && !bow.masteryPotionBonus,
                    "Spirit Bow was accepted");
            closePack.invoke(scene, false);
            check(ready.get(scene) == null && potion.quantity() == 2, "closing picker spent potion");

            use.invoke(scene, potion);
            use.invoke(scene, sword);
            long cancelled = token.getLong(scene);
            check(cancelled > 0L, "could not reserve mastery");
            sword.detach(pack);
            validate.invoke(scene);
            check(bridge.tacticalScroll(cancelled, 0) < 0 && token.getLong(scene) == 0,
                    "lost target did not cancel");
            check(potion.quantity() == 2 && !sword.masteryPotionBonus, "stale cast changed item");
            check(sword.collect(pack), "could not restore sword");

            int weaponStrength = sword.STRReq();
            int armorStrength = armor.STRReq();
            Item[] eligible = {sword, armor};
            for (int i = 0; i < eligible.length; i++) {
                use.invoke(scene, potion);
                if (i == 1) {
                    use.invoke(scene, sword);
                    check(ready.get(scene) == potion && token.getLong(scene) == 0 && potion.quantity() == 1,
                            "mastered sword accepted a second potion");
                }
                use.invoke(scene, eligible[i]);
                long committed = token.getLong(scene);
                check(committed > cancelled, "no targeted Mastery reservation");
                for (int tick = 0; tick < 9; tick++) {
                    step(bridge);
                    finish.invoke(scene);
                    check(potion.quantity() == 2 - i && FpsExoticPotionCatalog.acceptsMastery(eligible[i]),
                            "applied or spent before contact");
                }
                for (int tick = 0; tick < 18; tick++) {
                    step(bridge);
                    finish.invoke(scene);
                }
                check(token.getLong(scene) == 0 && !FpsExoticPotionCatalog.acceptsMastery(eligible[i]),
                        "target did not gain mastery");
                check(i == 0 ? potion.quantity() == 1 : !pack.contains(potion),
                        "mastery stack not spent exactly once");
            }
            check(sword.STRReq() == weaponStrength - 2 && armor.STRReq() == armorStrength - 2,
                    "real equipment strength requirement did not drop by 2");
            Bundle weaponBundle = new Bundle();
            Bundle armorBundle = new Bundle();
            sword.storeInBundle(weaponBundle);
            armor.storeInBundle(armorBundle);
            Shortsword loadedSword = new Shortsword();
            ClothArmor loadedArmor = new ClothArmor();
            loadedSword.restoreFromBundle(weaponBundle);
            loadedArmor.restoreFromBundle(armorBundle);
            check(loadedSword.masteryPotionBonus && loadedArmor.masteryPotionBonus,
                    "mastery missing from original bundle format");
        }
        System.out.println("FPS mastery JNI: target eligibility, two cancellations, exact debit, saved bonus OK");
    }
}
