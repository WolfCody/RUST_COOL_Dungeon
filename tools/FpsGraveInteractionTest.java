package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.actors.Actor;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Mob;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Wraith;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.shatteredpixel.shatteredpixeldungeon.items.Gold;
import com.shatteredpixel.shatteredpixeldungeon.items.Heap;
import com.shatteredpixel.shatteredpixeldungeon.items.keys.GoldenKey;
import com.shatteredpixel.shatteredpixeldungeon.journal.Notes;
import com.shatteredpixel.shatteredpixeldungeon.levels.Level;
import com.shatteredpixel.shatteredpixeldungeon.levels.Terrain;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;
import com.watabou.noosa.Game;

import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.util.ArrayList;

public final class FpsGraveInteractionTest {
    private static void check(boolean value, String reason) {
        if (!value) throw new AssertionError(reason);
    }

    private static Field field(Class<?> type, String name) throws Exception {
        Field field = type.getDeclaredField(name);
        field.setAccessible(true);
        return field;
    }

    private static void clearMobs() {
        for (Mob mob : new ArrayList<>(Dungeon.level.mobs)) Actor.remove(mob);
        Dungeon.level.mobs.clear();
    }

    private static Heap heap(int cell, Heap.Type type, boolean haunted) {
        Heap heap = new Heap();
        heap.pos = cell;
        heap.type = type;
        heap.haunted = haunted;
        heap.items.add(new Gold(7));
        Dungeon.level.heaps.put(cell, heap);
        return heap;
    }

    private static int alive(RustFpsBridge bridge) {
        float[] state = bridge.state();
        int count = 0;
        for (int i = 0; i < (int) state[RustFpsBridge.ENEMY_COUNT]; i++) {
            int offset = RustFpsBridge.ENEMY_DATA_START + i * RustFpsBridge.ENEMY_DATA_STRIDE;
            if (state[offset + 3] > 0.5f) count++;
        }
        return count;
    }

    public static void main(String[] args) throws Exception {
        FpsCatalystPickupTest.initialize(args[0]);
        Level level = Dungeon.level;
        clearMobs();
        int width = level.width();
        int own = (level.height() / 2) * width + width / 2;
        Dungeon.hero.pos = own;
        for (int y = -2; y <= 2; y++) {
            for (int x = -2; x <= 2; x++) Level.set(own + y * width + x, Terrain.EMPTY);
        }
        level.heaps.clear();
        Heap skeleton = heap(own - 1, Heap.Type.SKELETON, false);
        Heap bones = heap(own + 1, Heap.Type.SKELETON, true);
        Heap remains = heap(own + width, Heap.Type.REMAINS, false);
        Heap grave = heap(own - width, Heap.Type.TOMB, false);

        RustFpsScene fps = new RustFpsScene();
        field(Game.class, "scene").set(field(Game.class, "instance").get(null), fps);
        FpsLevelSnapshot snapshot = FpsLevelSnapshot.captureCurrentFloor();
        field(RustFpsScene.class, "activeLevelSnapshot").set(fps, snapshot);
        field(RustFpsScene.class, "activeCampaignScene").set(null, fps);
        Method sync = RustFpsScene.class.getDeclaredMethod("syncCampaignChangesToRust", float.class, float.class);
        sync.setAccessible(true);
        Method at = RustFpsScene.class.getDeclaredMethod("interactionTargetAt", int.class);
        at.setAccessible(true);
        Object prototype = at.invoke(fps, bones.pos);
        check(prototype != null, "haunted bones do not show an interaction");
        Method interact = RustFpsScene.class.getDeclaredMethod("performFpsInteraction", prototype.getClass());
        interact.setAccessible(true);
        float x = own % width + 0.5f, y = own / width + 0.5f;

        try (RustFpsBridge bridge = new RustFpsBridge(snapshot)) {
            field(RustFpsScene.class, "bridge").set(fps, bridge);
            sync.invoke(fps, x, y);
            check(alive(bridge) == 0, "reserve slots spawned phantom hostiles");
            check(at.invoke(fps, own + 2) == null, "distant empty cell has a prompt");
            skeleton.hidden = true;
            check(at.invoke(fps, skeleton.pos) == null, "hidden bones have a prompt");
            skeleton.hidden = false;
            for (Heap heap : new Heap[]{skeleton, remains, bones}) {
                Object target = at.invoke(fps, heap.pos);
                check(target != null && (boolean)interact.invoke(fps, target), "could not open " + heap.type);
                check(heap.type == Heap.Type.HEAP && heap.size() == 1, "opening did not expose original loot");
                check(!(boolean)interact.invoke(fps, target), "same container opened twice");
            }
            sync.invoke(fps, x, y);
            check(alive(bridge) == 1 && level.mobs.size() == 1, "haunted Wraith not in native roster");
            check(level.mobs.iterator().next() instanceof Wraith, "haunted heap spawned wrong actor");
            check(snapshot.canHostOpeningWraiths(grave), "haunted bones stole the grave reserve");
            // Model a saturated roster without adding actors unrelated to this encounter.
            Mob spawned = level.mobs.iterator().next();
            int unavailable = 0;
            for (int i = snapshot.enemyRefs.length - 1; i >= 0 && unavailable < 2; i--) {
                if (snapshot.enemyRefs[i] == null) {
                    snapshot.enemyRefs[i] = spawned;
                    unavailable++;
                }
            }
            check(unavailable == 2, "could not simulate roster saturation");
            check(!(boolean)interact.invoke(fps, at.invoke(fps, grave.pos)),
                    "grave consumed while four actor slots were not available");
            check(grave.type == Heap.Type.TOMB, "capacity check changed the grave");

            clearMobs();
            sync.invoke(fps, x, y);
            check(alive(bridge) == 0, "retired Wraith remains active");
            Object graveAction = at.invoke(fps, grave.pos);
            check(graveAction != null && (boolean) interact.invoke(fps, graveAction), "grave did not open");
            sync.invoke(fps, x, y);
            check(grave.type == Heap.Type.HEAP && grave.size() == 1, "grave did not expose loot");
            check(alive(bridge) == 4 && level.mobs.size() == 4, "grave spawn did not reach all four native slots");
            check(!(boolean)interact.invoke(fps, graveAction), "grave opened twice");

            Heap locked = heap(skeleton.pos, Heap.Type.LOCKED_CHEST, false);
            Object lock = at.invoke(fps, locked.pos);
            check(lock != null && !(boolean)interact.invoke(fps, lock), "opened locked chest without a key");
            Notes.add(new GoldenKey(Dungeon.depth));
            check((boolean)interact.invoke(fps, lock) && locked.type == Heap.Type.HEAP,
                    "ordinary key-backed chest no longer works");
            check(Notes.keyCount(new GoldenKey(Dungeon.depth)) == 0, "key was not consumed exactly once");
        } finally {
            field(RustFpsScene.class, "activeCampaignScene").set(null, null);
        }
        System.out.println("FPS: hidden, skeleton, remains, haunted, tomb, roster capacity/reuse, locks OK");
    }
}
