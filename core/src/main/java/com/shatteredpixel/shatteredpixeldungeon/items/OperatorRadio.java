package com.shatteredpixel.shatteredpixeldungeon.items;

import com.shatteredpixel.shatteredpixeldungeon.actors.hero.Hero;
import com.shatteredpixel.shatteredpixeldungeon.scenes.RustFpsScene;
import com.shatteredpixel.shatteredpixeldungeon.sprites.ItemSpriteSheet;

import java.util.ArrayList;

/** Persistent operator radio used to open the in-run field supply channel. */
public class OperatorRadio extends Item {

    public static final String AC_OPEN = "OPEN_RADIO";

    {
        image = ItemSpriteSheet.ARTIFACT_BEACON;
        stackable = false;
        unique = true;
        keptThoughLostInvent = true;
        defaultAction = AC_OPEN;
    }

    @Override
    public String name() {
        return "Wolf Tactical Radio";
    }

    @Override
    public String desc() {
        return "A compact encrypted field radio. Open the noisy supply channel to exchange recovered gold for ammunition and medical supplies.";
    }

    @Override
    public ArrayList<String> actions(Hero hero) {
        ArrayList<String> result = new ArrayList<>();
        result.add(AC_OPEN);
        return result;
    }

    @Override
    public String actionName(String action, Hero hero) {
        return AC_OPEN.equals(action) ? "OPEN RADIO" : super.actionName(action, hero);
    }

    @Override
    public void execute(Hero hero, String action) {
        if (AC_OPEN.equals(action)) {
            RustFpsScene.openRadioShop();
        }
    }

    @Override
    public void execute(Hero hero) {
        RustFpsScene.openRadioShop();
    }
}
