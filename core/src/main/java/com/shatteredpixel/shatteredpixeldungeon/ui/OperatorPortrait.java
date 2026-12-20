// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.ui;

import com.shatteredpixel.shatteredpixeldungeon.actors.hero.HeroClass;
import com.watabou.noosa.Image;

/** One monochrome atlas for selection, saves, profile and training. */
public final class OperatorPortrait {
    private static final int CELL = 384;
    private static final int[] ACCENTS = {
            0xFFBC62, 0xFF7545, 0x9DEC79, 0x73CCFF, 0xC49AFF, 0x52F4D3, 0xFF394E
    };

    private OperatorPortrait() {}

    public static int accent(HeroClass hero) {
        return ACCENTS[hero.operatorId - 1];
    }

    public static void show(Image target, HeroClass hero) {
        target.texture(hero.splashArt());
        int cell = hero.operatorId - 1;
        // Exclude the shared tile seams even during filtered scaling.
        target.frame(cell % 4 * CELL + 2, cell / 4 * CELL + 2, CELL - 4, CELL - 4);
        target.hardlight(accent(hero));
    }

    public static Image badge(HeroClass hero) {
        Image portrait = new Image();
        show(portrait, hero);
        portrait.scale.set(16f / portrait.width);
        return portrait;
    }
}
