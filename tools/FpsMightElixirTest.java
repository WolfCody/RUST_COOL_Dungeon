package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Mob;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Rat;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.shatteredpixel.shatteredpixeldungeon.items.Item;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.Potion;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.PotionOfStrength;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.elixirs.ElixirOfMight;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;
import com.watabou.noosa.Game;
import com.watabou.utils.Bundle;

import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.util.Arrays;

public final class FpsMightElixirTest {
    private static void check(boolean value, String message) {
        if (!value) throw new AssertionError(message);
    }

    private static Field field(Class<?> type, String name) throws Exception {
        Field result = type.getDeclaredField(name);
        result.setAccessible(true);
        return result;
    }

    private static Method method(String name, Class<?>... params) throws Exception {
        Method result = RustFpsScene.class.getDeclaredMethod(name, params);
        result.setAccessible(true);
        return result;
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
        var hero = Dungeon.hero;
        hero.HP = 2;
        int oldMax = hero.HT;
        int oldStrength = hero.STR;
        int[] mapping = Potion.fpsMapping().clone();
        var ordinary = new PotionOfStrength();
        boolean known = ordinary.isKnown();
        var might = new ElixirOfMight();
        might.quantity(2);
        check(might.collect(hero.belongings.backpack), "cannot collect crafted stack");

        var rat = new Rat();
        int farthest = -1;
        int distance = -1;
        for (int cell = 0; cell < Dungeon.level.length(); cell++) {
            if (!Dungeon.level.passable[cell] || Dungeon.level.solid[cell]
                    || Dungeon.level.map[cell] != com.shatteredpixel.shatteredpixeldungeon.levels.Terrain.EMPTY) continue;
            int candidate = Dungeon.level.distance(hero.pos, cell);
            if (candidate > distance) {
                farthest = cell;
                distance = candidate;
            }
        }
        check(farthest >= 0, "no open floor cell for the rat");
        rat.pos = farthest;
        rat.EXP = hero.maxExp();
        Dungeon.level.mobs.add(rat);

        var scene = new RustFpsScene();
        field(Game.class, "scene").set(field(Game.class, "instance").get(null), scene);
        var snapshot = FpsLevelSnapshot.captureCurrentFloor();
        int ratSlot = Arrays.asList(snapshot.enemyRefs).indexOf(rat);
        check(ratSlot >= 0, "test rat missing from roster");
        field(RustFpsScene.class, "activeLevelSnapshot").set(scene, snapshot);
        field(RustFpsScene.class, "live").setBoolean(scene, true);
        var token = field(RustFpsScene.class, "tacticalScrollToken");
        var use = method("useTacticalItem", Item.class);
        var finish = method("finishTacticalScroll");

        try (var bridge = new RustFpsBridge(snapshot)) {
            field(RustFpsScene.class, "bridge").set(scene, bridge);
            use.invoke(scene, might);
            long cancelled = token.getLong(scene);
            check(cancelled > 0 && bridge.tacticalScroll(cancelled, 2) == 1, "cancel rejected");
            finish.invoke(scene);
            check(might.quantity() == 2 && hero.STR == oldStrength && hero.HT == oldMax, "cancel changed hero or stack");

            use.invoke(scene, might);
            long id = token.getLong(scene);
            check(id > cancelled, "Might did not reserve");
            hero.HP = 1; // The receipt must start from Rust's live HP, not this stale copy.
            for (int i = 0; i < 9; i++) {
                step(bridge);
                finish.invoke(scene);
                check(might.quantity() == 2 && hero.buff(ElixirOfMight.HTBoost.class) == null,
                        "effect applied before bottle contact");
            }
            for (int i = 0; i < 20; i++) {
                step(bridge);
                finish.invoke(scene);
            }
            int bonus = ElixirOfMight.HTBoost.boost(15 + 5 * hero.lvl);
            var boost = hero.buff(ElixirOfMight.HTBoost.class);
            check(might.quantity() == 1 && hero.STR == oldStrength + 1 && boost != null
                    && hero.HT == oldMax + bonus && hero.HP == 2 + bonus
                    && bridge.state()[RustFpsBridge.PLAYER_HP] == hero.HP, "wrong one-shot progression");
            check(bridge.healPlayer(1000) == oldMax - 2
                    && bridge.state()[RustFpsBridge.PLAYER_HP] == hero.HT, "Rust cap didn't grow");
            check(ordinary.isKnown() == known && Arrays.equals(mapping, Potion.fpsMapping()),
                    "ordinary strength identity/mapping changed");
            var bundle = new Bundle();
            boost.storeInBundle(bundle);
            var restored = new ElixirOfMight.HTBoost();
            boost.detach();
            restored.restoreFromBundle(bundle);
            check(restored.attachTo(hero) && restored.boost() == bonus, "boost lost on persistence");

            // Level once with actual campaign monster XP from a 3D kill snapshot.
            float[] killState = bridge.state().clone();
            int offset = RustFpsBridge.ENEMY_DATA_START + ratSlot * RustFpsBridge.ENEMY_DATA_STRIDE;
            killState[offset + 2] = 0;
            killState[offset + 3] = 0;
            check(method("syncRustActorsToCampaign", float[].class).invoke(scene, killState).equals(true),
                    "3D snapshot ignored the slain enemy");
            check(hero.lvl == 2 && restored.boost() < bonus, "monster XP did not advance the boost by one level");
            check(bridge.state()[RustFpsBridge.PLAYER_HP] == hero.HT,
                    "campaign monster XP did not update the native HP after level-up");
            // Finish the same countdown using the production Experience receipt.
            for (int i = 0; i < 4; i++) FpsPotionCampaignReceipt.apply(12, hero, bridge);
            check(hero.buff(ElixirOfMight.HTBoost.class) == null && hero.STR == oldStrength + 1,
                    "five levels did not expire only the temporary health boost");
            check(bridge.healPlayer(1000) == hero.HT - hero.HP, "native cap disagrees at expiry");
        }
        System.out.println("FPS Might JNI: typed marker, cancel, strength, HP, save and level expiry OK");
    }
}
