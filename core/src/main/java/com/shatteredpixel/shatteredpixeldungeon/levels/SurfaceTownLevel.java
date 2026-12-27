package com.shatteredpixel.shatteredpixeldungeon.levels;

import com.shatteredpixel.shatteredpixeldungeon.Assets;
import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.actors.Actor;
import com.shatteredpixel.shatteredpixeldungeon.actors.Char;
import com.shatteredpixel.shatteredpixeldungeon.actors.blobs.Blob;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.Hero;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Mob;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.npcs.Shopkeeper;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.npcs.SurfaceShopkeeper;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.npcs.TownResident;
import com.shatteredpixel.shatteredpixeldungeon.items.Heap;
import com.shatteredpixel.shatteredpixeldungeon.items.Item;
import com.shatteredpixel.shatteredpixeldungeon.items.food.Food;
import com.shatteredpixel.shatteredpixeldungeon.levels.features.LevelTransition;
import com.shatteredpixel.shatteredpixeldungeon.scenes.GameScene;
import com.shatteredpixel.shatteredpixeldungeon.utils.RoseQuest;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustLibrary;
import com.shatteredpixel.shatteredpixeldungeon.Statistics;
import com.shatteredpixel.shatteredpixeldungeon.utils.TownJukebox;
import com.watabou.noosa.Camera;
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
    public static final int HEIGHT = 181;
    public static final int PREVIOUS_HEIGHT = 155;
    public static final int LEGACY_INN_HEIGHT = 63;
    public static final int MOTOR_COURT_HEIGHT = 51;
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
    private static native int nativeGrocerCell(boolean fallback);
    private static native int[] nativeInnCells();
    private static native int[] nativeDzekCells();
    private static native int[] nativeNewYearGuests();
    private static native boolean nativeHolidayDate(int month, int day);
    private boolean holiday;
    public boolean holiday() { return holiday; }
    private static native float[] nativeInnElevations();

    // These are indices in the Rust layout descriptor, never Java map coordinates.
    private static final int GROUND_STAIR = 0, GROUND_LANDING = 1, UPPER_STAIR = 2,
            UPPER_LANDING = 3, WIDOW = 4, RETURNED = 5, BED = 6, GUEST_DOOR = 7, WIDOW_DOOR = 8;
    private int[] innCells;
    private final TownJukebox jukebox = new TownJukebox(this);

    public TownJukebox jukebox() { return jukebox; }

    private int[] inn() {
        if (width() != WIDTH || (height() != HEIGHT && height() != PREVIOUS_HEIGHT && height() != LEGACY_INN_HEIGHT)) return null;
        if (innCells == null) {
            RustLibrary.ensureLoaded();
            int[] cells = nativeInnCells();
            if (cells == null || cells.length != 9) return null;
            for (int cell : cells) {
                if (cell < 0 || cell >= length()) return null;
            }
            int downstairs = map[cells[GROUND_STAIR]];
            // The old tavern tile is deliberately retained when appending
            // upstairs to an existing save, rather than repainted.
            if ((downstairs != Terrain.EMPTY_DECO && downstairs != Terrain.EMPTY_SP && downstairs != Terrain.EMPTY)
                    || map[cells[UPPER_STAIR]] != Terrain.EMPTY_DECO) return null;
            innCells = cells;
        }
        return innCells;
    }

    public boolean hasInn() { return inn() != null; }

    public float[] innElevations() {
        return hasInn() ? nativeInnElevations() : null;
    }

    public int innGroundStair() { return hasInn() ? innCells[GROUND_STAIR] : -1; }
    public int innUpperStair() { return hasInn() ? innCells[UPPER_STAIR] : -1; }

    public boolean downstairsInnStair(int cell) {
        return cell >= 0 && cell == innUpperStair();
    }

    public boolean isInnStair(int cell) {
        return cell >= 0 && (cell == innGroundStair() || cell == innUpperStair());
    }

    /** A local staircase is visible to Hero's normal 2D transition action but is
     * never saved as an interfloor transition or considered a dungeon entrance. */
    private static final class InnStair extends LevelTransition {
        InnStair(SurfaceTownLevel level, int cell) {
            super(level, cell, Type.BRANCH_ENTRANCE, 0, 0, null);
        }
    }

    @Override public LevelTransition getTransition(int cell) {
        return isInnStair(cell) ? new InnStair(this, cell) : super.getTransition(cell);
    }

    @Override public boolean activateTransition(Hero hero, LevelTransition transition) {
        if (transition instanceof InnStair) {
            return hero.pos == transition.cell() && useInnStair(hero, transition.cell());
        }
        return super.activateTransition(hero, transition);
    }

    public boolean useInnStair(Hero hero, int cell) {
        if (!isInnStair(cell) || Dungeon.level != this || Dungeon.hero != hero
                || !hero.isAlive() || hero.rooted || locked
                || (hero.pos != cell && !adjacent(hero.pos, cell))) return false;
        return moveInnHero(hero, cell == innGroundStair() ? innCells[UPPER_LANDING] : innCells[GROUND_LANDING]);
    }

    private boolean innDestinationFree(Hero hero, int cell) {
        if (hero == null || !hero.isAlive() || Dungeon.hero != hero || Dungeon.level != this
                || cell < 0 || cell >= length() || !passable[cell] || solid[cell] || pit[cell]
                || avoid[cell] || traps.get(cell) != null) return false;
        Char occupant = Actor.findChar(cell);
        if (occupant != null && occupant != hero) return false;
        return findMob(cell) == null;
    }

    public boolean innGuestBedAvailable(Hero hero) {
        return hasInn() && innDestinationFree(hero, innCells[BED]);
    }

    public boolean enterInnGuestRoom(Hero hero) {
        return hasInn() && moveInnHero(hero, innCells[BED]);
    }

    private boolean moveInnHero(Hero hero, int cell) {
        if (!innDestinationFree(hero, cell)) return false;
        hero.interrupt();
        hero.curAction = hero.lastAction = null;
        hero.pos = cell;
        if (GameScene.isGameSceneActive() && hero.sprite != null) {
            hero.sprite.interruptMotion();
            hero.sprite.place(cell);
            if (Camera.main != null) Camera.main.snapTo(hero.sprite.center().x, hero.sprite.center().y);
            Dungeon.observe();
            hero.ready = true;
            GameScene.ready();
        }
        return true;
    }

    public static int surfaceCarRow(int width, int height) {
        RustLibrary.ensureLoaded();
        return nativeSurfaceCarRow(width, height);
    }
    public static final int STORAGE_CAPACITY = 8;
    private final ArrayList<Item> storedSupplies = new ArrayList<>();
    public long diceRounds;
    public int explorationClaims;
    public int combatClaims;

    public List<Item> storedSupplies() { return Collections.unmodifiableList(storedSupplies); }
    public boolean storeSupply(Item item) {
        if (item == null || item.quantity() <= 0 || storedSupplies.size() >= STORAGE_CAPACITY
                || storedSupplies.contains(item)) return false;
        return storedSupplies.add(item);
    }
    public boolean removeSupply(Item item) { return storedSupplies.remove(item); }

    // Optional FPS overlay only. Terrain, paths and the 2D save layout stay intact.
    private static final String SHELF_STATE = "wolf_haven_shelves_v1";
    private int shelfMask;
    public int fpsShelfMask() { return shelfMask; }
    public void fpsShelfMask(int value) { shelfMask = value; }

    @Override public void storeInBundle(Bundle bundle) {
        super.storeInBundle(bundle);
        if (shelfMask != 0) bundle.put(SHELF_STATE, shelfMask);
        bundle.put("wolf_haven_jukebox", jukebox.save());
        bundle.put("wolf_haven_supplies", storedSupplies);
        bundle.put("wolf_haven_dice", diceRounds);
        bundle.put("wolf_haven_exploration_claims", explorationClaims);
        bundle.put("wolf_haven_combat_claims", combatClaims);
    }

    @Override public void playLevelMusic() {
        // The facade source uses its own scene-owned spatial player.
        Music.INSTANCE.end();
        Music.INSTANCE.reset();
    }

    @Override public String tilesTex() { return Assets.Environment.TILES_CITY; }
    @Override public String waterTex() { return Assets.Environment.WATER_WOLF_HAVEN; }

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
        shelfMask = bundle.contains(SHELF_STATE) ? bundle.getInt(SHELF_STATE) : 0;
        extendLegacyTown();
        RustLibrary.ensureLoaded();
        jukebox.restore(bundle.getInt("wolf_haven_jukebox"));
        storedSupplies.clear();
        if (bundle.contains("wolf_haven_supplies")) {
            for (Bundlable value : bundle.getCollection("wolf_haven_supplies")) {
                if (value instanceof Item && ((Item)value).quantity() > 0) storedSupplies.add((Item)value);
            }
        }
        diceRounds = Math.max(0L, bundle.getLong("wolf_haven_dice"));
        explorationClaims = Math.max(0, Math.min(5, bundle.getInt("wolf_haven_exploration_claims")));
        combatClaims = Math.max(0, Math.min(3, bundle.getInt("wolf_haven_combat_claims")));
        // Earlier Wolf Haven saves already contain a map and real shop stock.
        // Backfill residents in-place; never regenerate the settlement or its heaps.
        if (width() == WIDTH && (height() == HEIGHT || height() == PREVIOUS_HEIGHT || height() == LEGACY_INN_HEIGHT
                || height() == MOTOR_COURT_HEIGHT || height() == SMALL_COURT_HEIGHT
                || height() == LEGACY_HEIGHT)) {
            migrateSurfaceMerchant();
            // Old saves may have lost the keeper. Never recreate bought stock.
            if (merchantCell() < 0) {
                int hero = Dungeon.hero == null ? -1 : Dungeon.hero.pos;
                for (int cell : new int[]{MERCHANT, MERCHANT - 1, MERCHANT + 1, MERCHANT - WIDTH,
                        MERCHANT - WIDTH - 1, MERCHANT - WIDTH + 1}) {
                    if (residentCellFree(cell, hero)) {
                        SurfaceShopkeeper keeper = new SurfaceShopkeeper();
                        keeper.pos = cell;
                        mobs.add(keeper);
                        break;
                    }
                }
            }
            addTownResidents(Dungeon.hero == null ? -1 : Dungeon.hero.pos);
        }
    }

    /**
     * Width never changes, so original coordinates, heaps, transitions and actors
     * stay valid. Leave unusual maps and size-dependent saved effects untouched.
     */
    private void extendLegacyTown() {
        if (width() != WIDTH || (height() != LEGACY_HEIGHT && height() != SMALL_COURT_HEIGHT
                && height() != MOTOR_COURT_HEIGHT && height() != LEGACY_INN_HEIGHT && height() != PREVIOUS_HEIGHT && height() != HEIGHT)
                || map == null || visited == null || mapped == null
                || map.length != length() || visited.length != length() || mapped.length != length()
                || !customTiles.isEmpty() || !customTerrain.isEmpty() || !customWalls.isEmpty()) return;
        for (Blob blob : blobs.values()) {
            if (blob.cur != null) return;
        }
        RustLibrary.ensureLoaded();
        int[] expanded = nativeTownLayout(map, TERRAIN_IDS);
        if (expanded == null || expanded.length != WIDTH * HEIGHT) return;
        // The native extension also upgrades an untouched hillside garden. Preserve unusual
        // campaign content attached to one of these cells by leaving the
        // entire original layout in place until the obstruction is gone.
        // Dungeon.hero.pos can still reference the floor we are leaving.
        for (int cell = 0; cell < length(); cell++) {
            if (map[cell] != expanded[cell] && (heaps.get(cell) != null || traps.get(cell) != null
                    || plants.get(cell) != null || findMob(cell) != null
                    || (height() == HEIGHT && Dungeon.hero != null && Dungeon.hero.pos == cell))) return;
        }
        if (height() == HEIGHT) {
            map = expanded;
            buildFlagMaps();
            cleanWalls();
            return;
        }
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
        if (height() == HEIGHT && map[18 + 159 * WIDTH] == Terrain.BARRICADE
                && map[22 + 159 * WIDTH] == Terrain.BARRICADE) {
            addServiceResident(TownResident.Role.DEALER, 18, 158, 18, 18, 157, 160, reservedCell);
            addServiceResident(TownResident.Role.MINER, 22, 158, 22, 22, 157, 160, reservedCell);
        }
        java.util.Calendar now = java.util.Calendar.getInstance();
        holiday = nativeHolidayDate(now.get(java.util.Calendar.MONTH) + 1, now.get(java.util.Calendar.DAY_OF_MONTH));
        int[] square = holiday ? nativeNewYearGuests() : null;
        placeGuest(TownResident.Role.WARRIOR, square, 0, 17, 13, reservedCell);
        placeGuest(TownResident.Role.MAGE, square, 1, 19, 13, reservedCell);
        placeGuest(TownResident.Role.ROGUE, square, 2, 21, 13, reservedCell);
        placeGuest(TownResident.Role.HUNTRESS, square, 3, 17, 15, reservedCell);
        placeGuest(TownResident.Role.DUELIST, square, 4, 19, 15, reservedCell);
        placeGuest(TownResident.Role.CLERIC, square, 5, 21, 15, reservedCell);
        addResident(TownResident.Role.BARKEEP, 21, 12, reservedCell);
        addResident(TownResident.Role.LIBRARIAN, 19, 4, reservedCell);
        addResident(TownResident.Role.GUARD_REIN, 10, 17, reservedCell);
        addResident(TownResident.Role.GUARD_BROOK, 14, 17, reservedCell);
        addServiceResident(TownResident.Role.MEDIC, 4, 12, 3, 7, 12, 15, reservedCell);
        addServiceResident(TownResident.Role.QUARTERMASTER, 7, 13, 3, 7, 12, 15, reservedCell);
        placeInnkeeper(reservedCell);
        addServiceResident(TownResident.Role.CONTRACT_AGENT, 17, 6, 17, 21, 3, 6, reservedCell);
        if ((height() == HEIGHT || height() == PREVIOUS_HEIGHT) && residentWithRole(TownResident.Role.GROCER) == null) {
            int cell = nativeGrocerCell(false);
            if (!residentCellFree(cell, reservedCell)) cell = nativeGrocerCell(true);
            if (residentCellFree(cell, reservedCell)) {
                mobs.add(new TownResident(TownResident.Role.GROCER, cell));
            }
        }
        ensureReturnedGhost(reservedCell, false);
        if (Statistics.dzekFreed && width() == WIDTH
                && residentWithRole(TownResident.Role.DZEK_FREE) == null) {
            int[] candidates = nativeDzekCells();
            if (candidates == null) return;
            for (int cell : candidates) {
                if (residentCellFree(cell, reservedCell)) {
                    mobs.add(new TownResident(TownResident.Role.DZEK_FREE, cell));
                    break;
                }
            }
        }
    }

    public TownResident residentWithRole(TownResident.Role role) {
        for (Mob mob : mobs) {
            if (mob instanceof TownResident && ((TownResident)mob).role == role) return (TownResident)mob;
        }
        return null;
    }

    private void placeInnkeeper(int reservedCell) {
        TownResident keeper = residentWithRole(TownResident.Role.INNKEEPER);
        if (hasInn()) {
            if (keeper != null && isInnHost(keeper)) return;
            int cell = innCells[WIDOW];
            if (residentCellFree(cell, reservedCell)) {
                // The level is being created/restored, before the actor graph
                // attaches. Reuse the saved actor and its dialogue state.
                if (keeper == null) mobs.add(new TownResident(TownResident.Role.INNKEEPER, cell));
                else keeper.pos = cell;
                return;
            }
        }
        // A nonstandard map or blocked room keeps the original service.
        addServiceResident(TownResident.Role.INNKEEPER, 20, 12, 17, 21, 12, 15, reservedCell);
    }

    public boolean isInnHost(TownResident resident) {
        return hasInn() && resident != null && resident.role == TownResident.Role.INNKEEPER
                && resident.pos == innCells[WIDOW] && residentAt(resident.pos) == resident;
    }

    /** At most one mortal resident, restored from the run's canonical quest
     * phase, not from an item or a second copy of the ghost companion. */
    public void ensureReturnedGhost(int reservedCell, boolean live) {
        if (!hasInn() || !RoseQuest.isReunited(Dungeon.hero)
                || residentWithRole(TownResident.Role.RETURNED_GHOST) != null) return;
        int cell = availableReturnCell(reservedCell);
        if (cell < 0) return;
        TownResident returned = new TownResident(TownResident.Role.RETURNED_GHOST, cell);
        if (live && Dungeon.level == this && GameScene.isGameSceneActive()) {
            GameScene.add(returned);
        } else {
            mobs.add(returned);
            if (live && Dungeon.level == this) Actor.add(returned);
        }
    }

    private int availableReturnCell(int reservedCell) {
        if (!hasInn()) return -1;
        int preferred = innCells[RETURNED];
        if (residentCellFree(preferred, reservedCell)) return preferred;
        // Try only neighboring floor within the same room; never put an
        // immovable resident in either shared hallway or doorway.
        for (int cell : new int[]{preferred - width(), preferred + width()}) {
            if (cell / width() < innCells[WIDOW_DOOR] / width() && residentCellFree(cell, reservedCell)) {
                return cell;
            }
        }
        return -1;
    }

    public boolean canHostReunion(int reservedCell) {
        return availableReturnCell(reservedCell) >= 0;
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

    // Creation and restore run before the scene attaches sprites to the actors.
    private void placeGuest(TownResident.Role role, int[] square, int index,
                            int barX, int barY, int reservedCell) {
        TownResident guest = residentWithRole(role);
        if (square != null && square.length == 12) {
            for (int i = 2 * index; i < 2 * index + 2; i++) {
                int cell = square[i];
                if (guest != null && guest.pos == cell) return;
                if (!residentCellFree(cell, reservedCell) || plants.get(cell) != null) continue;
                if (guest == null) mobs.add(new TownResident(role, cell));
                else guest.pos = cell;
                return;
            }
        }
        if (guest == null) addResident(role, barX, barY, reservedCell);
        else if (!holiday && (guest.pos / WIDTH < 12 || guest.pos % WIDTH < 17)) {
            // A saved visitor keeps dialogue progress when returning to the tavern.
            int seat = barX + barY * WIDTH;
            if (residentCellFree(seat, reservedCell) && plants.get(seat) == null) guest.pos = seat;
        }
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
        if (cell < 0 || cell >= length() || cell == reservedCell || !passable[cell] || solid[cell] || avoid[cell]
                || (hasInn() && (isInnStair(cell) || cell == innCells[GROUND_LANDING] || cell == innCells[UPPER_LANDING]
                || cell == innCells[GUEST_DOOR] || cell == innCells[WIDOW_DOOR] || cell == innCells[BED]))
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
