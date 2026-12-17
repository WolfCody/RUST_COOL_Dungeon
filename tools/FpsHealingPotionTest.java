package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Mob;
import com.shatteredpixel.shatteredpixeldungeon.items.Item;
import com.shatteredpixel.shatteredpixeldungeon.items.Waterskin;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.PotionOfHealing;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;
import com.watabou.noosa.Game;

import java.lang.reflect.Field;
import java.lang.reflect.Method;

public final class FpsHealingPotionTest {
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

    private static boolean hasSkinPalette(RustFpsBridge bridge) {
        float[] vertices = bridge.ak47GpuVertices();
        return vertices[vertices.length - RustFpsBridge.GPU_VIEWMODEL_METADATA_FLOATS + 18] != 0f;
    }

    public static void main(String[] args) throws Exception {
        FpsCatalystPickupTest.initialize(args[0]);
        SPDSettings.wolfLive(true);
        for (Mob mob : Dungeon.level.mobs.toArray(new Mob[0])) mob.destroy();
        Dungeon.level.mobs.clear();
        Dungeon.hero.HP = 1;
        PotionOfHealing potion = new PotionOfHealing();
        potion.quantity(5);
        check(potion.collect(Dungeon.hero.belongings.backpack), "could not collect test stack");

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
            int[] slots = {0, 0, RustFpsBridge.BERSERK, RustFpsBridge.BERSERK,
                    RustFpsBridge.JACK_THE_RIPPER};
            long previous = 0;
            for (int i = 0; i < slots.length; i++) {
                Dungeon.hero.HP = 1;
                sync.invoke(fps, x, y);
                int[] loadout = bridge.campaignLoadout();
                loadout[1] = slots[i];
                bridge.restoreCampaignLoadout(loadout);
                step(bridge);
                check(bridge.state()[RustFpsBridge.ACTIVE_WEAPON] == slots[i], "could not equip slot");
                boolean blade = slots[i] != 0;
                check(hasSkinPalette(bridge) == blade, "wrong idle viewmodel layout");
                check((boolean) use.invoke(fps, potion), "tactical entry not handled");
                long current = token.getLong(fps);
                check(current > previous, "drink " + i + " rejected in slot " + slots[i] + ": " + field(RustFpsScene.class, "fpsHudFeedback").get(fps));
                previous = current;
                check(potion.quantity() == slots.length - i, "consumed before animation contact");
                for (int j = 0; j < 26; j++) {
                    step(bridge);
                    finish.invoke(fps);
                    if (j == 0) check(!hasSkinPalette(bridge), "drink did not switch to paw geometry");
                }
                check(token.getLong(fps) == 0 && bridge.tacticalScroll(current, 0) == -1,
                        "committed scene/native receipts were not cleared");
                check(hasSkinPalette(bridge) == blade, "drink did not restore the original viewmodel");
                check(potion.isKnown(), "heal did not reveal item");
                check(bridge.state()[RustFpsBridge.PLAYER_HP] > 1, "repeat use did not heal");
                check(bridge.state()[RustFpsBridge.ACTIVE_WEAPON] == slots[i], "drink changed selection");
                check(i == slots.length - 1 ? !Dungeon.hero.belongings.backpack.contains(potion)
                        : potion.quantity() == slots.length - 1 - i, "stack was not debited exactly once");
            }
            Waterskin skin = Dungeon.hero.belongings.getItem(Waterskin.class);
            if (skin == null) {
                skin = new Waterskin();
                check(skin.collect(Dungeon.hero.belongings.backpack), "could not collect waterskin");
            }
            skin.fill();
            Dungeon.hero.HP = 1;
            sync.invoke(fps, x, y);
            Method finishWater = sceneMethod("finishWaterskin", boolean.class);
            Field reservedWater = field(RustFpsScene.class, "reservedWaterskin");
            String filled = skin.status();
            check((boolean) use.invoke(fps, skin) && reservedWater.get(fps) == skin,
                    "waterskin was not reserved through the real inventory action");
            for (int i = 0; i < 4; i++) {
                step(bridge);
                finishWater.invoke(fps, false);
            }
            check(skin.status().equals(filled) && !hasSkinPalette(bridge),
                    "water spent before contact or the hand did not animate");
            finishWater.invoke(fps, true);
            check(reservedWater.get(fps) == null && skin.status().equals(filled)
                    && bridge.waterskin(0) == -1, "interrupted drink spent water");
            check((boolean) use.invoke(fps, skin) && reservedWater.get(fps) == skin,
                    "waterskin could not restart after cancellation");
            for (int i = 0; i < 12; i++) {
                step(bridge);
                finishWater.invoke(fps, false);
            }
            String spent = skin.status();
            check(reservedWater.get(fps) == null && !spent.equals(filled), "contact did not debit water");
            check(bridge.state()[RustFpsBridge.PLAYER_HP] > 1, "dew did not heal native HP");
            for (int i = 0; i < 16; i++) {
                step(bridge);
                finishWater.invoke(fps, false);
            }
            check(skin.status().equals(spent) && hasSkinPalette(bridge),
                    "receipt repeated or the original model did not return");
        }
        System.out.println("FPS healing JNI: repeated use, exact campaign debit, rifle, both blades and waterskin OK");
    }
}
