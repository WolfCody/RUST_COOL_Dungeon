package com.shatteredpixel.shatteredpixeldungeon.fps;

import com.shatteredpixel.shatteredpixeldungeon.items.quest.CeremonialCandle;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Elemental;
import com.badlogic.gdx.utils.IntMap;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Charm;
import com.shatteredpixel.shatteredpixeldungeon.items.scrolls.exotic.ScrollOfSirensSong;
import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.actors.Actor;
import com.shatteredpixel.shatteredpixeldungeon.actors.Char;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Cripple;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Degrade;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.FlavourBuff;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Hex;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Vulnerable;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Weakness;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.Hero;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.npcs.Ghost;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Mob;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Wraith;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.DM300;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Pylon;
import com.shatteredpixel.shatteredpixeldungeon.levels.CavesBossLevel;
import com.shatteredpixel.shatteredpixeldungeon.levels.CityBossLevel;
import com.shatteredpixel.shatteredpixeldungeon.levels.HallsBossLevel;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.DwarfKing;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.npcs.NPC;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.npcs.TownResident;
import com.shatteredpixel.shatteredpixeldungeon.items.Heap;
import com.shatteredpixel.shatteredpixeldungeon.items.LostBackpack;
import com.shatteredpixel.shatteredpixeldungeon.items.OperatorRadio;
import com.shatteredpixel.shatteredpixeldungeon.items.Item;
import com.shatteredpixel.shatteredpixeldungeon.items.artifacts.DriedRose;
import com.shatteredpixel.shatteredpixeldungeon.items.keys.Key;
import com.shatteredpixel.shatteredpixeldungeon.items.bags.Bag;
import com.shatteredpixel.shatteredpixeldungeon.levels.Level;
import com.shatteredpixel.shatteredpixeldungeon.levels.PrisonBossLevel;
import com.shatteredpixel.shatteredpixeldungeon.levels.SurfaceTownLevel;
import com.shatteredpixel.shatteredpixeldungeon.levels.SewerLevel;
import com.shatteredpixel.shatteredpixeldungeon.levels.MiningLevel;
import com.shatteredpixel.shatteredpixeldungeon.levels.Terrain;
import com.shatteredpixel.shatteredpixeldungeon.sprites.ItemSpriteSheet;
import com.shatteredpixel.shatteredpixeldungeon.tiles.DungeonTileSheet;
import com.shatteredpixel.shatteredpixeldungeon.QuickSlot;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustLibrary;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.BitSet;
import java.util.Comparator;

/**
 * Read-only adapter from the active turn-based dungeon floor to the Rust FPS runtime.
 *
 * The legacy level remains authoritative and untouched. Rust receives a compact
 * collision and enemy-placement snapshot, then owns all real-time FPS behavior.
 */
public final class FpsLevelSnapshot {

    public static final int ENEMY_STRIDE = 6;
    public static final int ENEMY_RECORDS_START = 1;
    private static final int ENEMY_MAX_HP_MARKER = -1;
    public static final int MAX_ENEMIES = 32;
    private static final int MAX_RESERVED_WRAITHS = 8;
    public static final int ITEM_STRIDE = 5;
    public static final int MAX_ITEMS = 64;
    public static final int BACKPACK_STRIDE = 8;
    public static final int MAX_BACKPACK_ITEMS = 32;

    /** Exact generated Level instance whose campaign snapshot this FPS session owns. */
    private final Level sourceLevel;
    private final boolean summonRoster;
    // FPS-only, non-persistent render probe on a reserved clear courtyard.
    private final boolean surfaceCarEnabled;
    private static final int CAR_X = 10, CAR_W = 4, CAR_H = 2;
    private final int surfaceCarRow;
    public float surfaceCarCenterY() { return surfaceCarRow + 1f; }
    public final int width;
    public final int height;
    /** Original campaign identity; the Java generator remains authoritative. */
    public final long worldSeed;
    public final int depth;
    public final int branch;
    public final int entranceCell;
    public final int exitCell;
    public final int[] tileTypes;
    /** Per-cell tile-atlas regions matching the original 2D terrain renderer. */
    public final int[] floorTileVisuals;
    public final int[] wallTileVisuals;
    private long tileVisualRevision;
    public long tileVisualRevision() { return tileVisualRevision; }
    public final String wallTexturePath;
    public final String waterTexturePath;
    public final float playerX;
    public final float playerY;
    public final float playerYaw;
    public final int playerHp;
    public final int playerMaxHp;
    public final boolean[] solid;
    /** Exact legacy Ballistica flags; unlike movement solid, pits remain separately represented. */
    public final boolean[] ballisticaSolid;
    public final boolean[] passable;
    public final boolean[] avoid;
    /** Living non-player characters not simulated by Rust; they still block legacy Ballistica traces. */
    public int[] staticOccupiedCells;
    /** Per-cell floor/ceiling elevations in Rust world units. Current campaign generator supplies a flat floor. */
    public final float[] floorHeights;
    public final float[] ceilingHeights;
    /** Stair direction: -1 = none, 0 = +X, 1 = -X, 2 = +Y, 3 = -Y. */
    public final int[] stairDirections;
    /** Stair count 0 = none; valid stair profiles use 1..16 steps. */
    public final int[] stairStepCounts;
    /** Positive elevation per stair tread, in Rust world units. */
    public final float[] stairRisePerSteps;
    public final int[] enemyData;
    /** Live original Mob references in the same order as enemyData. */
    public final Mob[] enemyRefs;
    public final Mob reservedGhostBoss;
    private final float[] enemyRolls;
    private int[] enemySyncData;
    private final ArrayList<Heap> itemSyncCandidates = new ArrayList<>();
    private final ItemUpload itemSync = new ItemUpload();

    /** Borrowed render-thread packet; both arrays have exactly the active heap count. */
    public static final class ItemUpload {
        private int[] records = new int[0];
        private int[] sprites = new int[0];
        public int[] records() { return records; }
        public int[] sprites() { return sprites; }
    }
    public final int totalEnemies;
    /** [cellX, cellY, Heap.Type ordinal, stack count, top-item visual kind] per visible heap. */
    public final int[] itemData;
    public final int totalItemHeaps;
    /** [instance id, type id, similarity key, qty, stackable, unique, kept, bag capacity]. */
    /** First word is the campaign pack capacity; the rest is a bounded visual snapshot. */
    public final int[] backpackData;
    public final String[] backpackNames;
    /** Remaining campaign debuffs in turn units: Weakness, Vulnerable, Hex, Degrade, Cripple. */
    public final float[] playerStatusEffects;

    public float initialCrippleSeconds() {
        return playerStatusEffects[4];
    }

