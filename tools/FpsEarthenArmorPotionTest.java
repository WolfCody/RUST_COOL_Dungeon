package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Mob;
import com.shatteredpixel.shatteredpixeldungeon.items.Item;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Buff;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Barkskin;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.exotic.PotionOfEarthenArmor;
import com.shatteredpixel.shatteredpixeldungeon.levels.Level;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;
import com.watabou.noosa.Game;

import java.lang.reflect.Field;
import java.lang.reflect.Method;

public final class FpsEarthenArmorPotionTest {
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
        Level level = Dungeon.level;
        for (Mob mob : level.mobs.toArray(new Mob[0])) mob.destroy();
        level.mobs.clear();
        Dungeon.hero.lvl = 18;
        PotionOfEarthenArmor potion = new PotionOfEarthenArmor();
        potion.quantity(2);
        check(potion.collect(Dungeon.hero.belongings.backpack), "potion collection");
        RustFpsScene fps = new RustFpsScene();
        field(Game.class, "scene").set(Game.instance, fps);
        FpsLevelSnapshot snapshot = FpsLevelSnapshot.captureCurrentFloor();
        field(RustFpsScene.class, "activeLevelSnapshot").set(fps, snapshot);
        field(RustFpsScene.class, "live").setBoolean(fps, true);
        Field token = field(RustFpsScene.class, "tacticalScrollToken");
        Method use = sceneMethod("useTacticalItem", Item.class);
        Method finish = sceneMethod("finishTacticalScroll");
        Method validate = sceneMethod("validateTacticalScroll");

        try (RustFpsBridge bridge = new RustFpsBridge(snapshot)) {
            field(RustFpsScene.class, "bridge").set(fps, bridge);
            check(bridge.reserveExoticDrink(9, 0, 2) == 0, "bypassed hero-level parameter");
            use.invoke(fps, potion);
            long cancelled = token.getLong(fps);
            check(cancelled > 0 && bridge.tacticalScroll(cancelled, 2) == 1, "cancellation rejected");
            finish.invoke(fps);
            check(potion.quantity() == 2 && bridge.state()[RustFpsBridge.BARKSKIN_LEVEL] == 0f,
                    "cancel consumed potion or granted armor");

            use.invoke(fps, potion);
            check(token.getLong(fps) > cancelled, "stale test reservation failed");
            potion.quantity(3);
            validate.invoke(fps);
            for (int i = 0; i < 15; i++) { step(bridge); finish.invoke(fps); }
            check(potion.quantity() == 3 && bridge.state()[RustFpsBridge.BARKSKIN_LEVEL] == 0f,
                    "stale reservation changed stock or armor");
            potion.quantity(2);

            use.invoke(fps, potion);
            for (int i = 0; i < 9; i++) {
                step(bridge);
                finish.invoke(fps);
                check(potion.quantity() == 2 && bridge.state()[RustFpsBridge.BARKSKIN_LEVEL] == 0f,
                        "committed before contact");
            }
            for (int i = 0; i < 6; i++) { step(bridge); finish.invoke(fps); }
            check(potion.quantity() == 1 && token.getLong(fps) == 0, "no exact debit");
            check(bridge.state()[RustFpsBridge.BARKSKIN_LEVEL] == 8f, "2 + hero level/3 not used");
            check(RustFpsScene.campaignHeroBarkskinLevel(Dungeon.hero) == 8, "legacy physical callbacks lack armor");
            long[] save = bridge.realtimeStatus();
            int index = RustFpsBridge.BARKSKIN_SAVE_WORD;
            float phase = Float.intBitsToFloat((int)save[index]);
            check((save[index] >>> 32) == 8 && phase > 48.7f && phase <= 49f, "first decay phase or strength missing");
            check(bridge.restoreRealtimeStatus(java.util.Arrays.copyOf(save, index)), "legacy save rejected");
            check(bridge.state()[RustFpsBridge.BARKSKIN_LEVEL] == 0f, "old save restored armor");
            check(bridge.restoreRealtimeStatus(save), "new save rejected");

            Barkskin.conditionallyAppend(Dungeon.hero, 9, 5);
            sceneMethod("returnBarkskinTo2D").invoke(fps);
            Barkskin stack = Barkskin.potionStack(Dungeon.hero);
            check(stack != null && stack.level() == 8 && Math.abs(stack.cooldown() - phase) < 0.002f,
                    "2D did not receive potion's exact clock and strength");
            check(bridge.realtimeStatus()[index] == 0, "double-owned armor");
            sceneMethod("take2DBarkskin").invoke(fps);
            check(Barkskin.potionStack(Dungeon.hero) == null, "2D still owns potion stack");
            check(Barkskin.currentLevel(Dungeon.hero) == 9, "unrelated Barkskin stack was moved");
            check(bridge.realtimeStatus()[index] == save[index], "switching modes changed potion state");
            long[] nearlyExpired = save.clone();
            nearlyExpired[index] = (1L << 32) | Float.floatToIntBits(0.1f);
            check(bridge.restoreRealtimeStatus(nearlyExpired), "expiry fixture rejected");
            for (int i = 0; i < 4; i++) step(bridge);
            check(bridge.state()[RustFpsBridge.BARKSKIN_LEVEL] == 0f, "armor remained after final decay");
        }
        System.out.println("FPS Earthen Armor JNI: policy, exact debit, stale stock, 2D stack and expiry OK");
    }
}
