// SPDX-License-Identifier: GPL-3.0-or-later
import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.actors.*;
import com.shatteredpixel.shatteredpixeldungeon.actors.blobs.SmokeScreen;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.*;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.*;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.abilities.cleric.PowerOfMany;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.abilities.huntress.SpiritHawk;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.spells.DivineSense;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.*;
import com.shatteredpixel.shatteredpixeldungeon.items.Heap;
import com.shatteredpixel.shatteredpixeldungeon.items.artifacts.TalismanOfForesight;
import com.shatteredpixel.shatteredpixeldungeon.items.wands.WandOfWarding;
import com.shatteredpixel.shatteredpixeldungeon.levels.*;
import com.watabou.utils.SparseArray;
import java.lang.reflect.Method;
import java.util.*;

/** Run the actual Java rollback method and the JNI transaction against the same objects. */
public final class CampaignVisionTest {
    private static final Random rng = new Random(712);
    private static int comparisons;

    private static int cell(Level l) {
        return 1 + rng.nextInt(l.width()-2) + (1 + rng.nextInt(l.height()-2)) * l.width();
    }

    private static void compare(Method java, Level l, Char viewer) throws Exception {
        Hero h = Dungeon.hero;
        boolean[] legacy = new boolean[l.length()];
        boolean[] rust = new boolean[l.length()];
        Arrays.fill(rust, true);
        List<Heap> heaps = l.heaps.valueList();
        boolean[] initial = new boolean[heaps.size()], expected = initial.clone();
        for (int i = 0; i < heaps.size(); i++) initial[i] = heaps.get(i).seen;
        List<Mob> before = new ArrayList<>(h.mindVisionEnemies);
        java.invoke(l, viewer, legacy);
        List<Mob> enemies = new ArrayList<>(h.mindVisionEnemies);
        h.mindVisionEnemies.clear();
        h.mindVisionEnemies.addAll(before);
        for (int i = 0; i < heaps.size(); i++) {
            expected[i] = heaps.get(i).seen;
            heaps.get(i).seen = initial[i];
        }
        if (viewer == h) for (Mob m : l.mobs) if (m instanceof WandOfWarding.Ward) m.fieldOfView = null;
        if (!CampaignVision.update(l, viewer, rust)) throw new AssertionError("native path declined");
        if (!Arrays.equals(legacy, rust) || !enemies.equals(h.mindVisionEnemies)) {
            throw new AssertionError("FOV " + comparisons + " cell " + Arrays.mismatch(legacy, rust));
        }
        for (int i = 0; i < heaps.size(); i++) {
            if (expected[i] != heaps.get(i).seen) throw new AssertionError("heap " + i);
        }
        Arrays.fill(rust, false);
        l.updateFieldOfView(viewer, rust);
        if (!Arrays.equals(legacy, rust)) throw new AssertionError("Level FOV dispatch");
        comparisons++;
    }

    public static void main(String[] args) throws Exception {
        Method java = Level.class.getDeclaredMethod("updateFieldOfViewJava", Char.class, boolean[].class);
        java.setAccessible(true);
        com.watabou.noosa.Game.version = "test";
        Dungeon.depth = 3;
        for (int n = 0; n < 240; n++) {
            Actor.clear();
            Hero h = Dungeon.hero = new Hero();
            Level l = Dungeon.level = new SewerLevel();
            l.setSize(5 + rng.nextInt(49), 5 + rng.nextInt(38));
            l.mobs = new LinkedHashSet<>();
            l.heaps = new SparseArray<>();
            l.blobs = new HashMap<>();
            l.discoverable = new boolean[l.length()];
            SmokeScreen smoke = new SmokeScreen();
            smoke.cur = new int[l.length()];
            smoke.volume = n % 3 == 0 ? 0 : 100;
            l.blobs.put(SmokeScreen.class, smoke);
            for (int i = 0; i < l.length(); i++) {
                int[] tiles = {Terrain.EMPTY, Terrain.EMPTY, Terrain.WALL, Terrain.HIGH_GRASS, Terrain.FURROWED_GRASS};
                l.map[i] = tiles[rng.nextInt(tiles.length)];
                l.losBlocking[i] = l.map[i] != Terrain.EMPTY;
                l.discoverable[i] = rng.nextBoolean();
                smoke.cur[i] = rng.nextInt(5) == 0 ? 100000 : 0;
            }
            h.pos = n % 17 == 0 ? 0 : cell(l);
            h.viewDistance = n % 28;
            if (n % 2 == 0) h.subClass = HeroSubClass.WARDEN;
            if (n % 3 == 0) h.heroClass = HeroClass.CLERIC;
            h.talents.add(new LinkedHashMap<>());
            h.talents.get(0).put(Talent.FARSIGHT, n % 4);
            h.talents.get(0).put(Talent.EAGLE_EYE, n % 5);
            h.talents.get(0).put(Talent.HEIGHTENED_SENSES, 2);
            h.talents.get(0).put(Talent.DIVINE_SENSE, n % 3);
            if (n % 4 == 0) h.add(new Blindness());
            if (n % 7 == 0) h.add(new Shadows());
            if (n % 3 == 1) h.add(new Awareness());
            if (n % 19 == 0) h.add(new MagicalSight());
            if (n % 5 == 0) h.add(new DivineSense.DivineSenseTracker());
            if (n % 4 < 2) {
                MindVision mind = new MindVision();
                mind.distance = 1 + (n / 2) % 20;
                h.add(mind);
            }
            if (n % 13 == 0) h.HP = 0;
            for (int i = 0; i < 32; i++) {
                Mob m = i == 0 ? new SpiritHawk.HawkAlly() : i == 1 ? new WandOfWarding.Ward()
                        : i == 2 ? new GnollGeomancer() : i == 3 ? new YogFist.SoiledFist()
                        : i == 4 ? new Mimic() { public boolean stealthy() { return true; } }
                        : new Rat();
                m.pos = cell(l);
                m.viewDistance = rng.nextInt(27);
                if (i == 4) m.alignment = Char.Alignment.NEUTRAL;
                if (i == 5) m.add(new Blindness());
                if (i == 6) m.alignment = Char.Alignment.ALLY;
                if (i == 7) {
                    m.add(new PowerOfMany.PowerBuff());
                    m.add(new DivineSense.DivineSenseTracker());
                    Actor.add(m);
                    TalismanOfForesight.CharAwareness a = new TalismanOfForesight.CharAwareness();
                    a.charID = m.id();
                    h.add(a);
                }
                l.mobs.add(m);
                Heap heap = new Heap();
                heap.pos = cell(l);
                heap.seen = rng.nextInt(5) == 0;
                l.heaps.put(heap.pos, heap);
            }
            TalismanOfForesight.HeapAwareness heap = new TalismanOfForesight.HeapAwareness();
            heap.pos = cell(l);
            heap.depth = Dungeon.depth + n % 2;
            h.add(heap);
            RevealedArea area = new RevealedArea();
            area.depth = Dungeon.depth;
            area.branch = Dungeon.branch + n % 3;
            area.pos = cell(l);
            h.add(area);
            compare(java, l, h);
            int count = 0;
            for (Mob m : l.mobs) {
                compare(java, l, m);
                if (++count == 8) break;
            }
        }
        System.out.println("Campaign FOV, ordered mind vision and heap parity: " + comparisons);
    }
}