    private FpsLevelSnapshot(Level sourceLevel, int width, int height,
                             long worldSeed, int depth, int branch,
                             int entranceCell, int exitCell, int[] tileTypes, String wallTexturePath,
                             float playerX, float playerY, int playerHp, int playerMaxHp,
                             float[] playerStatusEffects, boolean[] solid,
                             boolean[] ballisticaSolid, boolean[] passable, boolean[] avoid,
                             int[] staticOccupiedCells,
                             int[] enemyData, Mob[] enemyRefs, Mob reservedGhostBoss, int totalEnemies,
                             boolean summonRoster,
                             int[] itemData, int totalItemHeaps,
                             int[] backpackData, String[] backpackNames) {
        this.sourceLevel = sourceLevel;
        this.summonRoster = summonRoster;
        this.width = width;
        this.height = height;
        this.worldSeed = worldSeed;
        this.depth = depth;
        this.branch = branch;
        this.entranceCell = entranceCell;
        this.exitCell = exitCell;
        this.tileTypes = tileTypes;
        this.surfaceCarRow = sourceLevel instanceof SurfaceTownLevel
                ? SurfaceTownLevel.surfaceCarRow(width, height) : -1;
        this.surfaceCarEnabled = surfaceCarRow >= 0
                && tileTypes[surfaceCarRow * width + CAR_X] == Terrain.CUSTOM_DECO;
        this.wallTexturePath = wallTexturePath;
        this.waterTexturePath = sourceLevel.waterTex();
        this.floorTileVisuals = new int[width * height];
        this.wallTileVisuals = new int[width * height];
        this.playerX = playerX;
        this.playerY = playerY;
        this.playerYaw = 0.0f;
        this.playerHp = playerHp;
        this.playerMaxHp = Math.max(1, playerMaxHp);
        this.playerStatusEffects = playerStatusEffects.clone();
        this.solid = solid;
        this.ballisticaSolid = ballisticaSolid;
        this.passable = passable;
        this.avoid = avoid;
        this.staticOccupiedCells = staticOccupiedCells;
        int area = width * height;
        this.floorHeights = new float[area];
        this.ceilingHeights = new float[area];
        Arrays.fill(this.ceilingHeights, 2.8f);
        this.stairDirections = new int[area];
        Arrays.fill(this.stairDirections, -1);
        this.stairStepCounts = new int[area];
        this.stairRisePerSteps = new float[area];
        this.enemyData = enemyData;
        this.enemyRefs = enemyRefs;
        this.reservedGhostBoss = reservedGhostBoss;
        enemyRolls = new float[enemyRefs.length];
        this.totalEnemies = totalEnemies;
        this.itemData = itemData;
        this.totalItemHeaps = totalItemHeaps;
        this.backpackData = backpackData;
        this.backpackNames = backpackNames;
        if (sourceLevel instanceof SurfaceTownLevel) {
            applyInnElevations((SurfaceTownLevel)sourceLevel);
        } else if (sourceLevel instanceof SewerLevel && depth >= 1 && depth <= 4 && branch == 0) {
            applyDungeonElevations();
        }
        // Match GameScene's deterministic per-floor 2D tile variation setup.
        DungeonTileSheet.setupVariance(width * height, Dungeon.seedCurDepth());
        refreshCurrentTileVisuals();
    }

    private static native float[] nativeCorridorElevations(long seed, int depth,
            int width, int height, int[] tiles);

    private void applyDungeonElevations() {
        RustLibrary.ensureLoaded();
        float[] patch = nativeCorridorElevations(worldSeed, depth, width, height, tileTypes);
        if (patch == null || patch.length == 0) return;
        if (patch.length < 18 || patch.length > 210 || patch.length % 6 != 0) {
            throw new IllegalStateException("Invalid native corridor metadata");
        }
        // Rows: cell, base floor, ceiling, direction (-1 for flat), steps, rise.
        for (int i = 0; i < patch.length; i += 6) {
            int cell = (int)patch[i];
            setCellElevation(cell, patch[i + 1], patch[i + 2]);
            int direction = (int)patch[i + 3];
            if (direction >= 0) {
                setStairProfile(cell, direction, (int)patch[i + 4], patch[i + 5]);
            }
        }
    }

    // The same native footprint that defines elevations also scopes the
    // floor's Java-owned peaceful sprites; never drop the actors themselves.
    private BitSet hiddenInnSprites;

    private void applyInnElevations(SurfaceTownLevel town) {
        float[] inn = town.innElevations();
        if (inn == null || inn.length <= 4 || !Float.isFinite(inn[0])
                || !Float.isFinite(inn[1]) || !Float.isFinite(inn[2])
                || !Float.isFinite(inn[3]) || inn[1] >= inn[2] || inn[3] <= 0f) return;
        int start = (int)inn[0];
        if (start < 0 || start >= floorHeights.length) return;
        // Only the cells in Rust's upper-storey footprint are elevated.
        BitSet upperInn = new BitSet(floorHeights.length);
        for (int i = 4; i < inn.length; i++) {
            int cell = (int)inn[i];
            setCellElevation(cell, inn[1], inn[2]);
            upperInn.set(cell);
        }
        int spawnCell = (int)playerX + (int)playerY * width;
        hiddenInnSprites = upperInn.get(spawnCell) ? null : upperInn;
        int bottom = town.innGroundStair();
        int top = town.innUpperStair();
        if (bottom >= 0 && !solid[bottom]) setStairProfile(bottom, 2, 4, inn[3]);
        if (top >= start && !solid[top]) {
            setCellElevation(top, inn[1] - 4 * inn[3], inn[2]);
            setStairProfile(top, 3, 4, inn[3]);
        }
    }

