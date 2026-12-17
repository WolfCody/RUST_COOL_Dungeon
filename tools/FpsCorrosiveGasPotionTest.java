package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.shatteredpixel.shatteredpixeldungeon.actors.Char;
import com.shatteredpixel.shatteredpixeldungeon.actors.blobs.CorrosiveGas;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Mob;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Pylon;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.shatteredpixel.shatteredpixeldungeon.items.Item;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.Potion;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.exotic.PotionOfCorrosiveGas;
import com.shatteredpixel.shatteredpixeldungeon.levels.Level;
import com.shatteredpixel.shatteredpixeldungeon.levels.Terrain;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;
import com.watabou.noosa.Game;

import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;

public final class FpsCorrosiveGasPotionTest {
    private static final class ImmunePylon extends Pylon {
        { immunities.add(CorrosiveGas.class); }
    }

    private static void check(boolean ok, String failure) {
        if (!ok) throw new AssertionError(failure);
    }

    private static Field field(Class<?> owner, String name) throws Exception {
        Field f = owner.getDeclaredField(name);
        f.setAccessible(true);
        return f;
    }

    private static Method method(String name, Class<?>... args) throws Exception {
        Method m = RustFpsScene.class.getDeclaredMethod(name, args);
        m.setAccessible(true);
        return m;
    }

    private static void step(RustFpsBridge bridge, FpsLevelSnapshot snapshot) {
        bridge.step(.05f, 0, 0, 0, 0, 0, false, false, false,
                false, false, 5, 1f, snapshot.captureCurrentEnemyAttackRollMultipliers());
    }

    private static void pylon(Pylon mob, int cell) {
        mob.alignment = Char.Alignment.ENEMY;
        mob.pos = cell;
        mob.HP = mob.HT = 100;
        Dungeon.level.mobs.add(mob);
    }

    private static int health(FpsLevelSnapshot snap, Mob mob) {
        int slot = Arrays.asList(snap.enemyRefs).indexOf(mob);
        check(slot >= 0, "test actor missing from roster");
        return RustFpsBridge.ENEMY_DATA_START + slot * RustFpsBridge.ENEMY_DATA_STRIDE + 2;
    }

