// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.actors.blobs;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.levels.Level;
import com.shatteredpixel.shatteredpixeldungeon.levels.SewerLevel;
import com.watabou.noosa.Game;
import java.lang.reflect.Field;
import java.util.Arrays;
import java.util.Random;

public final class WebParityTest {
    private static final class CustomWeb extends Web {
        int calls;
        @Override public void onUpdateCellFlags(Level level, int cell) { calls++; }
    }

    public static void main(String[] args) throws Exception {
        Game.version = "test";
        Field enabled = Web.class.getDeclaredField("nativeAvailable");
        enabled.setAccessible(true);
        Random rng = new Random(0xCAB17);
        Level level = Dungeon.level = new SewerLevel();
        for (int test = 0; test < 1000; test++) {
            int w = 3 + rng.nextInt(60), h = 3 + rng.nextInt(60);
            level.setSize(w, h);
            Web a = new Web(), b = new Web();
            int x = rng.nextInt(w), y = rng.nextInt(h);
            a.area.set(x, y, x + 1 + rng.nextInt(w-x), y + 1 + rng.nextInt(h-y));
            b.area.set(a.area.left, a.area.top, a.area.right, a.area.bottom);
            a.volume = b.volume = 1;
            a.cur = new int[w*h];
            a.off = new int[w*h];
            for (int i = 0; i < w*h; i++) {
                a.cur[i] = test % 13 == 0 ? Integer.MAX_VALUE : rng.nextInt(6)-1;
                a.off[i] = rng.nextInt();
                level.solid[i] = rng.nextBoolean();
                level.flamable[i] = rng.nextBoolean();
            }
            b.cur = a.cur.clone();
            b.off = a.off.clone();
            boolean[] solid = level.solid.clone(), fire = level.flamable.clone();
            enabled.setBoolean(null, false);
            a.onBuildFlagMaps(level);
            a.evolve();
            boolean[] expectedSolid = level.solid, expectedFire = level.flamable;
            level.solid = solid;
            level.flamable = fire;
            enabled.setBoolean(null, true);
            b.onBuildFlagMaps(level);
            b.evolve();
            if (!enabled.getBoolean(null) || !Arrays.equals(expectedSolid, solid)
                    || !Arrays.equals(expectedFire, fire) || !Arrays.equals(a.off,b.off)
                    || !Arrays.equals(a.cur,b.cur) || a.volume != b.volume
                    || !a.cellsToFlagUpdate.equals(b.cellsToFlagUpdate)) {
                throw new AssertionError("web field " + test);
            }
        }
        Web live = new Web();
        StringBuilder calls = new StringBuilder();
        Dungeon.level = new SewerLevel() {
            @Override public void updateCellFlags(int cell) {
                if (live.cur[cell] != 0) throw new AssertionError("callback before swap");
                calls.append(cell).append(',');
            }
        };
        Dungeon.level.setSize(5, 5);
        live.cur = new int[25];
        live.off = new int[25];
        live.cur[6] = live.cur[11] = live.cur[7] = 1;
        live.cur[12] = 2;
        live.volume = 5;
        live.act();
        if (live.volume != 1 || live.cur[12] != 1 || !calls.toString().equals("6,11,7,")) {
            throw new AssertionError("first tick");
        }
        live.act();
        live.act();
        if (live.volume != 0 || !live.area.isEmpty() || !calls.toString().equals("6,11,7,12,")
                || !Arrays.equals(live.off, new int[25])) throw new AssertionError("cleanup");
        CustomWeb custom = new CustomWeb();
        custom.volume = 1;
        custom.cur = new int[level.length()];
        custom.onBuildFlagMaps(level);
        if (custom.calls != level.length()) throw new AssertionError("subclass hook lost");
        System.out.println("1000 web fields match Java flags, volume, decay and expiry order");
    }
}
