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
import com.shatteredpixel.shatteredpixeldungeon.actors.blobs.Blob;
import com.shatteredpixel.shatteredpixeldungeon.actors.blobs.WaterOfAwareness;
import com.shatteredpixel.shatteredpixeldungeon.actors.blobs.WaterOfHealth;
import com.shatteredpixel.shatteredpixeldungeon.actors.blobs.WellWater;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Awareness;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Buff;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Hunger;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Weakness;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.Hero;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.HeroClass;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.shatteredpixel.shatteredpixeldungeon.items.Ankh;
import com.shatteredpixel.shatteredpixeldungeon.items.Heap;
import com.shatteredpixel.shatteredpixeldungeon.items.Item;
import com.shatteredpixel.shatteredpixeldungeon.items.Waterskin;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.PotionOfHealing;
import com.shatteredpixel.shatteredpixeldungeon.levels.Level;
import com.shatteredpixel.shatteredpixeldungeon.levels.Terrain;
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

/** Exercises the original campaign hooks through the FPS cell-entry path, without 2D visuals. */
public final class FpsWellTest {
    private static void check(boolean value, String why) {
        if (!value) throw new AssertionError(why);
    }

    private static Field field(Class<?> type, String name) throws Exception {
        Field field = type.getDeclaredField(name);
        field.setAccessible(true);
        return field;
    }

    private static void initialize(String dir) {
        GdxNativesLoader.load();
        Files files = new HeadlessFiles();
        Gdx.files = (Files)Proxy.newProxyInstance(FpsWellTest.class.getClassLoader(),
                new Class<?>[]{Files.class}, (proxy, method, args) -> method.getName().equals("internal")
                        ? new FileHandle("core/src/main/assets/" + args[0]) : method.invoke(files, args));
        HeadlessPreferences prefs = new HeadlessPreferences(new FileHandle(Path.of(dir,"prefs").toFile()));
        GameSettings.set(prefs);
        Gdx.app = (Application)Proxy.newProxyInstance(FpsWellTest.class.getClassLoader(),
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

    private static int wellCell() {
        Level level = Dungeon.level;
        for (int i=0; i<level.length(); i++) {
            if (level.insideMap(i) && level.map[i] == Terrain.EMPTY && level.findMob(i) == null
                    && level.heaps.get(i) == null && Dungeon.hero.pos != i) return i;
        }
        throw new AssertionError("no dry cell for well");
    }

    private static <T extends WellWater> int seed(Class<T> type) {
        int cell = wellCell();
        Level.set(cell, Terrain.WELL);
        Blob.seed(cell, 1, type);
        return cell;
    }

    private static void consumed(int cell, Class<? extends WellWater> type) {
        check(Dungeon.level.map[cell] == Terrain.EMPTY_WELL && Blob.volumeAt(cell,type)==0,
                "well did not empty");
    }

    private static void health(RustFpsScene fps, RustFpsBridge bridge, Method enter, boolean cursed) throws Exception {
        Hero hero = Dungeon.hero;
        hero.HP = 3;
        hero.belongings.weapon().cursed = cursed;
        Buff.affect(hero, Weakness.class, 10f);
        hero.buff(Hunger.class).satisfy(-Hunger.STARVING);
        int cell = seed(WaterOfHealth.class);
        enter.invoke(fps, Dungeon.level, hero, cell);
        check(hero.HP == hero.HT && hero.buff(Weakness.class) == null
                && !hero.buff(Hunger.class).isStarving() && !hero.belongings.weapon().cursed,
                "healing, cure, hunger or curse removal failed");
        consumed(cell,WaterOfHealth.class);
        Method sync = RustFpsScene.class.getDeclaredMethod("syncCampaignChangesToRust",float.class,float.class);
        sync.setAccessible(true);
        int width = Dungeon.level.width();
        sync.invoke(fps,cell % width + 0.5f,cell / width + 0.5f);
        check(bridge.state()[RustFpsBridge.PLAYER_HP] == hero.HT, "healing was not reflected in the FPS state");
        hero.HP = 3;
        enter.invoke(fps,Dungeon.level,hero,cell);
        check(hero.HP == 3, "an empty well applied its effect again");
    }

    private static void item(Item item, Class<? extends WellWater> type) {
        int cell = seed(type);
        Heap heap = Dungeon.level.drop(item, cell);
        heap.sprite = null; // tile content must not depend even on a no-op sprite
        WellWater.affectCell(cell);
        check(heap.peek()==item,"well lost or replaced the item");
        consumed(cell,type);
    }

    public static void main(String[] args) throws Exception {
        initialize(args[0]);
        RustFpsScene fps = new RustFpsScene();
        field(Game.class,"scene").set(field(Game.class,"instance").get(null),fps);
        FpsLevelSnapshot snapshot = FpsLevelSnapshot.captureCurrentFloor();
        Method enter = RustFpsScene.class.getDeclaredMethod("applyCampaignCellEntry", Level.class, Hero.class,int.class);
        enter.setAccessible(true);
        try (RustFpsBridge bridge = new RustFpsBridge(snapshot)) {
            field(RustFpsScene.class,"activeLevelSnapshot").set(fps,snapshot);
            field(RustFpsScene.class,"bridge").set(fps,bridge);
            if (args.length > 1 && args[1].equals("awareness")) {
                enter.invoke(fps,Dungeon.level,Dungeon.hero,seed(WaterOfAwareness.class));
                return;
            }
            health(fps,bridge,enter,false);
            health(fps,bridge,enter,true);
            int cell = seed(WaterOfAwareness.class);
            int secret = wellCell();
            Level.set(secret,Terrain.SECRET_DOOR);
            enter.invoke(fps,Dungeon.level,Dungeon.hero,cell);
            check(Dungeon.hero.buff(Awareness.class)!=null && Dungeon.level.map[secret]==Terrain.DOOR,
                    "awareness did not reveal hidden terrain");
            consumed(cell,WaterOfAwareness.class);

            Waterskin skin = new Waterskin();
            check(!skin.isFull(),"expected an empty waterskin");
            item(skin,WaterOfHealth.class);
            check(skin.isFull(),"waterskin was not filled");
            Ankh ankh = new Ankh();
            item(ankh,WaterOfHealth.class);
            check(ankh.isBlessed(),"ankh was not blessed");
            PotionOfHealing potion = new PotionOfHealing();
            check(!potion.isIdentified(),"expected an unknown potion");
            item(potion,WaterOfAwareness.class);
            check(potion.isIdentified(),"potion was not identified");
            System.out.println("PASS FPS healing, curse removal, awareness, secret door and three well item paths");
        }
    }
}
