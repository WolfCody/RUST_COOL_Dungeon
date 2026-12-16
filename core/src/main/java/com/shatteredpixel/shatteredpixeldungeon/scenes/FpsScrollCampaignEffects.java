// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Degrade;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.Hero;
import com.shatteredpixel.shatteredpixeldungeon.items.Item;
import com.shatteredpixel.shatteredpixeldungeon.items.scrolls.Scroll;
import com.shatteredpixel.shatteredpixeldungeon.items.scrolls.ScrollOfIdentify;
import com.shatteredpixel.shatteredpixeldungeon.items.scrolls.ScrollOfRemoveCurse;
import com.shatteredpixel.shatteredpixeldungeon.items.scrolls.ScrollOfTransmutation;
import com.shatteredpixel.shatteredpixeldungeon.items.scrolls.ScrollOfUpgrade;

/** Applies committed Rust receipts to the original inventory objects. */
final class FpsScrollCampaignEffects {
    private FpsScrollCampaignEffects() {}

    static boolean accepts(Hero hero, Scroll source, Item target, boolean degraded) {
        if (target == null || target == source || !hero.belongings.contains(target)) return false;
        if (source instanceof ScrollOfUpgrade) return target.isUpgradable();
        if (source instanceof ScrollOfIdentify) return !target.isIdentified();
        if (source instanceof ScrollOfRemoveCurse) return ScrollOfRemoveCurse.uncursable(hero, target, degraded);
        if (source instanceof ScrollOfTransmutation) {
            return ((ScrollOfTransmutation) source).canTransmuteForFps(hero, target);
        }
        return false;
    }

    static boolean apply(int identity, Hero hero, Scroll source, Item target, boolean degraded) {
        if (!accepts(hero, source, target, degraded)) return false;
        switch (identity) {
            case 1:
                if (!(source instanceof ScrollOfUpgrade)) return false;
                ((ScrollOfUpgrade) source).upgradeForHero(hero, target);
                return true;
            case 2:
                if (!(source instanceof ScrollOfIdentify)) return false;
                ScrollOfIdentify.IDItem(target);
                return true;
            case 3:
                if (!(source instanceof ScrollOfRemoveCurse)) return false;
                ScrollOfRemoveCurse.uncurse(hero, target);
                Degrade.detach(hero, Degrade.class);
                return true;
            case 12:
                return source instanceof ScrollOfTransmutation
                        && ((ScrollOfTransmutation) source).transmuteForFps(hero, target);
            default:
                return false;
        }
    }
}
