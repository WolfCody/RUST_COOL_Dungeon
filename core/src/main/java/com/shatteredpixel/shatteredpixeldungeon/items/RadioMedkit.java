package com.shatteredpixel.shatteredpixeldungeon.items;

import com.shatteredpixel.shatteredpixeldungeon.actors.hero.Hero;
import com.shatteredpixel.shatteredpixeldungeon.scenes.RustFpsScene;
import com.shatteredpixel.shatteredpixeldungeon.sprites.ItemSpriteSheet;

import java.util.ArrayList;

/** A consumable field dressing purchased from the operator radio. */
public class RadioMedkit extends Item {

    public static final String AC_USE = "USE_MEDKIT";
    public static final int TOWN_PRICE = 60;
    public static final int RADIO_PRICE = 80;
    public static final int HEAL_AMOUNT = 40;

    {
        image = ItemSpriteSheet.ELIXIR_HOLDER;
        stackable = true;
        defaultAction = AC_USE;
    }

    @Override
    public String name() {
        return "Field Medkit";
    }

    @Override
    public String desc() {
        return "A compact trauma kit. Restores up to " + HEAL_AMOUNT + " HP when used from the FPS quick-access bar.";
    }

    @Override
    public ArrayList<String> actions(Hero hero) {
        ArrayList<String> result = new ArrayList<>();
        result.add(AC_USE);
        return result;
    }

    @Override
    public String actionName(String action, Hero hero) {
        return AC_USE.equals(action) ? "USE MEDKIT" : super.actionName(action, hero);
    }

    @Override
    public void execute(Hero hero, String action) {
        if (AC_USE.equals(action)) {
            RustFpsScene.useRadioMedkit(this);
        }
    }

    @Override
    public void execute(Hero hero) {
        RustFpsScene.useRadioMedkit(this);
    }
}
