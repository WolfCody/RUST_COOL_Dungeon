package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.Hero;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.shatteredpixel.shatteredpixeldungeon.items.Amulet;
import com.shatteredpixel.shatteredpixeldungeon.items.Dewdrop;
import com.shatteredpixel.shatteredpixeldungeon.items.EnergyCrystal;
import com.shatteredpixel.shatteredpixeldungeon.items.EquipableItem;
import com.shatteredpixel.shatteredpixeldungeon.items.Gold;
import com.shatteredpixel.shatteredpixeldungeon.items.Heap;
import com.shatteredpixel.shatteredpixeldungeon.items.Item;
import com.shatteredpixel.shatteredpixeldungeon.items.KingsCrown;
import com.shatteredpixel.shatteredpixeldungeon.items.LostBackpack;
import com.shatteredpixel.shatteredpixeldungeon.items.RedMoonInventory;
import com.shatteredpixel.shatteredpixeldungeon.items.TengusMask;
import com.shatteredpixel.shatteredpixeldungeon.items.artifacts.DriedRose;
import com.shatteredpixel.shatteredpixeldungeon.items.bombs.Bomb;
import com.shatteredpixel.shatteredpixeldungeon.items.journal.DocumentPage;
import com.shatteredpixel.shatteredpixeldungeon.items.journal.Guidebook;
import com.shatteredpixel.shatteredpixeldungeon.items.keys.Key;
import com.shatteredpixel.shatteredpixeldungeon.items.keys.WornKey;
import com.shatteredpixel.shatteredpixeldungeon.items.quest.CeremonialCandle;
import com.shatteredpixel.shatteredpixeldungeon.items.quest.CorpseDust;
import com.shatteredpixel.shatteredpixeldungeon.items.quest.DwarfToken;
import com.shatteredpixel.shatteredpixeldungeon.items.quest.Embers;
import com.shatteredpixel.shatteredpixeldungeon.items.quest.EscapeCrystal;
import com.shatteredpixel.shatteredpixeldungeon.items.quest.Pickaxe;
import com.shatteredpixel.shatteredpixeldungeon.items.trinkets.TrinketCatalyst;
import com.shatteredpixel.shatteredpixeldungeon.levels.Level;
import com.shatteredpixel.shatteredpixeldungeon.plants.Rotberry;

import java.util.HashMap;
import java.util.Map;

/** Presentation bridge for original campaign Item/Heap pickup, not a second inventory. */
final class FpsCampaignPickup {

    private final Map<Class<?>, Boolean> supportedTypes = new HashMap<>();

    boolean supports(Item item) {
        if (item == null || RedMoonInventory.blocked(item)) return false;
        Class<?> type = item.getClass();
        Boolean supported = supportedTypes.get(type);
        if (supported == null) {
            supported = supportsImplementation(type);
            supportedTypes.put(type, supported);
        }
        return supported;
    }

    private static boolean supportsImplementation(Class<?> type) {
        try {
            Class<?> owner = type.getMethod("doPickUp", Hero.class, int.class).getDeclaringClass();
            return owner == Item.class || owner == EquipableItem.class
                    || owner == Gold.class || owner == Dewdrop.class || owner == EnergyCrystal.class
                    || owner == LostBackpack.class || owner == Bomb.DoubleBomb.class
                    || owner == Key.class || owner == WornKey.class
                    || owner == Guidebook.class || owner == DocumentPage.class
                    || owner == DwarfToken.class || owner == DriedRose.Petal.class
                    || owner == CorpseDust.class || owner == CeremonialCandle.class
                    || owner == TengusMask.class || owner == Amulet.class || owner == TrinketCatalyst.class;
        } catch (NoSuchMethodException ignored) {
            return false;
        }
    }

    /** Commit one passive pickup on the eligible tile supplied by Rust. */
    Item collectUnderfoot(Hero hero, int cell) {
        if (hero == null || !hero.isAlive() || cell < 0 || cell != hero.pos) return null;
        Level floor = Dungeon.level;
        if (floor == null || cell >= floor.length()) return null;
        Heap heap = floor.heaps.get(cell);
        if (heap == null || heap.hidden || heap.type != Heap.Type.HEAP) return null;

        // Keys use the authoritative journal even when the backpack is full.
        // Select by instance, including items under unrelated loot.
        Item key = null;
        Gold gold = null;
        Dewdrop dew = null;
        for (Item item : heap.items) {
            if (item instanceof Key && supports(item)) {
                key = item;
                break;
            }
            if (gold == null && item.getClass() == Gold.class) gold = (Gold) item;
            if (dew == null && item.getClass() == Dewdrop.class) dew = (Dewdrop) item;
        }
        Item item = key != null ? key : gold != null ? gold : dew;
        if (item == null) return null;
        boolean picked = item == dew ? dew.doPassivePickupForFps(hero, cell) : item.doPickUp(hero, cell);
        if (!picked) return null;
        if (floor == Dungeon.level && floor.heaps.get(cell) == heap && heap.items.contains(item)) {
            heap.remove(item);
        }
        return item;
    }

    Item select(Heap heap) {
        if (heap == null || heap.hidden || heap.type != Heap.Type.HEAP || heap.isEmpty()) {
            return null;
        }
        // Keys go to Notes, not the pack. Salvage or a full inventory must not
        // cover a boss key and prevent the player from continuing the run.
        for (Item item : heap.items) {
            if (item instanceof Key && supports(item)) return item;
        }
        if (Dungeon.hero != null && Dungeon.hero.belongings.getItem(DriedRose.class) != null) {
            DriedRose.Petal petal = FpsLevelSnapshot.visibleRosePetal(heap);
            if (petal != null) return petal;
        }
        if (supports(heap.peek())) return heap.peek();
        // An unaudited pickup (e.g. a live bomb) remains untouched. It must not
        // hide progression items underneath it.
        for (Item item : heap.items) {
            if (isProgressionItem(item) && supports(item)) return item;
        }
        return null;
    }

    private static boolean isProgressionItem(Item item) {
        return item instanceof Amulet || item instanceof TengusMask || item instanceof KingsCrown
                || item instanceof CorpseDust || item instanceof CeremonialCandle
                || item instanceof DwarfToken || item instanceof Embers || item instanceof Rotberry.Seed
                || item instanceof Pickaxe || item instanceof EscapeCrystal || item instanceof DriedRose
                || item instanceof TrinketCatalyst;
    }
}
