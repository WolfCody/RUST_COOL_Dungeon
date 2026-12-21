// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.fps;

import com.shatteredpixel.shatteredpixeldungeon.utils.RustLibrary;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.Random;

public final class FloorEntryTest {
    public static void main(String[] args) {
        RustLibrary.ensureLoaded();
        Random random = new Random(731);
        for (int test = 0; test < 2000; test++) {
            int w = 1 + random.nextInt(32), h = 1 + random.nextInt(32);
            boolean[] solid = new boolean[w*h];
            for (int i = 0; i < solid.length; i++) solid[i] = test % 11 == 0 || random.nextInt(5) != 0;
            int hero = random.nextInt(w*h+4)-2, entrance = random.nextInt(w*h+2)-1;
            int requested = hero >= 0 && hero < solid.length ? hero : entrance;
            int result = nearestWalkableCell(requested, w, h, solid);
            final int spawn = result < 0 ? nearestWalkableCell(hero, w, h, solid) : result;
            int[] pos = new int[test%75];
            ArrayList<Integer> expected = new ArrayList<>();
            for (int i = 0; i < pos.length; i++) {
                pos[i] = random.nextInt(solid.length+4)-2;
                if (pos[i] >= 0 && pos[i] < solid.length && !solid[pos[i]]) expected.add(i);
            }
            expected.sort(Comparator.comparingLong(i -> distanceSquared(
                    pos[i]%w, pos[i]/w, spawn%w, spawn/w)));
            int actual = FpsLevelSnapshot.nativeFloorEntry(w, hero, entrance, solid, pos, pos.length);
            if (actual != spawn) throw new AssertionError("entry " + test);
            if (actual >= 0) for (int i = 0; i < pos.length; i++) {
                if (pos[i] != (i < expected.size() ? expected.get(i) : -1))
                    throw new AssertionError("actor order " + test);
            }
        }
        System.out.println("2000 campaign spawn and actor order checks OK");
    }

    private static int nearestWalkableCell(int origin, int width, int height, boolean[] solid) {
        if (origin >= 0 && origin < solid.length && !solid[origin]) {
            return origin;
        }

        int originX = Math.max(0, Math.min(width - 1, origin % width));
        int originY = Math.max(0, Math.min(height - 1, origin / width));
        int bestCell = -1;
        long bestDistance = Long.MAX_VALUE;
        int maxRadius = Math.max(width, height);
        for (int radius = 1; radius < maxRadius; radius++) {
            int minX = Math.max(0, originX - radius);
            int maxX = Math.min(width - 1, originX + radius);
            int minY = Math.max(0, originY - radius);
            int maxY = Math.min(height - 1, originY + radius);
            for (int y = minY; y <= maxY; y++) {
                for (int x = minX; x <= maxX; x++) {
                    int cell = y * width + x;
                    if (solid[cell]) {
                        continue;
                    }
                    long distance = distanceSquared(x, y, originX, originY);
                    if (distance < bestDistance) {
                        bestDistance = distance;
                        bestCell = cell;
                    }
                }
            }
            if (bestCell >= 0) {
                return bestCell;
            }
        }
        return bestCell;
    }

    private static long distanceSquared(int x1, int y1, int x2, int y2) {
        long dx = x1 - x2;
        long dy = y1 - y2;
        return dx * dx + dy * dy;
    }
}
