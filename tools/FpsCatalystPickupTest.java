package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.badlogic.gdx.Application;
import com.badlogic.gdx.Files;
import com.badlogic.gdx.Gdx;
import com.badlogic.gdx.backends.headless.HeadlessFiles;
import com.badlogic.gdx.backends.headless.HeadlessPreferences;
import com.badlogic.gdx.files.FileHandle;
import com.badlogic.gdx.utils.GdxNativesLoader;
import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.GamesInProgress;
import com.shatteredpixel.shatteredpixeldungeon.actors.Actor;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.HeroClass;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.shatteredpixel.shatteredpixeldungeon.items.Heap;
import com.shatteredpixel.shatteredpixeldungeon.items.Item;
import com.shatteredpixel.shatteredpixeldungeon.items.bombs.Bomb;
import com.shatteredpixel.shatteredpixeldungeon.items.keys.IronKey;
import com.shatteredpixel.shatteredpixeldungeon.items.trinkets.TrinketCatalyst;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;
import com.watabou.noosa.Game;
import com.watabou.noosa.audio.Music;
import com.watabou.noosa.audio.Sample;
import com.watabou.utils.FileUtils;
import com.watabou.utils.GameSettings;

import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.lang.reflect.Proxy;
import java.nio.file.Path;

public final class FpsCatalystPickupTest {
    private static void check(boolean value, String why) {
        if (!value) throw new AssertionError(why);
    }

    private static Field field(Class<?> type, String name) throws Exception {
        Field field = type.getDeclaredField(name);
        field.setAccessible(true);
        return field;
    }

    static void initialize(String dir) {
        GdxNativesLoader.load();
        Files files = new HeadlessFiles();
        Gdx.files = (Files)Proxy.newProxyInstance(FpsCatalystPickupTest.class.getClassLoader(),
                new Class<?>[]{Files.class}, (proxy, method, args) -> method.getName().equals("internal")
                        ? new FileHandle("core/src/main/assets/" + args[0]) : method.invoke(files, args));
        HeadlessPreferences prefs = new HeadlessPreferences(new FileHandle(Path.of(dir,"prefs").toFile()));
        GameSettings.set(prefs);
        Gdx.app = (Application)Proxy.newProxyInstance(FpsCatalystPickupTest.class.getClassLoader(),
                new Class<?>[]{Application.class}, (proxy, method, args) -> {
                    switch (method.getName()) {
                        case "getType": return Application.ApplicationType.HeadlessDesktop;
                        case "getPreferences": return prefs;
                        case "getFiles": return Gdx.files;
                        case "getVersion": return 0;
                        case "getJavaHeap": case "getNativeHeap": return 0L;
                        case "hashCode": return System.identityHashCode(proxy);
                        case "equals": return proxy == args[0];
                        default: return null;
                    }
                });
        new Game(null, null);
        Game.version = "4.0.3-INDEV";
        Game.versionCode = 934;
        Sample.INSTANCE.enable(false);
        Music.INSTANCE.enable(false);
        FileUtils.setDefaultFileProperties(Files.FileType.Absolute, Path.of(dir).toAbsolutePath()+"/");
        GamesInProgress.curSlot = 1;
        GamesInProgress.selectedClass = HeroClass.ROGUE;
        Dungeon.seed = 311;
        Dungeon.init();
        Dungeon.depth = 2;
        Dungeon.level = Dungeon.newLevel();
        Dungeon.hero.pos = Dungeon.level.entrance();
        Actor.init();
        Dungeon.observe();
    }

    public static void main(String[] args) throws Exception {
        initialize(args[0]);
        int cell = Dungeon.hero.pos;
        Heap heap = new Heap();
        heap.pos = cell;
        TrinketCatalyst catalyst = new TrinketCatalyst();
        heap.items.add(catalyst);
        Dungeon.level.heaps.put(cell, heap);

        FpsCampaignPickup selection = new FpsCampaignPickup();
        check(selection.select(heap) == catalyst, "3D pickup ignores Magic Catalyst");
        heap.hidden = true;
        check(selection.select(heap) == null, "hidden catalyst must remain hidden");
        heap.hidden = false;
        heap.type = Heap.Type.CHEST;
        check(selection.select(heap) == null, "a catalyst must not bypass a chest");
        heap.type = Heap.Type.HEAP;
        // A live bomb has its own unaudited pickup callback.
        Bomb bomb = new Bomb();
        heap.items.addFirst(bomb);
        check(selection.select(heap) == catalyst, "unaudited item hides the catalyst");
        IronKey key = new IronKey(Dungeon.depth);
        heap.items.addLast(key);
        check(selection.select(heap) == key, "keys must retain priority");
        heap.items.remove(key);

        RustFpsScene fps = new RustFpsScene();
        field(Game.class, "scene").set(field(Game.class, "instance").get(null), fps);
        FpsLevelSnapshot snapshot = FpsLevelSnapshot.captureCurrentFloor();
        Method at = RustFpsScene.class.getDeclaredMethod("interactionTargetAt", int.class);
        at.setAccessible(true);
        Object target = at.invoke(fps, cell);
        check(target != null && field(target.getClass(), "pickup").get(target) == catalyst,
                "interact did not select the real catalyst");
        Method interact = RustFpsScene.class.getDeclaredMethod("performFpsInteraction", target.getClass());
        interact.setAccessible(true);

        try (RustFpsBridge bridge = new RustFpsBridge(snapshot)) {
            field(RustFpsScene.class, "activeLevelSnapshot").set(fps, snapshot);
            field(RustFpsScene.class, "bridge").set(fps, bridge);
            var backpack = Dungeon.hero.belongings.backpack;
            while (backpack.items.size() < backpack.capacity()) backpack.items.add(new Item());
            check(!(boolean)interact.invoke(fps, target), "catalyst bypassed pack capacity");
            check(heap.items.contains(catalyst) && !backpack.items.contains(catalyst),
                    "a failed pickup lost or duplicated the catalyst");
            backpack.items.remove(backpack.items.size() - 1);
            check((boolean)interact.invoke(fps, target), "3D catalyst pickup failed");
            check(backpack.items.contains(catalyst) && !heap.items.contains(catalyst)
                            && heap.items.contains(bomb), "pickup must move only the original catalyst");
            check(!(boolean)interact.invoke(fps, target), "stale interaction picked up the catalyst twice");
        }
        System.out.println("PASS real 3D Magic Catalyst pickup, capacity, key priority and stale interaction");
    }
}
