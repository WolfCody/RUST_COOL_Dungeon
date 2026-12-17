package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Dread;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Terror;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Mob;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Rat;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.shatteredpixel.shatteredpixeldungeon.items.Item;
import com.shatteredpixel.shatteredpixeldungeon.items.scrolls.Scroll;
import com.shatteredpixel.shatteredpixeldungeon.items.scrolls.exotic.ScrollOfDread;
import com.shatteredpixel.shatteredpixeldungeon.levels.Level;
import com.shatteredpixel.shatteredpixeldungeon.levels.Terrain;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;
import com.watabou.noosa.Game;
import com.watabou.utils.Bundle;

import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.util.Arrays;

public final class FpsDreadScrollTest {
    private static class DreadImmune extends Rat {
        { immunities.add(Dread.class); }
    }

    private static final class FullyImmune extends DreadImmune {
        { immunities.add(Terror.class); }
    }

    private static void check(boolean ok, String message) {
        if (!ok) throw new AssertionError(message);
    }

    private static Field field(Class<?> owner, String name) throws Exception {
        Field f = owner.getDeclaredField(name);
        f.setAccessible(true);
        return f;
    }

    private static Method method(String name, Class<?>... args) throws Exception {
        Method m = RustFpsScene.class.getDeclaredMethod(name, args);
        m.setAccessible(true);
        return m;
    }

    private static void step(RustFpsBridge bridge, FpsLevelSnapshot snapshot) {
        bridge.step(.05f, 0, 0, 0, 0, 0, false, false, false,
                false, false, 5, 1f, snapshot.captureCurrentEnemyAttackRollMultipliers());
    }

    private static int slot(FpsLevelSnapshot snapshot, Mob mob) {
        int index = Arrays.asList(snapshot.enemyRefs).indexOf(mob);
        check(index >= 0, "test actor missing");
        return index;
    }

