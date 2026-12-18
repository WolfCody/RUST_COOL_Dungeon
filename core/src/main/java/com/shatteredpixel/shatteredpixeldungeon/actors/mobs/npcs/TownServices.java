package com.shatteredpixel.shatteredpixeldungeon.actors.mobs.npcs;

import com.shatteredpixel.shatteredpixeldungeon.Challenges;
import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.Statistics;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Hunger;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.Hero;
import com.shatteredpixel.shatteredpixeldungeon.items.Item;
import com.shatteredpixel.shatteredpixeldungeon.items.RadioMedkit;
import com.shatteredpixel.shatteredpixeldungeon.items.food.Food;
import com.shatteredpixel.shatteredpixeldungeon.items.food.ChargrilledMeat;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.Potion;
import com.shatteredpixel.shatteredpixeldungeon.items.scrolls.Scroll;
import com.shatteredpixel.shatteredpixeldungeon.levels.SurfaceTownLevel;
import com.shatteredpixel.shatteredpixeldungeon.messages.Messages;

import java.util.ArrayList;
import java.util.List;

/** Shared surface transactions. The active view supplies its authoritative HP adapter. */
public final class TownServices {
    private TownServices() {}
    public interface Heal { int apply(int amount); }
    public static final int INN_REST_PRICE = 45;
    private static final int[] EXPLORE = {5, 10, 15, 20, 25};
    private static final int[] EXPLORE_REWARD = {30, 50, 70, 90, 110};
    private static final int[] COMBAT = {10, 30, 60};
    private static final int[] COMBAT_REWARD = {25, 50, 80};

    private static String text(String key, Object... args) {
        return Messages.get(TownResident.class, "service_" + key, args);
    }

    private static SurfaceTownLevel town() {
        return Dungeon.level instanceof SurfaceTownLevel && Dungeon.hero != null && Dungeon.hero.isAlive()
                ? (SurfaceTownLevel)Dungeon.level : null;
    }

    public static String option(TownResident.Role role, int action) {
        switch (role) {
            case DEALER: return text(action == 0 ? "low" : "high");
            case GROCER: return text(action == 0 ? "steak" : "groceries", Grocery.PRICES[action]);
            case MEDIC: return text("treat", action == 0 ? 20 : 40, action == 0 ? 30 : 50);
            case INNKEEPER: return action == 0 ? text("meal", 20) : text("rest", INN_REST_PRICE);
            case QUARTERMASTER: return text(action == 0 ? "next" : "transfer");
            case CONTRACT_AGENT: return text(action == 0 ? "explore" : "combat");
            default: return text("unavailable");
        }
    }

    public static String status(TownResident.Role role, int cursor) {
        SurfaceTownLevel level = town();
        if (level == null) return text("unavailable");
        Hero hero = Dungeon.hero;
        switch (role) {
            case DEALER: return text("dice", Dungeon.gold);
            case GROCER: return text("checkout", Dungeon.gold);
            case MEDIC: return text("medic_status", Dungeon.gold, hero.HP, hero.HT);
            case INNKEEPER:
                Hunger hunger = hero.buff(Hunger.class);
                return text("inn_status", Dungeon.gold, hero.HP, hero.HT, hunger == null ? 0 : hunger.hunger());
            case QUARTERMASTER:
                Transfer selected = selectedTransfer(level, cursor);
                String description = selected == null ? text("storage_empty")
                        : text(selected.withdraw ? "withdraw" : "deposit", selected.item.name(), selected.item.quantity());
                return text("storage", level.storedSupplies().size(), SurfaceTownLevel.STORAGE_CAPACITY, description);
            case CONTRACT_AGENT:
                return text("contract_status", Dungeon.gold, Statistics.deepestFloor,
                        target(EXPLORE, level.explorationClaims), Statistics.enemiesSlain, target(COMBAT, level.combatClaims));
            default: return text("balance", Dungeon.gold);
        }
    }

    private static String target(int[] thresholds, int claimed) {
        return claimed >= thresholds.length ? text("complete") : Integer.toString(thresholds[claimed]);
    }

    public static String perform(TownResident.Role role, int action, int cursor, Heal heal) {
        SurfaceTownLevel level = town();
        if (level == null || action < 0 || action > 1) return text("unavailable");
        switch (role) {
            case DEALER: return playDice(level, action);
            case GROCER: return buyGroceries(action);
            case MEDIC:
                return treatment(action == 0 ? 30 : 50, action == 0 ? 20 : 40, 0, heal);
            case INNKEEPER:
                return treatment(action == 0 ? 20 : INN_REST_PRICE, action == 0 ? 0 : 20, 180, heal);
            case QUARTERMASTER:
                return action == 1 ? transfer(level, cursor) : text("unavailable");
            case CONTRACT_AGENT:
                return claim(level, action == 0);
            default: return text("unavailable");
        }
    }

    private static native long nativeDice(long seed, long round, int gold, int choice);

