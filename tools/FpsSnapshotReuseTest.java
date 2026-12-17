// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.Assets;
import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.sprites.ItemSprite;
import com.watabou.gltextures.TextureCache;
import com.watabou.noosa.Image;
import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.shatteredpixel.shatteredpixeldungeon.items.Gold;
import com.shatteredpixel.shatteredpixeldungeon.items.Heap;
import com.shatteredpixel.shatteredpixeldungeon.levels.Level;
import com.shatteredpixel.shatteredpixeldungeon.levels.Terrain;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;

import java.util.Arrays;

import static com.shatteredpixel.shatteredpixeldungeon.scenes.FpsCampaignDialogueTest.*;

public final class FpsSnapshotReuseTest {
    private static void detachedHeapHandles() throws Exception {
        TextureCache.remove(Assets.Sprites.ITEMS);
        long before = TextureCache.residentPixmapBytes();
        var vertices = field(Image.class, "vertices");
        var direct = field(Image.class, "verticesBuffer");
        var shadow = field(ItemSprite.class, "shadowMatrix");
        Heap[] heaps = new Heap[512];
        for (int i = 0; i < heaps.length; i++) {
            Heap heap = heaps[i] = new Heap();
            heap.pos = i;
            heap.useFpsSprite();
            ItemSprite sprite = heap.sprite;
            check(sprite.heap == heap && !heap.hasRenderSprite(), "detached handle lost its owner");
            sprite.drop();
            sprite.drop(1);
            sprite.view(0, null);
            sprite.frame(0);
            sprite.update();
            sprite.draw();
            heap.useFpsSprite();
            check(sprite == heap.sprite && sprite.texture == null && vertices.get(sprite) == null
                    && direct.get(sprite) == null && shadow.get(sprite) == null, "allocated 2D render data");
        }
        check(!TextureCache.contains(Assets.Sprites.ITEMS) && TextureCache.residentPixmapBytes() == before,
                "detached heap decoded atlas pixels");
        ItemSprite rendered = new ItemSprite();
        check(rendered.texture != null && vertices.get(rendered) != null && direct.get(rendered) != null,
                "real item sprite missing its render data");
        heaps[0].sprite = rendered;
        heaps[0].useFpsSprite();
        check(heaps[0].sprite != rendered && heaps[0].sprite.heap == heaps[0], "stale sprite retained");
        rendered.destroy();
        System.out.println("PASS 512 independent FPS heap handles, no item atlas or quad/shadow buffers");
    }

    private static void terrain(FpsLevelSnapshot floor) {
        // Reference capture methods still return independent arrays.
        int[] tiles = floor.captureCurrentTileTypes();
        boolean[] solid = floor.captureCurrentSolid();
        boolean[][] flags = floor.captureCurrentBallisticaFlags();
        int[] legacyMap = Dungeon.level.map.clone();
        int[] destination = floor.tileTypes;
        boolean[] movement = floor.solid;
        floor.refreshCurrentTerrainForSync();
        check(floor.tileTypes == destination && floor.solid == movement, "terrain buffers reallocated");
        check(Arrays.equals(tiles, floor.tileTypes) && Arrays.equals(solid, floor.solid)
                && Arrays.equals(flags[0], floor.ballisticaSolid)
                && Arrays.equals(flags[1], floor.passable)
                && Arrays.equals(flags[2], floor.avoid), "reused terrain differs from original snapshot");
        check(Arrays.equals(legacyMap, Dungeon.level.map), "projection mutated original level");
    }

    private static FpsLevelSnapshot.ItemUpload items(FpsLevelSnapshot floor) {
        int[] records = floor.captureCurrentItemData();
        int[] sprites = floor.captureCurrentItemSpriteIds();
        FpsLevelSnapshot.ItemUpload combined = floor.captureCurrentItemsForSync();
        check(Arrays.equals(records, combined.records()) && Arrays.equals(sprites, combined.sprites()),
                "combined item records or order differs");
        int[] data = combined.records();
        int[] ids = combined.sprites();
        check(floor.captureCurrentItemsForSync() == combined
                && combined.records() == data && combined.sprites() == ids, "stable item count reallocated buffers");
        return combined;
    }

    private static void verify(int depth) throws Exception {
        initFloor(depth, 8671L + depth);
        Level level = Dungeon.level;
        FpsLevelSnapshot floor = FpsLevelSnapshot.captureCurrentFloor();
        terrain(floor);
        floor.refreshEnemyRoster();
        int[] enemies = floor.captureCurrentEnemyDataForSync();
        check(Arrays.equals(enemies, floor.captureCurrentEnemyData())
                && enemies == floor.captureCurrentEnemyDataForSync(), "enemy JNI buffer parity/reuse");
        items(floor);
        // Exercise a real terrain change, item creation, empty container,
        // item removal and the fixed 64-item selection budget.
        if (depth != 0) {
            int cell = -1;
            for (int i = 0; i < level.length(); i++) {
                if (level.insideMap(i) && level.passable[i] && !level.solid[i]
                        && i != Dungeon.hero.pos && level.findMob(i) == null && level.heaps.get(i) == null) {
                    if (cell == -1) cell = i;
                    level.drop(new Gold(1), i);
                }
            }
            check(cell >= 0, "missing open test cell");
            items(floor);
            level.heaps.remove(cell);
            Heap empty = new Heap();
            empty.pos = cell;
            empty.type = Heap.Type.CHEST;
            empty.hidden = false;
            level.heaps.put(cell, empty);
            items(floor);
            // A mod may keep a heap under a mismatching map key; the legacy
            // scan must remain the compatibility reference in that case.
            empty.pos = Dungeon.hero.pos;
            items(floor);
            level.heaps.remove(cell);
            Level.set(cell, Terrain.CHASM, level);
            terrain(floor);
            check(floor.solid[cell] && !floor.ballisticaSolid[cell], "pit walking and projectile flags diverged");
        }
        try (RustFpsBridge bridge = new RustFpsBridge(floor)) {
            var packet = items(floor);
            bridge.syncCampaignSnapshot(floor.playerX, floor.playerY, Dungeon.hero.HP, true,
                    floor.tileTypes, floor.solid, floor.ballisticaSolid, floor.passable, floor.avoid,
                    floor.captureCurrentStaticOccupiedCells(), enemies, packet.records());
        }
        System.out.println("Depth " + depth + ": terrain parity and stable buffers, shared heap selection; "
                + (8L * floor.width * floor.height) + " bytes of map allocations avoided per reconciliation");
    }

    public static void main(String[] args) throws Exception {
        boot(args[0]);
        SPDSettings.wolfLive(true);
        detachedHeapHandles();
        verify(1);
        verify(20);
        verify(0);
    }
}