    public static void main(String[] args) throws Exception {
        FpsCatalystPickupTest.initialize(args[0]);
        SPDSettings.wolfLive(true);
        for (Mob mob : Dungeon.level.mobs.toArray(new Mob[0])) mob.destroy();
        Dungeon.level.mobs.clear();
        var hero = Dungeon.hero;
        hero.lvl = 1;
        hero.exp = 0;
        hero.HP = hero.HT = 100;
        int width = Dungeon.level.width();
        int own = width * (Dungeon.level.height() / 2) + width / 2 - 2;
        hero.pos = own;
        for (int dx = -5; dx <= 11; dx++) {
            for (int dy = -4; dy <= 4; dy++) Level.set(own + dy * width + dx, Terrain.EMPTY);
        }
        var rat = new Rat();
        rat.pos = own + 4;
        rat.EXP = 6;
        Dungeon.level.mobs.add(rat);
        var fallback = new DreadImmune();
        fallback.pos = own - 4 * width;
        Dungeon.level.mobs.add(fallback);
        var protectedRat = new FullyImmune();
        protectedRat.pos = own + 4 * width;
        Dungeon.level.mobs.add(protectedRat);
        var unseen = new Rat();
        unseen.pos = own + 3 * width - 4;
        Dungeon.level.mobs.add(unseen);
        for (int dy = 1; dy <= 4; dy++) Level.set(own + dy * width - 2, Terrain.WALL);
        var scroll = new ScrollOfDread();
        scroll.quantity(2);
        check(scroll.collect(hero.belongings.backpack), "scroll unavailable");
        int[] labels = Scroll.fpsMapping().clone();

        var scene = new RustFpsScene();
        field(Game.class, "scene").set(field(Game.class, "instance").get(null), scene);
        var snapshot = FpsLevelSnapshot.captureCurrentFloor();
        field(RustFpsScene.class, "activeLevelSnapshot").set(scene, snapshot);
        field(RustFpsScene.class, "live").setBoolean(scene, true);
        int vulnerableSlot = slot(snapshot, rat), fallbackSlot = slot(snapshot, fallback);
        int protectedSlot = slot(snapshot, protectedRat), unseenSlot = slot(snapshot, unseen);
        var use = method("useTacticalItem", Item.class);
        var finish = method("finishTacticalScroll");
        var sync = method("syncCampaignChangesToRust", float.class, float.class);
        var reconcile = method("syncRustActorsToCampaign", float[].class);
        var token = field(RustFpsScene.class, "tacticalScrollToken");
        float x = own % width + .5f, y = own / width + .5f;
        int dread = RustFpsBridge.DREAD_START;
        int vulnerable = RustFpsBridge.ENEMY_DATA_START + vulnerableSlot * RustFpsBridge.ENEMY_DATA_STRIDE;

        try (var bridge = new RustFpsBridge(snapshot)) {
            field(RustFpsScene.class, "bridge").set(scene, bridge);
            sync.invoke(scene, x, y);
            use.invoke(scene, scroll);
            long cancelled = token.getLong(scene);
            check(cancelled > 0 && bridge.tacticalScroll(cancelled, 2) == 1, "cancel failed");
            finish.invoke(scene);
            check(scroll.quantity() == 2 && rat.buff(Dread.class) == null, "cancel spent or applied");

            use.invoke(scene, scroll);
            long cast = token.getLong(scene);
            check(cast > cancelled, "Dread did not reserve");
            for (int i = 0; i < 8; i++) {
                step(bridge, snapshot);
                finish.invoke(scene);
                check(scroll.quantity() == 2 && bridge.state()[dread + vulnerableSlot] == 0f,
                        "Dread triggered before its rune marker");
            }
            for (int i = 0; i < 2; i++) { step(bridge, snapshot); finish.invoke(scene); }
            float[] frame = bridge.state();
            check(scroll.quantity() == 1 && scroll.isKnown() && token.getLong(scene) == 0,
                    "Dread did not debit once");
            check(frame[dread + vulnerableSlot] > 19f && frame[dread + fallbackSlot] < -19f
                    && frame[dread + protectedSlot] == 0f && frame[dread + unseenSlot] == 0f,
                    "actual immunity/visibility split did not apply");
            check(Arrays.equals(labels, 0, labels.length - 1, Scroll.fpsMapping(), 0, labels.length - 1),
                    "randomized appearance changed");

            // Exercise the actual per-Mob save and the 2D campaign import rather than an FPS-only timer.
            var bundle = new Bundle();
            rat.buff(Dread.class).storeInBundle(bundle);
            var restored = new Dread();
            restored.restoreFromBundle(bundle);
            check(restored.turnsForFps() == 20 && restored.object == hero.id(),
                    "original saved Dread lost owner or duration");
            check(!bridge.restoreDread(8, new float[]{Float.NaN}), "malformed roster accepted");

            float startX = frame[vulnerable];
            boolean moved = false, escaped = false;
            int initialXp = hero.exp;
            for (int i = 0; i < 125; i++) {
                step(bridge, snapshot);
                frame = bridge.state();
                moved |= frame[vulnerable] > startX + 1f && frame[vulnerable + 3] > 0f;
                if (frame[dread + vulnerableSlot] == -1024f) {
                    int heapCount = Dungeon.level.heaps.valueList().size();
                    check((boolean)reconcile.invoke(scene, (Object) frame), "campaign ignored escape receipt");
                    check(!Dungeon.level.mobs.contains(rat) && Dungeon.level.heaps.valueList().size() == heapCount,
                            "escape used death loot/salvage or retained actor");
                    check(hero.exp == initialXp + 3, "escape did not grant exactly original half XP");
                    check(Dungeon.level.mobs.contains(fallback) && Dungeon.level.mobs.contains(protectedRat),
                            "Dread removed a protected actor");
                    escaped = true;
                    break;
                }
                reconcile.invoke(scene, (Object) frame);
            }
            check(moved && escaped, "actor never ran out of sight and escaped");
        }
        System.out.println("FPS Dread JNI: marker, cancellation, live flight, immunity, half XP and no death loot");
    }
}
