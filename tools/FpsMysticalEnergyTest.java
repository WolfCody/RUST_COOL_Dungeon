package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Mob;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.ArtifactRecharge;
import com.shatteredpixel.shatteredpixeldungeon.items.artifacts.Artifact;
import com.shatteredpixel.shatteredpixeldungeon.items.artifacts.HornOfPlenty;
import com.shatteredpixel.shatteredpixeldungeon.items.artifacts.TimekeepersHourglass;
import com.shatteredpixel.shatteredpixeldungeon.items.Item;
import com.shatteredpixel.shatteredpixeldungeon.items.scrolls.exotic.ScrollOfMysticalEnergy;
import com.shatteredpixel.shatteredpixeldungeon.items.wands.WandOfMagicMissile;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;
import com.watabou.noosa.Game;

import java.lang.reflect.Field;
import java.lang.reflect.Method;

public final class FpsMysticalEnergyTest {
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
        ScrollOfMysticalEnergy scroll = new ScrollOfMysticalEnergy();
        check(scroll.collect(Dungeon.hero.belongings.backpack), "cannot collect test scroll");
        WandOfMagicMissile wand = new WandOfMagicMissile();
        wand.maxCharges = 10;
        wand.curCharges = 0;
        wand.partialCharge = 0f;
        wand.charge(Dungeon.hero);

        HornOfPlenty horn = new HornOfPlenty();
        field(Artifact.class, "chargeCap").setInt(horn, 10);
        Dungeon.hero.belongings.artifact = horn;
        horn.activate(Dungeon.hero);
        TimekeepersHourglass cursed = new TimekeepersHourglass();
        cursed.cursed = true;
        field(Artifact.class, "charge").setInt(cursed, 0);
        field(Artifact.class, "partialCharge").setFloat(cursed, 0f);
        Dungeon.hero.belongings.misc = cursed;
        cursed.activate(Dungeon.hero);
        Field charge = field(Artifact.class, "charge");
        Field partial = field(Artifact.class, "partialCharge");

        RustFpsScene fps = new RustFpsScene();
        field(Game.class, "scene").set(field(Game.class, "instance").get(null), fps);
        FpsLevelSnapshot snapshot = FpsLevelSnapshot.captureCurrentFloor();
        field(RustFpsScene.class, "activeLevelSnapshot").set(fps, snapshot);
        field(RustFpsScene.class, "live").setBoolean(fps, true);
        Field token = field(RustFpsScene.class, "tacticalScrollToken");
        Method use = sceneMethod("useTacticalItem", Item.class);
        Method finish = sceneMethod("finishTacticalScroll");
        Method pump = sceneMethod("pumpArtifactRecharge");
        Method handoff = sceneMethod("returnArtifactRechargeTo2D");
        Method resume = sceneMethod("take2DArtifactRecharge");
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
            check(charge.getInt(horn) == 0 && partial.getFloat(horn) == 0f, "charged before commit");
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
            check(charge.getInt(horn) == 0 && partial.getFloat(horn) == 0.25f, "wrong first pulse");
            long[] words = bridge.realtimeStatus();
            check(words != null && bridge.restoreRealtimeStatus(java.util.Arrays.copyOf(words, 31))
                    && bridge.tacticalScroll(0, 9) == -1, "legacy save did not default to no artifact timer");
            check(bridge.restoreRealtimeStatus(words), "same session status did not restore");
            handoff.invoke(fps);
            ArtifactRecharge buff = Dungeon.hero.buff(ArtifactRecharge.class);
            check(buff != null && buff.left() == 29f && !buff.ignoreHornOfPlenty
                    && bridge.tacticalScroll(0, 9) == -1, "handoff must move the one remaining effect");
            resume.invoke(fps);
            check(Dungeon.hero.buff(ArtifactRecharge.class) == null
                    && bridge.tacticalScroll(0, 9) == 0, "return to 3D copied or lost the timer");
            for (int i = 0; i < 610; i++) {
                step(bridge);
                pump.invoke(fps);
            }
            check(charge.getInt(horn) == 7 && partial.getFloat(horn) == 0.5f,
                    "must give exactly 30 charge callbacks to the equipped Horn");
            check(charge.getInt(cursed) == 0 && partial.getFloat(cursed) == 0f, "charged a cursed artifact");
            check(wand.curCharges == 0 && wand.partialCharge == 0f, "charged a wand");
            check(bridge.tacticalScroll(0, 9) == -1, "expired recharge did not stop polling");
            check(bridge.state()[RustFpsBridge.MAGAZINE] == magazine
                    && bridge.state()[RustFpsBridge.RESERVE_AMMO] == reserve, "touched FPS ammo");
        }
        System.out.println("FPS mystical energy JNI: one debit, 30 Horn pulses, 2D handoff/return, no cursed/wand/ammo charge");
    }
}
