// SPDX-License-Identifier: GPL-3.0-or-later

import com.shatteredpixel.shatteredpixeldungeon.Challenges;
import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.GamesInProgress;
import com.shatteredpixel.shatteredpixeldungeon.actors.Actor;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.Hero;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.HeroClass;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.DwarfKing;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.DM300;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Pylon;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Tengu;
import com.shatteredpixel.shatteredpixeldungeon.actors.Char;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Goo;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Mob;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.YogDzewa;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.YogFist;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.shatteredpixel.shatteredpixeldungeon.items.KingsCrown;
import com.shatteredpixel.shatteredpixeldungeon.items.keys.WornKey;
import com.shatteredpixel.shatteredpixeldungeon.levels.CityBossLevel;
import com.shatteredpixel.shatteredpixeldungeon.levels.CavesBossLevel;
import com.shatteredpixel.shatteredpixeldungeon.levels.PrisonBossLevel;
import com.shatteredpixel.shatteredpixeldungeon.levels.Level;
import com.shatteredpixel.shatteredpixeldungeon.levels.Terrain;
import com.shatteredpixel.shatteredpixeldungeon.scenes.RustFpsScene;
import com.shatteredpixel.shatteredpixeldungeon.ui.BossHealthBar;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;
import com.watabou.noosa.Game;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.util.ArrayList;

public final class FpsBossRosterTest {
    private static void check(boolean value, String message) {
        if (!value) throw new AssertionError(message);
    }

    private static Field field(Class<?> type, String name) throws Exception {
        Field f = type.getDeclaredField(name);
        f.setAccessible(true);
        return f;
    }

    private static Method method(String name, Class<?>... types) throws Exception {
        Method m = RustFpsScene.class.getDeclaredMethod(name, types);
        m.setAccessible(true);
        return m;
    }

    private static void newFloor(int depth, boolean challenge) throws Exception {
        field(BossHealthBar.class, "boss").set(null, null);
        GamesInProgress.curSlot = 1;
        GamesInProgress.selectedClass = HeroClass.ROGUE;
        Dungeon.seed = 131621L;
        Dungeon.init();
        Dungeon.challenges = challenge ? Challenges.STRONGER_BOSSES : 0;
        Dungeon.depth = depth;
        Dungeon.level = Dungeon.newLevel();
        Dungeon.hero.pos = Dungeon.level.entrance();
        Dungeon.hero.HP = Dungeon.hero.HT = 1000;
        Dungeon.hero.viewDistance = 10;
        Actor.init();
        Dungeon.observe();
    }

    private static <T extends Mob> T mob(Class<T> type) {
        for (Mob m : Dungeon.level.mobs) if (type.isInstance(m)) return type.cast(m);
        return null;
    }

    private static final class Fixture implements AutoCloseable {
        final RustFpsScene fps = new RustFpsScene();
        final FpsLevelSnapshot snapshot = FpsLevelSnapshot.captureCurrentFloor();
        final RustFpsBridge bridge = new RustFpsBridge(snapshot);
        final Method sync = method("syncCampaignChangesToRust", float.class, float.class);
        final Method mirror = method("syncRustActorsToCampaign", float[].class);
        final Method entry = method("applyCampaignCellEntry", Level.class, Hero.class, int.class);
        final Method tick = method("tickCampaignBoss", float.class);

        Fixture() throws Exception {
            field(Game.class, "scene").set(Game.instance, fps);
            field(RustFpsScene.class, "activeCampaignScene").set(null, fps);
            field(RustFpsScene.class, "activeLevelSnapshot").set(fps, snapshot);
            field(RustFpsScene.class, "bridge").set(fps, bridge);
            sync();
        }

        void sync() throws Exception {
            int pos = Dungeon.hero.pos;
            sync.invoke(fps, pos % snapshot.width + 0.5f, pos / snapshot.width + 0.5f);
        }

