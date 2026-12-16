package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Mob;
import com.shatteredpixel.shatteredpixeldungeon.items.Item;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.Potion;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.PotionOfHaste;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.exotic.PotionOfShielding;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.exotic.PotionOfStamina;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;
import com.watabou.noosa.Game;

import java.lang.reflect.Field;
import java.lang.reflect.Method;

public final class FpsExoticStaminaTest {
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
        Dungeon.hero.HP = 1;
        RustFpsScene fps = new RustFpsScene();
        field(Game.class, "scene").set(field(Game.class, "instance").get(null), fps);
        FpsLevelSnapshot snapshot = FpsLevelSnapshot.captureCurrentFloor();
        field(RustFpsScene.class, "activeLevelSnapshot").set(fps, snapshot);
        field(RustFpsScene.class, "live").setBoolean(fps, true);
        Field token = field(RustFpsScene.class, "tacticalScrollToken");
        Method use = sceneMethod("useTacticalItem", Item.class);
        Method finish = sceneMethod("finishTacticalScroll");
        Method sync = sceneMethod("syncCampaignChangesToRust", float.class, float.class);
        float x = Dungeon.hero.pos % Dungeon.level.width() + 0.5f;
        float y = Dungeon.hero.pos / Dungeon.level.width() + 0.5f;

        try (RustFpsBridge bridge = new RustFpsBridge(snapshot)) {
            field(RustFpsScene.class, "bridge").set(fps, bridge);
            Potion exotic = new PotionOfStamina();
            Potion ordinary = new PotionOfHaste();
            Potion unsupported = new PotionOfShielding();
            check(exotic.collect(Dungeon.hero.belongings.backpack), "exotic collect");
            check(ordinary.collect(Dungeon.hero.belongings.backpack), "regular collect");
            check(unsupported.collect(Dungeon.hero.belongings.backpack), "unsupported collect");
            int[] mapping = Potion.fpsMapping();
            sync.invoke(fps, x, y);
            step(bridge);
            check(bridge.reserveExoticDrink(3, 3, 1) == 0, "unknown direct code accepted");
            check((boolean)use.invoke(fps, unsupported) && token.getLong(fps) == 0
                    && Dungeon.hero.belongings.backpack.contains(unsupported), "unsupported item consumed");
            check((boolean)use.invoke(fps, exotic), "exotic interaction not handled");
            long id = token.getLong(fps);
            check(id > 0 && bridge.tacticalScroll(id, 6) == -1, "receipt released early");
            for (int tick = 0; tick < 9; tick++) {
                step(bridge);
                finish.invoke(fps);
                check(Dungeon.hero.belongings.backpack.contains(exotic), "debited before contact");
                check(bridge.state()[RustFpsBridge.EXOTIC_STAMINA_SECONDS] == 0f, "timer started early");
            }
            boolean sawReceipt = false;
            for (int tick = 0; tick < 18; tick++) {
                step(bridge);
                if (bridge.tacticalScroll(id, 0) == 1) {
                    check(bridge.tacticalScroll(id, 6) == 1 && bridge.tacticalScroll(id, 3) == -1,
                            "exotic receipt was reported as regular");
                    sawReceipt = true;
                }
                finish.invoke(fps);
            }
            check(sawReceipt && !Dungeon.hero.belongings.backpack.contains(exotic)
                    && token.getLong(fps) == 0, "exotic was not debited exactly once");
            check(Dungeon.hero.belongings.backpack.contains(ordinary), "regular potion was spent");
            float stamina = bridge.state()[RustFpsBridge.EXOTIC_STAMINA_SECONDS];
            check(stamina > 98f && stamina <= 100f
                    && bridge.state()[RustFpsBridge.REALTIME_HASTE_SECONDS] == 0f, "regular Haste effect alias");
            int[] after = Potion.fpsMapping();
            for (int i = 0; i < 12; i++) check(after[i] == mapping[i], "appearance mapping mutated");
            check((boolean)use.invoke(fps, ordinary) && token.getLong(fps) > id, "regular drink blocked after exotic");
            for (int tick = 0; tick < 26; tick++) { step(bridge); finish.invoke(fps); }
            check(bridge.state()[RustFpsBridge.REALTIME_HASTE_SECONDS] > 0f
                    && bridge.state()[RustFpsBridge.EXOTIC_STAMINA_SECONDS] < stamina, "timers are not independent");
            long[] snapshotWords = bridge.realtimeStatus();
            check(snapshotWords.length == RustFpsBridge.REALTIME_STATUS_WORDS
                    && Double.longBitsToDouble(snapshotWords[snapshotWords.length - 1]) > 95,
                    "exotic duration was not saved");
            check(bridge.restoreRealtimeStatus(java.util.Arrays.copyOf(snapshotWords, snapshotWords.length - 1)),
                    "rejected previous version");
        }
        System.out.println("FPS exotic JNI: delayed Stamina, unknown denial, and unchanged regular Haste mapping OK");
    }
}