    private static String playDice(SurfaceTownLevel town, int action) {
        TownResident dealer = town.residentWithRole(TownResident.Role.DEALER);
        if (dealer == null || town.distance(Dungeon.hero.pos, dealer.pos) > 3)
            return text("unavailable");
        long receipt = nativeDice(Dungeon.seed, town.diceRounds, Dungeon.gold, action);
        if (receipt == 0) return text(Dungeon.gold < 5 ? "no_gold" : "unavailable", 5);
        boolean won = (int)receipt > Dungeon.gold;
        Dungeon.gold = (int)receipt;
        town.diceRounds++;
        return text(won ? "dice_win" : "dice_loss", (int)(receipt >>> 32));
    }

    // The price and number of items in the offer come from the same Rust quote
    // used at checkout. Cache labels so the overlay does not poll JNI per frame.
    private static native int nativeGroceryQuote(int action, int gold);
    private static class Grocery {
        static final int[] PRICES = {
                nativeGroceryQuote(0, Integer.MAX_VALUE) >>> 8,
                nativeGroceryQuote(1, Integer.MAX_VALUE) >>> 8
        };
    }

    private static String buyGroceries(int action) {
        int offer = nativeGroceryQuote(action, Dungeon.gold);
        if (offer == 0) return text("no_gold", Grocery.PRICES[action]);
        Food food = action == 0 ? new ChargrilledMeat() : new Food();
        int count = offer & 255;
        int price = offer >>> 8;
        food.quantity(count);
        if (!food.collect(Dungeon.hero.belongings.backpack)) return text("checkout_full");
        Dungeon.gold -= price;
        return text("receipt", count, price);
    }

    private static String treatment(int cost, int hp, int food, Heal heal) {
        Hero hero = Dungeon.hero;
        if (Dungeon.isChallenged(Challenges.NO_HEALING)) {
            if (food == 0) return text("no_heal");
            hp = 0;
        }
        if (Dungeon.isChallenged(Challenges.NO_FOOD)) food /= 3;
        Hunger hunger = hero.buff(Hunger.class);
        int before = hunger == null ? 0 : hunger.hunger();
        boolean needsHp = hp > 0 && hero.HP < hero.HT;
        boolean needsFood = food > 0 && before > 0;
        if (!needsHp && !needsFood) return text("no_need");
        if (Dungeon.gold < cost) return text("no_gold", cost);
        int healed = needsHp ? heal.apply(hp) : 0;
        if (needsFood) hunger.satisfy(food);
        int fed = hunger == null ? 0 : Math.max(0, before - hunger.hunger());
        if (healed <= 0 && fed <= 0) return text("no_need");
        Dungeon.gold -= cost;
        return text("paid", cost, healed, fed);
    }

    private static String claim(SurfaceTownLevel level, boolean exploration) {
        int[] thresholds = exploration ? EXPLORE : COMBAT;
        int[] rewards = exploration ? EXPLORE_REWARD : COMBAT_REWARD;
        int claimed = exploration ? level.explorationClaims : level.combatClaims;
        if (claimed >= thresholds.length) return text("all_claimed");
        int progress = exploration ? Statistics.deepestFloor : Statistics.enemiesSlain;
        if (progress < thresholds[claimed]) return text("not_ready");
        int reward = rewards[claimed];
        if (exploration) level.explorationClaims++;
        else level.combatClaims++;
        Dungeon.gold += reward;
        return text("claimed", reward);
    }

    private static class Transfer {
        final Item item;
        final boolean withdraw;
        Transfer(Item item, boolean withdraw) { this.item = item; this.withdraw = withdraw; }
    }

    private static boolean eligible(Item item) {
        // Limit the first storage release to ordinary supplies, excluding
        // unique quest items, equipped items and nested containers.
        return item != null && !item.unique && item.quantity() > 0
                && !item.isEquipped(Dungeon.hero)
                && (item instanceof Food || item instanceof Potion
                    || item instanceof Scroll || item instanceof RadioMedkit);
    }

    private static Transfer selectedTransfer(SurfaceTownLevel level, int cursor) {
        List<Transfer> options = new ArrayList<>();
        for (Item item : level.storedSupplies()) options.add(new Transfer(item, true));
        for (Item item : Dungeon.hero.belongings.backpack.items) {
            if (eligible(item) && Dungeon.hero.belongings.contains(item)) options.add(new Transfer(item, false));
        }
        return options.isEmpty() ? null : options.get(Math.floorMod(cursor, options.size()));
    }

    private static String transfer(SurfaceTownLevel level, int cursor) {
        Transfer selected = selectedTransfer(level, cursor);
        if (selected == null) return text("storage_empty");
        Item item = selected.item;
        Hero hero = Dungeon.hero;
        if (selected.withdraw) {
            if (!item.collect(hero.belongings.backpack)) return text("pack_full");
            level.removeSupply(item);
            return text("retrieved");
        }
        if (level.storedSupplies().size() >= SurfaceTownLevel.STORAGE_CAPACITY) return text("storage_full");
        if (!eligible(item) || !hero.belongings.backpack.items.contains(item)) return text("unavailable");
        // The capacity and identity checks occur before removal; no copy is made.
        Item detached = item.detachAll(hero.belongings.backpack);
        if (detached == null) return text("unavailable");
        if (!level.storeSupply(detached)) {
            // Defensive rollback: keep the original object rather than deleting it.
            if (!detached.collect(hero.belongings.backpack)) level.drop(detached, hero.pos);
            return text("unavailable");
        }
        return text("stored");
    }
}
