// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.items;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.QuickSlot;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.Belongings;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.Hero;
import com.shatteredpixel.shatteredpixeldungeon.items.bags.Bag;
import com.shatteredpixel.shatteredpixeldungeon.items.bombs.Bomb;
import com.shatteredpixel.shatteredpixeldungeon.items.weapon.AK102;
import com.shatteredpixel.shatteredpixeldungeon.items.wands.Wand;
import com.shatteredpixel.shatteredpixeldungeon.items.weapon.melee.MagesStaff;
import com.shatteredpixel.shatteredpixeldungeon.items.weapon.missiles.MissileWeapon;
import com.shatteredpixel.shatteredpixeldungeon.levels.RedMoonLevel;

/** Bind the Rust disarm event to the campaign objects which actually own these items. */
public final class RedMoonInventory {
    private RedMoonInventory() {}

    // AK102 inherits SpiritBow, so matching its base type would consume the Huntress's bow.
    private static boolean ordnance(Item item) {
        return item instanceof AK102 || item instanceof F1 || item instanceof Bomb
                || item instanceof MissileWeapon || item instanceof Wand;
    }

    public static boolean blocked(Item item) {
        return RedMoonLevel.ritualActive() && ordnance(item);
    }

    static boolean blocksCollection(Item item, Bag target) {
        if (!RedMoonLevel.ritualActive() || Belongings.bundleRestoring) return false;
        Bag pack = Dungeon.hero.belongings.backpack;
        if (target != pack && !pack.contains(target)) return false;
        if (ordnance(item)) return true;
        if (item instanceof MagesStaff && ((MagesStaff)item).wandClass() != null) return true;
        // Do not smuggle weapons in as contents of a pre-filled bag.
        if (item instanceof Bag) {
            for (Item nested : (Bag)item) if (ordnance(nested) || nested instanceof MagesStaff && ((MagesStaff)nested).wandClass() != null) return true;
        }
        return false;
    }

    public static void dissolve(Hero owner) {
        Belongings gear = owner.belongings;
        // Unequip would spend a turn, invoke curses and potentially drop the rifle.
        if (ordnance(gear.weapon)) gear.weapon = null;
        if (ordnance(gear.secondWep)) gear.secondWep = null;
        if (ordnance(gear.thrownWeapon)) gear.thrownWeapon = null;
        if (ordnance(gear.abilityWeapon)) gear.abilityWeapon = null;
        stripStaff(gear.weapon);
        stripStaff(gear.secondWep);
        stripStaff(gear.thrownWeapon);
        stripStaff(gear.abilityWeapon);
        dissolveBag(gear.backpack);
        // Also clear zero-count quickslot placeholders and stale item aliases.
        for (int i = 0; i < QuickSlot.SIZE; i++) {
            if (ordnance(Dungeon.quickslot.getItem(i))) Dungeon.quickslot.clearSlot(i);
        }
        Item.updateQuickslot();
    }

    private static void stripStaff(Item item) {
        if (item instanceof MagesStaff) ((MagesStaff)item).dissolveWandForRedMoon();
    }

    private static void dissolveBag(Bag bag) {
        if (ordnance(bag.quickUseItem)) bag.quickUseItem = null;
        for (int i = bag.items.size() - 1; i >= 0; i--) {
            Item item = bag.items.get(i);
            if (item instanceof Bag) {
                dissolveBag((Bag)item);
            } else if (ordnance(item)) {
                // Direct removal avoids detachAll's automatic bag refill during traversal.
                bag.items.remove(i);
                item.onDetach();
            } else {
                stripStaff(item);
            }
        }
    }
}