    public static FpsLevelSnapshot captureCurrentFloor() {
        Level level = Dungeon.level;
        Hero hero = Dungeon.hero;
        if (level == null || hero == null || !hero.isAlive()) {
            throw new IllegalStateException("An active living dungeon floor is required for FPS preview");
        }
        int width = level.width();
        int height = level.height();
        long area = (long)width * height;
        if (width <= 0 || height <= 0 || area > 65_536L
                || level.map == null || level.map.length != area
                || level.solid == null || level.solid.length != area
                || level.passable == null || level.passable.length != area
                || level.avoid == null || level.avoid.length != area) {
            throw new IllegalStateException("Invalid FPS floor snapshot: " + width + "x" + height
                    + ", map=" + (level.map == null ? -1 : level.map.length)
                    + ", solid=" + (level.solid == null ? -1 : level.solid.length)
                    + ", passable=" + (level.passable == null ? -1 : level.passable.length)
                    + ", avoid=" + (level.avoid == null ? -1 : level.avoid.length));
        }
        ensureOperatorRadio(hero);

        // The FPS camera may be entered while the Hero is standing in a
        // closed doorway. Open that exact cell through Level's data/flag path
        // only: Door.enter() also refreshes the legacy 2D CharSprite/FOV scene,
        // which is not active while Rust owns the real-time scene.
        if (hero.pos >= 0 && hero.pos < level.map.length
                && level.map[hero.pos] == Terrain.DOOR) {
            Level.set(hero.pos, Terrain.OPEN_DOOR, level);
        }

        int[] tileTypes = level.map.clone();
        boolean[] solid = new boolean[(int)area];
        boolean[] ballisticaSolid = level.solid.clone();
        boolean[] passable = level.passable.clone();
        boolean[] avoid = level.avoid.clone();
        for (int cell = 0; cell < solid.length; cell++) {
            // Level.solid includes closed doors and blocking decorations even
            // where passability alone would incorrectly treat a door as open.
            solid[cell] = level.solid[cell]
                    || (level.pit != null && level.pit.length == solid.length && level.pit[cell]);
        }

        projectCityThrone(level, tileTypes, solid, ballisticaSolid, passable);

        if (canPlaceSurfaceCar(level)) {
            markSurfaceCar(width, SurfaceTownLevel.surfaceCarRow(width, height), tileTypes, solid, ballisticaSolid, passable);
        }

        // Resume the exact active floor at the Hero's current cell. The map,
        // mobs, heaps and deterministic seed still come from the original Level.
        int requestedEntrance = hero.pos >= 0 && hero.pos < solid.length
                ? hero.pos : level.entrance;
        int entranceCell = nearestWalkableCell(requestedEntrance, width, height, solid);
        if (entranceCell < 0) {
            entranceCell = nearestWalkableCell(hero.pos, width, height, solid);
        }
        if (entranceCell < 0) {
            throw new IllegalStateException("No safe FPS spawn cell exists near the level entrance");
        }
        int requestedExit = level instanceof SurfaceTownLevel ? level.exit() : level.exit;
        int exitCell = requestedExit >= 0 && requestedExit < solid.length ? requestedExit : -1;

        ArrayList<Mob> candidates = new ArrayList<>();
        for (Mob mob : level.mobs) {
            if (mob == null || (mob.alignment != Char.Alignment.ENEMY && !sirenAlly(mob)
                    && !(level instanceof CavesBossLevel && mob instanceof Pylon)) || !mob.isAlive()) {
                continue;
            }
            if (mob.pos < 0 || mob.pos >= solid.length || solid[mob.pos]) {
                continue;
            }
            candidates.add(mob);
        }

        final int spawnCell = entranceCell;
        candidates.sort(Comparator.comparingLong(mob -> distanceSquared(
                mob.pos % width, mob.pos / width,
                spawnCell % width, spawnCell / width)));

        // Reserve a stable native actor slot for Tengu before he enters the map.
        // Native creation needs positive HP; the scene hides the slot before its first step.
        if (level instanceof PrisonBossLevel) {
            Mob tengu = ((PrisonBossLevel)level).fpsTengu();
            if (tengu != null) {
                candidates.remove(tengu);
                candidates.add(0, tengu);
            }
        }
        // Like Tengu, DM-300 has a stable slot before the arena seal spawns him.
        // Neutral pylons retain slots too, becoming live targets on activation.
        if (level instanceof CavesBossLevel) {
            DM300 boss = ((CavesBossLevel) level).fpsBoss();
            if (boss != null) {
                candidates.remove(boss);
                candidates.add(0, boss);
            }
        }
        Mob reservedGhostBoss = null;
        for (Mob mob : level.mobs) {
            if (mob instanceof Ghost && mob.isAlive()) {
                reservedGhostBoss = Ghost.Quest.reserveFpsBoss();
                break;
            }
        }
        // Keep the JNI actor count and order stable when the original quest spawns its monster.
        if (reservedGhostBoss != null) {
            reservedGhostBoss.pos = entranceCell;
            candidates.add(0, reservedGhostBoss);
        }

        int selectedCount = Math.min(MAX_ENEMIES, candidates.size());
        // These arenas have no initial actor, then spawn a boss and several
        // generations of summons. The JNI roster size stays constant.
        int reserve = 0;
        for (Heap heap : level.heaps.valueList()) {
            reserve = Math.min(MAX_RESERVED_WRAITHS, reserve + heap.possibleOpeningWraiths());
            if (reserve == MAX_RESERVED_WRAITHS) break;
        }
        // Reserve independently of chest wraiths, including after a mid-ritual save.
        if (CeremonialCandle.hasRitualSite()) reserve++;
        int slotCount = usesDynamicBossRoster(level) ? MAX_ENEMIES
                : Math.min(MAX_ENEMIES, selectedCount + reserve);
        int[] enemyData = new int[ENEMY_RECORDS_START + slotCount * ENEMY_STRIDE];
        enemyData[0] = ENEMY_MAX_HP_MARKER;
        Mob[] enemyRefs = new Mob[slotCount];
        for (int i = 0; i < selectedCount; i++) {
            Mob mob = candidates.get(i);
            enemyRefs[i] = mob;
            int offset = ENEMY_RECORDS_START + i * ENEMY_STRIDE;
            int spawn = mob.pos >= 0 && mob.pos < solid.length && !solid[mob.pos]
                    ? mob.pos : entranceCell;
            enemyData[offset] = spawn % width;
            enemyData[offset + 1] = spawn / width;
            enemyData[offset + 2] = Math.max(1, mob.HP);
            enemyData[offset + 3] = campaignEnemyProfile(mob);
            enemyData[offset + 4] = enemyVisualKind(mob);
            enemyData[offset + 5] = Math.max(enemyData[offset + 2], mob.HT);
        }

        // Native construction uses a positive health placeholder; all reserved
        // rows are deactivated before the first rendered frame or simulation.
        for (int i = selectedCount; i < slotCount; i++) {
            int offset = ENEMY_RECORDS_START + i * ENEMY_STRIDE;
            enemyData[offset] = entranceCell % width;
            enemyData[offset + 1] = entranceCell / width;
            enemyData[offset + 2] = 1;
            enemyData[offset + 5] = 1;
        }
        int[] staticOccupiedCells = captureStaticOccupiedCells(hero, enemyRefs, solid.length);

        final boolean carriesRose = hero.belongings.getItem(DriedRose.class) != null;
        ArrayList<Heap> itemCandidates = visibleItemHeaps(level, entranceCell, carriesRose);

        int selectedItems = Math.min(MAX_ITEMS, itemCandidates.size());
        int[] itemData = new int[selectedItems * ITEM_STRIDE];
        for (int i = 0; i < selectedItems; i++) {
            Heap heap = itemCandidates.get(i);
            int offset = i * ITEM_STRIDE;
            itemData[offset] = heap.pos % width;
            itemData[offset + 1] = heap.pos / width;
            itemData[offset + 2] = heap.type.ordinal();
            itemData[offset + 3] = Math.max(1, heap.size());
            itemData[offset + 4] = fpsItemVisualKind(presentedItem(heap, carriesRose));
        }

        int selectedBackpack = Math.min(MAX_BACKPACK_ITEMS, hero.belongings.backpack.items.size());
        int[] backpackData = new int[1 + selectedBackpack * BACKPACK_STRIDE];
        backpackData[0] = hero.belongings.backpack.capacity();
        String[] backpackNames = new String[selectedBackpack];
        for (int i = 0; i < selectedBackpack; i++) {
            Item item = hero.belongings.backpack.items.get(i);
            int offset = 1 + i * BACKPACK_STRIDE;
            int classId = Math.max(1, item.getClass().getName().hashCode() & 0x7fffffff);
            backpackData[offset] = i + 1;
            backpackData[offset + 1] = classId;
            backpackData[offset + 2] = classId;
            backpackData[offset + 3] = Math.max(1, item.quantity());
            backpackData[offset + 4] = item.stackable ? 1 : 0;
            backpackData[offset + 5] = item.unique ? 1 : 0;
            backpackData[offset + 6] = item.keptThroughLostInventory() ? 1 : 0;
            backpackData[offset + 7] = item instanceof Bag ? ((Bag)item).capacity() : 0;
            backpackNames[i] = item.name();
        }

        return new FpsLevelSnapshot(
                level,
                width,
                height,
                Dungeon.seed,
                Dungeon.depth,
                Dungeon.branch,
                entranceCell,
                exitCell,
                tileTypes,
                level.tilesTex(),
                entranceCell % width + 0.5f,
                entranceCell / width + 0.5f,
                Math.max(1, hero.HP),
                Math.max(1, hero.HT),
                capturePlayerStatusEffects(hero),
                solid,
                ballisticaSolid,
                passable,
                avoid,
                staticOccupiedCells,
                enemyData,
                enemyRefs,
                reservedGhostBoss,
                candidates.size() - (reservedGhostBoss == null ? 0 : 1),
                reserve > 0,
                itemData,
                itemCandidates.size(),
                backpackData,
                backpackNames);
    }

    // Do not alter Level.map, saved tiles, or the 2D generator. Existing saves
    // with loot, an actor or a non-floor tile in the parking bay omit the probe.
    public boolean hasSurfaceCar() {
        return surfaceCarEnabled && isCurrentFloor();
    }

    /** Real legacy obstacles, without the stationary FPS parking overlay. */
    public boolean[] vehicleBlockedCells() {
        Level level = requireCurrentFloor();
        boolean[] blocked = new boolean[width * height];
        for (int cell = 0; cell < blocked.length; cell++) {
            int tile = level.map[cell];
            blocked[cell] = level.solid[cell] || !level.passable[cell] || level.avoid[cell]
                    || level.pit[cell] || tile == Terrain.WATER || tile == Terrain.DOOR
                    || tile == Terrain.OPEN_DOOR || tile == Terrain.EXIT || tile == Terrain.ENTRANCE
                    || level.heaps.get(cell) != null || level.traps.get(cell) != null;
        }
        for (Mob mob : level.mobs) {
            if (mob.isAlive() && mob.pos >= 0 && mob.pos < blocked.length) blocked[mob.pos] = true;
        }
        return blocked;
    }

    private static boolean canPlaceSurfaceCar(Level level) {
        if (!(level instanceof SurfaceTownLevel) || Dungeon.depth != 0) return false;
        int width = level.width();
        int row = SurfaceTownLevel.surfaceCarRow(width, level.height());
        if (row < 0) return false;
        for (int y = row; y < row + CAR_H; y++) {
            for (int x = CAR_X; x < CAR_X + CAR_W; x++) {
                int cell = y * width + x;
                if ((level.map[cell] != Terrain.EMPTY && level.map[cell] != Terrain.EMPTY_DECO)
                        || level.solid[cell] || level.avoid[cell]
                        || level.heaps.get(cell) != null || level.traps.get(cell) != null
                        || level.plants.get(cell) != null) return false;
                for (Mob mob : level.mobs) {
                    if (mob.isAlive() && mob.pos == cell) return false;
                }
            }
        }
        return true;
    }

