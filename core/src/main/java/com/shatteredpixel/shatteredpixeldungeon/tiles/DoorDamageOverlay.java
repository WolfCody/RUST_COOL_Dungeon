package com.shatteredpixel.shatteredpixeldungeon.tiles;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.levels.Level;
import com.shatteredpixel.shatteredpixeldungeon.levels.Terrain;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;
import com.watabou.noosa.ColorBlock;
import com.watabou.noosa.Group;
import java.util.Arrays;

/**
 * A small elevation glyph over the existing 2D door sprite, not a second
 * damage model. Rows/runs use a pixel projection of the saved Rust polygons.
 * Drawn below fog; does not change walkability or the terrain atlas.
 */
public final class DoorDamageOverlay extends Group {
    private final Level level;
    private int[] previous = new int[0];
    private int previousDoorMask;
    private int[] projection;
    private Group layer = new Group();

    public DoorDamageOverlay(Level level) {
        this.level = level;
        add(layer);
        refresh();
    }

    public void refresh() {
        int[] data = level.fpsFractureData();
        int doorMask = 0;
        for (int i = 0; i < data.length; i += 7) {
            int cell = data[i];
            if (cell < 0 || cell >= level.length()) continue;
            int tile = level.map[cell];
            int state = tile == Terrain.DOOR ? 1 : tile == Terrain.OPEN_DOOR ? 2 : 0;
            doorMask |= state << (2 * (i / 7));
        }
        boolean geometryChanged = !Arrays.equals(previous, data);
        if (!geometryChanged && previousDoorMask == doorMask) return;
        previous = data;
        previousDoorMask = doorMask;
        remove(layer);
        layer.destroy();
        Group next = new Group();
        if (geometryChanged) {
            projection = null;
            if (data.length != 0) {
                try {
                    projection = RustFpsBridge.projectFracture(Dungeon.seed, data);
                } catch (RuntimeException | LinkageError unavailable) {
                    // Legacy-only platforms can still display the stable bin glyph.
                }
            }
        }
        int[] pixels = projection;
        int cols = pixels == null ? 8 : RustFpsBridge.FRACTURE_PROJECTION_WIDTH;
        int rows = pixels == null ? 12 : RustFpsBridge.FRACTURE_PROJECTION_HEIGHT;
        for (int i = 0; i < data.length; i += 7) {
            int cell = data[i];
            if (cell < 0 || cell >= level.length() || level.fpsDoorDestroyed(cell)) continue;
            int tile = level.map[cell];
            if (tile != Terrain.DOOR && tile != Terrain.OPEN_DOOR) continue;
            // The legacy open-door sprite has no central leaf. Show a small
            // edge glyph rather than floating damage over the traversable floor.
            if (tile == Terrain.OPEN_DOOR) {
                ColorBlock mark = new ColorBlock(2, 5, 0xFF9B6034);
                mark.x = (cell % level.width()) * 16 + 2;
                mark.y = (cell / level.width()) * 16 + 5;
                next.add(mark);
                continue;
            }
            int x = (cell % level.width()) * 16 + (16 - cols) / 2;
            int y = (cell / level.width()) * 16 + (16 - rows) / 2;
            for (int row = 0; row < rows; row++) {
                int col = 0;
                while (col < cols) {
                    int state = stage(data, pixels, i, row, col, cols, rows);
                    int start = col++;
                    while (col < cols && stage(data, pixels, i, row, col, cols, rows) == state) col++;
                    if (state == 0) continue;
                    ColorBlock mark = new ColorBlock(col - start, 1,
                            state == 2 ? 0xFF211B18 : 0xFF9B6034);
                    mark.x = x + start;
                    mark.y = y + row;
                    next.add(mark);
                }
            }
        }
        add(next);
        layer = next;
    }

    private static int stage(int[] data, int[] pixels, int offset,
                             int row, int col, int cols, int rows) {
        if (pixels != null) return pixels[offset / 7 * cols * rows + row * cols + col];
        int piece = (rows - 1 - row) * cols + col;
        return (data[offset + 1 + piece / 16] >>> (2 * (piece % 16))) & 3;
    }
}