        int slot(Mob mob) {
            for (int i = 0; i < snapshot.enemyRefs.length; i++) {
                if (snapshot.enemyRefs[i] == mob) {
                    return RustFpsBridge.ENEMY_DATA_START + i * RustFpsBridge.ENEMY_DATA_STRIDE;
                }
            }
            throw new AssertionError("missing Rust actor: " + mob);
        }

        void nativeHp(Mob mob, int hp) throws Exception {
            int slot = slot(mob);
            float[] state = bridge.state().clone();
            check(state[slot + 3] == 1, "native actor is not alive");
            state[slot + 2] = hp;
            state[slot + 3] = hp > 0 ? 1f : 0f;
            mirror.invoke(fps, (Object)state);
            sync();
        }

        void enter(int pos) throws Exception {
            entry.invoke(fps, Dungeon.level, Dungeon.hero, pos);
            sync();
        }

        void advanceSecond() throws Exception {
            for (int i = 0; i < 10; i++) {
                if ((boolean)tick.invoke(fps, .1f)) sync();
            }
        }

        @Override
        public void close() {
            bridge.close();
        }
    }

    private static void city(boolean challenge) throws Exception {
        newFloor(20, challenge);
        Level level = Dungeon.level;
        try (Fixture f = new Fixture()) {
            check(mob(DwarfKing.class) == null, "premature King spawn");
            check(f.bridge.waygate() == -1, "gate before fight");
            int bottom = field(CityBossLevel.class,"bottomDoor").getInt(null);
            f.enter(bottom - level.width());
            DwarfKing king = mob(DwarfKing.class);
            check(level.solid[CityBossLevel.throne] && !f.snapshot.solid[CityBossLevel.throne],
                    "3D throne projection changed legacy collision or hid the boss");
            check(king != null && Dungeon.level.locked && Actor.findChar(king.pos) == king,
                    "moving into the arena did not register the King");
            check(f.bridge.state()[f.slot(king) + 2] == king.HT, "King spawned with wrong Rust HP");
            f.nativeHp(king, 0);
            check(king.fpsOnThrone() && king.pos == CityBossLevel.throne && king.shielding() == king.HT,
                    "first hit skipped the shield phase");
            f.nativeHp(king, 0);
            check(king.fpsOnThrone() && king.shielding() == king.HT, "damage bypassed shield");
            int summoningLimit = challenge ? 18 : 12;
            int killed = 0;
            int maxSummonsMade = 0;
            Field summonsMade = field(DwarfKing.class, "summonsMade");
            for (int sec = 0; sec < 100 && king.fpsOnThrone(); sec++) {
                f.advanceSecond();
                maxSummonsMade = Math.max(maxSummonsMade, summonsMade.getInt(king));
                for (Mob m : new ArrayList<>(level.mobs)) {
                    if (m != king && m.buff(DwarfKing.KingDamager.class) != null && m.isAlive()) {
                        f.nativeHp(m, 0);
                        if (m.buff(DwarfKing.KingDamager.class) == null) killed++;
                    }
                }
            }
            check(!king.fpsOnThrone() && king.shielding() == 0
                            && maxSummonsMade == summoningLimit && killed > 0,
                    "wrong summon schedule or phase stuck: " + maxSummonsMade + "/" + summoningLimit);
            f.nativeHp(king, 0);
            check(king.isAlive(), "damage should defer before killing enraged King");
            for (int sec = 0; sec < 22 && king.isAlive(); sec++) {
                // Keep adding confirmed hits while time passes.
                f.nativeHp(king, 0);
                f.advanceSecond();
            }
            check(!king.isAlive() && !level.locked && level.map[bottom] == Terrain.DOOR,
                    "final phase failed to reopen arena");
            check(f.bridge.waygate() == 0,"King gate");
            boolean crown = false;
            for (com.shatteredpixel.shatteredpixeldungeon.items.Heap heap : level.heaps.valueList()) {
                for (com.shatteredpixel.shatteredpixeldungeon.items.Item item : heap.items) {
                    crown |= item instanceof KingsCrown;
                }
            }
            check(crown, "King's original reward missing");
            System.out.println("PASS native King spawn, " + maxSummonsMade + " scheduled shield summons, deferred phase, crown and unlocked stairs");
        }
    }

