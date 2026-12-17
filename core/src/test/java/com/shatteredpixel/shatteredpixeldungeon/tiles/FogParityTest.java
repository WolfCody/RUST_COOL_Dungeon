// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.tiles;

import com.badlogic.gdx.Gdx;
import com.badlogic.gdx.graphics.GL20;
import com.badlogic.gdx.graphics.Pixmap;
import com.badlogic.gdx.utils.GdxNativesLoader;
import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.levels.SewerLevel;
import com.watabou.noosa.Game;
import java.lang.reflect.Proxy;
import java.util.Random;

public final class FogParityTest {
    public static void main(String[] args) throws Exception {
        GdxNativesLoader.load();
        Game.version = "test";
        Gdx.gl = (GL20) Proxy.newProxyInstance(GL20.class.getClassLoader(), new Class<?>[]{GL20.class},
                (proxy, method, values) -> method.getName().equals("glGenTexture") ? 1 : null);
        var move = FogOfWar.class.getDeclaredMethod("moveToUpdating");
        move.setAccessible(true);
        Random rng = new Random(741);
        int[] tiles = {-1, 4, 12, 16, 21, 22, 27, 0, 1, 5, 6, 10, 29, 31, 33};
        for (int w : new int[]{3, 7, 32, 57}) {
            int h = w+4;
            var level = Dungeon.level = new SewerLevel();
            level.setSize(w,h);
            level.discoverable = new boolean[w*h];
            var fog = new FogOfWar(w,h);
            Pixmap a = new Pixmap(2*w+5, 2*h+1, Pixmap.Format.RGBA8888);
            Pixmap b = new Pixmap(2*w+5, 2*h+1, Pixmap.Format.RGBA8888);
            try {
                for (int round=0; round<150; round++) {
                    for (int i=0; i<w*h; i++) {
                        level.map[i] = tiles[rng.nextInt(tiles.length)];
                        level.heroFOV[i] = rng.nextBoolean();
                        level.mapped[i] = rng.nextBoolean();
                        level.visited[i] = rng.nextBoolean();
                        level.discoverable[i] = rng.nextBoolean();
                    }
                    if (round%3==0) fog.updateFog();
                    else for (int k=0; k<9; k++) fog.updateFog(rng.nextInt(w*h),rng.nextInt(3));
                    move.invoke(fog);
                    int brightness = round%5-2;
                    fog.raster(a,level.heroFOV,level.visited,level.mapped,brightness,false);
                    if (!fog.raster(b,level.heroFOV,level.visited,level.mapped,brightness,true))
                        throw new AssertionError("native declined");
                    if (!a.getPixels().equals(b.getPixels())) throw new AssertionError("pixel mismatch "+w+"/"+round);
                }
            } finally { a.dispose(); b.dispose(); }
        }
        System.out.println("600 full and partial fog batches match Java RGBA bytes");
    }
}
