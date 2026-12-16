// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.levels;

import com.shatteredpixel.shatteredpixeldungeon.actors.blobs.Blob;
import com.shatteredpixel.shatteredpixeldungeon.actors.blobs.Web;
import com.watabou.noosa.Game;

import java.lang.reflect.Field;
import java.util.Arrays;
import java.util.LinkedHashMap;
import java.util.Random;

/** Java rollback vs production JNI using real terrain flags, blob hooks and level subclasses. */
public final class TerrainMasksTest {
    private static final Random random = new Random(0xCAB1E);
    private static int comparisons;

    private static final class Probe extends Blob {
        int builds, edits;
        @Override public void onBuildFlagMaps(Level l) {
            builds++;
            l.passable[0] = true;
            l.solid[0] = false;
            Arrays.fill(l.flamable, false);
        }
        @Override public void onUpdateCellFlags(Level l, int cell) {
            edits++;
            l.avoid[cell] = l.flamable[cell];
        }
    }

    private static Level create(int type, int w, int h, int[] map, int[] webs) {
        Level l = type == 0 ? new PrisonLevel() : type == 1 ? new SewerLevel() : new LastLevel();
        l.setSize(w, h);
        l.map = map.clone();
        l.blobs = new LinkedHashMap<>();
        Web web = new Web();
        web.volume = 1;
        web.cur = webs;
        l.blobs.put(Web.class, web);
        l.blobs.put(Probe.class, new Probe());
        l.visited[w + 1] = true;
        return l;
    }

    private static boolean[][] masks(Level l) {
        return new boolean[][]{l.passable, l.losBlocking, l.flamable, l.secret, l.solid,
                l.avoid, l.water, l.pit, l.openSpace, l.discoverable, l.visited};
    }

    private static void compare(Level java, Level rust) {
        boolean[][] a = masks(java), b = masks(rust);
        for (int i = 0; i < a.length; i++) {
            int cell = Arrays.mismatch(a[i], b[i]);
            if (cell != -1) throw new AssertionError("case " + comparisons + " layer " + i + " cell " + cell);
        }
        Probe old = (Probe) java.blobs.get(Probe.class);
        Probe current = (Probe) rust.blobs.get(Probe.class);
        if (old.builds != 1 || current.builds != 1 || old.edits != current.edits) {
            throw new AssertionError("blob callbacks");
        }
        comparisons++;
    }

    private static void require(boolean ok) {
        if (!ok) throw new AssertionError("JNI declined valid input");
    }

    public static void main(String[] args) throws Exception {
        Game.version = "test";
        Field enabled = TerrainMasks.class.getDeclaredField("available");
        enabled.setAccessible(true);
        for (int n = 0; n < 180; n++) {
            int type = n % 3;
            int w = type == 2 ? 16 : 3 + random.nextInt(51);
            int h = type == 2 ? 64 : 3 + random.nextInt(44);
            int[] map = new int[w*h], webs = new int[w*h];
            for (int i = 0; i < map.length; i++) {
                map[i] = n < 3 ? i % 256 : random.nextInt(40);
                webs[i] = random.nextInt(6) == 0 ? 1 : 0;
            }
            Level java = create(type,w,h,map,webs), rust = create(type,w,h,map,webs);
            enabled.setBoolean(null, false);
            java.buildFlagMaps();
            java.cleanWalls();
            enabled.setBoolean(null, true);
            if (n % 2 == 0) {
                rust.buildFlagMaps();
                rust.cleanWalls();
                require(enabled.getBoolean(null));
            } else {
                require(TerrainMasks.decode(rust));
                for (Blob blob : rust.blobs.values()) blob.onBuildFlagMaps(rust);
                require(TerrainMasks.finish(rust, type == 2 ? 10 : 0));
                rust.discoverable = new boolean[map.length];
                require(TerrainMasks.discover(rust, type == 2 ? 10 : 0));
            }
            compare(java, rust);

            for (int edit = 0; edit < 96; edit++) {
                int cell = edit == 0 ? 0 : edit == 1 ? w-1 : edit == 2 ? w*h-1 :
                        edit == 3 ? w*(h-1) : random.nextInt(map.length);
                java.map[cell] = rust.map[cell] = random.nextInt(40);
                enabled.setBoolean(null, false);
                java.updateCellFlags(cell);
                enabled.setBoolean(null, true);
                rust.updateCellFlags(cell);
                require(enabled.getBoolean(null));
                compare(java, rust);
            }
        }
        System.out.println("Terrain masks, discovery and blob ordering: " + comparisons + " comparisons");
    }
}
