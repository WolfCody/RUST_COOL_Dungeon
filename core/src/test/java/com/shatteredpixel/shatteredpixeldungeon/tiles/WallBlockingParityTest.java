// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.tiles;

import com.badlogic.gdx.Gdx;
import com.badlogic.gdx.graphics.GL20;
import com.badlogic.gdx.utils.GdxNativesLoader;
import com.shatteredpixel.shatteredpixeldungeon.Assets;
import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.levels.*;
import com.watabou.gltextures.TextureCache;
import com.watabou.noosa.Game;
import com.watabou.noosa.Tilemap;
import com.watabou.utils.Rect;
import java.lang.reflect.Field;
import java.lang.reflect.Proxy;
import java.util.Arrays;
import java.util.Random;

public final class WallBlockingParityTest {
    public static void main(String[] args) throws Exception {
        GdxNativesLoader.load();
        Game.version = "test";
        Gdx.gl = (GL20) Proxy.newProxyInstance(GL20.class.getClassLoader(), new Class<?>[]{GL20.class},
                (proxy, method, values) -> method.getName().equals("glGenTexture") ? 1 : null);
        TextureCache.create(Assets.Environment.WALL_BLOCKING,64,16);
        Field enabled = WallBlockingTilemap.class.getDeclaredField("nativeAvailable");
        Field data = Tilemap.class.getDeclaredField("data");
        Field updated = Tilemap.class.getDeclaredField("updated");
        enabled.setAccessible(true);
        data.setAccessible(true);
        updated.setAccessible(true);
        Random r = new Random(1978);
        int[] tiles = {-1,4,12,16,21,22,27,1,0,6,9,31,29};
        for (Level level : new Level[]{new SewerLevel(),new MiningLevel(),new HallsBossLevel()}) {
            Dungeon.level = level;
            for (int w : new int[]{4,9,36}) {
                int h = w+4, n = w*h;
                level.setSize(w,h);
                level.discoverable = new boolean[n];
                enabled.setBoolean(null,false);
                WallBlockingTilemap a = new WallBlockingTilemap();
                enabled.setBoolean(null,true);
                WallBlockingTilemap b = new WallBlockingTilemap();
                Rect ar = (Rect) updated.get(a), br = (Rect) updated.get(b);
                for (int round=0; round<300; round++) {
                    for (int i=0; i<n; i++) {
                        level.map[i] = i%w==0 || i%w==w-1 || i<w || i>=n-w ? Terrain.WALL : tiles[r.nextInt(tiles.length)];
                        level.mapped[i] = r.nextInt(6)==0;
                        level.visited[i] = r.nextInt(3)==0;
                        level.discoverable[i] = r.nextInt(6)!=0;
                    }
                    int cell = w+1+r.nextInt(n-2*w-1), radius = r.nextInt(w);
                    ar.setEmpty();
                    br.setEmpty();
                    for (WallBlockingTilemap t : new WallBlockingTilemap[]{a,b}) {
                        enabled.setBoolean(null,t==b);
                        if (round%3==0) t.updateMap();
                        else if (round%3==1) t.updateArea(cell,radius);
                        else t.updateMapCell(cell);
                    }
                    if (!enabled.getBoolean(null) || !Arrays.equals((int[])data.get(a),(int[])data.get(b))
                            || ar.left!=br.left || ar.top!=br.top || ar.right!=br.right || ar.bottom!=br.bottom) {
                        throw new AssertionError(level.getClass()+" width="+w+" step="+round);
                    }
                }
            }
        }
        System.out.println("2700 wall masks and dirty rectangles match Java");
    }
}
