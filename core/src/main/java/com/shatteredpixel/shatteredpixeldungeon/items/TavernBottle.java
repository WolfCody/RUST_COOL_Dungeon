package com.shatteredpixel.shatteredpixeldungeon.items;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.Hero;
import com.shatteredpixel.shatteredpixeldungeon.levels.SurfaceTownLevel;
import com.shatteredpixel.shatteredpixeldungeon.messages.Messages;
import com.shatteredpixel.shatteredpixeldungeon.sprites.ItemSpriteSheet;
import com.shatteredpixel.shatteredpixeldungeon.utils.GLog;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustLibrary;

import java.util.ArrayList;

/** Campaign inventory adapters. Concrete item classes preserve stack identity on save/load. */
public abstract class TavernBottle extends Item {
    static { RustLibrary.ensureLoaded(); }
    private static native int nativePrice(int strength);
    private static native int nativeBalance(int strength, int gold, int stored);
    public static native int nativeStackDrink(int incoming, int strength, int ticks);
    public static native int nativeDrinkTicks(int strength, int remaining);
    public static native int nativeRemaining(int strength, int ticks, int steps);
    private static final int ALE_PRICE = nativePrice(1);
    private static final int WOLF_PRICE = nativePrice(2);
    private static final String DRINK = "DRINK";

    public final int strength;

    private TavernBottle(int strength, int sprite) {
        this.strength = strength;
        image = sprite;
        stackable = levelKnown = cursedKnown = true;
        defaultAction = DRINK;
    }

    public static final class Ale extends TavernBottle {
        public Ale() { super(1, ItemSpriteSheet.RUST_ALE); }
    }
    public static final class GreenWolf extends TavernBottle {
        public GreenWolf() { super(2, ItemSpriteSheet.RUST_GREEN_WOLF); }
    }

    public static int price(int strength) {
        if (strength == 1) return ALE_PRICE;
        if (strength == 2) return WOLF_PRICE;
        throw new IllegalArgumentException("Unknown tavern bottle");
    }

    public static int stored(int strength) {
        if (Dungeon.hero == null) return 0;
        TavernBottle item = strength == 1 ? Dungeon.hero.belongings.getItem(Ale.class)
                : Dungeon.hero.belongings.getItem(GreenWolf.class);
        return item == null ? 0 : item.quantity();
    }

    public static boolean purchase(int strength) {
        if (!(Dungeon.level instanceof SurfaceTownLevel) || Dungeon.hero == null || !Dungeon.hero.isAlive()) {
            return false;
        }
        int balance = nativeBalance(strength, Dungeon.gold, stored(strength));
        if (balance < 0) return false;
        TavernBottle bottle = strength == 1 ? new Ale() : new GreenWolf();
        if (!bottle.collect(Dungeon.hero.belongings.backpack)) return false;
        Dungeon.gold = balance;
        return true;
    }

    public String label() { return strength == 1 ? "ALE" : "GREEN WOLF"; }

    @Override public String name() {
        return Messages.get(TavernBottle.class, strength == 1 ? "ale" : "wolf");
    }

    public int seconds() { return nativeDrinkTicks(strength, 0) / 120; }

    @Override public String desc() {
        return Messages.get(TavernBottle.class, "desc", seconds());
    }

    @Override public boolean isUpgradable() { return false; }

    @Override public ArrayList<String> actions(Hero hero) {
        ArrayList<String> actions = super.actions(hero);
        actions.add(DRINK);
        return actions;
    }

    @Override public void execute(Hero hero, String action) {
        if (!DRINK.equals(action)) {
            super.execute(hero, action);
        } else if (hero != null && hero == Dungeon.hero) {
            if (hero.startTavernDrink(this)) {
                GLog.i(Messages.get(TavernBottle.class, "used", name(), hero.tavernSeconds()));
            } else {
                GLog.w(Messages.get(TavernBottle.class, "blocked", hero.tavernSeconds()));
            }
        }
    }
}
