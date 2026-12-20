package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.windows.WndTradeItem;
import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.actors.Char;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.Hero;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Mob;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.npcs.Blacksmith;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.npcs.Ghost;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.npcs.Imp;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.npcs.RatKing;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.npcs.Shopkeeper;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.npcs.Wandmaker;
import com.shatteredpixel.shatteredpixeldungeon.items.Heap;
import com.shatteredpixel.shatteredpixeldungeon.items.Item;
import com.shatteredpixel.shatteredpixeldungeon.levels.Level;
import com.shatteredpixel.shatteredpixeldungeon.levels.SurfaceTownLevel;
import com.shatteredpixel.shatteredpixeldungeon.messages.Messages;

/** Bridges a close-range Rust-selected cell to the original campaign dialogue or trade. */
final class FpsDungeonInteraction {

    private final Level level;
    private final Hero hero;
    private final int cell;
    private final Mob npc;
    private final Heap heap;
    private final Item item;

    private FpsDungeonInteraction(Level level, Hero hero, int cell, Mob npc, Heap heap) {
        this.level = level;
        this.hero = hero;
        this.cell = cell;
        this.npc = npc;
        this.heap = heap;
        this.item = heap == null ? null : heap.peek();
    }

    static FpsDungeonInteraction at(int cell) {
        Level level = Dungeon.level;
        Hero hero = Dungeon.hero;
        if (level == null || level instanceof SurfaceTownLevel || hero == null || !hero.isAlive()
                || !walkable(level, cell) || !walkable(level, hero.pos)) {
            return null;
        }
        Mob mob = level.findMob(cell);
        if (supportedNpc(mob) && canTalk(level, hero, cell, mob)) {
            return new FpsDungeonInteraction(level, hero, cell, mob, null);
        }
        Heap sale = level.heaps.get(cell);
        // Match the original buy action: first stand on this shop item, not
        // another tile of the shop and never on the other side of a wall.
        if (hero.pos == cell && isSale(sale) && hasKeeper(level)) {
            return new FpsDungeonInteraction(level, hero, cell, null, sale);
        }
        return null;
    }

    static FpsDungeonInteraction townTrade(int cell) {
        Level level = Dungeon.level;
        Hero hero = Dungeon.hero;
        if (!(level instanceof SurfaceTownLevel) || hero == null || !hero.isAlive()
                || cell < 0 || ((SurfaceTownLevel) level).merchantCell() != cell) return null;
        Mob keeper = level.findMob(cell);
        if (!(keeper instanceof Shopkeeper)) return null;
        FpsDungeonInteraction trade = new FpsDungeonInteraction(level, hero, cell, keeper, null);
        return trade.stillValid() ? trade : null;
    }

    private static boolean supportedNpc(Mob m) {
        return m instanceof Ghost || m instanceof Shopkeeper || m instanceof Wandmaker
                || m instanceof Blacksmith || m instanceof Imp || m instanceof RatKing;
    }

    private static boolean walkable(Level level, int cell) {
        return cell >= 0 && cell < level.length() && !level.solid[cell] && !level.pit[cell];
    }

    private static boolean canTalk(Level level, Hero hero, int cell, Mob m) {
        if (m.pos != cell || !m.isAlive() || m.invisible != 0
                || m.alignment != Char.Alignment.NEUTRAL || !m.heroShouldInteract()
                || !m.canInteract(hero)) {
            return false;
        }
        int width = level.width();
        if (hero.pos % width != cell % width && hero.pos / width != cell / width) {
            // A DDA corner can enter a diagonal cell. Don't talk through a
            // closed corner whose two intervening cells are solid.
            int flankA = hero.pos / width * width + cell % width;
            int flankB = cell / width * width + hero.pos % width;
            if (level.solid[flankA] && level.solid[flankB]) return false;
        }
        return true;
    }

    private static boolean isSale(Heap heap) {
        return heap != null && !heap.hidden && heap.type == Heap.Type.FOR_SALE
                && heap.size() == 1 && heap.peek().value() > 0;
    }

    private static boolean hasKeeper(Level level) {
        for (Mob mob : level.mobs) {
            if (mob instanceof Shopkeeper && mob.isAlive() && mob.alignment == Char.Alignment.NEUTRAL) return true;
        }
        return false;
    }

    String label() {
        if (heap != null) {
            return Messages.get(RustFpsScene.class, "dungeon_buy", Shopkeeper.sellPrice(item));
        }
        return Messages.get(RustFpsScene.class, npc instanceof Shopkeeper ? "dungeon_shop" : "dungeon_talk");
    }

    boolean stillValid() {
        if (Dungeon.level != level || Dungeon.hero != hero || !hero.isAlive()
                || !walkable(level, cell) || !walkable(level, hero.pos)) {
            return false;
        }
        if (npc != null) {
            return level.findMob(cell) == npc && canTalk(level, hero, cell, npc);
        }
        return hero.pos == cell && level.heaps.get(cell) == heap && isSale(heap)
                && heap.peek() == item && hasKeeper(level);
    }

    boolean open(Mob reservedGhostBoss) {
        if (!stillValid()) return false;
        if (npc == null) {
            GameScene.show(new WndTradeItem(heap));
        } else if (level instanceof SurfaceTownLevel && npc instanceof Shopkeeper
                && ((Shopkeeper)npc).buybackItems.isEmpty()) {
            // No history yet. Go straight to the normal priced sale confirmation.
            return Shopkeeper.sell() != null;
        } else if (npc instanceof Ghost) {
            ((Ghost)npc).interactWithQuestBoss(hero, reservedGhostBoss);
        } else {
            npc.interact(hero);
        }
        return true;
    }
}
