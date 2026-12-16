package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Mob;
import com.shatteredpixel.shatteredpixeldungeon.items.Item;
import com.shatteredpixel.shatteredpixeldungeon.items.scrolls.ScrollOfMirrorImage;
import com.shatteredpixel.shatteredpixeldungeon.levels.Level;
import com.shatteredpixel.shatteredpixeldungeon.levels.Terrain;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;
import com.watabou.noosa.Game;

import java.lang.reflect.Field;
import java.lang.reflect.Method;

public final class FpsMirrorImageTest {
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
        ScrollOfMirrorImage scroll = new ScrollOfMirrorImage();
        check(scroll.collect(Dungeon.hero.belongings.backpack), "cannot collect test scroll");
        int width = Dungeon.level.width();
        int own = width * (Dungeon.level.height() / 2) + width / 2;
        for (int dy = -2; dy <= 2; dy++) {
            for (int dx = -2; dx <= 2; dx++) {
                Level.set(own + dy * width + dx, Terrain.EMPTY);
            }
        }
        Dungeon.hero.pos = own;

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
            sync.invoke(fps, x, y);
            step(bridge);
            float magazine = bridge.state()[RustFpsBridge.MAGAZINE];
            float reserve = bridge.state()[RustFpsBridge.RESERVE_AMMO];
            float enemySlots = bridge.state()[RustFpsBridge.ENEMY_COUNT];
            check((boolean) use.invoke(fps, scroll) && token.getLong(fps) > 0, "cast rejected");
            for (int i = 0; i < 8; i++) {
                step(bridge);
                finish.invoke(fps);
            }
            check(Dungeon.hero.belongings.backpack.contains(scroll), "spent before cast marker");
            check(bridge.state()[RustFpsBridge.MIRROR_START + 3] == 0, "spawned before commit");
            for (int i = 0; i < 2; i++) {
                step(bridge);
                finish.invoke(fps);
            }
            check(scroll.isKnown() && !Dungeon.hero.belongings.backpack.contains(scroll)
                    && token.getLong(fps) == 0, "did not commit once at the rune marker");
            float[] state = bridge.state();
            int first = RustFpsBridge.MIRROR_START;
            int second = first + RustFpsBridge.MIRROR_STRIDE;
            check(state[first + 3] == 1 && state[second + 3] == 1,
                    "no two Mirror positions in the independent render tail");
            check(state[first] != state[second] || state[first + 1] != state[second + 1],
                    "two Mirror images occupy the same cell");
            check(state[first] != x || state[first + 1] != y, "spawned on top of hero");
            check(state[second] != x || state[second + 1] != y, "spawned on top of hero");
            check(state[RustFpsBridge.ENEMY_COUNT] == enemySlots, "mirrors showed up as enemies");
            check(state[RustFpsBridge.MAGAZINE] == magazine
                    && state[RustFpsBridge.RESERVE_AMMO] == reserve, "touched FPS ammo");
        }
        System.out.println("FPS Mirror Image JNI: one debit; two original-hero render poses, not hostiles");
    }
}
