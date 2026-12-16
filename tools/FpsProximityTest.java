package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.shatteredpixel.shatteredpixeldungeon.items.Gold;
import com.shatteredpixel.shatteredpixeldungeon.items.Heap;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.PotionOfHealing;
import com.shatteredpixel.shatteredpixeldungeon.levels.Level;
import com.shatteredpixel.shatteredpixeldungeon.levels.Terrain;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;

public final class FpsProximityTest {
    private static void check(boolean condition, String message) {
        if (!condition) throw new AssertionError(message);
    }

    public static void main(String[] args) throws Exception {
        FpsCatalystPickupTest.initialize(args[0]);
        Level level = Dungeon.level;
        int width = level.width();
        int own = (level.height() / 2) * width + width / 2;
        Dungeon.hero.pos = own;
        level.heaps.clear();
        Level.set(own, Terrain.EMPTY, level);
        Level.set(own + 1, Terrain.SECRET_DOOR, level);
        FpsLevelSnapshot snapshot = FpsLevelSnapshot.captureCurrentFloor();
        RustFpsScene scene = new RustFpsScene();
        var snapshotField = RustFpsScene.class.getDeclaredField("activeLevelSnapshot");
        snapshotField.setAccessible(true);
        snapshotField.set(scene, snapshot);
        var bridgeField = RustFpsScene.class.getDeclaredField("bridge");
        bridgeField.setAccessible(true);
        var sync = RustFpsScene.class.getDeclaredMethod("syncCampaignChangesToRust", float.class, float.class);
        sync.setAccessible(true);

        try (RustFpsBridge bridge = new RustFpsBridge(snapshot)) {
            bridgeField.set(scene, bridge);
            float x = own % width, y = own / width + 0.5f;
            sync.invoke(scene, x + 0.5f, y);
            check(bridge.state()[RustFpsBridge.NEARBY_SECRET_DOOR] < 0, "revealed at a distance");
            sync.invoke(scene, x + 0.7f, y);
            int door = (int) bridge.state()[RustFpsBridge.NEARBY_SECRET_DOOR];
            check(door == own + 1 && snapshot.revealDoorForFps(door), "did not reveal adjacent secret door");
            check(level.map[door] == Terrain.DOOR && !level.secret[door], "door must become ordinary and stay closed");
            check(!snapshot.revealDoorForFps(door), "door revealed twice");
            sync.invoke(scene, x + 0.7f, y);
            check(bridge.state()[RustFpsBridge.NEARBY_SECRET_DOOR] < 0, "stale reveal after snapshot sync");

            Heap heap = new Heap();
            heap.pos = own;
            heap.items.add(new PotionOfHealing());
            heap.items.add(new Gold(17));
            level.heaps.put(own, heap);
            int before = Dungeon.gold;
            int cell = (int) bridge.state()[RustFpsBridge.PASSIVE_PICKUP_CELL];
            check(cell == own, "not the player tile");
            FpsCampaignPickup pickup = new FpsCampaignPickup();
            heap.hidden = true;
            check(!pickup.autoCollectGold(Dungeon.hero, cell), "picked up a hidden heap");
            heap.hidden = false;
            heap.type = Heap.Type.FOR_SALE;
            check(!pickup.autoCollectGold(Dungeon.hero, cell), "picked up a sale item");
            heap.type = Heap.Type.HEAP;
            check(!pickup.autoCollectGold(Dungeon.hero, cell + 1), "picked up an adjacent tile");
            check(pickup.autoCollectGold(Dungeon.hero, cell), "did not pick up gold under other loot");
            check(Dungeon.gold == before + 17 && heap.size() == 1 && heap.peek() instanceof PotionOfHealing,
                    "changed the wrong item or gave the wrong gold");
            check(!pickup.autoCollectGold(Dungeon.hero, cell), "picked up twice or removed a potion");
        }
        System.out.println("FPS: JNI door proximity/closed reveal and gold-only collection OK");
    }
}