    // CUSTOM_DECO is an existing solid, non-wall terrain ID. The Rust mesh
    // recognises the complete surface-only rectangle; normal dungeon props
    // with the same ID retain their ordinary rendering.
    private static void markSurfaceCar(int width, int row, int[] tiles, boolean[] collision,
                                       boolean[] ballisticaSolid, boolean[] passable) {
        for (int y = row; y < row + CAR_H; y++) {
            for (int x = CAR_X; x < CAR_X + CAR_W; x++) {
                int cell = y * width + x;
                if (tiles != null) tiles[cell] = Terrain.CUSTOM_DECO;
                if (collision != null) collision[cell] = true;
                if (ballisticaSolid != null) ballisticaSolid[cell] = true;
                if (passable != null) passable[cell] = false;
            }
        }
    }

    private static float[] capturePlayerStatusEffects(Hero hero) {
        return new float[]{
                remainingStatusEffectTurns(hero, Weakness.class),
                remainingStatusEffectTurns(hero, Vulnerable.class),
                remainingStatusEffectTurns(hero, Hex.class),
                remainingStatusEffectTurns(hero, Degrade.class),
                remainingStatusEffectTurns(hero, Cripple.class)
        };
    }

    private static <T extends FlavourBuff> float remainingStatusEffectTurns(
            Hero hero, Class<T> buffClass) {
        T buff = hero.buff(buffClass);
        if (buff == null) {
            return 0.0f;
        }
        float remaining = buff.cooldown();
        return Float.isNaN(remaining) || Float.isInfinite(remaining)
                ? 0.0f : Math.max(0.0f, remaining);
    }

    /**
     * Override a cell's elevation when an authored campaign or test-level
     * generator provides explicit 3D terrain metadata. Existing Pixel Dungeon
     * campaign levels leave this untouched and therefore remain exactly flat.
     */
    public void setCellElevation(int cell, float floor, float ceiling) {
        if (cell < 0 || cell >= floorHeights.length
                || Float.isNaN(floor) || Float.isInfinite(floor)
                || Float.isNaN(ceiling) || Float.isInfinite(ceiling)
                || ceiling <= floor
                || (stairStepCounts[cell] > 0
                    && floor + stairStepCounts[cell] * stairRisePerSteps[cell] >= ceiling)) {
            throw new IllegalArgumentException("Invalid FPS floor/ceiling elevation");
        }
        floorHeights[cell] = floor;
        ceilingHeights[cell] = ceiling;
    }

    /**
     * Attach a five-strip (or otherwise bounded) staircase profile to one open
     * tile. Direction values match Rust StairDirection's stable JNI encoding.
     */
    public void setStairProfile(int cell, int direction, int steps, float risePerStep) {
        if (cell < 0 || cell >= stairDirections.length || solid[cell]
                || direction < 0 || direction > 3 || steps < 1 || steps > 16
                || Float.isNaN(risePerStep) || Float.isInfinite(risePerStep)
                || risePerStep <= 0.0f
                || floorHeights[cell] + steps * risePerStep >= ceilingHeights[cell]) {
            throw new IllegalArgumentException("Invalid FPS stair profile");
        }
        stairDirections[cell] = direction;
        stairStepCounts[cell] = steps;
        stairRisePerSteps[cell] = risePerStep;
    }

    /**
     * Rebuild the original 2D atlas-region lookup for every cell. The selected
     * wallTexturePath is the real region atlas returned by Level.tilesTex().
     */
    public void refreshCurrentTileVisuals() {
        Level level = requireCurrentFloor();
        int[] map = level.map;
        if (map == null || map.length != width * height) {
            throw new IllegalStateException("The active campaign terrain map is unavailable");
        }
        boolean changed = false;
        for (int cell = 0; cell < map.length; cell++) {
            int x = cell % width;
            int y = cell / width;
            int tile = map[cell];
            int above = y > 0 ? map[cell - width] : -1;
            int right = x + 1 < width ? map[cell + 1] : -1;
            int below = y + 1 < height ? map[cell + width] : -1;
            int left = x > 0 ? map[cell - 1] : -1;

            // Match DungeonTerrainTilemap.getTileVisual(..., flat=true).
            int floorVisual = DungeonTileSheet.directVisuals.get(tile, -1);
            if (floorVisual >= 0) {
                if (floorVisual == DungeonTileSheet.FLOOR_DECO
                        && level instanceof MiningLevel
                        && (above == Terrain.MINE_BOULDER || right == Terrain.MINE_BOULDER
                        || below == Terrain.MINE_BOULDER || left == Terrain.MINE_BOULDER)) {
                    floorVisual = DungeonTileSheet.MINE_FLOOR_DECO_HEAVY;
                }
            } else if (tile == Terrain.WATER) {
                floorVisual = DungeonTileSheet.stitchWaterTile(above, right, below, left);
            } else if (tile == Terrain.CHASM) {
                floorVisual = DungeonTileSheet.stitchChasmTile(above);
            } else {
                floorVisual = DungeonTileSheet.directFlatVisuals.get(tile, DungeonTileSheet.FLOOR);
            }
            // Raised prop sprites already include an isometric silhouette.
            // The mesh supplies the object; its supporting floor must not
            // repeat the flattened sprite beneath it.
            switch (tile) {
                case Terrain.PEDESTAL:
                case Terrain.STATUE_SP:
                    floorVisual = DungeonTileSheet.FLOOR_SP;
                    break;
                case Terrain.WELL:
                case Terrain.STATUE:
                case Terrain.REGION_DECO:
                case Terrain.MINE_CRYSTAL:
                case Terrain.MINE_BOULDER:
                case Terrain.ALCHEMY:
                case Terrain.BOOKSHELF:
                case Terrain.BARRICADE:
                    floorVisual = DungeonTileSheet.FLOOR;
                    break;
                case Terrain.REGION_DECO_ALT:
                    floorVisual = Dungeon.depth <= 5 || (Dungeon.depth > 10 && Dungeon.depth <= 20)
                            ? DungeonTileSheet.FLOOR_SP : DungeonTileSheet.FLOOR;
                    break;
                default:
                    break;
            }
            floorVisual = safeTileVariation(floorVisual, cell);
            changed |= floorTileVisuals[cell] != floorVisual;
            floorTileVisuals[cell] = floorVisual;

            // The vertical faces use the matching raised 2D visual, mirroring
            // DungeonTerrainTilemap.getTileVisual(..., flat=false).
            int wallVisual = DungeonTileSheet.directVisuals.get(tile, -1);
            if (wallVisual >= 0) {
                if (wallVisual == DungeonTileSheet.FLOOR_DECO
                        && level instanceof MiningLevel
                        && (above == Terrain.MINE_BOULDER || right == Terrain.MINE_BOULDER
                        || below == Terrain.MINE_BOULDER || left == Terrain.MINE_BOULDER)) {
                    wallVisual = DungeonTileSheet.MINE_FLOOR_DECO_HEAVY;
                }
                wallVisual = safeTileVariation(wallVisual, cell);
            } else if (tile == Terrain.WATER) {
                wallVisual = DungeonTileSheet.stitchWaterTile(above, right, below, left);
            } else if (tile == Terrain.CHASM) {
                wallVisual = DungeonTileSheet.stitchChasmTile(above);
            } else if (DungeonTileSheet.doorTile(tile)) {
                wallVisual = DungeonTileSheet.getRaisedDoorTile(tile, above);
            } else if (DungeonTileSheet.wallStitcheable(tile)) {
                // Isometric internal/overhang tiles deliberately contain transparent
                // cut-outs. A vertical 3D wall must use a continuous wall face.
                if (tile == Terrain.BOOKSHELF) {
                    wallVisual = DungeonTileSheet.RAISED_WALL_BOOKSHELF;
                } else if (tile == Terrain.WALL_DECO) {
                    wallVisual = DungeonTileSheet.RAISED_WALL_DECO;
                } else {
                    wallVisual = DungeonTileSheet.RAISED_WALL;
                }
                wallVisual = safeTileVariation(wallVisual, cell);
            } else if (tile == Terrain.STATUE) {
                wallVisual = DungeonTileSheet.RAISED_STATUE;
            } else if (tile == Terrain.STATUE_SP) {
                wallVisual = DungeonTileSheet.RAISED_STATUE_SP;
            } else if (tile == Terrain.REGION_DECO) {
                wallVisual = DungeonTileSheet.RAISED_REGION_DECO;
            } else if (tile == Terrain.REGION_DECO_ALT) {
                wallVisual = DungeonTileSheet.RAISED_REGION_DECO_ALT;
            } else if (tile == Terrain.MINE_CRYSTAL) {
                wallVisual = safeTileVariation(DungeonTileSheet.RAISED_MINE_CRYSTAL_BLUE_1, cell);
            } else if (tile == Terrain.MINE_BOULDER) {
                wallVisual = safeTileVariation(DungeonTileSheet.RAISED_MINE_BOULDER, cell);
            } else if (tile == Terrain.ALCHEMY) {
                wallVisual = DungeonTileSheet.RAISED_ALCHEMY_POT;
            } else if (tile == Terrain.BARRICADE) {
                wallVisual = DungeonTileSheet.RAISED_BARRICADE;
            } else if (tile == Terrain.HIGH_GRASS) {
                wallVisual = safeTileVariation(DungeonTileSheet.RAISED_HIGH_GRASS, cell);
            } else if (tile == Terrain.FURROWED_GRASS) {
                wallVisual = safeTileVariation(DungeonTileSheet.RAISED_FURROWED_GRASS, cell);
            } else {
                wallVisual = safeTileVariation(
                        DungeonTileSheet.directFlatVisuals.get(tile, -1), cell);
            }
            changed |= wallTileVisuals[cell] != wallVisual;
            wallTileVisuals[cell] = wallVisual;
        }
        if (changed) tileVisualRevision++;
    }

