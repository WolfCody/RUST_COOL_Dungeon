import com.badlogic.gdx.Application;
import com.badlogic.gdx.Files;
import com.badlogic.gdx.Gdx;
import com.badlogic.gdx.backends.headless.HeadlessFiles;
import com.badlogic.gdx.backends.headless.HeadlessPreferences;
import com.badlogic.gdx.files.FileHandle;
import com.badlogic.gdx.utils.GdxNativesLoader;
import com.shatteredpixel.shatteredpixeldungeon.Challenges;
import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;
import com.shatteredpixel.shatteredpixeldungeon.GamesInProgress;
import com.shatteredpixel.shatteredpixeldungeon.Statistics;
import com.shatteredpixel.shatteredpixeldungeon.actors.Actor;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.HeroClass;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Mob;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.YogDzewa;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.YogFist;
import com.shatteredpixel.shatteredpixeldungeon.levels.HallsBossLevel;
import com.shatteredpixel.shatteredpixeldungeon.levels.Terrain;
import com.watabou.noosa.Game;
import com.watabou.noosa.audio.Music;
import com.watabou.noosa.audio.Sample;
import com.watabou.utils.FileUtils;
import com.watabou.utils.GameSettings;
import com.watabou.utils.PathFinder;
import java.lang.reflect.Proxy;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashSet;

public final class FpsYogEncounterTest {
    private static void check(boolean ok, String failure) {
        if (!ok) throw new AssertionError(failure);
    }

    private static void boot(String dir) {
        Path data = Path.of(dir).toAbsolutePath();
        GdxNativesLoader.load();
        Files files = new HeadlessFiles();
        Gdx.files = (Files) Proxy.newProxyInstance(FpsYogEncounterTest.class.getClassLoader(),
                new Class<?>[]{Files.class}, (proxy, method, args) ->
                method.getName().equals("internal")
                        ? new FileHandle("core/src/main/assets/" + args[0])
                        : method.invoke(files, args));
        HeadlessPreferences prefs = new HeadlessPreferences(
                new FileHandle(data.resolve("prefs").toFile()));
        Gdx.app = (Application) Proxy.newProxyInstance(FpsYogEncounterTest.class.getClassLoader(),
                new Class<?>[]{Application.class}, (proxy, method, args) -> {
                    switch (method.getName()) {
                        case "getType": return Application.ApplicationType.HeadlessDesktop;
                        case "getPreferences": return prefs;
                        case "getFiles": return Gdx.files;
                        case "getVersion": return 0;
                        case "getJavaHeap":
                        case "getNativeHeap": return 0L;
                        default: return null;
                    }
                });
        GameSettings.set(prefs);
        new Game(null, null);
        Game.version = "4.0.3-INDEV";
        Game.versionCode = 934;
        Sample.INSTANCE.enable(false);
        Music.INSTANCE.enable(false);
        FileUtils.setDefaultFileProperties(Files.FileType.Absolute, data + "/");
    }

    private static int awayFromYog(HallsBossLevel level, YogDzewa yog) {
        for (int i = 0; i < level.length(); i++) {
            if (level.insideMap(i) && level.passable[i] && !level.avoid[i]
                    && level.distance(i, yog.pos) > 5 && Actor.findChar(i) == null) return i;
        }
        throw new AssertionError("no clear cell away from Yog");
    }

    private static void defeatFist(HallsBossLevel level, YogDzewa yog, YogFist fist) {
        fist.damage(5000, Dungeon.hero);
        check(level.mobs.contains(fist) && fist.HP == fist.HT, "fist vulnerable near Yog");
        fist.pos = awayFromYog(level, yog);
        for (int i = 0; i < 12 && level.mobs.contains(fist); i++) {
            fist.damage(5000, Dungeon.hero);
            fist.actEffectsForFps();
        }
        check(!level.mobs.contains(fist), "fist could not be defeated: " + fist.getClass());
    }

