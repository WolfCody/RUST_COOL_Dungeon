package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.items.Item;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.exotic.ExoticPotion;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.exotic.PotionOfStamina;

/** Direct exotic codes paired with the Rust ExoticDrinkKind protocol. */
final class FpsExoticPotionCatalog {
    private static final int STAMINA = 1;

    private FpsExoticPotionCatalog() {}

    static boolean isExotic(Item item) {
        return item instanceof ExoticPotion;
    }

    static int code(Item item) {
        return item != null && item.getClass() == PotionOfStamina.class ? STAMINA : 0;
    }

    static int visualLabel(Item item) {
        return item instanceof ExoticPotion ? ((ExoticPotion)item).fpsExoticVisualLabel() : -1;
    }
}