    private static int safeTileVariation(int visual, int cell) {
        byte[] variance = DungeonTileSheet.tileVariance;
        if (visual < 0 || variance == null || cell < 0 || cell >= variance.length) {
            return visual;
        }
        return DungeonTileSheet.getVisualWithAlts(visual, cell);
    }

    private static final Comparator<NPC> BY_CELL = (a, b) -> Integer.compare(a.pos, b.pos);

    /** Refill renderer-owned lists from live actors. Never cache visibility across frames. */
    public void collectFrameNpcs(ArrayList<NPC> neutral, ArrayList<TownResident> residents) {
        neutral.clear();
        residents.clear();
        if (!isCurrentFloor()) return;
        boolean town = sourceLevel instanceof SurfaceTownLevel;
        for (Mob mob : sourceLevel.mobs) {
            if (mob.pos >= 0 && hiddenInnSprites != null && hiddenInnSprites.get(mob.pos)) continue;
            if (mob instanceof TownResident) {
                if (town && mob.isAlive()) residents.add((TownResident)mob);
            } else if (mob instanceof NPC && mob.alignment == Char.Alignment.NEUTRAL
                    && mob.isAlive() && mob.invisible == 0 && mob.pos >= 0 && mob.pos < width * height
                    && FpsEnemySpriteCatalog.neutralNpcSheet((NPC)mob) != null) {
                neutral.add((NPC)mob);
            }
        }
        if (neutral.size() > 1) java.util.Collections.sort(neutral, BY_CELL);
    }

    public int surfaceMerchantCell() {
        return isCurrentFloor() && sourceLevel instanceof SurfaceTownLevel
                ? ((SurfaceTownLevel) sourceLevel).merchantCell() : -1;
    }

    /** Equal dimensions alone do not make a different floor the same session. */
    public boolean isCurrentFloor() {
        return Dungeon.level == sourceLevel
                && Dungeon.seed == worldSeed
                && Dungeon.depth == depth
                && Dungeon.branch == branch;
    }

    private Level requireCurrentFloor() {
        if (!isCurrentFloor()) {
            throw new IllegalStateException(
                    "The active campaign floor no longer matches the FPS session identity");
        }
        return sourceLevel;
    }

    /**
     * Refresh the existing per-floor JNI input arrays in place. The calling
     * FPS thread must transfer them synchronously before applying session-local
     * overlays (such as destroyed shelves) to its walkability cache.
     */
    public void refreshCurrentTerrainForSync() {
        Level level = requireCurrentFloor();
        int area = width * height;
        if (level.width() != width || level.height() != height
                || level.map == null || level.map.length != area
                || level.solid == null || level.solid.length != area
                || level.passable == null || level.passable.length != area
                || level.avoid == null || level.avoid.length != area) {
            throw new IllegalStateException("The active campaign terrain or flags are unavailable");
        }
        System.arraycopy(level.map, 0, tileTypes, 0, area);
        System.arraycopy(level.solid, 0, ballisticaSolid, 0, area);
        System.arraycopy(level.passable, 0, passable, 0, area);
        System.arraycopy(level.avoid, 0, avoid, 0, area);
        boolean hasPits = level.pit != null && level.pit.length == area;
        for (int cell = 0; cell < area; cell++) {
            solid[cell] = ballisticaSolid[cell] || (hasPits && level.pit[cell]);
        }
        projectCityThrone(level, tileTypes, solid, ballisticaSolid, passable);
        if (surfaceCarEnabled) markSurfaceCar(width, surfaceCarRow, tileTypes, solid, ballisticaSolid, passable);
    }

    /**
     * Re-copy the current legacy terrain after a trap, door, plant or other
     * original campaign cell callback changes the active floor.
     */
    public int[] captureCurrentTileTypes() {
        Level level = requireCurrentFloor();
        if (level == null || level.width() != width || level.height() != height
                || level.map == null || level.map.length != width * height) {
            throw new IllegalStateException("The active campaign floor no longer matches the FPS snapshot");
        }
        int[] current = level.map.clone();
        projectCityThrone(level, current, null, null, null);
        if (surfaceCarEnabled) markSurfaceCar(width, surfaceCarRow, current, null, null, null);
        return current;
    }

    /** Commit a Rust-selected hidden door into the authoritative campaign map. */
    public boolean revealDoorForFps(int cell) {
        Level level = requireCurrentFloor();
        if (cell < 0 || cell >= level.map.length || level.map[cell] != Terrain.SECRET_DOOR) {
            return false;
        }
        Level.set(cell, Terrain.discover(level.map[cell]), level);
        return true;
    }

    /**
     * Open a normal wooden door without invoking the old GameScene/CharSprite
     * presentation callbacks. Rust's world mesh receives the updated cell via
     * the normal campaign snapshot synchronization.
     */
    public boolean openDoorForFps(int cell) {
        Level level = requireCurrentFloor();
        if (cell < 0 || cell >= level.map.length || level.map[cell] != Terrain.DOOR) {
            return false;
        }
        Level.set(cell, Terrain.OPEN_DOOR, level);
        return true;
    }

    /**
     * Mirror Char.move()/Door.leave() when leaving an open doorway, without
     * touching the inactive 2D sprite graph. A heap or another actor keeps the
     * doorway open exactly as in the campaign rules.
     */
    public boolean closeDoorForFps(int cell) {
        Level level = requireCurrentFloor();
        if (cell < 0 || cell >= level.map.length || level.map[cell] != Terrain.OPEN_DOOR
                || level.fpsDoorDestroyed(cell) || level.heaps.get(cell) != null) {
            return false;
        }
        for (Char character : Actor.chars()) {
            if (character != Dungeon.hero && character.pos == cell) {
                return false;
            }
        }
        Level.set(cell, Terrain.DOOR, level);
        return true;
    }

    private static boolean isCityThrone(Level level, int cell) {
        return level instanceof CityBossLevel && cell == CityBossLevel.throne
                && level.map[cell] == Terrain.CUSTOM_DECO;
    }

