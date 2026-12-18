// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.Hero;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.shatteredpixel.shatteredpixeldungeon.items.Item;
import com.shatteredpixel.shatteredpixeldungeon.items.TavernBottle;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;
import com.watabou.noosa.Game;
import com.watabou.utils.Bundle;

public final class FpsTavernWheelTest {
    private static void check(boolean value, String reason) {
        if (!value) throw new AssertionError(reason);
    }

    private static java.lang.reflect.Field field(Class<?> type, String name) throws Exception {
        var result = type.getDeclaredField(name);
        result.setAccessible(true);
        return result;
    }

    private static java.lang.reflect.Method method(String name, Class<?>... types) throws Exception {
        var result = RustFpsScene.class.getDeclaredMethod(name, types);
        result.setAccessible(true);
        return result;
    }

    private static void tap(RustFpsScene scene, Item[] slots, Item item) throws Exception {
        int index = FpsWheelInventory.indexOf(slots, item);
        check(index >= 0, "owned bottle absent from wheel");
        field(RustFpsScene.class, "tacticalQuickSelection").setInt(scene, index);
        method("resolveTacticalGesture", float.class, float.class, float.class).invoke(scene, .05f, 0f, 0f);
    }

    public static void main(String[] args) throws Exception {
        FpsCatalystPickupTest.initialize(args[0]);
        SPDSettings.wolfLive(true);
        Hero hero = Dungeon.hero;
        TavernBottle ale = new TavernBottle.Ale();
        TavernBottle wolf = new TavernBottle.GreenWolf();
        ale.quantity(3);
        wolf.quantity(3);
        check(ale.collect(hero.belongings.backpack) && wolf.collect(hero.belongings.backpack), "inventory setup");
        RustFpsScene scene = new RustFpsScene();
        field(Game.class, "scene").set(Game.instance, scene);
        field(RustFpsScene.class, "live").setBoolean(scene, true);
        FpsLevelSnapshot snapshot = FpsLevelSnapshot.captureCurrentFloor();
        field(RustFpsScene.class, "activeLevelSnapshot").set(scene, snapshot);
        try (RustFpsBridge bridge = new RustFpsBridge(snapshot)) {
            field(RustFpsScene.class, "bridge").set(scene, bridge);
            method("refreshTacticalItems").invoke(scene);
            Item[] slots = (Item[])field(RustFpsScene.class, "tacticalItems").get(scene);
            check(!hero.startTavernDrink(new TavernBottle.Ale()), "unowned clone consumed");
            tap(scene, slots, ale);
            check(ale.quantity() == 2 && hero.tavernStrength() == 1 && hero.tavernSeconds() == 35, "ale tap");
            tap(scene, slots, wolf);
            check(wolf.quantity() == 2 && hero.tavernStrength() == 3 && hero.tavernSeconds() == 48, "mixed stack");
            tap(scene, slots, wolf);
            check(wolf.quantity() == 1 && hero.tavernStrength() == 4 && hero.tavernSeconds() == 60, "stack cap strength");
            tap(scene, slots, ale);
            check(ale.quantity() == 1 && hero.tavernSeconds() == 70, "time cap");
            tap(scene, slots, ale);
            check(ale.quantity() == 1 && hero.tavernSeconds() == 70, "wasted bottle at caps");

            Bundle saved = new Bundle();
            hero.storeInBundle(saved);
            check(saved.getInt("fps_tavern_strength") == 4 && saved.getInt("fps_tavern_ticks") == 8400, "saved stack");
            Hero restored = new Hero();
            restored.restoreFromBundle(saved);
            check(restored.tavernStrength() == 4 && restored.tavernSeconds() == 70, "reload lost stacked effect");
            field(GameScene.class, "scene").set(null, new GameScene());
            try {
                restored.spend(1f);
                check(restored.tavernSeconds() == 69, "classic turn did not age exactly once");
            } finally {
                field(GameScene.class, "scene").set(null, null);
            }
            restored.advanceTavernTicks(8400);
            check(restored.tavernStrength() == 0 && restored.tavernSeconds() == 0, "expired impairment");
        }
        System.out.println("PASS tavern wheel original inventory, stacked potency/time, caps, save and classic clock");
    }
}
