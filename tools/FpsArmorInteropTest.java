// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Mob;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.shatteredpixel.shatteredpixeldungeon.items.Item;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.elixirs.ElixirOfArcaneArmor;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.exotic.PotionOfEarthenArmor;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;
import com.watabou.noosa.Game;

import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.util.Arrays;

public final class FpsArmorInteropTest {
    private static void check(boolean result, String message) {
        if (!result) throw new AssertionError(message);
    }

    private static Field field(Class<?> owner, String name) throws Exception {
        Field result = owner.getDeclaredField(name);
        result.setAccessible(true);
        return result;
    }

    private static Method method(String name, Class<?>... signature) throws Exception {
        Method result = RustFpsScene.class.getDeclaredMethod(name, signature);
        result.setAccessible(true);
        return result;
    }

    private static void step(RustFpsBridge bridge) {
        bridge.step(.05f, 0f, 0f, 0f, 0f, 0f, false, false, false,
                false, false, 5, 1f, new float[0]);
    }

    private static void drink(RustFpsScene fps, RustFpsBridge bridge, Item bottle,
                              Method use, Method finish, Field token) throws Exception {
        int before = bottle.quantity();
        check((boolean)use.invoke(fps, bottle) && token.getLong(fps) > 0, "no typed drink reservation");
        for (int i = 0; i < 8; i++) {
            step(bridge);
            finish.invoke(fps);
            check(bottle.quantity() == before, "spent a dose before bottle contact");
        }
        for (int i = 0; i < 30; i++) {
            step(bridge);
            finish.invoke(fps);
        }
        check(token.getLong(fps) == 0 && bottle.quantity() == before - 1, "dose did not commit once");
    }

    public static void main(String[] args) throws Exception {
        FpsCatalystPickupTest.initialize(args[0]);
        SPDSettings.wolfLive(true);
        for (Mob mob : Dungeon.level.mobs.toArray(new Mob[0])) mob.destroy();
        Dungeon.level.mobs.clear();

        var earth = new PotionOfEarthenArmor();
        var arcane = new ElixirOfArcaneArmor();
        earth.quantity(2);
        arcane.quantity(2);
        check(earth.collect(Dungeon.hero.belongings.backpack)
                        && arcane.collect(Dungeon.hero.belongings.backpack),
                "failed to stage the actual campaign stacks");
        var fps = new RustFpsScene();
        field(Game.class, "scene").set(field(Game.class, "instance").get(null), fps);
        FpsLevelSnapshot floor = FpsLevelSnapshot.captureCurrentFloor();
        field(RustFpsScene.class, "activeLevelSnapshot").set(fps, floor);
        field(RustFpsScene.class, "live").setBoolean(fps, true);
        var token = field(RustFpsScene.class, "tacticalScrollToken");
        var use = method("useTacticalItem", Item.class);
        var finish = method("finishTacticalScroll");
        try (var bridge = new RustFpsBridge(floor)) {
            field(RustFpsScene.class, "bridge").set(fps, bridge);
            int earthWord = RustFpsBridge.BARKSKIN_SAVE_WORD;
            int arcaneWord = RustFpsBridge.ARCANE_ARMOR_SAVE_WORD;
            check(earthWord < arcaneWord, "shield snapshot words overlap");
            drink(fps, bridge, earth, use, finish, token);
            long[] earthOnly = bridge.realtimeStatus();
            check(earthOnly[earthWord] != 0 && earthOnly[arcaneWord] == 0, "physical armor changed magic state");
            drink(fps, bridge, arcane, use, finish, token);
            long[] both = bridge.realtimeStatus();
            check(both[earthWord] != 0 && both[arcaneWord] != 0,
                    "one drink replaced the other protection");
            check(bridge.restoreRealtimeStatus(Arrays.copyOf(both, arcaneWord)),
                    "pre-Arcane save prefix rejected");
            long[] restoredEarth = bridge.realtimeStatus();
            check(restoredEarth[earthWord] == both[earthWord] && restoredEarth[arcaneWord] == 0,
                    "prefix restore lost Barkskin or falsely restored Arcane Armor");
            check(bridge.restoreRealtimeStatus(Arrays.copyOf(both, earthWord)),
                    "older Magical Sight save prefix rejected");
            long[] old = bridge.realtimeStatus();
            check(old[earthWord] == 0 && old[arcaneWord] == 0, "older save invented defenses");
            check(bridge.restoreRealtimeStatus(both) && Arrays.equals(bridge.realtimeStatus(), both),
                    "full restore changed one of the two independent defenses");
        }
        System.out.println("PASS physical and arcane armor coexist with exact independent save round-trip");
    }
}
