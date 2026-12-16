package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Mob;
import com.shatteredpixel.shatteredpixeldungeon.items.Item;
import com.shatteredpixel.shatteredpixeldungeon.Challenges;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.elixirs.ElixirOfAquaticRejuvenation;
import com.shatteredpixel.shatteredpixeldungeon.levels.Level;
import com.shatteredpixel.shatteredpixeldungeon.levels.Terrain;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;
import com.watabou.noosa.Game;

import java.lang.reflect.Field;
import java.lang.reflect.Method;

public final class FpsAquaticElixirTest {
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
        int cell = Dungeon.hero.pos;
        Level.set(cell, Terrain.EMPTY);
        ElixirOfAquaticRejuvenation aqua = new ElixirOfAquaticRejuvenation();
        aqua.quantity(2);
        check(aqua.collect(Dungeon.hero.belongings.backpack), "test elixir collection");
        RustFpsScene fps = new RustFpsScene();
        field(Game.class, "scene").set(field(Game.class, "instance").get(null), fps);
        FpsLevelSnapshot snapshot = FpsLevelSnapshot.captureCurrentFloor();
        field(RustFpsScene.class, "activeLevelSnapshot").set(fps, snapshot);
        field(RustFpsScene.class, "live").setBoolean(fps, true);
        Field token = field(RustFpsScene.class, "tacticalScrollToken");
        Method use = sceneMethod("useTacticalItem", Item.class);
        Method finish = sceneMethod("finishTacticalScroll");
        Method sync = sceneMethod("syncCampaignChangesToRust", float.class, float.class);
        float x = cell % Dungeon.level.width() + 0.5f;
        float y = cell / Dungeon.level.width() + 0.5f;

        try (RustFpsBridge bridge = new RustFpsBridge(snapshot)) {
            field(RustFpsScene.class, "bridge").set(fps, bridge);
            check(bridge.reserveExoticDrink(3, 4, 1) == 0, "elixir accepted without campaign policy");
            use.invoke(fps, aqua);
            long cancelled = token.getLong(fps);
            check(cancelled > 0 && bridge.tacticalScroll(cancelled, 2) == 1, "native cancellation rejected");
            finish.invoke(fps);
            check(aqua.quantity() == 2 && token.getLong(fps) == 0, "cancel consumed alchemy item");

            use.invoke(fps, aqua);
            long id = token.getLong(fps);
            check(id > cancelled, "elixir use rejected");
            for (int i = 0; i < 9; i++) {
                step(bridge);
                finish.invoke(fps);
                check(aqua.quantity() == 2 && bridge.state()[RustFpsBridge.AQUATIC_HEALING_BUDGET] == 0f,
                        "dose spent or started before contact");
            }
            for (int i = 0; i < 30; i++) { step(bridge); finish.invoke(fps); }
            int budget = Math.round(Dungeon.hero.HT * 1.5f);
            check(aqua.quantity() == 1 && bridge.state()[RustFpsBridge.AQUATIC_HEALING_BUDGET] == budget,
                    "no exact marker debit or dry budget");
            check(bridge.state()[RustFpsBridge.PLAYER_HP] == 2f, "dry tile took healing");
            long[] saved = bridge.realtimeStatus();
            check(saved[31] == budget, "missing reserve in effect snapshot");
            check(bridge.restoreRealtimeStatus(java.util.Arrays.copyOf(saved, 31)),
                    "previous Stamina packet rejected");
            check(bridge.restoreRealtimeStatus(saved), "new effect packet rejected");

            Level.set(cell, Terrain.WATER);
            sync.invoke(fps, x, y);
            for (int i = 0; i < 30; i++) step(bridge);
            check(bridge.state()[RustFpsBridge.PLAYER_HP] > 2f
                    && bridge.state()[RustFpsBridge.AQUATIC_HEALING_BUDGET] < budget,
                    "moving the original campaign tile to water did not heal");
        }
        Dungeon.challenges |= Challenges.NO_HEALING;
        Dungeon.hero.HP = Dungeon.hero.HT / 2;
        FpsLevelSnapshot challenged = FpsLevelSnapshot.captureCurrentFloor();
        field(RustFpsScene.class, "activeLevelSnapshot").set(fps, challenged);
        try (RustFpsBridge bridge = new RustFpsBridge(challenged)) {
            field(RustFpsScene.class, "bridge").set(fps, bridge);
            use.invoke(fps, aqua);
            check(token.getLong(fps) > 0, "challenge elixir rejected instead of applying policy");
            for (int i = 0; i < 20; i++) { step(bridge); finish.invoke(fps); }
            check(!Dungeon.hero.belongings.backpack.contains(aqua)
                    && bridge.state()[RustFpsBridge.AQUATIC_HEALING_BUDGET] == 0f
                    && bridge.state()[RustFpsBridge.REALTIME_POISON_SECONDS] > 0f,
                    "NO_HEALING did not apply pharmacophobia");
        }
        System.out.println("FPS Aqua JNI: marker, cancellation, dry/water, saved reserve and challenge OK");
    }
}