    private static void encounter(boolean challenge) {
        GamesInProgress.curSlot = challenge ? 2 : 1;
        GamesInProgress.selectedClass = HeroClass.ROGUE;
        Dungeon.seed = 131621L;
        Dungeon.init();
        Dungeon.challenges = challenge ? Challenges.STRONGER_BOSSES : 0;
        Dungeon.depth = 25;
        HallsBossLevel level = (HallsBossLevel) Dungeon.newLevel();
        Dungeon.level = level;
        Dungeon.hero.pos = level.entrance();
        Dungeon.hero.HP = Dungeon.hero.HT = 1000;
        Dungeon.hero.viewDistance = 8;
        Actor.init();
        int secondStep = -1;
        for (int i = 0; i < level.length(); i++) {
            int distance = level.distance(i, level.entrance());
            if (level.passable[i] && distance == 2
                    && PathFinder.getStep(level.entrance(), i, level.passable) != -1) {
                secondStep = i;
                break;
            }
        }
        check(secondStep >= 0, "no arena entrance cell");
        check(level.mobs.isEmpty() && !level.locked, "boss should spawn on entry only");
        Dungeon.hero.pos = secondStep;
        level.occupyCell(Dungeon.hero);
        check(level.locked && level.map[level.entrance()] != Terrain.ENTRANCE, "entry not sealed");
        YogDzewa yog = null;
        for (Mob mob : level.mobs) if (mob instanceof YogDzewa) yog = (YogDzewa) mob;
        check(yog != null && yog.sprite == null && !yog.fpsCanTakeDamage(), "inactive Yog missing");
        level.occupyCell(Dungeon.hero);
        check(level.mobs.size() == 1, "reentering the cell spawned a second Yog");

        Dungeon.hero.pos = yog.pos + 2 * level.width();
        Dungeon.observe();
        for (int i = 0; i < 20 && yog.fpsTargetedCells().length == 0; i++) {
            yog.actForFps();
        }
        check(yog.fpsCanTakeDamage(), "Yog did not activate when seen");
        check(Arrays.stream(yog.fpsTargetedCells()).anyMatch(cell -> cell == Dungeon.hero.pos),
                "beam did not telegraph hero cell");
        int preBeam = Dungeon.hero.HP;
        yog.actForFps();
        check(Dungeon.hero.HP < preBeam && yog.fpsTargetedCells().length == 0,
                "telegraphed beam failed to resolve");

        for (int i = 0; i < 20 && yog.fpsTargetedCells().length == 0; i++) yog.actForFps();
        int[] footprint = yog.fpsTargetedCells();
        check(footprint.length > 0, "second beam never queued");
        for (int cell = 0; cell < level.length(); cell++) {
            if (level.insideMap(cell) && level.passable[cell]
                    && level.distance(cell, Dungeon.hero.pos) == 1
                    && Arrays.binarySearch(footprint, cell) < 0) {
                Dungeon.hero.pos = cell;
                break;
            }
        }
        check(Arrays.binarySearch(footprint, Dungeon.hero.pos) < 0, "fixture lacks a dodge cell");
        int beforeDodge = Dungeon.hero.HP;
        yog.actForFps();
        check(Dungeon.hero.HP == beforeDodge, "beam followed the hero instead of using stored aim");

        HashSet<Class<?>> fistsSeen = new HashSet<>();
        int[] gates = {700, 400, 100};
        for (int gate : gates) {
            yog.damage(5000, Dungeon.hero);
            check(yog.HP == gate && !yog.fpsCanTakeDamage(), "missing phase gate at " + gate);
            yog.damage(5000, Dungeon.hero);
            check(yog.HP == gate, "damage bypassed active fist(s)");
            ArrayList<YogFist> fists = new ArrayList<>();
            for (Mob mob : level.mobs) if (mob instanceof YogFist) fists.add((YogFist) mob);
            check(fists.size() == (challenge ? 2 : 1), "wrong fist count");
            for (YogFist fist : fists) {
                check(fist.sprite == null, "unexpected 2D fist");
                check(fistsSeen.add(fist.getClass()), "duplicate fist");
                defeatFist(level, yog, fist);
                if (fist != fists.get(fists.size()-1)) {
                    check(!yog.fpsCanTakeDamage(), "first of paired fists unlocked Yog");
                }
            }
            check(yog.fpsCanTakeDamage(), "Yog stayed invulnerable after all fists fell");
        }

        yog.damage(5000, Dungeon.hero);
        check(!yog.isAlive() && !level.mobs.contains(yog), "Yog not defeated");
        check(!level.locked && level.map[level.entrance()] == Terrain.ENTRANCE
                && level.map[level.exit()] == Terrain.EXIT, "Yog death did not open both stairs");
        check(Statistics.bossScores[4] > 0, "original kill score missing");
        int position = Dungeon.hero.pos;
        try (RustFpsBridge bridge = new RustFpsBridge(FpsLevelSnapshot.captureCurrentFloor())) {
            check(bridge.score() == 8, "Yog music");
            check(bridge.advanceYogGate(-1, .1f) == 0, "gate outside map");
            boolean pulling = false;
            int status = 0;
            for (int frame = 0; frame < 205; frame++) {
                status = bridge.advanceYogGate(yog.pos, 1f/60f);
                if (status == 2) break;
                float[] pose = bridge.yogGateFrame();
                check(status == 1 && pose != null && pose.length == 9, "missing eye camera");
                for (float v : pose) check(Float.isFinite(v), "invalid gate pose");
                if (pose[6] > .5f) pulling = true;
            }
            check(status == 2 && pulling && position == Dungeon.hero.pos && !level.locked,
                    "gate should finish without moving the saved hero");
        }
        System.out.println("PASS Halls entry, beam, all three Yog gates and exit"
                + (challenge ? " with six challenge fists" : " with three normal fists"));
    }

    public static void main(String[] args) {
        boot(args[0]);
        encounter(false);
        encounter(true);
    }
}
