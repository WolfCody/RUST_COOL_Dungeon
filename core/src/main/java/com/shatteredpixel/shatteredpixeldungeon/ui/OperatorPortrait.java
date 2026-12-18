// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.ui;

import com.shatteredpixel.shatteredpixeldungeon.actors.hero.HeroClass;
import com.watabou.noosa.Image;

/** Six edge-to-edge portraits sharing one texture. The existing Wolf has his own art. */
public final class OperatorPortrait {
    private static final int W = 627, H = 418;
    private static final int[] FACE_X = {372, 407, 397, 454, 390, 358};

    private OperatorPortrait() {}

    public static void show(Image target, HeroClass hero) {
        target.texture(hero.splashArt());
        if (hero == HeroClass.WOLF_OPERATOR) return;
        int cell = hero.operatorId - 1;
        target.frame(cell % 2 * W + 2, cell / 2 * H + 2, W-4, H-4);
    }

    public static Image badge(HeroClass hero) {
        if (hero == HeroClass.WOLF_OPERATOR) {
            Image wolf = new Image(hero.splashArt(), 670, 0, 550, 550);
            wolf.scale.set(16f/550);
            return wolf;
        }
        int cell = hero.operatorId - 1;
        Image portrait = new Image(hero.splashArt(), cell % 2 * W + FACE_X[cell] - 125,
                cell / 2 * H + 6, 250, 250);
        portrait.scale.set(16f/250);
        return portrait;
    }
}
