package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.items.Item;
import com.shatteredpixel.shatteredpixeldungeon.items.armor.Armor;
import com.shatteredpixel.shatteredpixeldungeon.items.weapon.Weapon;
import com.shatteredpixel.shatteredpixeldungeon.items.weapon.SpiritBow;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.exotic.ExoticPotion;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.exotic.PotionOfStamina;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.exotic.PotionOfMastery;

/** Direct exotic codes paired with the Rust ExoticDrinkKind protocol. */
final class FpsExoticPotionCatalog {
    private static final int STAMINA = 1;
    static final int MASTERY = 2;

    private FpsExoticPotionCatalog() {}

    static boolean isExotic(Item item) {
        return item instanceof ExoticPotion;
    }

    static int code(Item item) {
        if (item == null) return 0;
        if (item.getClass() == PotionOfStamina.class) return STAMINA;
        return item.getClass() == PotionOfMastery.class ? MASTERY : 0;
    }

    static boolean acceptsMastery(Item target) {
        return (target instanceof Weapon && !(target instanceof SpiritBow)
                    && !((Weapon)target).masteryPotionBonus)
                || (target instanceof Armor && !((Armor)target).masteryPotionBonus);
    }

    static boolean applyMastery(Item target) {
        if (!acceptsMastery(target)) return false;
        if (target instanceof Weapon) ((Weapon)target).masteryPotionBonus = true;
        else ((Armor)target).masteryPotionBonus = true;
        return true;
    }

    static int visualLabel(Item item) {
        return item instanceof ExoticPotion ? ((ExoticPotion)item).fpsExoticVisualLabel() : -1;
    }
}