    private static void halls() throws Exception {
        newFloor(25, false);
        Level level = Dungeon.level;
        try (Fixture f = new Fixture()) {
            int entry = -1;
            for (int i = 0; i < level.length(); i++) {
                if (level.passable[i] && level.distance(i, level.entrance()) == 2) {
                    entry = i;
                    break;
                }
            }
            check(entry >= 0, "missing Halls entrance fixture");
            f.enter(entry);
            YogDzewa yog = mob(YogDzewa.class);
            check(yog != null && f.bridge.state()[f.slot(yog) + 2] == yog.HT, "Yog missing in native state");
            f.nativeHp(yog, 0);
            check(yog.HP == yog.HT, "unseen Yog was damaged");
            f.enter(yog.pos + 2 * level.width());
            f.advanceSecond();
            check(yog.fpsCanTakeDamage(), "Yog didn't wake up");
            for (int gate : new int[]{700, 400, 100}) {
                f.nativeHp(yog, 0);
                YogFist fist = mob(YogFist.class);
                check(fist != null && f.bridge.state()[f.slot(fist) + 2] == fist.HP,
                        "phase fist didn't appear in Rust");
                check(yog.HP == gate && !yog.fpsCanTakeDamage(), "Yog skipped a phase gate: " + gate);
                f.nativeHp(yog, 0);
                check(yog.HP == gate, "native hits bypassed a live fist");
                for (int i = 0; i < 12 && level.mobs.contains(fist); i++) {
                    int away = -1;
                    for (int cell = 0; cell < level.length(); cell++) {
                        if (level.insideMap(cell) && level.passable[cell] && !level.avoid[cell]
                                && level.distance(yog.pos, cell) > 5 && Actor.findChar(cell) == null) {
                            away = cell;
                            break;
                        }
                    }
                    check(away >= 0, "no clear cell to draw fist out");
                    fist.pos = away;
                    f.sync();
                    f.nativeHp(fist, 0);
                    f.advanceSecond();
                }
                check(!level.mobs.contains(fist) && yog.fpsCanTakeDamage(),
                        "fist still locks phase after death: " + gate);
            }
            f.nativeHp(yog, 0);
            check(!level.locked && level.map[level.exit()] == Terrain.EXIT && !level.mobs.contains(yog),
                    "Yog death did not open the exit");
            System.out.println("PASS native Yog spawn, all three phases and exit");
        }
    }

    private static void sewer() throws Exception {
        newFloor(5, false);
        Level level = Dungeon.level;
        try (Fixture f = new Fixture()) {
            Goo goo = mob(Goo.class);
            check(goo != null, "Goo missing");
            f.nativeHp(goo, goo.HT / 2);
            check(level.locked && BossHealthBar.isBleeding(), "Goo didn't seal or enrage");
            f.nativeHp(goo, 0);
            check(!level.locked && level.map[level.entrance()] == Terrain.ENTRANCE, "Goo left arena sealed");
            check(f.bridge.waygate() == 0, "Goo gate");
            com.shatteredpixel.shatteredpixeldungeon.Statistics.amuletObtained = true;
            check(f.bridge.waygate() == -1,"Amulet seals gate");
            com.shatteredpixel.shatteredpixeldungeon.Statistics.amuletObtained = false;
            boolean key = false;
            for (com.shatteredpixel.shatteredpixeldungeon.items.Heap heap : level.heaps.valueList()) {
                for (com.shatteredpixel.shatteredpixeldungeon.items.Item item : heap.items) {
                    key |= item instanceof WornKey;
                }
            }
            check(key, "Goo didn't drop its original key");
            System.out.println("PASS native Goo enrage, death and key");
        }
        Dungeon.hero.fpsReturnGate = 5;
        Dungeon.hero.fpsTraining = 5;
        com.watabou.utils.Bundle save = new com.watabou.utils.Bundle();
        Dungeon.hero.storeInBundle(save);
        Hero restored = new Hero();
        restored.restoreFromBundle(save);
        check(restored.fpsReturnGate == 5 && restored.fpsTraining == 5, "lost training or return gate");
        Dungeon.depth = 0;
        Dungeon.level = Dungeon.newLevel();
        Dungeon.hero.pos = Dungeon.level.exit();
        Actor.init();
        try (Fixture f = new Fixture()) {
            check(f.bridge.waygate() == 5, "missing city link");
            check(RustFpsBridge.nativeGateFx(12.5f, 17.5f, 0, 3, new float[1024*7]) > 0, "gate mesh");
            System.out.println("PASS city gate, seal and hero save");
        }
    }

