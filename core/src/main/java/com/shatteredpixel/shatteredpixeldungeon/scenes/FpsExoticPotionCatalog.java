package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.items.Item;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.elixirs.Elixir;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.elixirs.ElixirOfArcaneArmor;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.elixirs.ElixirOfAquaticRejuvenation;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.elixirs.ElixirOfFeatherFall;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.elixirs.ElixirOfMight;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.elixirs.ElixirOfHoneyedHealing;
import com.shatteredpixel.shatteredpixeldungeon.items.armor.Armor;
import com.shatteredpixel.shatteredpixeldungeon.items.weapon.Weapon;
import com.shatteredpixel.shatteredpixeldungeon.items.weapon.SpiritBow;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.exotic.ExoticPotion;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.exotic.PotionOfCorrosiveGas;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.exotic.PotionOfStamina;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.exotic.PotionOfShielding;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.elixirs.ElixirOfIcyTouch;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.exotic.PotionOfMastery;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.exotic.PotionOfCleansing;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.exotic.PotionOfMagicalSight;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.exotic.PotionOfEarthenArmor;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.exotic.PotionOfDivineInspiration;

/** Direct exotic codes paired with the Rust ExoticDrinkKind protocol. */
final class FpsExoticPotionCatalog {
    private static final int STAMINA = 1;
    static final int MASTERY = 2;
    static final int AQUATIC_REJUVENATION = 3;
    static final int FEATHER_FALL = 4;
    static final int MIGHT = 5;
    static final int HONEYED_HEALING = 6;
    static final int CLEANSING = 7;
    static final int MAGICAL_SIGHT = 8;
    static final int EARTHEN_ARMOR = 9;
    static final int ARCANE_ARMOR = 10;
    static final int DIVINE_INSPIRATION = 11;
    static final int SHIELDING = 12;
    static final int ICY_TOUCH = 14;

    private FpsExoticPotionCatalog() {}

    static boolean isExotic(Item item) {
        return item instanceof ExoticPotion || item instanceof Elixir;
    }

    static final int CORROSIVE_GAS = 13;

    static int code(Item item) {
        if (item instanceof PotionOfCorrosiveGas) return CORROSIVE_GAS;
        if (item == null) return 0;
        if (item.getClass() == PotionOfStamina.class) return STAMINA;
        if (item.getClass() == PotionOfMastery.class) return MASTERY;
        if (item.getClass() == ElixirOfAquaticRejuvenation.class) return AQUATIC_REJUVENATION;
        if (item.getClass() == ElixirOfFeatherFall.class) return FEATHER_FALL;
        if (item.getClass() == ElixirOfMight.class) return MIGHT;
        if (item.getClass() == ElixirOfHoneyedHealing.class) return HONEYED_HEALING;
        if (item.getClass() == PotionOfCleansing.class) return CLEANSING;
        if (item.getClass() == PotionOfMagicalSight.class) return MAGICAL_SIGHT;
        if (item.getClass() == PotionOfEarthenArmor.class) return EARTHEN_ARMOR;
        if (item.getClass() == ElixirOfArcaneArmor.class) return ARCANE_ARMOR;
        if (item.getClass() == PotionOfDivineInspiration.class) return DIVINE_INSPIRATION;
        if (item.getClass() == PotionOfShielding.class) return SHIELDING;
        if (item.getClass() == ElixirOfIcyTouch.class) return ICY_TOUCH;
        return 0;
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
        if (code(item) == ARCANE_ARMOR) return 6;
        if (code(item) == ICY_TOUCH) return 7;
        if (code(item) == AQUATIC_REJUVENATION) return 4;
        if (code(item) == FEATHER_FALL) return 8;
        if (code(item) == MIGHT) return 0;
        if (code(item) == HONEYED_HEALING) return 1;
        return item instanceof ExoticPotion ? ((ExoticPotion)item).fpsExoticVisualLabel() : -1;
    }
}