    private static void projectCityThrone(Level level, int[] tiles, boolean[] collision,
                                          boolean[] ballistica, boolean[] passable) {
        int cell = CityBossLevel.throne;
        if (!isCityThrone(level, cell)) return;
        // The original King occupies this solid 2D decoration. In 3D it is his
        // platform, not a full occluding block; the legacy map stays untouched.
        if (tiles != null) tiles[cell] = Terrain.CUSTOM_DECO_EMPTY;
        if (collision != null) collision[cell] = false;
        if (ballistica != null) ballistica[cell] = false;
        if (passable != null) passable[cell] = true;
    }

    /** Re-copy the legacy collision flags after campaign interactions. */
    public boolean[] captureCurrentSolid() {
        Level level = requireCurrentFloor();
        if (level.width() != width || level.height() != height
                || level.solid == null || level.solid.length != width * height) {
            throw new IllegalStateException("The active campaign collision map is unavailable");
        }
        boolean[] current = new boolean[level.solid.length];
        for (int cell = 0; cell < current.length; cell++) {
            current[cell] = level.solid[cell]
                    || (level.pit != null && level.pit.length == current.length && level.pit[cell]);
        }
        projectCityThrone(level, null, current, null, null);
        if (surfaceCarEnabled) markSurfaceCar(width, surfaceCarRow, null, current, null, null);
        return current;
    }

    /** Snapshot the exact Level arrays consumed by Ballistica.MAGIC_BOLT. */
    public boolean[][] captureCurrentBallisticaFlags() {
        Level level = requireCurrentFloor();
        int area = width * height;
        if (level.solid == null || level.solid.length != area
                || level.passable == null || level.passable.length != area
                || level.avoid == null || level.avoid.length != area) {
            throw new IllegalStateException("The active campaign Ballistica flags are unavailable");
        }
        boolean[] ballisticaSolid = level.solid.clone();
        boolean[] passable = level.passable.clone();
        projectCityThrone(level, null, null, ballisticaSolid, passable);
        if (surfaceCarEnabled) markSurfaceCar(width, surfaceCarRow, null, null, ballisticaSolid, passable);
        return new boolean[][]{ballisticaSolid, passable, level.avoid.clone()};
    }

    /** Snapshot characters not managed by Rust; their cells still stop Ballistica. */
    public int[] captureCurrentStaticOccupiedCells() {
        requireCurrentFloor();
        return captureStaticOccupiedCells(Dungeon.hero, enemyRefs, width * height);
    }

    private static int[] captureStaticOccupiedCells(Hero hero, Mob[] managedEnemies, int area) {
        ArrayList<Integer> occupied = new ArrayList<>();
        for (Char character : Actor.chars()) {
            if (character == null || character == hero || !character.isAlive()
                    || character.pos < 0 || character.pos >= area) {
                continue;
            }
            boolean managedByRust = false;
            for (Mob managed : managedEnemies) {
                if (character == managed && (character.alignment == Char.Alignment.ENEMY
                        || character instanceof Mob && sirenAlly((Mob)character))) {
                    managedByRust = true;
                    break;
                }
            }
            if (!managedByRust) {
                occupied.add(character.pos);
            }
        }
        int[] result = new int[occupied.size()];
        for (int i = 0; i < occupied.size(); i++) {
            result[i] = occupied.get(i);
        }
        return result;
    }

    /**
     * Refresh the selected original Mob references without changing their
     * stable order or Rust actor identities. Dead originals remain as zero-HP
     * records so campaign death hooks cannot resurrect a Rust-killed actor.
     */
    public static boolean usesDynamicBossRoster(Level level) {
        return level instanceof CityBossLevel || level instanceof HallsBossLevel;
    }

    // Preserve the identity of every still-active slot. A retired row is
    // emitted with zero HP before it can be reused, clearing its native AI.
    public void refreshEnemyRoster() {
        boolean bossRoster = usesDynamicBossRoster(sourceLevel);
        if (!bossRoster && !summonRoster) return;
        int slot = 0;
        for (Mob mob : sourceLevel.mobs) {
            if ((!bossRoster && !(mob instanceof Wraith) && !(mob instanceof Elemental.NewbornFireElemental))
                    || !mob.isAlive() || mob.alignment != Char.Alignment.ENEMY
                    || mob.pos < 0 || mob.pos >= width * height
                    || (sourceLevel.solid[mob.pos] && !isCityThrone(sourceLevel, mob.pos))) continue;
            boolean assigned = false;
            for (Mob existing : enemyRefs) if (existing == mob) { assigned = true; break; }
            if (assigned) continue;
            while (slot < enemyRefs.length && enemyRefs[slot] != null) slot++;
            if (slot == enemyRefs.length) break;
            enemyRefs[slot++] = mob;
        }
        for (int i = 0; i < enemyRefs.length; i++) {
            Mob old = enemyRefs[i];
            if (old != null && (!old.isAlive() || !sourceLevel.mobs.contains(old))) enemyRefs[i] = null;
        }
    }

    /** Positive-HP construction placeholders must be cleared before simulation. */
    public boolean hasReservedEnemySlots() {
        for (Mob mob : enemyRefs) if (mob == null) return true;
        return false;
    }

    public boolean canHostOpeningWraiths(Heap heap) {
        int needed = heap.possibleOpeningWraiths();
        if (needed == 0) return true;
        if (!summonRoster && !usesDynamicBossRoster(sourceLevel)) return false;
        for (Mob mob : enemyRefs) {
            if (mob == null && --needed == 0) return true;
        }
        return false;
    }

    private static boolean sirenAlly(Mob mob) {
        return mob.alignment == Char.Alignment.ALLY && mob.buff(ScrollOfSirensSong.Enthralled.class) != null;
    }

    private static int campaignEnemyProfile(Mob mob) {
        return enemyProfile(mob) | (sirenAlly(mob) ? 1 << 16 : 0);
    }

    /** Original-actor immunity is authoritative; the native combat effect owns cadence. */
    public int[] captureSirenEffects() {
        requireCurrentFloor();
        int[] flags = new int[enemyRefs.length];
        for (int i = 0; i < enemyRefs.length; i++) {
            Mob mob = enemyRefs[i];
            if (mob != null && mob.alignment == Char.Alignment.ENEMY && mob.isAlive()
                    && sourceLevel.mobs.contains(mob)) {
                flags[i] = (mob.isImmune(ScrollOfSirensSong.Enthralled.class) ? 0 : 1)
                        | (mob.isImmune(Charm.class) ? 0 : 2);
            }
        }
        return flags;
    }

    public int[] captureCurrentEnemyData() {
        requireCurrentFloor();
        return writeCurrentEnemyData(new int[ENEMY_RECORDS_START + enemyRefs.length * ENEMY_STRIDE]);
    }

    /** Stable per-floor JNI buffer, consumed before the next sync. */
    public int[] captureCurrentEnemyDataForSync() {
        requireCurrentFloor();
        if (enemySyncData == null) enemySyncData = new int[ENEMY_RECORDS_START + enemyRefs.length * ENEMY_STRIDE];
        return writeCurrentEnemyData(enemySyncData);
    }

    private int[] writeCurrentEnemyData(int[] result) {
        result[0] = ENEMY_MAX_HP_MARKER;
        for (int index = 0; index < enemyRefs.length; index++) {
            int offset = ENEMY_RECORDS_START + index * ENEMY_STRIDE;
            Mob mob = enemyRefs[index];
            int fallbackCell = enemyData[offset + 1] * width + enemyData[offset];
            int cell = mob != null && mob.pos >= 0 && mob.pos < width * height
                    ? mob.pos : fallbackCell;
            result[offset] = cell % width;
            result[offset + 1] = cell / width;
            result[offset + 2] = mob != null && sourceLevel.mobs.contains(mob) && mob.isAlive()
                    && (mob.alignment == Char.Alignment.ENEMY || sirenAlly(mob)) ? Math.max(1, mob.HP) : 0;
            result[offset + 3] = mob != null ? campaignEnemyProfile(mob) : enemyData[offset + 3];
            result[offset + 4] = mob != null ? enemyVisualKind(mob) : enemyData[offset + 4];
            result[offset + 5] = mob != null ? Math.max(1, Math.max(mob.HT, result[offset + 2]))
                    : enemyData[offset + 5];
        }
        return result;
    }

