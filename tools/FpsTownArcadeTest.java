package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.shatteredpixel.shatteredpixeldungeon.levels.SurfaceTownLevel;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;
import com.watabou.noosa.Game;

import java.lang.reflect.Field;
import java.lang.reflect.Method;

public final class FpsTownArcadeTest {
    private static void check(boolean pass, String why) {
        if (!pass) throw new AssertionError(why);
    }

    private static Field field(Class<?> type, String name) throws Exception {
        Field f = type.getDeclaredField(name);
        f.setAccessible(true);
        return f;
    }

    private static Method method(String name, Class<?>... args) throws Exception {
        Method m = RustFpsScene.class.getDeclaredMethod(name, args);
        m.setAccessible(true);
        return m;
    }

    private static void step(RustFpsBridge bridge, FpsLevelSnapshot snapshot) {
        bridge.step(.05f, 0, 0, 0, 0, 0, false, false, false, false, false,
                5, 1f, snapshot.captureCurrentEnemyAttackRollMultipliers());
    }

    public static void main(String[] args) throws Exception {
        FpsCatalystPickupTest.initialize(args[0]);
        SPDSettings.wolfLive(true);
        Dungeon.depth = 0;
        Dungeon.level = Dungeon.newLevel();
        var level = (SurfaceTownLevel) Dungeon.level;
        int cabinet = 20 + 156 * level.width();
        int approach = cabinet + level.width();
        check(level.solid[cabinet] && level.passable[approach], "cabinet blocks approach or lost its wall");
        Dungeon.hero.pos = approach;
        int gold = Dungeon.gold;
        long diceRounds = level.diceRounds;
        var scene = new RustFpsScene();
        field(Game.class, "scene").set(field(Game.class, "instance").get(null), scene);
        var snapshot = FpsLevelSnapshot.captureCurrentFloor();
        field(RustFpsScene.class, "activeLevelSnapshot").set(scene, snapshot);
        field(RustFpsScene.class, "live").setBoolean(scene, true);
        try (var bridge = new RustFpsBridge(snapshot)) {
            field(RustFpsScene.class, "bridge").set(scene, bridge);
            step(bridge, snapshot);
            method("findArcadeCabinet").invoke(scene);
            check(bridge.townArcade(2, cabinet + 1) == 0, "neighbor started cabinet");
            var target = method("interactionTargetAt", int.class).invoke(scene, cabinet);
            check(target != null, "world interaction prompt missing");
            var press = method("performFpsInteraction", target.getClass());
            check((boolean) press.invoke(scene, target), "user interaction refused to spin");
            check(!(boolean) press.invoke(scene, target), "duplicate interaction started a second round");
            int start = bridge.townArcade(0, 0);
            check((start >>> 6 & 3) == 0, "reels settled before clock");
            for (int i = 0; i < 12; i++) step(bridge, snapshot);
            check((bridge.townArcade(0, 0) >>> 6 & 3) == 1, "no staggered first stop");
            for (int i = 0; i < 15; i++) step(bridge, snapshot);
            int result = bridge.townArcade(0, 0);
            check((result >>> 6 & 3) == 3 && bridge.townArcade(0, 0) == 0,
                    "did not settle exactly once");
            check((result >>> 8 & 65535) == (result >>> 24 & 15), "score not credited once");
            check(Dungeon.gold == gold && level.diceRounds == diceRounds,
                    "free arcade touched campaign gold or original Ivory Dice wagers");
        }
        System.out.println("PASS Ivory Dice cabinet interaction, staged reels, single score, no wager");
    }
}
