package com.shatteredpixel.shatteredpixeldungeon.levels;

import com.shatteredpixel.shatteredpixeldungeon.Assets;
import com.shatteredpixel.shatteredpixeldungeon.actors.Actor;
import com.shatteredpixel.shatteredpixeldungeon.actors.Char;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Mob;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.npcs.Shopkeeper;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.npcs.TownResident;
import com.shatteredpixel.shatteredpixeldungeon.items.Heap;
import com.shatteredpixel.shatteredpixeldungeon.items.Item;
import com.shatteredpixel.shatteredpixeldungeon.items.food.Food;
import com.shatteredpixel.shatteredpixeldungeon.levels.features.LevelTransition;

/** Wolf Haven: a persistent, non-combat settlement on the surface. */
public class SurfaceTownLevel extends Level {
    public static final int WIDTH = 25;
    public static final int HEIGHT = 19;
    private static final int GATE = 12 + 17 * WIDTH;
    private static final int MERCHANT = 5 + 4 * WIDTH;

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
        fill(1, 1, 23, 17, Terrain.EMPTY);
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
        map[18 + 14 * WIDTH] = Terrain.STATUE;
        map[20 + 14 * WIDTH] = Terrain.STATUE;
        map[21 + 12 * WIDTH] = Terrain.EMPTY_DECO;
        map[17 + 12 * WIDTH] = Terrain.BARRICADE;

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
            Shopkeeper keeper = new Shopkeeper();
            keeper.pos = MERCHANT;
            mobs.add(keeper);
        }
        addResident(TownResident.Role.WARRIOR, 17, 13);
        addResident(TownResident.Role.MAGE, 19, 13);
        addResident(TownResident.Role.ROGUE, 21, 13);
        addResident(TownResident.Role.HUNTRESS, 17, 15);
        addResident(TownResident.Role.DUELIST, 19, 15);
        addResident(TownResident.Role.CLERIC, 21, 15);
        addResident(TownResident.Role.BARKEEP, 21, 12);
        addResident(TownResident.Role.LIBRARIAN, 19, 4);
    }

    private void addResident(TownResident.Role role, int x, int y) {
        int cell = x + y * width();
        for (Mob mob : mobs) {
            if (mob instanceof TownResident && ((TownResident) mob).role == role) return;
            if (mob.pos == cell) return;
        }
        if (!solid[cell]) mobs.add(new TownResident(role, cell));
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
