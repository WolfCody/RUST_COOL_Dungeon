package com.shatteredpixel.shatteredpixeldungeon.tiles;

import com.shatteredpixel.shatteredpixeldungeon.levels.Level;
import com.watabou.noosa.ColorBlock;
import com.watabou.noosa.Group;
import java.util.Arrays;

/**
 * A small elevation glyph over the existing 2D door sprite, not a second
 * damage model. Rows/runs are derived from the saved Rust piece indices.
 * Drawn below fog; does not change walkability or the terrain atlas.
 */
public final class DoorDamageOverlay extends Group {
    private final Level level;
    private int[] previous = new int[0];
    private Group layer = new Group();

    public DoorDamageOverlay(Level level) {
        this.level = level;
        add(layer);
        refresh();
    }

    public void refresh() {
        int[] data = level.fpsFractureData();
        if (Arrays.equals(previous, data)) return;
        previous = data;
        remove(layer);
        layer.destroy();
        // Group.destroy clears its child list; create a fresh owned layer.
        Group next = new Group();
        for (int i = 0; i < data.length; i += 7) {
            int cell = data[i];
            if (cell < 0 || cell >= level.length() || level.fpsDoorDestroyed(cell)) continue;
            int x = (cell % level.width()) * 16 + 4;
            int y = (cell / level.width()) * 16 + 2;
            for (int row = 0; row < 12; row++) {
                int col = 0;
                while (col < 8) {
                    int state = stage(data, i, row * 8 + col);
                    int start = col++;
                    while (col < 8 && stage(data, i, row * 8 + col) == state) col++;
                    if (state == 0) continue;
                    ColorBlock mark = new ColorBlock(col - start, 1,
                            state == 2 ? 0xFF211B18 : 0xFF9B6034);
                    mark.x = x + start;
                    mark.y = y + 11 - row;
                    next.add(mark);
                }
            }
        }
        add(next);
        layer = next;
    }

    private static int stage(int[] data, int offset, int piece) {
        return (data[offset + 1 + piece / 16] >>> (2 * (piece % 16))) & 3;
    }
}
