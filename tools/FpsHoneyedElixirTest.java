package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Mob;
import com.shatteredpixel.shatteredpixeldungeon.items.Item;
import com.shatteredpixel.shatteredpixeldungeon.Challenges;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.elixirs.ElixirOfHoneyedHealing;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Buff;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Hunger;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;
import com.watabou.noosa.Game;

import java.lang.reflect.Field;
import java.lang.reflect.Method;

public final class FpsHoneyedElixirTest {
    private static final float[] NO_ENEMY_ROLLS = {};

    private static void check(boolean value, String reason) {
        if (!value) throw new AssertionError(reason);
    }

    private static Field field(Class<?> type, String name) throws Exception {
        Field result = type.getDeclaredField(name);
        result.setAccessible(true);
        return result;
    }

    private static Method sceneMethod(String name, Class<?>... types) throws Exception {
        Method result = RustFpsScene.class.getDeclaredMethod(name, types);
        result.setAccessible(true);
        return result;
    }

    private static void step(RustFpsBridge bridge) {
        bridge.step(0.05f, 0, 0, 0, 0, 0, false, false, false,
                false, false, 5, 1, NO_ENEMY_ROLLS);
    }

    public static void main(String[] args) throws Exception {
        FpsCatalystPickupTest.initialize(args[0]);
        SPDSettings.wolfLive(true);
        for (Mob mob : Dungeon.level.mobs.toArray(new Mob[0])) mob.destroy();
        Dungeon.level.mobs.clear();
        Dungeon.hero.HP = 2;
        ElixirOfHoneyedHealing honey = new ElixirOfHoneyedHealing();
        honey.quantity(2);
        check(honey.collect(Dungeon.hero.belongings.backpack), "test elixir collection");
        Hunger hunger = Buff.affect(Dungeon.hero, Hunger.class);
        hunger.affectHunger(-300f);
        int hungry = hunger.hunger();
        RustFpsScene fps = new RustFpsScene();
        field(Game.class, "scene").set(field(Game.class, "instance").get(null), fps);
        FpsLevelSnapshot snapshot = FpsLevelSnapshot.captureCurrentFloor();
        field(RustFpsScene.class, "activeLevelSnapshot").set(fps, snapshot);
        field(RustFpsScene.class, "live").setBoolean(fps, true);
        Field token = field(RustFpsScene.class, "tacticalScrollToken");
        Method use = sceneMethod("useTacticalItem", Item.class);
        Method finish = sceneMethod("finishTacticalScroll");
        try (RustFpsBridge bridge = new RustFpsBridge(snapshot)) {
            field(RustFpsScene.class, "bridge").set(fps, bridge);
            check(bridge.reserveExoticDrink(6, 1, 1) == 0, "missing challenge policy accepted");
            use.invoke(fps, honey);
            long canceled = token.getLong(fps);
            check(canceled > 0 && bridge.tacticalScroll(canceled, 2) == 1, "cancel failed");
            finish.invoke(fps);
            check(honey.quantity() == 2 && hunger.hunger() == hungry, "canceled drink fed or spent");

            use.invoke(fps, honey);
            long id = token.getLong(fps);
            check(id > canceled, "drink not reserved");
            for (int i = 0; i < 9; i++) {
                step(bridge);
                finish.invoke(fps);
                check(honey.quantity() == 2 && hunger.hunger() == hungry
                        && bridge.state()[RustFpsBridge.PLAYER_HP] == 2f, "effect appeared early");
            }
            for (int i = 0; i < 22; i++) { step(bridge); finish.invoke(fps); }
            check(honey.quantity() == 1 && hunger.hunger() == hungry - 150,
                    "single exact campaign debit or hunger feed failed");
            check(bridge.state()[RustFpsBridge.PLAYER_HP] == Dungeon.hero.HT, "native healing missing");
        }
        Dungeon.challenges |= Challenges.NO_HEALING;
        Dungeon.hero.HP = Dungeon.hero.HT / 2;
        FpsLevelSnapshot challenged = FpsLevelSnapshot.captureCurrentFloor();
        field(RustFpsScene.class, "activeLevelSnapshot").set(fps, challenged);
        try (RustFpsBridge bridge = new RustFpsBridge(challenged)) {
            field(RustFpsScene.class, "bridge").set(fps, bridge);
            use.invoke(fps, honey);
            check(token.getLong(fps) > 0, "challenge elixir rejected");
            for (int i = 0; i < 20; i++) { step(bridge); finish.invoke(fps); }
            check(!Dungeon.hero.belongings.backpack.contains(honey)
                    && bridge.state()[RustFpsBridge.REALTIME_POISON_SECONDS] > 0f
                    && hunger.hunger() == Math.max(0, hungry - 300), "challenge lost poison or nourishment");
        }
        System.out.println("FPS Honey JNI: marker, cancellation, native healing/poison and campaign nourishment OK");
    }
}
