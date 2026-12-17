package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.PrismaticGuard;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Mob;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Rat;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.shatteredpixel.shatteredpixeldungeon.items.Item;
import com.shatteredpixel.shatteredpixeldungeon.items.scrolls.exotic.ScrollOfPrismaticImage;
import com.shatteredpixel.shatteredpixeldungeon.items.scrolls.Scroll;
import com.shatteredpixel.shatteredpixeldungeon.levels.Level;
import com.shatteredpixel.shatteredpixeldungeon.levels.Terrain;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;
import com.watabou.noosa.Game;

import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.util.Arrays;

public final class FpsPrismaticImageTest {
    private static void check(boolean condition, String failure) {
        if (!condition) throw new AssertionError(failure);
    }

    private static Field field(Class<?> owner, String name) throws Exception {
        Field field = owner.getDeclaredField(name);
        field.setAccessible(true);
        return field;
    }

    private static Method sceneMethod(String name, Class<?>... params) throws Exception {
        Method method = RustFpsScene.class.getDeclaredMethod(name, params);
        method.setAccessible(true);
        return method;
    }

    private static void step(RustFpsBridge bridge, FpsLevelSnapshot snapshot) {
        bridge.step(0.05f, 0, 0, 0, 0, 0, false, false, false,
                false, false, 5, 1, snapshot.captureCurrentEnemyAttackRollMultipliers());
    }

    public static void main(String[] args) throws Exception {
        FpsCatalystPickupTest.initialize(args[0]);
        SPDSettings.wolfLive(true);
        for (Mob mob : Dungeon.level.mobs.toArray(new Mob[0])) mob.destroy();
        Dungeon.level.mobs.clear();
        var hero = Dungeon.hero;
        hero.HP = hero.HT = 100;
        int width = Dungeon.level.width();
        int own = width * (Dungeon.level.height() / 2) + width / 2;
        for (int dy = -5; dy <= 5; dy++) {
            for (int dx = -5; dx <= 5; dx++) Level.set(own + dy * width + dx, Terrain.EMPTY);
        }
        hero.pos = own;
        // Start with a safely occluded enemy, then open this threat's line to the owner.
        Level.set(own + 2, Terrain.WALL);
        Level.set(own + 3, Terrain.WALL);
        var rat = new Rat();
        rat.pos = own + 4;
        rat.HP = rat.HT = 60;
        Dungeon.level.mobs.add(rat);

        int[] appearance = Scroll.fpsMapping().clone();
        var scroll = new ScrollOfPrismaticImage();
        scroll.quantity(2);
        check(scroll.collect(hero.belongings.backpack), "Prismatic scroll unavailable");
        var scene = new RustFpsScene();
        field(Game.class, "scene").set(field(Game.class, "instance").get(null), scene);
        var snapshot = FpsLevelSnapshot.captureCurrentFloor();
        check(snapshot.enemyRefs[0] == rat, "test rat missing");
        field(RustFpsScene.class, "activeLevelSnapshot").set(scene, snapshot);
        field(RustFpsScene.class, "live").setBoolean(scene, true);
        var use = sceneMethod("useTacticalItem", Item.class);
        var finish = sceneMethod("finishTacticalScroll");
        var sync = sceneMethod("syncCampaignChangesToRust", float.class, float.class);
        var token = field(RustFpsScene.class, "tacticalScrollToken");
        float x = own % width + 0.5f, y = own / width + 0.5f;

        try (var bridge = new RustFpsBridge(snapshot)) {
            field(RustFpsScene.class, "bridge").set(scene, bridge);
            sync.invoke(scene, x, y);
            use.invoke(scene, scroll);
            long cancelled = token.getLong(scene);
            check(cancelled > 0 && bridge.tacticalScroll(cancelled, 2) == 1, "cancel refused");
            finish.invoke(scene);
            check(scroll.quantity() == 2, "cancel spent a scroll");

            use.invoke(scene, scroll);
            long cast = token.getLong(scene);
            check(cast > cancelled && !bridge.renewPrism(cast, hero.lvl), "native cast prematurely renewable");
            for (int i = 0; i < 8; i++) {
                step(bridge, snapshot);
                finish.invoke(scene);
                check(scroll.quantity() == 2 && bridge.state()[RustFpsBridge.PRISM_HEALTH] == 0f,
                        "guard appeared before marker");
            }
            for (int i = 0; i < 12; i++) {
                step(bridge, snapshot);
                finish.invoke(scene);
            }
            int at = RustFpsBridge.PRISM_START;
            int hp = RustFpsBridge.PRISM_HEALTH;
            int max = PrismaticGuard.maxHP(hero);
            int enemyHp = RustFpsBridge.ENEMY_DATA_START + 2;
            check(scroll.quantity() == 1 && scroll.isKnown() && !bridge.renewPrism(cast, hero.lvl)
                    && bridge.state()[hp] == max && bridge.state()[at + 3] == 0
                    && Arrays.equals(appearance, 0, appearance.length - 1,
                        Scroll.fpsMapping(), 0, appearance.length - 1), "typed dormant reserve not committed once");

            long[] saved = bridge.realtimeStatus();
            check(bridge.restoreRealtimeStatus(Arrays.copyOf(saved, RustFpsBridge.PRISM_RESERVE_WORD)),
                    "historical save packet rejected");
            check(bridge.restoreRealtimeStatus(saved), "prismatic reserve save rejected");
            long[] corrupt = saved.clone();
            corrupt[RustFpsBridge.PRISM_RESERVE_WORD] = (1L << 32) | 0x7fc00000L;
            check(!bridge.restoreRealtimeStatus(corrupt), "nonfinite reserve accepted");

            Level.set(own + 2, Terrain.EMPTY);
            Level.set(own + 3, Terrain.EMPTY);
            sync.invoke(scene, x, y);
            boolean moving = false, dealtDamage = false, intercepted = false;
            float initialEnemyHp = bridge.state()[enemyHp];
            for (int i = 0; i < 80; i++) {
                step(bridge, snapshot);
                float[] state = bridge.state();
                moving |= state[at + 3] > 0 && state[at + 5] < 0;
                dealtDamage |= state[at + 3] > 0 && state[at + 5] > 0 && state[enemyHp] < initialEnemyHp;
                intercepted |= state[at + 3] > 0 && state[hp] < max && state[hp] > 0
                        && state[RustFpsBridge.PLAYER_HP] == hero.HT;
                if (moving && dealtDamage && intercepted) break;
            }
            check(moving, "danger did not summon a pursuing guard");
            check(dealtDamage, "guard struck nothing");
            check(intercepted, "no guardian HP was consumed protecting the hero");
            check(bridge.state()[RustFpsBridge.MIRROR_START + 3] == 0,
                    "prismatic used an ordinary Mirror slot");

            int surviving = (int) bridge.state()[hp];
            sceneMethod("returnPrismTo2D").invoke(scene);
            var legacy = hero.buff(PrismaticGuard.class);
            check(legacy != null && (int) legacy.healthForFps() == surviving, "lost saved 2D reserve");
            sceneMethod("take2DPrism").invoke(scene);
            check(hero.buff(PrismaticGuard.class) == null, "duplicated reserve on mode return");
            long restored = bridge.realtimeStatus()[RustFpsBridge.PRISM_RESERVE_WORD];
            check((int) Float.intBitsToFloat((int) restored) == surviving, "lost reserve returning to 3D");
        }
        System.out.println("FPS Prismatic JNI: exact marker, saved dormant reserve, real pursuit and interception, 2D handoff");
    }
}