    private static void run(Path dir, boolean drink) throws Exception {
        FpsCatalystPickupTest.initialize(Files.createDirectories(dir).toString());
        SPDSettings.wolfLive(true);
        for (Mob mob : Dungeon.level.mobs.toArray(new Mob[0])) mob.destroy();
        Dungeon.level.mobs.clear();
        var hero = Dungeon.hero;
        hero.HP = hero.HT = 150;
        int width = Dungeon.level.width();
        int own = width * (Dungeon.level.height() / 2) + width / 2;
        for (int dy = -4; dy <= 6; dy++) {
            for (int dx = -5; dx <= 5; dx++) Level.set(own + dy * width + dx, Terrain.EMPTY);
        }
        for (int dx = -5; dx <= 5; dx++) Level.set(own + 3 * width + dx, Terrain.WALL);
        hero.pos = own;

        var affected = new Pylon();
        var behindWall = new Pylon();
        var immune = new ImmunePylon();
        if (!drink) {
            pylon(affected, own + 2 * width + 1);
            pylon(behindWall, own + 4 * width);
            pylon(immune, own + 2 * width - 1);
        }

        var bottle = new PotionOfCorrosiveGas();
        bottle.quantity(2);
        check(bottle.collect(hero.belongings.backpack), "exotic item collection");
        Dungeon.quickslot.setSlot(0, bottle);
        int[] colors = Potion.fpsMapping().clone();

        var scene = new RustFpsScene();
        field(Game.class, "scene").set(field(Game.class, "instance").get(null), scene);
        var snapshot = FpsLevelSnapshot.captureCurrentFloor();
        field(RustFpsScene.class, "activeLevelSnapshot").set(scene, snapshot);
        field(RustFpsScene.class, "live").setBoolean(scene, true);
        var sync = method("syncCampaignChangesToRust", float.class, float.class);
        float x = own % width + .5f, y = own / width + .5f;
        try (var bridge = new RustFpsBridge(snapshot)) {
            field(RustFpsScene.class, "bridge").set(scene, bridge);
            sync.invoke(scene, x, y);
            step(bridge, snapshot);
            if (drink) {
                var use = method("useTacticalItem", Item.class);
                var finish = method("finishTacticalScroll");
                var token = field(RustFpsScene.class, "tacticalScrollToken");
                use.invoke(scene, bottle);
                long cancelled = token.getLong(scene);
                check(cancelled > 0 && bridge.tacticalScroll(cancelled, 2) == 1, "cancel failed");
                finish.invoke(scene);
                check(bottle.quantity() == 2, "cancel spent the elixir");
                use.invoke(scene, bottle);
                long cast = token.getLong(scene);
                check(cast > cancelled && !bridge.confirmCorrosiveDrink(cast, 2, 0L), "pre-marker confirmation");
                for (int i = 0; i < 9; i++) {
                    step(bridge, snapshot);
                    finish.invoke(scene);
                    check(bottle.quantity() == 2, "premature self-shatter");
                }
                for (int i = 0; i < 4; i++) {
                    step(bridge, snapshot);
                    finish.invoke(scene);
                }
                check(bottle.quantity() == 1 && bottle.isKnown() && !bridge.confirmCorrosiveDrink(cast, 2, 0L),
                        "self-shatter did not commit/identify once");
                int expected = 2 + Dungeon.scalingDepth() / 5;
                for (int i = 0; i < 19; i++) step(bridge, snapshot);
                check(bridge.state()[RustFpsBridge.PLAYER_HP] == 150 - expected,
                        "first self corrosion tick has wrong depth scaling: " + bridge.state()[RustFpsBridge.PLAYER_HP]);
                for (int i = 0; i < 20; i++) step(bridge, snapshot);
                check(bridge.state()[RustFpsBridge.PLAYER_HP] < 150 - expected * 2,
                        "self corrosion did not ramp");
                check(bridge.state()[RustFpsBridge.REALTIME_POISON_SECONDS] == 0, "aliased Poison");
            } else {
                method("requestPotionThrow", Item.class).invoke(scene, bottle);
                check(bottle.quantity() == 1, "game wheel throw did not debit exactly one");
                int target = health(snapshot, affected);
                int occluded = health(snapshot, behindWall);
                int immuneHealth = health(snapshot, immune);
                boolean impacted = false;
                for (int i = 0; i < 40 && !impacted; i++) {
                    step(bridge, snapshot);
                    impacted = bridge.pollThrowSound();
                }
                check(impacted && bridge.potionImpactReveals() && bridge.sceneFxVisible(),
                        "native corrosive throw did not produce a revealable field");
                var fx = new float[60_000];
                check(bridge.copySceneFx(fx) > 0, "active gas has no world visualization");
                float before = bridge.state()[target];
                for (int i = 0; i < 24; i++) step(bridge, snapshot);
                check(bridge.state()[target] < before, "native impact did not corrode actual enemy HP");
                check(bridge.state()[occluded] == 100f && bridge.state()[immuneHealth] == 100f,
                        "corrosive gas crossed a wall or attacked an immune actor");
            }
            check(Arrays.equals(colors, 0, colors.length - 1, Potion.fpsMapping(), 0, colors.length - 1),
                    "base randomized potion colors changed");
        }
    }

    public static void main(String[] args) throws Exception {
        Path dir = Path.of(args[0]);
        run(dir.resolve("self"), true);
        run(dir.resolve("throw"), false);
        System.out.println("FPS Corrosive Gas JNI: thrown and self-shatter, exact scaling/ramp, no Poison, wall and immunity");
    }
}
