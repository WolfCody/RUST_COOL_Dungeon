package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Mob;
import com.shatteredpixel.shatteredpixeldungeon.items.Item;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Buff;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Weakness;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Hunger;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.exotic.PotionOfCleansing;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;
import com.watabou.noosa.Game;

import java.lang.reflect.Field;
import java.lang.reflect.Method;

public final class FpsCleansingPotionTest {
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
        PotionOfCleansing potion = new PotionOfCleansing();
        potion.quantity(2);
        check(potion.collect(Dungeon.hero.belongings.backpack), "potion collection");
        Hunger hunger = Buff.affect(Dungeon.hero, Hunger.class);
        field(Hunger.class, "level").setFloat(hunger, Hunger.STARVING);
        check(new Weakness().attachTo(Dungeon.hero), "no campaign debuff");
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
            use.invoke(fps, potion);
            long cancelled = token.getLong(fps);
            check(cancelled > 0 && bridge.tacticalScroll(cancelled, 2) == 1, "cancellation rejected");
            finish.invoke(fps);
            check(potion.quantity() == 2 && token.getLong(fps) == 0, "cancel consumed potion");
            check(Dungeon.hero.buff(Weakness.class) != null, "cancel cured Weakness");

            use.invoke(fps, potion);
            check(token.getLong(fps) > cancelled, "stale-stack trial reservation failed");
            potion.quantity(3); // Inventory mutation before the marker.
            validate.invoke(fps);
            check(token.getLong(fps) == 0, "invalid reservation survived pre-step validation");
            for (int i = 0; i < 15; i++) { step(bridge); finish.invoke(fps); }
            check(potion.quantity() == 3 && !RustFpsScene.campaignHeroCleansed(Dungeon.hero),
                    "stale reservation consumed a dose or granted immunity");
            potion.quantity(2);

            use.invoke(fps, potion);
            check(token.getLong(fps) > cancelled, "second reservation failed");
            for (int i = 0; i < 9; i++) {
                step(bridge);
                finish.invoke(fps);
                check(potion.quantity() == 2 && !RustFpsScene.campaignHeroCleansed(Dungeon.hero),
                        "committed before bottle contact");
            }
            for (int i = 0; i < 6; i++) { step(bridge); finish.invoke(fps); }
            check(potion.quantity() == 1 && token.getLong(fps) == 0, "no exact debit");
            check(Dungeon.hero.buff(Weakness.class) == null, "campaign debuff not cleansed");
            check(field(Hunger.class, "level").getFloat(hunger) == 0, "hunger not satisfied");
            check(!new Weakness().attachTo(Dungeon.hero), "immunity ignored by campaign buff");
            long[] save = bridge.realtimeStatus();
            int index = RustFpsBridge.CLEANSING_SAVE_WORD;
            int prism = RustFpsBridge.PRISM_RESERVE_WORD;
            long guard = (long) Dungeon.hero.lvl << 32 | Integer.toUnsignedLong(Float.floatToRawIntBits(6f));
            check(Double.longBitsToDouble(save[index]) > 4, "immunity missing from snapshot");
            save[prism] = guard;
            check(bridge.restoreRealtimeStatus(java.util.Arrays.copyOf(save, index)), "Prism-era save rejected");
            check(!RustFpsScene.campaignHeroCleansed(Dungeon.hero), "old save restored immunity");
            check(bridge.realtimeStatus()[prism] == guard, "Prism reserve did not survive old save import");
            check(bridge.restoreRealtimeStatus(save), "new save rejected");

            sceneMethod("returnCleansingTo2D").invoke(fps);
            check(Dungeon.hero.buff(PotionOfCleansing.Cleanse.class) != null, "2D did not receive immunity");
            check(bridge.realtimeStatus()[index] == 0, "double-owned immunity");
            sceneMethod("take2DCleansing").invoke(fps);
            check(Dungeon.hero.buff(PotionOfCleansing.Cleanse.class) == null, "2D buff not transferred back");
            check(RustFpsScene.campaignHeroCleansed(Dungeon.hero), "3D immunity not restored");
            check(bridge.realtimeStatus()[prism] == guard, "Cleansing handoff changed the saved Prism reserve");
            double roundTrip = Double.longBitsToDouble(bridge.realtimeStatus()[index]);
            check(Math.abs(roundTrip - Double.longBitsToDouble(save[index])) < 0.002,
                    "switching modes prolonged or shortened immunity");

            for (int i = 0; i < 110; i++) step(bridge);
            check(!RustFpsScene.campaignHeroCleansed(Dungeon.hero), "immunity did not expire");
            check(new Weakness().attachTo(Dungeon.hero), "immunity blocked a buff after expiry");
        }
        System.out.println("FPS Cleansing JNI: exact debit, cancellation, legacy buff/hunger, save and 2D handoff OK");
    }
}
