package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.badlogic.gdx.audio.Sound;
import com.shatteredpixel.shatteredpixeldungeon.Assets;
import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.shatteredpixel.shatteredpixeldungeon.items.Dewdrop;
import com.shatteredpixel.shatteredpixeldungeon.items.Gold;
import com.shatteredpixel.shatteredpixeldungeon.items.Item;
import com.shatteredpixel.shatteredpixeldungeon.items.Waterskin;
import com.shatteredpixel.shatteredpixeldungeon.items.keys.IronKey;
import com.shatteredpixel.shatteredpixeldungeon.journal.Notes;
import com.shatteredpixel.shatteredpixeldungeon.items.Heap;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.PotionOfHealing;
import com.shatteredpixel.shatteredpixeldungeon.levels.Level;
import com.shatteredpixel.shatteredpixeldungeon.levels.Terrain;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;

import com.watabou.noosa.audio.Sample;

import java.lang.reflect.Proxy;
import java.util.HashMap;
import java.util.concurrent.atomic.AtomicInteger;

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

        var reveal = RustFpsScene.class.getDeclaredMethod("revealNearbySecretDoor", int.class);
        reveal.setAccessible(true);
        AtomicInteger discoverySounds = new AtomicInteger();
        var samplesField = Sample.class.getDeclaredField("ids");
        samplesField.setAccessible(true);
        @SuppressWarnings("unchecked")
        var samples = (HashMap<Object, Sound>) samplesField.get(Sample.INSTANCE);
        Sound mockSound = (Sound) Proxy.newProxyInstance(Sound.class.getClassLoader(),
                new Class<?>[]{Sound.class}, (self, method, params) -> {
                    if (method.getName().equals("play")) return (long) discoverySounds.incrementAndGet();
                    return null;
                });
        Sound previous = samples.put(Assets.Sounds.SECRET, mockSound);
        boolean wasEnabled = Sample.INSTANCE.isEnabled();
        Sample.INSTANCE.enable(true);

        try (RustFpsBridge bridge = new RustFpsBridge(snapshot)) {
            bridgeField.set(scene, bridge);
            float x = own % width, y = own / width + 0.5f;
            sync.invoke(scene, x + 0.5f, y);
            int farDoor = (int) bridge.state()[RustFpsBridge.NEARBY_SECRET_DOOR];
            check(farDoor < 0 && !(boolean) reveal.invoke(scene, farDoor), "revealed at a distance");
            check(discoverySounds.get() == 0, "played a discovery cue without a reveal");
            sync.invoke(scene, x + 0.7f, y);
            int door = (int) bridge.state()[RustFpsBridge.NEARBY_SECRET_DOOR];
            check(door == own + 1 && (boolean) reveal.invoke(scene, door), "did not reveal adjacent secret door");
            check(level.map[door] == Terrain.DOOR && !level.secret[door], "door must become ordinary and stay closed");
            check(discoverySounds.get() == 1, "successful reveal must play the existing secret cue");
            check(!(boolean) reveal.invoke(scene, door), "door revealed twice");
            check(discoverySounds.get() == 1, "stale reveal replayed the secret cue");
            sync.invoke(scene, x + 0.7f, y);
            int syncedDoor = (int) bridge.state()[RustFpsBridge.NEARBY_SECRET_DOOR];
            check(syncedDoor < 0 && !(boolean) reveal.invoke(scene, syncedDoor), "stale reveal after snapshot sync");
            snapshotField.set(scene, FpsLevelSnapshot.captureCurrentFloor());
            check(!(boolean) reveal.invoke(scene, door) && discoverySounds.get() == 1,
                    "recreated campaign snapshot replayed a discovery cue");

            Heap heap = new Heap();
            heap.pos = own;
            Item potion = new PotionOfHealing();
            IronKey key = new IronKey(Dungeon.depth);
            Dewdrop dew = new Dewdrop();
            heap.items.add(potion);
            heap.items.add(new Gold(17));
            heap.items.add(dew);
            heap.items.add(key);
            level.heaps.put(own, heap);
            var hero = Dungeon.hero;
            Waterskin flask = hero.belongings.getItem(Waterskin.class);
            if (flask == null) {
                flask = new Waterskin();
                hero.belongings.backpack.items.add(flask);
            }
            flask.empty();
            var pack = hero.belongings.backpack;
            while (pack.items.size() < pack.capacity()) pack.items.add(new Item());
            int before = Dungeon.gold, keys = Notes.keyCount(key);
            int cell = (int) bridge.state()[RustFpsBridge.PASSIVE_PICKUP_CELL];
            check(cell == own, "not the player tile");
            FpsCampaignPickup pickup = new FpsCampaignPickup();
            heap.hidden = true;
            check(pickup.collectUnderfoot(hero, cell) == null, "picked up a hidden heap");
            heap.hidden = false;
            for (Heap.Type blocked : new Heap.Type[]{Heap.Type.FOR_SALE, Heap.Type.LOCKED_CHEST,
                    Heap.Type.SKELETON}) {
                heap.type = blocked;
                check(pickup.collectUnderfoot(hero, cell) == null, "bypassed " + blocked);
            }
            heap.type = Heap.Type.HEAP;
            check(pickup.collectUnderfoot(hero, cell + 1) == null, "picked up an adjacent tile");
            check(pickup.collectUnderfoot(hero, -1) == null, "ignored unavailable Rust cell");
            check(pickup.collectUnderfoot(hero, cell) == key, "key did not bypass other loot and full pack");
            check(Notes.keyCount(key) == keys + 1 && !pack.items.contains(key),
                    "key did not go straight to the campaign journal");
            check(pickup.collectUnderfoot(hero, cell) instanceof Gold && Dungeon.gold == before + 17,
                    "gold stopped being collected under other loot");
            check(pickup.collectUnderfoot(hero, cell) == dew && flask.status().equals("1/20"),
                    "dew did not fill the actual waterskin");
            check(pickup.collectUnderfoot(hero, cell) == null && heap.size() == 1 && heap.peek() == potion,
                    "repeated pickup touched ordinary loot");
            check(Notes.keyCount(key) == keys + 1, "key was duplicated");

            Dewdrop remaining = new Dewdrop();
            heap.items.add(remaining);
            flask.fill();
            hero.HP = hero.HT;
            Level.set(cell, Terrain.ENTRANCE, level);
            for (int i = 0; i < 3; i++) {
                check(pickup.collectUnderfoot(hero, cell) == null && heap.items.contains(remaining),
                        "wasted dew at full health with a full flask");
            }
            hero.HP -= 4;
            int injured = hero.HP;
            check(pickup.collectUnderfoot(hero, cell) == remaining && hero.HP > injured
                            && flask.isFull() && heap.peek() == potion && heap.size() == 1,
                    "available dew did not heal through the real campaign callback");
        } finally {
            if (previous == null) samples.remove(Assets.Sounds.SECRET);
            else samples.put(Assets.Sounds.SECRET, previous);
            Sample.INSTANCE.enable(wasEnabled);
        }
        System.out.println("FPS: JNI door proximity/closed reveal, one-shot discovery audio and auto key journal, dew, and gold collection OK");
    }
}