    private static void prison() throws Exception {
        newFloor(10, false);
        PrisonBossLevel level = (PrisonBossLevel) Dungeon.level;
        try (Fixture f = new Fixture()) {
            Tengu tengu = level.fpsTengu();
            check(f.bridge.state()[f.slot(tengu) + 3] == 0, "premature Tengu");
            level.progress();
            f.sync();
            check(level.state() == PrisonBossLevel.State.FIGHT_START, "first Tengu phase missing");
            f.nativeHp(tengu, 0);
            check(level.state() == PrisonBossLevel.State.FIGHT_PAUSE, "Tengu skipped intermission");
            level.progress();
            f.sync();
            check(level.state() == PrisonBossLevel.State.FIGHT_ARENA, "Tengu did not return for phase two");
            f.nativeHp(tengu, 0);
            check(level.state() == PrisonBossLevel.State.WON && !level.locked, "Tengu did not open exit");
            check(f.bridge.waygate() == 0, "Tengu gate");
            System.out.println("PASS native Tengu both phases and exit");
        }
    }

    private static void caves() throws Exception {
        newFloor(15, false);
        CavesBossLevel level = (CavesBossLevel) Dungeon.level;
        try (Fixture f = new Fixture()) {
            DM300 boss = level.fpsBoss();
            check(f.bridge.state()[f.slot(boss) + 3] == 0, "premature DM-300");
            f.enter(CavesBossLevel.pylonPositions[0] + level.width());
            check(level.locked && level.mobs.contains(boss), "DM-300 did not start");
            for (int i = 0; i < 2; i++) {
                f.nativeHp(boss, 0);
                check(boss.isSupercharged() && boss.HP > 0, "boss skipped a pylon phase");
                f.nativeHp(boss, 0);
                check(boss.isSupercharged() && boss.HP > 0, "boss wasn't invulnerable");
                Pylon active = null;
                for (Mob m : level.mobs) {
                    if (m instanceof Pylon && m.alignment == Char.Alignment.ENEMY) active = (Pylon) m;
                }
                check(active != null, "no active pylon");
                f.nativeHp(active, 0);
                check(!boss.isSupercharged(), "dead pylon didn't remove invulnerability");
            }
            f.nativeHp(boss, 0);
            check(!level.locked && !level.mobs.contains(boss), "DM-300 victory didn't open exit");
            check(f.bridge.waygate() == 0,"DM gate");
            System.out.println("PASS native DM-300 both pylons and exit");
        }
    }

    public static void main(String[] args) throws Exception {
        Method boot = FpsYogEncounterTest.class.getDeclaredMethod("boot", String.class);
        boot.setAccessible(true);
        boot.invoke(null, args[0]);
        sewer();
        prison();
        caves();
        city(false);
        city(true);
        halls();
    }
}
