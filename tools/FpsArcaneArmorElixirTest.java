package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.ArcaneArmor;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.DM100;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Mob;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.shatteredpixel.shatteredpixeldungeon.items.Item;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.elixirs.ElixirOfArcaneArmor;
import com.shatteredpixel.shatteredpixeldungeon.levels.Level;
import com.shatteredpixel.shatteredpixeldungeon.levels.Terrain;
import com.shatteredpixel.shatteredpixeldungeon.levels.traps.DisintegrationTrap;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;
import com.watabou.noosa.Game;
import com.watabou.utils.Random;

import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;

public final class FpsArcaneArmorElixirTest {
    private static void check(boolean ok, String message) {
        if (!ok) throw new AssertionError(message);
    }

    private static Field field(Class<?> owner, String name) throws Exception {
        Field field = owner.getDeclaredField(name);
        field.setAccessible(true);
        return field;
    }

    private static Method method(String name, Class<?>... types) throws Exception {
        Method method = RustFpsScene.class.getDeclaredMethod(name, types);
        method.setAccessible(true);
        return method;
    }

    private static void step(RustFpsBridge bridge, FpsLevelSnapshot snapshot) {
        bridge.step(0.05f, 0, 0, 0, 0, 0, false, false, false,
                false, false, 0, 1f, snapshot.captureCurrentEnemyAttackRollMultipliers());
    }

