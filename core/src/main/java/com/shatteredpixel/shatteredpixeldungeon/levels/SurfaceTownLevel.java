package com.shatteredpixel.shatteredpixeldungeon.levels;

import com.shatteredpixel.shatteredpixeldungeon.Assets;
import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.actors.Actor;
import com.shatteredpixel.shatteredpixeldungeon.actors.Char;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Mob;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.npcs.Shopkeeper;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.npcs.SurfaceShopkeeper;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.npcs.TownResident;
import com.shatteredpixel.shatteredpixeldungeon.items.Heap;
import com.shatteredpixel.shatteredpixeldungeon.items.Item;
import com.shatteredpixel.shatteredpixeldungeon.items.food.Food;
import com.shatteredpixel.shatteredpixeldungeon.levels.features.LevelTransition;
import com.watabou.utils.Bundle;
import com.watabou.utils.Bundlable;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import com.watabou.noosa.audio.Music;

/** Wolf Haven: a persistent, non-combat settlement on the surface. */
public class SurfaceTownLevel extends Level {
    public static final int WIDTH = 25;
    public static final int HEIGHT = 31;
    public static final int LEGACY_HEIGHT = 19;
    private static final int GATE = 12 + 17 * WIDTH;
    private static final int MERCHANT = 5 + 4 * WIDTH;
    public static final int STORAGE_CAPACITY = 8;
    private final ArrayList<Item> storedSupplies = new ArrayList<>();
    public int explorationClaims;
    public int combatClaims;

    public List<Item> storedSupplies() { return Collections.unmodifiableList(storedSupplies); }
    public boolean storeSupply(Item item) {
        if (item == null || item.quantity() <= 0 || storedSupplies.size() >= STORAGE_CAPACITY
                || storedSupplies.contains(item)) return false;
        return storedSupplies.add(item);
    }
    public boolean removeSupply(Item item) { return storedSupplies.remove(item); }

    @Override public void storeInBundle(Bundle bundle) {
        super.storeInBundle(bundle);
        bundle.put("wolf_haven_supplies", storedSupplies);
        bundle.put("wolf_haven_exploration_claims", explorationClaims);
        bundle.put("wolf_haven_combat_claims", combatClaims);
    }

    @Override public void playLevelMusic() {
        Music.INSTANCE.play(Assets.Music.WOLF_HAVEN_NORDIC, true);
    }

    @Override public String tilesTex() { return Assets.Environment.TILES_CITY; }
    @Override public String waterTex() { return Assets.Environment.WATER_CITY; }

    private void fill(int x0, int y0, int x1, int y1, int terrain) {
        for (int y = y0; y <= y1; y++) {
            for (int x = x0; x <= x1; x++) {
                map[x + y * width()] = terrain;
            }
        }
    }

    private void building(int x0, int y0, int x1, int y1, int doorX, int doorY) {
        fill(x0, y0, x1, y1, Terrain.WALL);
        fill(x0 + 1, y0 + 1, x1 - 1, y1 - 1, Terrain.EMPTY_SP);
        map[doorX + doorY * width()] = Terrain.DOOR;
    }

