// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Mob;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.shatteredpixel.shatteredpixeldungeon.items.Item;
import com.shatteredpixel.shatteredpixeldungeon.items.scrolls.exotic.ScrollOfPsionicBlast;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;
import com.watabou.noosa.Game;

import java.lang.reflect.Field;
import java.lang.reflect.Method;

public final class FpsPsionicBlastTest {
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
        Dungeon.hero.HT = Dungeon.hero.HP = 100;
        var scroll = new ScrollOfPsionicBlast();
        scroll.quantity(2);
        check(scroll.collect(Dungeon.hero.belongings.backpack), "cannot collect scroll");
        var scene = new RustFpsScene();
        field(Game.class, "scene").set(field(Game.class, "instance").get(null), scene);
        field(RustFpsScene.class, "live").setBoolean(scene, true);
        var snapshot = FpsLevelSnapshot.captureCurrentFloor();
        field(RustFpsScene.class, "activeLevelSnapshot").set(scene, snapshot);
        Field token = field(RustFpsScene.class, "tacticalScrollToken");
        Method use = method("useTacticalItem", Item.class);
        Method finish = method("finishTacticalScroll");
        try (RustFpsBridge bridge = new RustFpsBridge(snapshot)) {
            field(RustFpsScene.class, "bridge").set(scene, bridge);
            step(bridge);
            use.invoke(scene, scroll);
            long cast = token.getLong(scene);
            check(cast > 0, "could not reserve psionic scroll");
            for (int n = 0; n < 4; n++) { step(bridge); finish.invoke(scene); }
            check(scroll.quantity() == 2 && bridge.state()[RustFpsBridge.PLAYER_HP] == 100,
                    "self damage or debit before marker");
            bridge.tacticalScroll(cast, 2);
            finish.invoke(scene);
            for (int n = 0; n < 30; n++) { step(bridge); finish.invoke(scene); }
            check(scroll.quantity() == 2 && bridge.state()[RustFpsBridge.PLAYER_HP] == 100,
                    "canceled cast spent or dealt damage");

            use.invoke(scene, scroll);
            long committed = token.getLong(scene);
            check(committed > 0, "second cast rejected");
            for (int n = 0; n < 32; n++) { step(bridge); finish.invoke(scene); }
            finish.invoke(scene);
            check(scroll.quantity() == 1 && scroll.isKnown() && token.getLong(scene) == 0,
                    "receipt did not debit and reveal exactly once");
            check(bridge.state()[RustFpsBridge.PLAYER_HP] == 50,
                    "self damage at zero affected targets was not 50% max HP");
            check(bridge.state()[RustFpsBridge.PLAYER_BLINDNESS_SECONDS] > 7f
                    && bridge.state()[RustFpsBridge.STATUS_WEAKNESS_SECONDS] > 96f,
                    "missing prolonged native self debuffs");
        }
        System.out.println("PASS 3D Psionic Blast exact debit, cancellation, self damage and debuffs");
    }
}
