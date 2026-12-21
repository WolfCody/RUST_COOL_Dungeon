package com.shatteredpixel.shatteredpixeldungeon.fps;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.npcs.Blacksmith;
import com.shatteredpixel.shatteredpixeldungeon.levels.*;
import com.shatteredpixel.shatteredpixeldungeon.tiles.DungeonTileSheet;
import java.util.Random;
import java.util.zip.CRC32;

public class TileProjectionTest {
    public static void main(String[] args) throws Exception {
        com.watabou.noosa.Game.version = "test";
        Random rng = new Random(777);
        CRC32 crc = new CRC32();
        java.lang.reflect.Field quest = Blacksmith.Quest.class.getDeclaredField("type");
        quest.setAccessible(true);
        Level mines = new MiningLevel(), caves = new CavesLevel();
        for (int i = 0; i < 300; i++) {
            Dungeon.depth = rng.nextInt(27) + 1;
            Dungeon.level = i % 3 == 0 ? caves : mines;
            quest.setInt(null, i % 3);
            DungeonTileSheet.updateAltVariants();
            int w = 1 + rng.nextInt(41), h = 1 + rng.nextInt(41);
            int[] map = new int[w*h], floor = new int[w*h], wall = new int[w*h];
            for (int k = 0; k < map.length; k++) map[k] = rng.nextInt(43) - 1;
            byte[] v = new byte[i % 4 == 0 ? map.length/2 : map.length];
            rng.nextBytes(v);
            DungeonTileSheet.tileVariance = i % 7 == 0 ? null : v;
            FpsLevelSnapshot.projectTiles(w, Dungeon.level, map, floor, wall);
            if (FpsLevelSnapshot.projectTiles(w, Dungeon.level, map, floor, wall))
                throw new AssertionError("Unchanged floor dirtied the atlas");
            for (int k = 0; k < map.length; k++) {
                crc.update(floor[k]);
                crc.update(wall[k]);
            }
        }
        // Original Java flat and raised projections across 300 randomized floors.
        if (crc.getValue() != 1807011722L) throw new AssertionError(crc.getValue());
    }
}
