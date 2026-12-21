package com.shatteredpixel.shatteredpixeldungeon.items;

import com.shatteredpixel.shatteredpixeldungeon.actors.hero.Hero;
import com.shatteredpixel.shatteredpixeldungeon.sprites.ItemSpriteSheet;
import java.util.ArrayList;

/** A distinct campaign stack. A 2D throw must never enter the Bomb fuse path. */
public final class F1 extends Item {
    {
        image = ItemSpriteSheet.BOMB;
        stackable = true;
        levelKnown = cursedKnown = true;
    }

    @Override public String name() { return "F-1"; }
    @Override public String desc() {
        return com.shatteredpixel.shatteredpixeldungeon.messages.Messages.get(F1.class, "desc");
    }
    @Override public boolean isUpgradable() { return false; }
    @Override public ArrayList<String> actions(Hero hero) {
        ArrayList<String> actions = super.actions(hero);
        actions.remove(AC_THROW);
        return actions;
    }
}
