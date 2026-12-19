// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.sprites;

import com.shatteredpixel.shatteredpixeldungeon.items.F1;
import com.shatteredpixel.shatteredpixeldungeon.items.Item;
import java.util.Arrays;
import static com.shatteredpixel.shatteredpixeldungeon.sprites.ItemSpriteSheet.*;

/** Inventory art only. Keep the original 16px world sprites and unidentified appearances. */
public final class WatchIcons {
    private WatchIcons() {}
    public static final String PATH = "sprites/watch_items.png";
    public static final int CELL = 64;
    public static final int COLUMNS = 4;
    private static final byte[] BY_IMAGE = new byte[16 * 32];

    static {
        Arrays.fill(BY_IMAGE, (byte)-1);
        int[] cells = {
            AMULET, CROWN, ANKH, GOLD,
            IRON_KEY, GOLDEN_KEY, CRYSTAL_KEY, WORN_KEY,
            TORCH, BOMB, PICKAXE, HONEYPOT,
            RATION, STEAK, PASTY, BERRY,
            POTION_CRIMSON, POTION_AMBER, POTION_GOLDEN, POTION_JADE,
            POTION_TURQUOISE, POTION_AZURE, POTION_INDIGO, POTION_MAGENTA,
            POTION_BISTRE, POTION_CHARCOAL, POTION_SILVER, POTION_IVORY,
            MASK, MASTERY, ORE, CANDLE
        };
        for (int id=0; id<cells.length; ++id) BY_IMAGE[cells[id]] = (byte)id;
    }

    public static int index(Item item, int image) {
        // F-1 shares BOMB's campaign ID. It keeps the FPS icon.
        if (item instanceof F1 || image < 0 || image >= BY_IMAGE.length) return -1;
        return BY_IMAGE[image];
    }

    public static int x(int id) { return id % COLUMNS * CELL; }
    public static int y(int id) { return id / COLUMNS * CELL; }
}