    private static int run(Path dir, boolean drink, boolean melee) throws Exception {
        FpsCatalystPickupTest.initialize(Files.createDirectories(dir).toString());
        SPDSettings.wolfLive(true);
        for (Mob mob : Dungeon.level.mobs.toArray(new Mob[0])) mob.destroy();
        Dungeon.level.mobs.clear();
        var hero = Dungeon.hero;
        hero.lvl = 30;
        hero.HT = hero.HP = 200;
        int width = Dungeon.level.width();
        int own = width * (Dungeon.level.height() / 2) + width / 2;
        for (int dy = -4; dy <= 4; dy++) {
            for (int dx = -5; dx <= 5; dx++) Level.set(own + dy * width + dx, Terrain.EMPTY);
        }
        hero.pos = own;
        var dm = new DM100();
        dm.pos = own + 4;
        Level.set(own + 2, Terrain.WALL);
        Level.set(own + 3, Terrain.WALL);
        Dungeon.level.mobs.add(dm);

        var scene = new RustFpsScene();
        field(Game.class, "scene").set(field(Game.class, "instance").get(null), scene);
        var snapshot = FpsLevelSnapshot.captureCurrentFloor();
        check(snapshot.enemyRefs[0] == dm, "test DM100 missing");
        field(RustFpsScene.class, "activeLevelSnapshot").set(scene, snapshot);
        field(RustFpsScene.class, "live").setBoolean(scene, true);
        var finish = method("finishTacticalScroll");
        var sync = method("syncCampaignChangesToRust", float.class, float.class);
        var mirror = method("mirrorArcaneArmorToCampaign");
        float x = own % width + 0.5f, y = own / width + 0.5f;

        try (var bridge = new RustFpsBridge(snapshot)) {
            field(RustFpsScene.class, "bridge").set(scene, bridge);
            sync.invoke(scene, x, y);
            if (drink) {
                var elixir = new ElixirOfArcaneArmor();
                elixir.quantity(2);
                check(elixir.collect(hero.belongings.backpack), "crafted item unavailable");
                var use = method("useTacticalItem", Item.class);
                var tokenField = field(RustFpsScene.class, "tacticalScrollToken");
                use.invoke(scene, elixir);
                long cancelled = tokenField.getLong(scene);
                check(cancelled > 0 && bridge.tacticalScroll(cancelled, 2) == 1, "cancel rejected");
                finish.invoke(scene);
                check(elixir.quantity() == 2 && hero.buff(ArcaneArmor.class) == null, "cancel spent elixir");
                use.invoke(scene, elixir);
                long token = tokenField.getLong(scene);
                check(token > cancelled && !bridge.confirmArcaneArmor(token, hero.lvl), "premature confirmation");
                for (int i = 0; i < 9; i++) {
                    step(bridge, snapshot);
                    finish.invoke(scene);
                    check(elixir.quantity() == 2 && bridge.state()[RustFpsBridge.ARCANE_ARMOR_LEVEL] == 0,
                            "applied before bottle contact");
                }
                for (int i = 0; i < 4; i++) {
                    step(bridge, snapshot);
                    finish.invoke(scene);
                }
                check(elixir.quantity() == 1 && !bridge.confirmArcaneArmor(token, hero.lvl),
                        "receipt did not debit once");
                check(bridge.state()[RustFpsBridge.ARCANE_ARMOR_LEVEL] == 20
                        && hero.buff(ArcaneArmor.class).level() == 20,
                        "Rust and campaign did not share the original level scaling");
                long[] saved = bridge.realtimeStatus();
                int at = RustFpsBridge.ARCANE_ARMOR_SAVE_WORD;
                check(bridge.restoreRealtimeStatus(Arrays.copyOf(saved, at)),
                        "previous save prefix rejected");
                check(bridge.restoreRealtimeStatus(saved), "new Arcane Armor save rejected");
                long[] corrupt = saved.clone();
                corrupt[at] = (20L << 32) | 0x7fc00000L;
                check(!bridge.restoreRealtimeStatus(corrupt), "NaN accepted in armor snapshot");

                // The campaign Char.damage path applies its own original source whitelist.
                Random.pushGenerator(404);
                try {
                    hero.damage(35, new DisintegrationTrap());
                } finally {
                    Random.popGenerator();
                }
                check(hero.HP > 165 && hero.HP < 200, "original trap magic did not see arcane armor");
                hero.HP = hero.HT; // Restore fixture before comparing native attacks.
            } else {
                for (int i = 0; i < 13; i++) step(bridge, snapshot);
            }

            Level.set(own + 2, Terrain.EMPTY);
            Level.set(own + 3, Terrain.EMPTY);
            if (melee) dm.pos = own + 1;
            sync.invoke(scene, x, y);
            for (int i = 0; i < 34; i++) {
                step(bridge, snapshot);
                mirror.invoke(scene);
            }
            int loss = 200 - (int) bridge.state()[RustFpsBridge.PLAYER_HP];
            if (drink && !melee) {
                float secs = bridge.state()[RustFpsBridge.ARCANE_ARMOR_DECAY];
                method("returnArcaneArmorTo2D").invoke(scene);
                check(bridge.realtimeStatus()[RustFpsBridge.ARCANE_ARMOR_SAVE_WORD] == 0
                        && hero.buff(ArcaneArmor.class).level() == 20
                        && Math.abs(hero.buff(ArcaneArmor.class).cooldown() - secs) < .01f,
                        "2D handoff lost remaining level or phase");
                method("take2DArcaneArmor").invoke(scene);
                check(bridge.state()[RustFpsBridge.ARCANE_ARMOR_LEVEL] == 20,
                        "2D armor not imported back to Rust");
            }
            return loss;
        }
    }

    public static void main(String[] args) throws Exception {
        Path base = Path.of(args[0]);
        int bareMagic = run(base.resolve("bare-magic"), false, false);
        int wardedMagic = run(base.resolve("warded-magic"), true, false);
        check(bareMagic > wardedMagic,
                "actual DM100 bolt was not reduced: " + bareMagic + " vs " + wardedMagic);
        int bareMelee = run(base.resolve("bare-melee"), false, true);
        int wardedMelee = run(base.resolve("warded-melee"), true, true);
        check(bareMelee > 0 && bareMelee == wardedMelee,
                "physical strike was incorrectly mitigated: " + bareMelee + " vs " + wardedMelee);
        System.out.println("FPS Arcane Armor JNI: exact marker/debit, real magic-only mitigation, save and 2D handoff");
    }
}