    @Override protected boolean build() {
        setSize(WIDTH, HEIGHT);
        fill(1, 1, 23, HEIGHT - 2, Terrain.EMPTY);
        // Southern motor court, separated from the residential buildings.
        fill(2, 19, 22, 28, Terrain.EMPTY_DECO);
        fill(1, 19, 1, 29, Terrain.GRASS);
        fill(23, 19, 23, 29, Terrain.GRASS);
        fill(2, 29, 22, 29, Terrain.GRASS);
        // Market, archive, warehouse and the Howling Wolf tavern surround a central plaza.
        building(2, 2, 8, 7, 5, 7);
        building(16, 2, 22, 7, 19, 7);
        building(2, 11, 8, 16, 5, 11);
        building(16, 11, 22, 16, 19, 11);

        fill(3, 3, 7, 3, Terrain.EMPTY_DECO);
        map[3 + 4 * WIDTH] = Terrain.STATUE;
        map[7 + 4 * WIDTH] = Terrain.STATUE;
        fill(17, 3, 21, 3, Terrain.BOOKSHELF);
        map[17 + 5 * WIDTH] = Terrain.BOOKSHELF;
        map[21 + 5 * WIDTH] = Terrain.BOOKSHELF;
        map[3 + 14 * WIDTH] = Terrain.BARRICADE;
        map[7 + 14 * WIDTH] = Terrain.BARRICADE;
        // Tavern: seat markers use existing decorative floor tiles; solid
        // counter and table proxies leave an aisle between the residents.
        for (int x = 17; x <= 21; x += 2) {
            map[x + 13 * WIDTH] = Terrain.EMPTY_DECO;
            map[x + 15 * WIDTH] = Terrain.EMPTY_DECO;
        }
        map[17 + 14 * WIDTH] = Terrain.STATUE;
        map[21 + 14 * WIDTH] = Terrain.STATUE;
        map[21 + 12 * WIDTH] = Terrain.EMPTY_DECO;
        map[17 + 12 * WIDTH] = Terrain.BARRICADE;

        // Paved walkways connect the gate, central square and building doors.
        // Decorative floor remains passable and never changes the town topology.
        fill(12, 11, 12, 16, Terrain.EMPTY_DECO);
        fill(5, 8, 10, 8, Terrain.EMPTY_DECO);
        fill(14, 8, 19, 8, Terrain.EMPTY_DECO);
        fill(5, 10, 10, 10, Terrain.EMPTY_DECO);
        fill(14, 10, 19, 10, Terrain.EMPTY_DECO);

        // Shallow fountain and small garden beds. Keep both side streets open.
        fill(11, 8, 13, 10, Terrain.WATER);
        map[12 + 9 * WIDTH] = Terrain.STATUE;
        fill(2, 8, 4, 9, Terrain.GRASS);
        fill(20, 8, 22, 9, Terrain.GRASS);
        map[10 + 3 * WIDTH] = Terrain.STATUE;
        map[14 + 3 * WIDTH] = Terrain.STATUE;

        map[GATE] = Terrain.EXIT;
        // The surface entrance on floor 1 is the correct return point,
        // not that floor's exit to depth 2.
        transitions.add(new LevelTransition(this, GATE,
                LevelTransition.Type.REGULAR_EXIT, 1, 0, LevelTransition.Type.SURFACE));
        return true;
    }

    @Override public Mob createMob() { return null; }
    @Override public Actor addRespawner() { return null; }
    @Override public int randomRespawnCell(Char ch) { return GATE - width(); }

    @Override protected void createMobs() {
        if (merchantCell() < 0) {
            Shopkeeper keeper = new SurfaceShopkeeper();
            keeper.pos = MERCHANT;
            mobs.add(keeper);
        }
        addTownResidents(-1);
    }

    @Override public void restoreFromBundle(Bundle bundle) {
        super.restoreFromBundle(bundle);
        storedSupplies.clear();
        if (bundle.contains("wolf_haven_supplies")) {
            for (Bundlable value : bundle.getCollection("wolf_haven_supplies")) {
                if (value instanceof Item && ((Item)value).quantity() > 0) storedSupplies.add((Item)value);
            }
        }
        explorationClaims = Math.max(0, Math.min(5, bundle.getInt("wolf_haven_exploration_claims")));
        combatClaims = Math.max(0, Math.min(3, bundle.getInt("wolf_haven_combat_claims")));
        // Earlier Wolf Haven saves already contain a map and real shop stock.
        // Backfill residents in-place; never regenerate the settlement or its heaps.
        if (width() == WIDTH && (height() == HEIGHT || height() == LEGACY_HEIGHT)) {
            migrateSurfaceMerchant();
            addTownResidents(Dungeon.hero == null ? -1 : Dungeon.hero.pos);
        }
    }

    private void migrateSurfaceMerchant() {
        // Replace only the legacy merchant in this surface map, preserving its
        // complete saved state and stock. Never call destroy(), which removes stock.
        for (Mob mob : mobs.toArray(new Mob[0])) {
            if (mob.getClass() == Shopkeeper.class) {
                Bundle saved = new Bundle();
                mob.storeInBundle(saved);
                SurfaceShopkeeper replacement = new SurfaceShopkeeper();
                replacement.restoreFromBundle(saved);
                mobs.remove(mob);
                mobs.add(replacement);
            }
        }
    }

