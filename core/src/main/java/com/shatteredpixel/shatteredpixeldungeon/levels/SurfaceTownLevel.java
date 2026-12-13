package com.shatteredpixel.shatteredpixeldungeon.levels;

import com.shatteredpixel.shatteredpixeldungeon.Assets;
import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.actors.Actor;
import com.shatteredpixel.shatteredpixeldungeon.actors.Char;
import com.shatteredpixel.shatteredpixeldungeon.actors.blobs.Blob;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Mob;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.npcs.Shopkeeper;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.npcs.SurfaceShopkeeper;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.npcs.TownResident;
import com.shatteredpixel.shatteredpixeldungeon.items.Heap;
import com.shatteredpixel.shatteredpixeldungeon.items.Item;
import com.shatteredpixel.shatteredpixeldungeon.items.food.Food;
import com.shatteredpixel.shatteredpixeldungeon.levels.features.LevelTransition;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustLibrary;
import com.watabou.utils.Bundle;
import com.watabou.utils.Bundlable;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.List;
import com.watabou.noosa.audio.Music;

/** Wolf Haven: a persistent, non-combat settlement on the surface. */
public class SurfaceTownLevel extends Level {
    public static final int WIDTH = 25;
    public static final int HEIGHT = 51;
    public static final int SMALL_COURT_HEIGHT = 31;
    public static final int LEGACY_HEIGHT = 19;
    private static final int GATE = 12 + 17 * WIDTH;
    private static final int MERCHANT = 5 + 4 * WIDTH;
    private static final int[] TERRAIN_IDS = {
            Terrain.WALL, Terrain.EMPTY, Terrain.GRASS, Terrain.EMPTY_DECO, Terrain.EMPTY_SP,
            Terrain.DOOR, Terrain.STATUE, Terrain.BOOKSHELF, Terrain.BARRICADE, Terrain.WATER, Terrain.EXIT
    };
    private static native int[] nativeTownLayout(int[] previous, int[] terrainIds);
    private static native int nativeSurfaceCarRow(int width, int height);

    public static int surfaceCarRow(int width, int height) {
        RustLibrary.ensureLoaded();
        return nativeSurfaceCarRow(width, height);
    }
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

    @Override protected boolean build() {
        RustLibrary.ensureLoaded();
        setSize(WIDTH, HEIGHT);
        map = nativeTownLayout(new int[0], TERRAIN_IDS);
        if (map == null || map.length != length()) {
            throw new IllegalStateException("Invalid native Wolf Haven layout");
        }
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
        extendLegacyMotorCourt();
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
        if (width() == WIDTH && (height() == HEIGHT || height() == SMALL_COURT_HEIGHT
                || height() == LEGACY_HEIGHT)) {
            migrateSurfaceMerchant();
            addTownResidents(Dungeon.hero == null ? -1 : Dungeon.hero.pos);
        }
    }

    /**
     * Width never changes, so original coordinates, heaps, transitions and actors
     * stay valid. Leave unusual maps and size-dependent saved effects untouched.
     */
    private void extendLegacyMotorCourt() {
        if (width() != WIDTH || (height() != LEGACY_HEIGHT && height() != SMALL_COURT_HEIGHT)
                || map == null || visited == null || mapped == null
                || map.length != length() || visited.length != length() || mapped.length != length()
                || !customTiles.isEmpty() || !customTerrain.isEmpty() || !customWalls.isEmpty()) return;
        for (Blob blob : blobs.values()) {
            if (blob.cur != null) return;
        }
        RustLibrary.ensureLoaded();
        int[] expanded = nativeTownLayout(map, TERRAIN_IDS);
        if (expanded == null || expanded.length != WIDTH * HEIGHT) return;
        boolean[] oldVisited = visited;
        boolean[] oldMapped = mapped;
        setSize(WIDTH, HEIGHT);
        map = expanded;
        visited = Arrays.copyOf(oldVisited, length());
        mapped = Arrays.copyOf(oldMapped, length());
        buildFlagMaps();
        cleanWalls();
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