    /**
     * Snapshot the exact Char.hit attacker-side roll multipliers in the same
     * stable order as enemyRefs and the Rust FPS actor roster. The synchronous
     * JNI step copies this borrowed array before the next frame overwrites it.
     */
    public float[] captureCurrentEnemyAttackRollMultipliers() {
        requireCurrentFloor();
        float[] result = enemyRolls;
        for (int index = 0; index < enemyRefs.length; index++) {
            Mob mob = enemyRefs[index];
            result[index] = mob != null && sourceLevel.mobs.contains(mob) && mob.isAlive()
                    ? mob.fpsAccuracyRollMultiplier() : 1.0f;
        }
        return result;
    }

    /** Spell-specific compatibility snapshot in the native stable enemy-slot order. */
    public float[] capturePsionicResistance() {
        requireCurrentFloor();
        var source = com.shatteredpixel.shatteredpixeldungeon.items.scrolls.exotic.ScrollOfPsionicBlast.class;
        var blindness = com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Blindness.class;
        float[] result = new float[1 + enemyRefs.length * 2];
        Hero hero = Dungeon.hero;
        if (hero != null && !hero.isInvulnerable(source) && !hero.isImmune(source)) {
            result[0] = hero.resist(source);
        }
        for (int index = 0; index < enemyRefs.length; index++) {
            Mob mob = enemyRefs[index];
            if (mob == null || !sourceLevel.mobs.contains(mob) || !mob.isAlive()) {
                result[2 + index * 2] = 1f;
                continue;
            }
            if (!mob.isInvulnerable(source) && !mob.isImmune(source)) {
                result[1 + index * 2] = mob.resist(source);
            }
            result[2 + index * 2] = mob.isImmune(blindness) ? 1f : 0f;
        }
        return result;
    }

    /** Keep the operator radio as a real persistent backpack item and reserve a quick slot. */
    private static void ensureOperatorRadio(Hero hero) {
        OperatorRadio radio = null;
        for (Item item : hero.belongings.backpack.items) {
            if (item instanceof OperatorRadio) {
                radio = (OperatorRadio)item;
                break;
            }
        }
        if (radio == null) {
            radio = new OperatorRadio();
            // The radio is a campaign starting tool, not loot that can be
            // blocked by a full pack. Backpack.capacity grants its extra slot.
            hero.belongings.backpack.items.add(radio);
        }
        boolean quickslotted = false;
        for (int slot = 0; slot < QuickSlot.SIZE; slot++) {
            if (Dungeon.quickslot.getItem(slot) == radio) {
                quickslotted = true;
                break;
            }
        }
        if (!quickslotted) {
            for (int slot = 0; slot < QuickSlot.SIZE; slot++) {
                if (Dungeon.quickslot.getItem(slot) == null) {
                    Dungeon.quickslot.setSlot(slot, radio);
                    break;
                }
            }
        }
        Item.updateQuickslot();
    }

    private static void writeItemRecord(int[] result, int index, Heap heap, int width, Item top) {
        int offset = index * ITEM_STRIDE;
        result[offset] = heap.pos % width;
        result[offset + 1] = heap.pos / width;
        result[offset + 2] = heap.type.ordinal();
        result[offset + 3] = Math.max(1, heap.size());
        result[offset + 4] = fpsItemVisualKind(top);
    }

    private static int itemSpriteId(Heap heap, Item top) {
        // ItemSprite.view(Heap) selects container art independently of the top item.
        switch (heap.type) {
            case CHEST: return ItemSpriteSheet.CHEST;
            case LOCKED_CHEST: return ItemSpriteSheet.LOCKED_CHEST;
            case CRYSTAL_CHEST: return ItemSpriteSheet.CRYSTAL_CHEST;
            case TOMB: return ItemSpriteSheet.TOMB;
            case SKELETON: return ItemSpriteSheet.BONES;
            case REMAINS: return ItemSpriteSheet.REMAINS;
            default: return top == null ? ItemSpriteSheet.SOMETHING : top.image();
        }
    }

    public int[] captureCurrentItemData() {
        Level level = requireCurrentFloor();
        Hero hero = Dungeon.hero;
        if (hero == null || level.width() != width || level.height() != height) {
            throw new IllegalStateException("The active campaign floor is unavailable for item refresh");
        }
        boolean carriesRose = hero.belongings.getItem(DriedRose.class) != null;
        int origin = hero.pos >= 0 && hero.pos < width * height ? hero.pos : level.entrance;
        ArrayList<Heap> candidates = visibleItemHeaps(level, origin, carriesRose);
        int count = Math.min(MAX_ITEMS, candidates.size());
        int[] result = new int[count * ITEM_STRIDE];
        for (int index = 0; index < count; index++) {
            Heap heap = candidates.get(index);
            writeItemRecord(result, index, heap, width, presentedItem(heap, carriesRose));
        }
        return result;
    }

    /** Top-item sprite IDs in exactly the same order as captureCurrentItemData(). */
    public int[] captureCurrentItemSpriteIds() {
        Level level = requireCurrentFloor();
        Hero hero = Dungeon.hero;
        if (hero == null || level.width() != width || level.height() != height) {
            throw new IllegalStateException("The active campaign floor is unavailable for item sprite refresh");
        }
        boolean carriesRose = hero.belongings.getItem(DriedRose.class) != null;
        int origin = hero.pos >= 0 && hero.pos < width * height ? hero.pos : level.entrance;
        ArrayList<Heap> candidates = visibleItemHeaps(level, origin, carriesRose);
        int count = Math.min(MAX_ITEMS, candidates.size());
        int[] result = new int[count];
        for (int index = 0; index < count; index++) {
            Heap heap = candidates.get(index);
            result[index] = itemSpriteId(heap, presentedItem(heap, carriesRose));
        }
        return result;
    }

    /** Build matching native item records and sprite IDs with one scan and sort. */
    public ItemUpload captureCurrentItemsForSync() {
        Level level = requireCurrentFloor();
        Hero hero = Dungeon.hero;
        if (hero == null || level.width() != width || level.height() != height) {
            throw new IllegalStateException("The active campaign floor is unavailable for item refresh");
        }
        boolean carriesRose = hero.belongings.getItem(DriedRose.class) != null;
        int origin = hero.pos >= 0 && hero.pos < width * height ? hero.pos : level.entrance;
        collectSyncHeaps(level, origin, carriesRose, itemSyncCandidates);
        int count = Math.min(MAX_ITEMS, itemSyncCandidates.size());
        if (itemSync.sprites.length != count) {
            itemSync.records = new int[count * ITEM_STRIDE];
            itemSync.sprites = new int[count];
        }
        for (int index = 0; index < count; index++) {
            Heap heap = itemSyncCandidates.get(index);
            Item top = presentedItem(heap, carriesRose);
            writeItemRecord(itemSync.records, index, heap, width, top);
            itemSync.sprites[index] = itemSpriteId(heap, top);
        }
        itemSyncCandidates.clear();
        return itemSync;
    }

    /** Return live bag contents after pickups, drops or item merges. */
    public int[] captureCurrentBackpackData() {
        Level level = requireCurrentFloor();
        Hero hero = Dungeon.hero;
        if (hero == null || level == null || hero.belongings == null
                || hero.belongings.backpack == null) {
            return new int[0];
        }
        int count = Math.min(MAX_BACKPACK_ITEMS, hero.belongings.backpack.items.size());
        int[] result = new int[count * BACKPACK_STRIDE];
        for (int i = 0; i < count; i++) {
            Item item = hero.belongings.backpack.items.get(i);
            int offset = i * BACKPACK_STRIDE;
            int classId = Math.max(1, item.getClass().getName().hashCode() & 0x7fffffff);
            result[offset] = i + 1;
            result[offset + 1] = classId;
            result[offset + 2] = classId;
            result[offset + 3] = Math.max(1, item.quantity());
            result[offset + 4] = item.stackable ? 1 : 0;
            result[offset + 5] = item.unique ? 1 : 0;
            result[offset + 6] = item.keptThroughLostInventory() ? 1 : 0;
            result[offset + 7] = item instanceof Bag ? ((Bag)item).capacity() : 0;
        }
        return result;
    }