    private void addTownResidents(int reservedCell) {
        addResident(TownResident.Role.WARRIOR, 17, 13, reservedCell);
        addResident(TownResident.Role.MAGE, 19, 13, reservedCell);
        addResident(TownResident.Role.ROGUE, 21, 13, reservedCell);
        addResident(TownResident.Role.HUNTRESS, 17, 15, reservedCell);
        addResident(TownResident.Role.DUELIST, 19, 15, reservedCell);
        addResident(TownResident.Role.CLERIC, 21, 15, reservedCell);
        addResident(TownResident.Role.BARKEEP, 21, 12, reservedCell);
        addResident(TownResident.Role.LIBRARIAN, 19, 4, reservedCell);
        addResident(TownResident.Role.GUARD_REIN, 10, 17, reservedCell);
        addResident(TownResident.Role.GUARD_BROOK, 14, 17, reservedCell);
        addServiceResident(TownResident.Role.MEDIC, 4, 12, 3, 7, 12, 15, reservedCell);
        addServiceResident(TownResident.Role.QUARTERMASTER, 7, 13, 3, 7, 12, 15, reservedCell);
        addServiceResident(TownResident.Role.INNKEEPER, 20, 12, 17, 21, 12, 15, reservedCell);
        addServiceResident(TownResident.Role.CONTRACT_AGENT, 17, 6, 17, 21, 3, 6, reservedCell);
    }

    private void addServiceResident(TownResident.Role role, int x, int y,
                                    int minX, int maxX, int minY, int maxY, int reservedCell) {
        for (Mob mob : mobs) {
            if (mob instanceof TownResident && ((TownResident)mob).role == role) return;
        }
        int best = -1;
        int distance = Integer.MAX_VALUE;
        for (int row = minY; row <= maxY; row++) {
            for (int col = minX; col <= maxX; col++) {
                // Keep every building entrance and central interior aisle clear.
                if (col == 5 || col == 19) continue;
                int cell = col + row * width();
                int d = Math.abs(col - x) + Math.abs(row - y);
                if (d < distance && residentCellFree(cell, reservedCell)) {
                    best = cell;
                    distance = d;
                }
            }
        }
        if (best >= 0) mobs.add(new TownResident(role, best));
    }

    private void addResident(TownResident.Role role, int x, int y, int reservedCell) {
        for (Mob mob : mobs) {
            if (mob instanceof TownResident && ((TownResident) mob).role == role) return;
        }
        int cell = x + y * width();
        if (!residentCellFree(cell, reservedCell)) {
            // A legacy save may have the hero, a visitor or dropped loot on a
            // seat. Find the closest free floor in the same building instead.
            int firstRow = role.isGuard() ? 17 : role == TownResident.Role.LIBRARIAN ? 3 : 12;
            int lastRow = role.isGuard() ? 17 : role == TownResident.Role.LIBRARIAN ? 6 : 15;
            int doorwayRow = role == TownResident.Role.LIBRARIAN ? 6 : 12;
            int bestDistance = Integer.MAX_VALUE;
            cell = -1;
            for (int row = firstRow; row <= lastRow; row++) {
                for (int col = role.isGuard() ? 9 : 17; col <= (role.isGuard() ? 15 : 21); col++) {
                    if (role.isGuard() && (col == 11 || col == 12 || col == 13)) continue;
                    // Leave the sole doorway's inside tile open in legacy 2D.
                    if (col == 19 && row == doorwayRow) continue;
                    int candidate = col + row * width();
                    int distance = Math.abs(col - x) + Math.abs(row - y);
                    if (distance < bestDistance && residentCellFree(candidate, reservedCell)) {
                        cell = candidate;
                        bestDistance = distance;
                    }
                }
            }
        }
        if (cell >= 0) mobs.add(new TownResident(role, cell));
    }

    private boolean residentCellFree(int cell, int reservedCell) {
        if (cell == reservedCell || !passable[cell] || solid[cell] || avoid[cell]
                || heaps.get(cell) != null || traps.get(cell) != null) return false;
        for (Mob mob : mobs) {
            if (mob.pos == cell) return false;
        }
        return true;
    }

    public TownResident residentAt(int cell) {
        for (Mob mob : mobs) {
            if (mob instanceof TownResident && mob.pos == cell && mob.isAlive()) {
                return (TownResident) mob;
            }
        }
        return null;
    }

    @Override protected void createItems() {
        // Real, finite shop inventory saved with this Level. No free respawn loot.
        stock(new Food(), 4 + 5 * WIDTH);
        stock(new Food(), 6 + 5 * WIDTH);
    }

    private void stock(Item item, int cell) {
        Heap heap = drop(item, cell);
        if (heap.size() > 0) heap.type = Heap.Type.FOR_SALE;
    }

    public int merchantCell() {
        for (Mob mob : mobs) {
            if (mob instanceof Shopkeeper && mob.isAlive()) return mob.pos;
        }
        return -1;
    }
}
