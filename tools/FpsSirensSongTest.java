package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.shatteredpixel.shatteredpixeldungeon.Statistics;
import com.shatteredpixel.shatteredpixeldungeon.actors.Char;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Mob;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Gnoll;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.shatteredpixel.shatteredpixeldungeon.items.Item;
import com.shatteredpixel.shatteredpixeldungeon.items.scrolls.exotic.ScrollOfSirensSong;
import com.shatteredpixel.shatteredpixeldungeon.levels.Level;
import com.shatteredpixel.shatteredpixeldungeon.levels.Terrain;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;
import com.watabou.noosa.Game;

import java.lang.reflect.Field;
import java.lang.reflect.Method;

public final class FpsSirensSongTest {
    private static void check(boolean ok, String note) {
        if (!ok) throw new AssertionError(note);
    }

    private static Field field(Class<?> type, String name) throws Exception {
        Field field = type.getDeclaredField(name);
        field.setAccessible(true);
        return field;
    }

    private static Method method(String name, Class<?>... args) throws Exception {
        Method method = RustFpsScene.class.getDeclaredMethod(name, args);
        method.setAccessible(true);
        return method;
    }

    private static void step(RustFpsBridge bridge, FpsLevelSnapshot snap, float pitch) {
        bridge.step(0.05f, 0, 0, 0, pitch, 0, false, false, false,
                false, false, 5, 1, snap.captureCurrentEnemyAttackRollMultipliers());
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
        var target = new Gnoll();
        target.pos = own + 4 * width;
        target.HP = target.HT = 40;
        Dungeon.level.mobs.add(target);
        var side = new Gnoll();
        side.pos = own + 4 * width + 2;
        side.HP = side.HT = 40;
        Dungeon.level.mobs.add(side);
        var scroll = new ScrollOfSirensSong();
        scroll.quantity(3);
        check(scroll.collect(hero.belongings.backpack), "cannot equip Siren");
        var scene = new RustFpsScene();
        field(Game.class, "scene").set(field(Game.class, "instance").get(null), scene);
        var snap = FpsLevelSnapshot.captureCurrentFloor();
        field(RustFpsScene.class, "activeLevelSnapshot").set(scene, snap);
        field(RustFpsScene.class, "live").setBoolean(scene, true);
        var token = field(RustFpsScene.class, "tacticalScrollToken");
        var use = method("useTacticalItem", Item.class);
        var finish = method("finishTacticalScroll");
        var validate = method("validateTacticalScroll");
        var sync = method("syncCampaignChangesToRust", float.class, float.class);
        float x = own % width + 0.5f, y = own / width + 0.5f;
        int count = Statistics.enemiesSlain;
        try (var bridge = new RustFpsBridge(snap)) {
            field(RustFpsScene.class, "bridge").set(scene, bridge);
            Level.set(own + 2 * width, Terrain.WALL);
            sync.invoke(scene, x, y);
            step(bridge, snap, 0);
            use.invoke(scene, scroll);
            check(token.getLong(scene) == 0 && scroll.quantity() == 3, "target picked through a wall");
            Level.set(own + 2 * width, Terrain.EMPTY);
            sync.invoke(scene, x, y);
            step(bridge, snap, 0);
            int slot = bridge.sirenTarget();
            if (slot < 0) {
                for (int i = 0; i < 8 && slot < 0; i++) {
                    step(bridge, snap, 0.02f);
                    slot = bridge.sirenTarget();
                }
            }
            check(slot >= 0 && snap.enemyRefs[slot] == target, "did not select aim-aligned foe");
            use.invoke(scene, scroll);
            long pending = token.getLong(scene);
            check(pending > 0 && bridge.tacticalScroll(pending, 2) == 1, "cancel failed");
            finish.invoke(scene);
            check(scroll.quantity() == 3 && Statistics.enemiesSlain == count, "cancel spent item or granted rewards");

            use.invoke(scene, scroll);
            check(token.getLong(scene) > 0, "could not reserve second cast");
            target.alignment = Char.Alignment.NEUTRAL;
            validate.invoke(scene);
            check(token.getLong(scene) == 0 && scroll.quantity() == 3, "stale original Mob remained selected");
            target.alignment = Char.Alignment.ENEMY;

            use.invoke(scene, scroll);
            long cast = token.getLong(scene);
            check(cast > pending, "could not reserve Siren after cancelling");
            for (int i = 0; i < 8; i++) {
                step(bridge, snap, 0);
                finish.invoke(scene);
                check(scroll.quantity() == 3 && target.alignment == Char.Alignment.ENEMY, "cast committed early");
            }
            for (int i = 0; i < 3; i++) {
                step(bridge, snap, 0);
                finish.invoke(scene);
            }
            check(scroll.quantity() == 2 && scroll.isKnown(), "real successful cast did not debit once");
            check(target.alignment == Char.Alignment.ALLY && target.buff(ScrollOfSirensSong.Enthralled.class) != null,
                    "original mob not permanently controlled");
            check(Statistics.enemiesSlain == count + 1 && bridge.tacticalScroll(cast, 0) < 0,
                    "real conversion rewards or receipt were not exactly once");
            sync.invoke(scene, x, y);
            check(bridge.state()[RustFpsBridge.ENEMY_DATA_START + slot * RustFpsBridge.ENEMY_DATA_STRIDE + 3] > 0.5f,
                    "campaign sync killed ally");
            FpsLevelSnapshot reentry = FpsLevelSnapshot.captureCurrentFloor();
            check(java.util.Arrays.asList(reentry.enemyRefs).contains(target), "re-entry loses the ally");
        }
        System.out.println("PASS Siren JNI: aim, wall, cancel, stale target, timed ally conversion and persistent campaign reward");
    }
}