    /** Human-readable labels matching captureCurrentBackpackData() order. */
    public String[] captureCurrentBackpackNames() {
        requireCurrentFloor();
        Hero hero = Dungeon.hero;
        if (hero == null || hero.belongings == null || hero.belongings.backpack == null) {
            return new String[0];
        }
        int count = Math.min(MAX_BACKPACK_ITEMS, hero.belongings.backpack.items.size());
        String[] result = new String[count];
        for (int i = 0; i < count; i++) {
            result[i] = hero.belongings.backpack.items.get(i).name();
        }
        return result;
    }

    /**
     * Stable renderer archetypes are deliberately separate from Java class IDs:
     * Rust receives only a small visual category, never Java class metadata.
     */
    // A petal normally sinks to the bottom of a pile. In first person it must
    // still be visible and reachable, without changing the saved heap order.
    public static DriedRose.Petal visibleRosePetal(Heap heap) {
        if (heap == null || heap.hidden || heap.type != Heap.Type.HEAP) return null;
        DriedRose.Petal petal = null;
        for (Item item : heap.items) {
            if (item instanceof Key) return null; // These retain first pickup priority.
            if (petal == null && item instanceof DriedRose.Petal) petal = (DriedRose.Petal) item;
        }
        return petal;
    }

    private static Item presentedItem(Heap heap, boolean carriesRose) {
        DriedRose.Petal petal = carriesRose ? visibleRosePetal(heap) : null;
        return petal != null ? petal : heap.peek();
    }

    private static ArrayList<Heap> visibleItemHeaps(Level level, int origin, boolean carriesRose) {
        return visibleItemHeaps(level, origin, carriesRose, new ArrayList<>());
    }

    private static ArrayList<Heap> visibleItemHeaps(Level level, int origin, boolean carriesRose,
                                                    ArrayList<Heap> candidates) {
        int width = level.width();
        candidates.clear();
        for (int cell = 0; cell < level.length(); cell++) {
            Heap heap = level.heaps.get(cell);
            if (isVisibleFpsHeap(heap)) candidates.add(heap);
        }
        // Reserve a drawable slot for exposed petals even when many nearby
        // heaps fill the fixed native render budget.
        candidates.sort(Comparator.<Heap>comparingInt(
                heap -> carriesRose && visibleRosePetal(heap) != null ? 0 : 1)
                .thenComparingLong(heap -> distanceSquared(
                        heap.pos % width, heap.pos / width, origin % width, origin / width)));
        return candidates;
    }

    /** Sparse heap traversal instead of probing every tile. The original stable
     * cell order is the last tie-breaker; malformed mod heaps use the legacy path. */
    private static void collectSyncHeaps(Level level, int origin, boolean carriesRose,
                                         ArrayList<Heap> candidates) {
        candidates.clear();
        int width = level.width();
        synchronized (level.heaps) {
            for (IntMap.Entry<Heap> entry : level.heaps) {
                if (entry.key < 0 || entry.key >= level.length() || !isVisibleFpsHeap(entry.value)) continue;
                if (entry.value.pos != entry.key) {
                    visibleItemHeaps(level, origin, carriesRose, candidates);
                    return;
                }
                candidates.add(entry.value);
            }
        }
        candidates.sort(Comparator.<Heap>comparingInt(
                heap -> carriesRose && visibleRosePetal(heap) != null ? 0 : 1)
                .thenComparingLong(heap -> distanceSquared(
                        heap.pos % width, heap.pos / width, origin % width, origin / width))
                .thenComparingInt(heap -> heap.pos));
    }

    private static boolean isVisibleFpsHeap(Heap heap) {
        if (heap == null || heap.hidden) return false;
        // Empty containers are still visible and interactive before they
        // generate their contents. Ordinary HEAP piles need at least one item.
        switch (heap.type) {
            case CHEST:
            case LOCKED_CHEST:
            case CRYSTAL_CHEST:
            case TOMB:
            case SKELETON:
            case REMAINS:
                return true;
            default:
                return heap.size() > 0;
        }
    }

    private static int fpsItemVisualKind(Item item) {
        if (item == null) return 0;
        if (item instanceof LostBackpack) return 1;
        if (item instanceof Bag) return 2;
        String name = item.getClass().getName().toLowerCase(java.util.Locale.ROOT);
        if (name.contains(".weapon.")) return 3;
        if (name.contains(".armor.")) return 4;
        if (name.contains(".potions.")) return 5;
        if (name.contains(".scrolls.")) return 6;
        if (name.contains(".bombs.")) return 7;
        if (name.contains(".keys.")) return 8;
        if (name.contains(".food.")) return 9;
        if (name.contains(".wands.")) return 10;
        if (name.contains(".rings.")) return 11;
        if (name.contains(".artifacts.")) return 12;
        if (name.endsWith("gold") || name.contains(".gold.")) return 13;
        return 0;
    }

    private static int nearestWalkableCell(int origin, int width, int height, boolean[] solid) {
        if (origin >= 0 && origin < solid.length && !solid[origin]) {
            return origin;
        }

        int originX = Math.max(0, Math.min(width - 1, origin % width));
        int originY = Math.max(0, Math.min(height - 1, origin / width));
        int bestCell = -1;
        long bestDistance = Long.MAX_VALUE;
        int maxRadius = Math.max(width, height);
        for (int radius = 1; radius < maxRadius; radius++) {
            int minX = Math.max(0, originX - radius);
            int maxX = Math.min(width - 1, originX + radius);
            int minY = Math.max(0, originY - radius);
            int maxY = Math.min(height - 1, originY + radius);
            for (int y = minY; y <= maxY; y++) {
                for (int x = minX; x <= maxX; x++) {
                    int cell = y * width + x;
                    if (solid[cell]) {
                        continue;
                    }
                    long distance = distanceSquared(x, y, originX, originY);
                    if (distance < bestDistance) {
                        bestDistance = distance;
                        bestCell = cell;
                    }
                }
            }
            if (bestCell >= 0) {
                return bestCell;
            }
        }
        return bestCell;
    }

    private static long distanceSquared(int x1, int y1, int x2, int y2) {
        long dx = x1 - x2;
        long dy = y1 - y2;
        return dx * dx + dy * dy;
    }

    /**
     * Map common small/basic enemies to the fast profile and durable bruisers
     * to the heavy profile. Unknown legacy Mob subclasses use the balanced AI.
     */
    /**
     * Stable low-poly render archetypes consumed by the GLES3 scene.
     * Unknown and mod-provided Mob subclasses retain the generic humanoid proxy.
     */
    private static int enemyVisualKind(Mob mob) {
        return FpsEnemySpriteCatalog.idFor(mob);
    }

    private static int enemyProfile(Mob mob) {
        if (mob instanceof DwarfKing && ((DwarfKing) mob).fpsOnThrone()) return 9;
        if (mob instanceof Pylon) return 0; // dedicated stationary native visual profile
        String name = mob.getClass().getSimpleName();
        // Profile 3 is a gameplay ability selector, separate from visual kind 9:
        // DM100 uses a ranged, one-second MAGIC_BOLT zap in the original game.
        if ("DM100".equals(name)) {
            return 3;
        }
        if ("Warlock".equals(name) || "DKWarlock".equals(name)) {
            return 4;
        }
        if ("RedShaman".equals(name)) {
            return 5;
        }
        if ("BlueShaman".equals(name)) {
            return 6;
        }
        if ("PurpleShaman".equals(name)) {
            return 7;
        }
        // Profile 8 identifies Scorpio's ranged projectile and Cripple ability.
        if ("Scorpio".equals(name) || "YogScorpio".equals(name)) {
            return 8;
        }
        if ("Rat".equals(name) || "Snake".equals(name) || "Gnoll".equals(name)
                || "Crab".equals(name) || "Thief".equals(name)) {
            return 1;
        }
        if ("Brute".equals(name) || "Guard".equals(name) || "ArmoredBrute".equals(name)
                || "DM300".equals(name) || mob.HT >= 60) {
            return 2;
        }
        return 0;
    }
}
