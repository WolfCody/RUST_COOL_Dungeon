// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.ui;

import com.shatteredpixel.shatteredpixeldungeon.actors.hero.HeroClass;
import com.shatteredpixel.shatteredpixeldungeon.messages.Messages;
import com.watabou.noosa.Image;

/** Shared presentation of the Rust field tree, in save ABI node order. */
public final class OperatorTraining {
    private OperatorTraining() {}
    private static final Icons[] ICONS = {Icons.TALENT, Icons.CONTROLLER, Icons.CHALLENGE_COLOR,
        Icons.TARGET, Icons.SKULL, Icons.SNAKE, Icons.SACRIFICE_ALTAR, Icons.COMPASS,
        Icons.MAGNIFY, Icons.ARROW, Icons.REPEAT, Icons.SLEEP, Icons.ALERT, Icons.ENERGY_SML, Icons.GRASS};
    public static final int COUNT = ICONS.length;

    public static String name(HeroClass hero, int node) {
        return Messages.get("scenes.operatortreewindow." +
                (node == 0 ? "role" + hero.operatorId : "node" + node));
    }

    public static String unit(int node) {
        return node == 9 ? Messages.get("scenes.operatortreewindow.cm") : "%";
    }

    public static Image icon(HeroClass hero, int node) {
        return node == 0 ? OperatorPortrait.badge(hero) : Icons.get(ICONS[node]);
    }
}
