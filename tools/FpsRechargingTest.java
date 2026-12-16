package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Mob;
import com.shatteredpixel.shatteredpixeldungeon.items.Item;
import com.shatteredpixel.shatteredpixeldungeon.items.scrolls.ScrollOfRecharging;
import com.shatteredpixel.shatteredpixeldungeon.items.wands.WandOfMagicMissile;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;
import com.watabou.noosa.Game;

import java.lang.reflect.Field;
import java.lang.reflect.Method;

public final class FpsRechargingTest {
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
        ScrollOfRecharging scroll = new ScrollOfRecharging();
        check(scroll.collect(Dungeon.hero.belongings.backpack), "cannot collect test scroll");
        WandOfMagicMissile wand = new WandOfMagicMissile();
        wand.maxCharges = 10;
        wand.curCharges = 0;
        wand.partialCharge = 0f;
        wand.charge(Dungeon.hero);

        RustFpsScene fps = new RustFpsScene();
        field(Game.class, "scene").set(field(Game.class, "instance").get(null), fps);
        FpsLevelSnapshot snapshot = FpsLevelSnapshot.captureCurrentFloor();
        field(RustFpsScene.class, "activeLevelSnapshot").set(fps, snapshot);
        field(RustFpsScene.class, "live").setBoolean(fps, true);
        Field token = field(RustFpsScene.class, "tacticalScrollToken");
        Method use = sceneMethod("useTacticalItem", Item.class);
        Method finish = sceneMethod("finishTacticalScroll");
        Method pump = sceneMethod("pumpWandRecharge");
        Method sync = sceneMethod("syncCampaignChangesToRust", float.class, float.class);
        float x = Dungeon.hero.pos % Dungeon.level.width() + 0.5f;
        float y = Dungeon.hero.pos / Dungeon.level.width() + 0.5f;

        try (RustFpsBridge bridge = new RustFpsBridge(snapshot)) {
            field(RustFpsScene.class, "bridge").set(fps, bridge);
            sync.invoke(fps, x, y);
            step(bridge);
            float magazine = bridge.state()[RustFpsBridge.MAGAZINE];
            float reserve = bridge.state()[RustFpsBridge.RESERVE_AMMO];
            check((boolean) use.invoke(fps, scroll) && token.getLong(fps) > 0, "cast rejected");
            for (int i = 0; i < 8; i++) {
                step(bridge);
                finish.invoke(fps);
                pump.invoke(fps);
            }
            check(Dungeon.hero.belongings.backpack.contains(scroll), "spent before cast marker");
            check(wand.curCharges == 0 && wand.partialCharge == 0f, "charged before commit");
            for (int i = 0; i < 2; i++) {
                step(bridge);
                finish.invoke(fps);
            }
            check(scroll.isKnown() && !Dungeon.hero.belongings.backpack.contains(scroll)
                    && token.getLong(fps) == 0, "did not commit once at the rune marker");
            for (int i = 0; i < 22; i++) {
                step(bridge);
                pump.invoke(fps);
                pump.invoke(fps); // Two render reads cannot award two credits.
            }
            check(wand.curCharges == 0 && wand.partialCharge == 0.25f, "wrong first pulse");
            for (int i = 0; i < 610; i++) {
                step(bridge);
                pump.invoke(fps);
            }
            check(wand.curCharges == 7 && wand.partialCharge == 0.5f, "must give exactly 7.5 charges");
            check(bridge.tacticalScroll(0, 5) == -1, "expired recharge did not stop polling");
            check(bridge.state()[RustFpsBridge.MAGAZINE] == magazine
                    && bridge.state()[RustFpsBridge.RESERVE_AMMO] == reserve, "touched FPS ammo");
        }
        System.out.println("FPS recharging JNI: one scroll debit, 30 quarter-charge pulses, no firearm ammo");
    }
}
