// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.levels;

import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Rat;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Mob;
import com.watabou.utils.Bundle;
import com.watabou.utils.Random;
import com.shatteredpixel.shatteredpixeldungeon.utils.DungeonSeed;
import com.watabou.utils.Bundlable;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collection;
import java.util.GregorianCalendar;
import java.util.TimeZone;
import java.util.Calendar;
import com.shatteredpixel.shatteredpixeldungeon.utils.Holiday;

/** The old untyped accessors and typed reads must share a save format. */
public final class CampaignBundlesTest {
    public static class Entry implements Bundlable {
        int id;
        public Entry() {}
        Entry(int id) { this.id = id; }
        public void storeInBundle(Bundle out) { out.put("id", id); }
        public void restoreFromBundle(Bundle in) { id = in.getInt("id"); }
    }
    public static final class Special extends Entry {
        public Special() {}
        Special(int id) { super(id); }
    }
    public static final class Other implements Bundlable {
        public void storeInBundle(Bundle out) {}
        public void restoreFromBundle(Bundle in) {}
    }

    private static void check(boolean ok, String reason) {
        if (!ok) throw new AssertionError(reason);
    }

    private static void seedParity() {
        for (long seed : new long[]{0, 13, -1, Long.MIN_VALUE, Long.MAX_VALUE}) {
            Random.pushGenerator(seed);
            for (int step = 0; step < 150; step++) {
                check(DungeonSeed.forDepth(seed, step % 30, step / 30) == Random.Long(), "depth seed");
            }
            Random.popGenerator();
            Random.pushGenerator(seed);
            Random.Int(19);
            long expected;
            do {
                expected = Random.Long(DungeonSeed.TOTAL_SEEDS);
            } while (DungeonSeed.convertToCode(expected).matches(".*[AEIOU].*"));
            long tail = Random.Long();
            Random.popGenerator();
            Random.pushGenerator(seed);
            Random.Int(19);
            check(DungeonSeed.randomSeed() == expected && Random.Long() == tail, "seed RNG continuation");
            Random.popGenerator();
        }
        System.out.println("PASS 750 legacy floor seeds and campaign RNG continuation");
    }

    private static void calendarParity() {
        var c = new GregorianCalendar(TimeZone.getTimeZone("UTC"));
        c.clear();
        c.set(2019, Calendar.JANUARY, 1);
        var digest = new java.util.zip.CRC32();
        int days = 0;
        while (c.get(Calendar.YEAR) <= 2101) {
            digest.update(Holiday.getHolidayForDate(c).ordinal());
            c.add(Calendar.DAY_OF_YEAR, 1);
            days++;
        }
        // Original Holiday.java, including years outside the lunar table.
        check(days == 30315 && digest.getValue() == 489405941L, "legacy campaign calendar");
        System.out.println("PASS seasonal campaign events 2019-2101");
    }

    public static void main(String[] args) throws Exception {
        calendarParity();
        seedParity();
        Bundle.addAlias(Rat.class, "legacy.Rat");
        for (boolean compressed : new boolean[]{false, true}) {
            Bundle original = new Bundle();
            original.put("mob", Rat.class);
            original.put("old", "class legacy.Rat");
            original.put("sequence", new Class<?>[]{Entry.class, Special.class});
            original.put("contents", Arrays.asList(new Entry(3), new Other(), new Special(5), new Entry(3)));
            ByteArrayOutputStream bytes = new ByteArrayOutputStream();
            check(Bundle.write(original, bytes, compressed), "write");
            Bundle restored = Bundle.read(new ByteArrayInputStream(bytes.toByteArray()));
            check(restored.getClass("mob") == Rat.class, "original type");
            check(restored.getClass("mob", Mob.class) == Rat.class, "typed read");
            check(restored.getClass("old", Mob.class) == Rat.class, "alias");
            check(restored.getClass("absent", Mob.class) == null, "missing");
            check(restored.getClass("mob", Entry.class) == null, "wrong class");
            check(Arrays.equals(original.getClassArray("sequence"), restored.getClassArray("sequence")), "classes");
            Collection<Bundlable> all = restored.getCollection("contents");
            check(all.size() == 4 && all.toArray()[1] instanceof Other, "original collection");
            ArrayList<Entry> selected = restored.getCollection("contents", Entry.class);
            check(selected.size() == 3 && selected.get(0).id == 3 && selected.get(1).id == 5
                    && selected.get(1) instanceof Special && selected.get(2).id == 3, "order and duplicates");
            selected.clear();
            check(restored.getCollection("contents").size() == 4, "save mutated");
        }
        System.out.println("Campaign bundle aliases, class arrays and typed collections OK");
    }
}
