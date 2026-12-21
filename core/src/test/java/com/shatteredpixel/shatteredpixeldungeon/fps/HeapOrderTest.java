// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.fps;

import com.shatteredpixel.shatteredpixeldungeon.items.Heap;
import com.shatteredpixel.shatteredpixeldungeon.items.artifacts.DriedRose;
import com.shatteredpixel.shatteredpixeldungeon.items.keys.IronKey;
import com.shatteredpixel.shatteredpixeldungeon.levels.SewerLevel;
import com.watabou.noosa.Game;
import com.watabou.utils.SparseArray;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.Random;

public final class HeapOrderTest {
    private static long distance(int p, int origin) {
        long dx = p % 24 - origin % 24, dy = p / 24 - origin / 24;
        return dx*dx + dy*dy;
    }

    public static void main(String[] args) {
        Game.version = "test";
        SewerLevel level = new SewerLevel();
        level.setSize(24, 24);
        level.heaps = new SparseArray<>();
        Random rng = new Random(700);
        FpsLevelSnapshot.HeapBatch batch = new FpsLevelSnapshot.HeapBatch();
        for (int n = 0; n < 400; n++) {
            level.heaps.clear();
            int origin = rng.nextInt(level.length());
            boolean rose = n % 2 == 0;
            ArrayList<Heap> expected = new ArrayList<>();
            for (int i = 0; i < n % 200; i++) {
                Heap h = new Heap();
                h.pos = i % 19 == 0 ? 8 : i;
                h.hidden = rng.nextInt(10) == 0;
                if (i % 3 == 0) h.type = Heap.Type.CHEST;
                if (i % 5 == 0) h.items.add(new DriedRose.Petal());
                if (i % 7 == 0) h.items.add(new IronKey());
                level.heaps.put(i, h);
                if (!h.hidden && (h.type == Heap.Type.CHEST || !h.items.isEmpty())) expected.add(h);
            }
            expected.sort(Comparator.<Heap>comparingInt(
                    h -> rose && FpsLevelSnapshot.visibleRosePetal(h) != null ? 0 : 1)
                    .thenComparingLong(h -> distance(h.pos, origin)));
            batch.collect(level, origin, rose);
            if (batch.size() != expected.size()) throw new AssertionError("heap count " + n);
            for (int i = 0; i < Math.min(expected.size(), FpsLevelSnapshot.MAX_ITEMS); i++)
                if (batch.get(i) != expected.get(i)) throw new AssertionError("heap order " + n + "/" + i);
        }
        System.out.println("400 heap orders including overflow, misplaced heaps, petals and keys OK");
    }
}
