package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Mob;
import com.shatteredpixel.shatteredpixeldungeon.items.Item;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Buff;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Blindness;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.MagicalSight;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.exotic.PotionOfMagicalSight;
import com.shatteredpixel.shatteredpixeldungeon.levels.Level;
import com.shatteredpixel.shatteredpixeldungeon.levels.Terrain;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;
import com.watabou.noosa.Game;

import java.lang.reflect.Field;
import java.lang.reflect.Method;

public final class FpsMagicalSightPotionTest {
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
        PotionOfMagicalSight potion = new PotionOfMagicalSight();
        potion.quantity(2);
        check(potion.collect(Dungeon.hero.belongings.backpack), "potion collection");
        check(new Blindness().attachTo(Dungeon.hero), "no campaign debuff");
        RustFpsScene fps = new RustFpsScene();
        field(Game.class, "scene").set(Game.instance, fps);
        FpsLevelSnapshot snapshot = FpsLevelSnapshot.captureCurrentFloor();
        field(RustFpsScene.class, "activeLevelSnapshot").set(fps, snapshot);
        field(RustFpsScene.class, "live").setBoolean(fps, true);
        Field token = field(RustFpsScene.class, "tacticalScrollToken");
        Method use = sceneMethod("useTacticalItem", Item.class);
        Method finish = sceneMethod("finishTacticalScroll");
        Method reveal = sceneMethod("revealMagicalSightTerrain");

        try (RustFpsBridge bridge = new RustFpsBridge(snapshot)) {
            field(RustFpsScene.class, "bridge").set(fps, bridge);
            int cell = Dungeon.hero.pos;
            int nearby = cell + 2 * (cell % level.width() > 2 ? -1 : 1);
            int excluded = cell + level.width();
            level.discoverable[nearby] = true;
            level.discoverable[excluded] = false;
            level.visited[nearby] = level.visited[excluded] = false;
            level.map[nearby] = Terrain.SECRET_DOOR;
            use.invoke(fps, potion);
            long cancelled = token.getLong(fps);
            check(cancelled > 0 && bridge.tacticalScroll(cancelled, 2) == 1, "cancellation rejected");
            finish.invoke(fps);
            reveal.invoke(fps);
            check(potion.quantity() == 2 && !level.visited[nearby], "cancel consumed potion or revealed fog");
            check(Dungeon.hero.buff(Blindness.class) != null, "cancel cured Blindness");

            use.invoke(fps, potion);
            check(token.getLong(fps) > cancelled, "second reservation failed");
            for (int i = 0; i < 9; i++) {
                step(bridge);
                finish.invoke(fps);
                reveal.invoke(fps);
                check(potion.quantity() == 2 && !level.visited[nearby], "committed before contact");
            }
            for (int i = 0; i < 6; i++) { step(bridge); finish.invoke(fps); }
            // Legacy Blindness.detach observes the floor; isolate the new native reveal.
            level.visited[nearby] = level.visited[excluded] = false;
            reveal.invoke(fps);
            check(potion.quantity() == 1 && token.getLong(fps) == 0, "no exact debit");
            check(Dungeon.hero.buff(Blindness.class) == null, "campaign blindness not cured");
            check(!new Blindness().attachTo(Dungeon.hero), "campaign blindness not blocked");
            check(level.visited[nearby] && !level.visited[excluded], "wrong discoverable fog cells");
            check(level.map[nearby] == Terrain.SECRET_DOOR, "sight discovered or opened a secret door");
            long[] save = bridge.realtimeStatus();
            int index = RustFpsBridge.MAGICAL_SIGHT_SAVE_WORD;
            check(Double.longBitsToDouble(save[index]) > 49, "duration missing from snapshot");
            check(bridge.restoreRealtimeStatus(java.util.Arrays.copyOf(save, index)), "legacy save rejected");
            check(!RustFpsScene.campaignHeroHasMagicalSight(Dungeon.hero), "old save restored sight");
            check(bridge.restoreRealtimeStatus(save), "new save rejected");

            sceneMethod("returnMagicalSightTo2D").invoke(fps);
            check(Dungeon.hero.buff(MagicalSight.class) != null, "2D did not receive sight");
            check(bridge.realtimeStatus()[index] == 0, "double-owned timer");
            sceneMethod("take2DMagicalSight").invoke(fps);
            check(Dungeon.hero.buff(MagicalSight.class) == null, "2D timer not transferred");
            check(RustFpsScene.campaignHeroHasMagicalSight(Dungeon.hero), "3D sight not restored");
            double roundTrip = Double.longBitsToDouble(bridge.realtimeStatus()[index]);
            check(Math.abs(roundTrip - Double.longBitsToDouble(save[index])) < 0.002,
                    "switching modes prolonged or shortened sight");
        }
        System.out.println("FPS Magical Sight JNI: exact debit, cancellation, fog, blindness and 2D handoff OK");
    }
}
