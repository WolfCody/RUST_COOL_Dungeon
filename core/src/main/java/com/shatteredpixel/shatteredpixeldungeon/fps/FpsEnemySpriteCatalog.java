package com.shatteredpixel.shatteredpixeldungeon.fps;

import com.shatteredpixel.shatteredpixeldungeon.Assets;
import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.abilities.Ratmogrify;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Mob;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.npcs.NPC;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.npcs.Shopkeeper;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.npcs.ImpShopkeeper;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.npcs.Imp;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.npcs.Ghost;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.npcs.Wandmaker;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.npcs.Blacksmith;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.npcs.RatKing;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.npcs.Sheep;
import com.shatteredpixel.shatteredpixeldungeon.utils.Holiday;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.DM300;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.GnollGeomancer;

/**
 * Exact original Shattered Pixel Dungeon mob sprite atlases and animation
 * sequences used by the first-person billboard renderer.
 *
 * Frame dimensions and frame sequences mirror the matching *Sprite.java
 * TextureFilm/Animation declarations. Atlas dimensions are queried from the
 * loaded texture at runtime; no guessed columns or rows are used.
 */
public final class FpsEnemySpriteCatalog {

    public static final int RAT = 1;
    public static final int ALBINO_RAT = 2;
    public static final int FETID_RAT = 3;
    public static final int SNAKE = 4;
    public static final int GNOLL = 5;
    public static final int GNOLL_GUARD = 6;
    public static final int GNOLL_SAPPER = 7;
    public static final int GNOLL_GEOMANCER = 8;
    public static final int GNOLL_TRICKSTER = 9;
    public static final int CRAB = 10;
    public static final int BAT = 11;
    public static final int BEE = 12;
    public static final int BRUTE = 13;
    public static final int GOLEM = 14;
    public static final int SKELETON = 15;
    public static final int WRAITH = 16;
    public static final int GHOUL = 17;
    public static final int DM100 = 18;
    public static final int DM200 = 19;
    public static final int DM300 = 20;
    public static final int SLIME = 21;
    public static final int CAUSTIC_SLIME = 22;
    public static final int GOO = 23;
    public static final int MIMIC = 24;
    public static final int PIRANHA = 25;
    public static final int SCORPIO = 26;
    public static final int EYE = 27;
    public static final int THIEF = 28;
    public static final int ELEMENTAL = 29;
    public static final int SHAMAN = 30;
    public static final int NECROMANCER = 31;
    public static final int WARLOCK = 32;
    public static final int GUARD = 33;
    public static final int MONK = 34;
    public static final int SUCCUBUS = 35;
    public static final int FUNGAL_SENTRY = 36;
    public static final int FUNGAL_SPINNER = 37;
    public static final int FUNGAL_CORE = 38;
    public static final int CRYSTAL_GUARDIAN = 39;
    public static final int CRYSTAL_SPIRE = 40;
    public static final int CRYSTAL_WISP = 41;
    public static final int PYLON = 42;
    public static final int RIPPER = 43;
    public static final int SPAWNER = 44;
    public static final int KING = 45;
    public static final int TENGU = 46;
    public static final int YOG = 47;
    public static final int YOG_FIST = 48;
    public static final int SWARM = 49;
    public static final int SPINNER = 50;
    public static final int STATUE = 51;
    public static final int HERMIT_CRAB = 52;
    public static final int GREAT_CRAB = 53;
    public static final int PHANTOM_PIRANHA = 54;
    public static final int DM201 = 55;
    public static final int DM200_VAULT = 56;
    public static final int GOLDEN_MIMIC = 57;
    public static final int CRYSTAL_MIMIC = 58;
    public static final int EBONY_MIMIC = 59;
    public static final int GNOLL_GEOMANCER_ARMORED = 60;
    public static final int ELEMENTAL_NEWBORN = 61;
    public static final int ELEMENTAL_FROST = 62;
    public static final int ELEMENTAL_SHOCK = 63;
    public static final int ELEMENTAL_CHAOS = 64;
    public static final int SHAMAN_BLUE = 65;
    public static final int SHAMAN_PURPLE = 66;
    public static final int SHAMAN_VAULT = 67;
    public static final int CRYSTAL_GUARDIAN_GREEN = 68;
    public static final int CRYSTAL_GUARDIAN_RED = 69;
    public static final int CRYSTAL_WISP_GREEN = 70;
    public static final int CRYSTAL_WISP_RED = 71;
    public static final int CRYSTAL_SPIRE_GREEN = 72;
    public static final int CRYSTAL_SPIRE_RED = 73;
    public static final int DM300_ENRAGED = 74;
    public static final int SKELETON_VAULT = 75;
    public static final int ROT_LASHER = 76;
    public static final int ROT_HEART = 77;
    public static final int YOG_FIST_SOILED = 78;
    public static final int YOG_FIST_ROTTING = 79;
    public static final int YOG_FIST_RUSTED = 80;
    public static final int YOG_FIST_BRIGHT = 81;
    public static final int YOG_FIST_DARK = 82;

    public static final class Sheet {
        public final int id;
        public final String texturePath;
        public final int frameWidth;
        public final int frameHeight;
        /** Multiplier applied to frameHeight / 16 for its world-space height. */
        public final float worldScale;
        public final int idleFps;
        public final int runFps;
        public final int attackFps;
        public final int deathFps;
        public final int[] idleFrames;
        public final int[] runFrames;
        public final int[] attackFrames;
        public final int[] deathFrames;

        private Sheet(int id, String texturePath, int frameWidth, int frameHeight,
                      float worldScale, int idleFps, int runFps,
                      int attackFps, int deathFps, int[] idleFrames,
                      int[] runFrames, int[] attackFrames, int[] deathFrames) {
            this.id = id;
            this.texturePath = texturePath;
            this.frameWidth = frameWidth;
            this.frameHeight = frameHeight;
            this.worldScale = worldScale;
            this.idleFps = idleFps;
            this.runFps = runFps;
            this.attackFps = attackFps;
            this.deathFps = deathFps;
            this.idleFrames = idleFrames;
            this.runFrames = runFrames == null ? idleFrames : runFrames;
            this.attackFrames = attackFrames == null ? idleFrames : attackFrames;
            this.deathFrames = deathFrames == null ? idleFrames : deathFrames;
        }
    }

    // Renderer-only sheet: not part of the native hostile archetype protocol.
    public static final Sheet SURFACE_MERCHANT = new Sheet(-1, "sprites/shopkeeper.png",
            14, 14, 1.25f, 10, 10, 10, 10,
            new int[]{1, 1, 1, 1, 1, 0, 0, 0, 0}, null, null, null);

    // Renderer-only NPC atlases, with the original sprite frame dimensions.
    // Negative IDs never enter the native hostile archetype protocol.
    private static Sheet neutralSheet(int id, String texture, int width, int height,
                                      float scale, int fps, int... idle) {
        return new Sheet(id, texture, width, height, scale, fps, fps, fps, fps,
                idle, null, null, null);
    }

    private static final Sheet NPC_GHOST = neutralSheet(-10, Assets.Sprites.GHOST, 14, 15, 1.20f, 5, 0, 1);
    private static final Sheet NPC_WANDMAKER = neutralSheet(-11, Assets.Sprites.MAKER, 12, 14, 1.40f, 10,
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 2, 3, 3, 3, 3, 3, 3, 2, 1);
    private static final Sheet NPC_BLACKSMITH = neutralSheet(-12, Assets.Sprites.TROLL, 13, 16, 1.45f, 15,
            0, 0, 0, 0, 0, 0, 0, 1, 2, 2, 2, 3);
    private static final Sheet NPC_IMP = neutralSheet(-13, Assets.Sprites.IMP, 12, 14, 1.10f, 10,
            0, 1, 2, 3, 0, 1, 2, 3, 0, 0, 0, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4,
            0, 1, 2, 3, 0, 1, 2, 3, 0, 1, 3, 0, 0, 0, 4, 4, 4, 4, 4, 4, 4, 4,
            0, 0, 0, 4, 4, 4, 4, 4, 4, 4, 4);
    private static final Sheet NPC_RAT_KING = neutralSheet(-14, Assets.Sprites.RATKING, 16, 16, 1.10f, 2, 0, 0, 0, 1);
    private static final Sheet NPC_RAT_KING_ARMOR = neutralSheet(-14, Assets.Sprites.RATKING, 16, 16, 1.10f, 2, 8, 8, 8, 9);
    private static final Sheet NPC_RAT_KING_APRIL = neutralSheet(-14, Assets.Sprites.RATKING, 16, 17, 1.10f, 2, 16, 16, 16, 17);
    private static final Sheet NPC_RAT_KING_WINTER = neutralSheet(-14, Assets.Sprites.RATKING, 16, 17, 1.10f, 2, 24, 24, 24, 25);
    private static final Sheet NPC_SHEEP = neutralSheet(-15, Assets.Sprites.SHEEP, 16, 15, 1.0f, 8,
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 2, 3, 0);

    private static final java.util.Map<String, Sheet> MIRROR_SHEETS = new java.util.HashMap<>();

    /** Original class sprite, selected by live armor tier; gameplay remains in Rust. */
    public static Sheet mirrorImageSheet() {
        if (Dungeon.hero == null) return null;
        String texture = Dungeon.hero.heroClass.spritesheet();
        return heroSheet(MIRROR_SHEETS, texture, -16, 1.35f);
    }

    // Map.computeIfAbsent requires API 24. Keep the render loop usable on API 21.
    private static Sheet heroSheet(java.util.Map<String, Sheet> cache, String path, int id, float height) {
        Sheet sheet = cache.get(path);
        if (sheet == null) {
            sheet = neutralSheet(id, path, 12, 15, height, 2, 0, 0, 1, 0);
            cache.put(path, sheet);
        }
        return sheet;
    }

    public static Sheet neutralNpcSheet(NPC npc) {
        // ImpShopkeeper subclasses Shopkeeper but uses the imp atlas.
        if (npc instanceof ImpShopkeeper || npc instanceof Imp) return NPC_IMP;
        if (npc instanceof Shopkeeper) return SURFACE_MERCHANT;
        if (npc instanceof Ghost) return NPC_GHOST;
        if (npc instanceof Wandmaker) return NPC_WANDMAKER;
        if (npc instanceof Blacksmith) return NPC_BLACKSMITH;
        if (npc instanceof Sheep) return NPC_SHEEP;
        if (npc instanceof RatKing) {
            if (Dungeon.hero != null && Dungeon.hero.armorAbility instanceof Ratmogrify) return NPC_RAT_KING_ARMOR;
            switch (Holiday.getCurrentHoliday()) {
                case APRIL_FOOLS: return NPC_RAT_KING_APRIL;
                case WINTER_HOLIDAYS: return NPC_RAT_KING_WINTER;
                default: return NPC_RAT_KING;
            }
        }
        return null;
    }

    public static final Sheet TOWN_WEAPON = new Sheet(-3, "sprites/items.png",
            16, 16, 0.62f, 1, 1, 1, 1, new int[]{0}, null, null, null);

    public static final Sheet TOWN_RIFLE = new Sheet(-4, "sprites/wf516_item.png",
            16, 16, 0.62f, 1, 1, 1, 1, new int[]{0}, null, null, null);

    // One descriptor per hero atlas, shared by residents and guards.
    private static final java.util.Map<String, Sheet> TOWN_SHEETS = new java.util.HashMap<>();

    public static Sheet townResidentSheet(com.shatteredpixel.shatteredpixeldungeon.actors.mobs.npcs.TownResident.Role role) {
        if (role.heroClass == null) return SURFACE_MERCHANT;
        return heroSheet(TOWN_SHEETS, role.texturePath(), -2, 1.10f);
    }

    private static final Sheet[] SHEETS = new Sheet[] {
            new Sheet(RAT, "sprites/rat.png", 16, 15, 0.92f, 2, 10, 15, 10,
                    new int[]{0, 0, 0, 1}, new int[]{6, 7, 8, 9, 10},
                    new int[]{2, 3, 4, 5, 0}, new int[]{11, 12, 13, 14}),
            new Sheet(ALBINO_RAT, "sprites/rat.png", 16, 15, 0.92f, 2, 10, 15, 10,
                    new int[]{16, 16, 16, 17}, new int[]{22, 23, 24, 25, 26},
                    new int[]{18, 19, 20, 21}, new int[]{27, 28, 29, 30}),
            new Sheet(FETID_RAT, "sprites/rat.png", 16, 15, 0.92f, 2, 10, 15, 10,
                    new int[]{32, 32, 32, 33}, new int[]{38, 39, 40, 41, 42},
                    new int[]{34, 35, 36, 37, 32}, new int[]{43, 44, 45, 46}),
            new Sheet(SNAKE, "sprites/snake.png", 12, 11, 0.82f, 10, 8, 15, 10,
                    new int[]{0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 2, 3, 2, 1, 1}, new int[]{4, 5, 6, 7},
                    new int[]{8, 9, 10, 9, 0}, new int[]{11, 12, 13}),
            new Sheet(GNOLL, "sprites/gnoll.png", 12, 15, 1.36f, 2, 12, 12, 12,
                    new int[]{0, 0, 0, 1, 0, 0, 1, 1}, new int[]{4, 5, 6, 7},
                    new int[]{2, 3, 0}, new int[]{8, 9, 10}),
            new Sheet(GNOLL_GUARD, "sprites/gnoll_guard.png", 12, 16, 1.34f, 2, 12, 12, 12,
                    new int[]{0, 0, 0, 1, 0, 0, 1, 1}, new int[]{4, 5, 6, 7},
                    new int[]{2, 3, 0}, new int[]{8, 9, 10}),
            new Sheet(GNOLL_SAPPER, "sprites/gnoll_sapper.png", 12, 15, 1.36f, 2, 12, 12, 12,
                    new int[]{0, 0, 0, 1, 0, 0, 1, 1}, new int[]{4, 5, 6, 7},
                    new int[]{2, 3, 0}, new int[]{8, 9, 10}),
            new Sheet(GNOLL_GEOMANCER, "sprites/gnoll_geomancer.png", 12, 16, 1.46f, 2, 12, 12, 12,
                    new int[]{0, 0, 0, 1, 0, 0, 1, 1}, new int[]{4, 5, 6, 7},
                    new int[]{2, 3, 0}, new int[]{8, 9, 10}),
            new Sheet(GNOLL_TRICKSTER, "sprites/gnoll.png", 12, 15, 1.36f, 2, 12, 12, 12,
                    new int[]{42, 42, 42, 43, 42, 42, 43, 43}, new int[]{46, 47, 48, 49},
                    new int[]{44, 45, 42}, new int[]{50, 51, 52}),
            new Sheet(CRAB, "sprites/crab.png", 16, 16, 1.0f, 5, 15, 12, 12,
                    new int[]{0, 1, 0, 2}, new int[]{3, 4, 5, 6},
                    new int[]{7, 8, 9}, new int[]{10, 11, 12, 13}),
            new Sheet(BAT, "sprites/bat.png", 15, 15, 0.88f, 8, 12, 12, 12,
                    new int[]{0, 1}, new int[]{0, 1}, new int[]{2, 3, 0, 1},
                    new int[]{4, 5, 6}),
            new Sheet(BEE, "sprites/bee.png", 16, 16, 0.70f, 12, 15, 20, 20,
                    new int[]{0, 1, 1, 0, 2, 2}, new int[]{0, 1, 1, 0, 2, 2},
                    new int[]{3, 4, 5, 6}, new int[]{7, 8, 9, 10}),
            new Sheet(BRUTE, "sprites/brute.png", 12, 16, 1.45f, 2, 12, 12, 12,
                    new int[]{0, 0, 0, 1, 0, 0, 1, 1}, new int[]{4, 5, 6, 7},
                    new int[]{2, 3, 0}, new int[]{8, 9, 10}),
            new Sheet(GOLEM, "sprites/golem.png", 17, 19, 1.42f, 4, 12, 10, 15,
                    new int[]{0, 1}, new int[]{2, 3, 4, 5},
                    new int[]{6, 7, 8}, new int[]{9, 10, 11, 12, 13}),
            new Sheet(SKELETON, "sprites/skeleton.png", 12, 15, 1.45f, 12, 15, 15, 12,
                    new int[]{0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 2, 3},
                    new int[]{4, 5, 6, 7, 8, 9}, new int[]{14, 15, 16},
                    new int[]{10, 11, 12, 13}),
            new Sheet(WRAITH, "sprites/wraith.png", 14, 15, 1.25f, 5, 10, 10, 8,
                    new int[]{0, 1}, new int[]{0, 1}, new int[]{0, 2, 3},
                    new int[]{0, 4, 5, 6, 7}),
            new Sheet(GHOUL, "sprites/ghoul.png", 12, 14, 1.42f, 2, 12, 12, 15,
                    new int[]{0, 0, 0, 1}, new int[]{2, 3, 4, 5, 6, 7},
                    new int[]{0, 8, 9}, new int[]{0, 10, 11, 12, 13}),
            new Sheet(DM100, "sprites/dm100.png", 16, 14, 1.25f, 1, 12, 12, 12,
                    new int[]{0, 1}, new int[]{6, 7, 8, 9},
                    new int[]{2, 3, 4, 0}, new int[]{10, 11, 12, 13, 14, 15}),
            new Sheet(DM200, "sprites/dm200.png", 21, 18, 1.50f, 10, 10, 15, 8,
                    new int[]{0, 1}, new int[]{2, 3}, new int[]{4, 5, 6},
                    new int[]{9, 10, 11}),
            new Sheet(DM300, "sprites/dm300.png", 25, 22, 1.55f, 10, 10, 15, 20,
                    new int[]{0, 1}, new int[]{0, 2}, new int[]{3, 4, 5},
                    new int[]{0, 10, 0, 10, 0, 10, 0, 10, 0, 10, 0, 10, 0, 10, 0, 10, 0, 10, 0, 10}),
            new Sheet(SLIME, "sprites/slime.png", 14, 12, 1.10f, 3, 10, 15, 10,
                    new int[]{0, 1, 1, 0}, new int[]{0, 2, 3, 3, 2, 0},
                    new int[]{2, 3, 4, 6, 5}, new int[]{0, 5, 6, 7}),
            new Sheet(CAUSTIC_SLIME, "sprites/slime.png", 14, 12, 1.10f, 3, 10, 15, 10,
                    new int[]{9, 10, 10, 9}, new int[]{9, 11, 12, 12, 11, 9},
                    new int[]{11, 12, 13, 15, 14}, new int[]{9, 14, 15, 16}),
            new Sheet(GOO, "sprites/goo.png", 20, 14, 1.32f, 10, 15, 10, 10,
                    new int[]{2, 1, 0, 0, 1}, new int[]{3, 2, 1, 2},
                    new int[]{8, 9, 10}, new int[]{5, 6, 7}),
            new Sheet(MIMIC, "sprites/mimic.png", 16, 16, 1.25f, 5, 10, 10, 5,
                    new int[]{3, 3, 3, 4, 4}, new int[]{3, 4, 5, 6, 6, 5, 4},
                    new int[]{3, 7, 8, 9}, new int[]{10, 11, 12}),
            new Sheet(PIRANHA, "sprites/piranha.png", 12, 16, 1.05f, 8, 20, 20, 4,
                    new int[]{0, 1, 2, 1}, new int[]{0, 1, 2, 1},
                    new int[]{3, 4, 5, 6, 7, 8, 9, 10, 11}, new int[]{12, 13, 14}),
            new Sheet(SCORPIO, "sprites/scorpio.png", 17, 17, 1.20f, 12, 8, 15, 12,
                    new int[]{0, 0, 0, 0, 0, 0, 0, 0, 1, 2, 1, 2, 1, 2},
                    new int[]{5, 5, 6, 6}, new int[]{0, 3, 4},
                    new int[]{0, 7, 8, 9, 10}),
            new Sheet(EYE, "sprites/eye.png", 16, 18, 1.05f, 8, 12, 8, 8,
                    new int[]{0, 1, 2}, new int[]{5, 6}, new int[]{4, 3},
                    new int[]{7, 8, 9}),
            new Sheet(THIEF, "sprites/thief.png", 12, 13, 1.38f, 1, 15, 12, 10,
                    new int[]{0, 0, 0, 1, 0, 0, 0, 0, 1}, new int[]{0, 0, 2, 3, 3, 4},
                    new int[]{10, 11, 12, 0}, new int[]{5, 6, 7, 8, 9}),
            new Sheet(ELEMENTAL, "sprites/elemental.png", 12, 14, 1.32f, 10, 12, 15, 15,
                    new int[]{0, 1, 2}, new int[]{0, 1, 3},
                    new int[]{4, 5, 6}, new int[]{7, 8, 9, 10, 11, 12, 13, 12}),
            new Sheet(SHAMAN, "sprites/shaman.png", 12, 15, 1.36f, 2, 12, 12, 12,
                    new int[]{0, 0, 0, 1, 0, 0, 1, 1}, new int[]{4, 5, 6, 7},
                    new int[]{2, 3, 0}, new int[]{8, 9, 10}),
            new Sheet(NECROMANCER, "sprites/necromancer.png", 16, 16, 1.34f, 1, 8, 10, 10,
                    new int[]{0, 0, 0, 1, 0, 0, 0, 0, 1}, new int[]{0, 0, 0, 2, 3, 4},
                    new int[]{5, 6, 7, 8}, new int[]{9, 10, 11, 12}),
            new Sheet(WARLOCK, "sprites/warlock.png", 12, 15, 1.36f, 2, 15, 12, 15,
                    new int[]{0, 0, 0, 1, 0, 0, 1, 1}, new int[]{0, 2, 3, 4},
                    new int[]{0, 5, 6}, new int[]{0, 7, 8, 8, 9, 10}),
            new Sheet(GUARD, "sprites/guard.png", 12, 16, 1.45f, 2, 12, 12, 12,
                    new int[]{0, 0, 0, 1, 0, 0, 1, 1}, new int[]{2, 3, 4, 5},
                    new int[]{6, 7, 8}, new int[]{9, 10, 11}),
            new Sheet(MONK, "sprites/monk.png", 15, 14, 1.35f, 6, 15, 12, 15,
                    new int[]{1, 0, 1, 2}, new int[]{11, 12, 13, 14, 15, 16},
                    new int[]{3, 4, 3, 4}, new int[]{1, 7, 8, 8, 9, 10}),
            new Sheet(SUCCUBUS, "sprites/succubus.png", 12, 15, 1.36f, 8, 15, 12, 10,
                    new int[]{0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 2, 2, 2, 2, 1},
                    new int[]{3, 4, 5, 6, 7, 8}, new int[]{9, 10, 11}, new int[]{12}),
            new Sheet(FUNGAL_SENTRY, "sprites/fungal_sentry.png", 18, 18, 1.15f, 1, 1, 24, 12,
                    new int[]{0}, new int[]{0}, new int[]{0}, new int[]{0}),
            new Sheet(FUNGAL_SPINNER, "sprites/fungal_spinner.png", 16, 16, 1.0f, 10, 15, 12, 12,
                    new int[]{0, 0, 0, 0, 0, 1, 0, 1}, new int[]{0, 2, 0, 3},
                    new int[]{0, 4, 5, 0}, new int[]{6, 7, 8, 9}),
            new Sheet(FUNGAL_CORE, "sprites/fungal_core.png", 27, 27, 1.0f, 1, 1, 24, 12,
                    new int[]{0}, new int[]{0}, new int[]{0}, new int[]{0}),
            new Sheet(CRYSTAL_GUARDIAN, "sprites/crystal_guardian.png", 12, 15, 1.45f, 2, 12, 12, 12,
                    new int[]{0, 0, 0, 0, 0, 1, 1}, new int[]{2, 3, 4, 5, 6, 7},
                    new int[]{8, 9, 10}, new int[]{11, 12, 13, 14, 15, 15}),
            new Sheet(CRYSTAL_SPIRE, "sprites/crystal_spire.png", 29, 40, 1.0f, 1, 1, 1, 1,
                    new int[]{0}, new int[]{0}, new int[]{0}, new int[]{4}),
            new Sheet(CRYSTAL_WISP, "sprites/crystal_wisp.png", 12, 14, 1.10f, 1, 12, 16, 15,
                    new int[]{0}, new int[]{0, 0, 0, 1},
                    new int[]{2, 3, 4, 5}, new int[]{6, 7, 8, 9, 10, 11, 12, 11}),
            new Sheet(PYLON, "sprites/pylon.png", 10, 20, 1.15f, 1, 1, 1, 1,
                    new int[]{0}, new int[]{0}, new int[]{0}, new int[]{2}),
            new Sheet(RIPPER, "sprites/ripper.png", 15, 14, 1.25f, 4, 15, 12, 15,
                    new int[]{1, 0, 1, 2}, new int[]{3, 4, 5, 6, 7, 8},
                    new int[]{0, 9, 10, 9}, new int[]{1, 13, 14, 15, 16}),
            new Sheet(SPAWNER, "sprites/spawner.png", 16, 16, 1.35f, 8, 8, 8, 8,
                    new int[]{0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15},
                    new int[]{0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15},
                    new int[]{0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15},
                    new int[]{0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15}),
            new Sheet(KING, "sprites/king.png", 16, 16, 1.5f, 12, 15, 15, 8,
                    new int[]{0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 2},
                    new int[]{3, 4, 5, 6, 7, 8}, new int[]{9, 10, 11},
                    new int[]{12, 13, 14, 15}),
            new Sheet(TENGU, "sprites/tengu.png", 14, 16, 1.45f, 2, 15, 15, 8,
                    new int[]{0, 0, 0, 1}, new int[]{2, 3, 4, 5, 0},
                    new int[]{6, 7, 7, 0}, new int[]{8, 9, 10, 10, 10, 10, 10, 10}),
            new Sheet(YOG, "sprites/yog.png", 20, 19, 1.45f, 10, 12, 12, 10,
                    new int[]{0, 1, 2, 2, 1, 0, 3, 4, 4, 3, 0, 5, 6, 6, 5},
                    new int[]{0}, new int[]{0}, new int[]{0, 7, 8, 9}),
            new Sheet(YOG_FIST, "sprites/yog_fists.png", 24, 17, 1.42f, 2, 3, 4, 10,
                    new int[]{0, 0, 1}, new int[]{0, 1},
                    new int[]{0}, new int[]{0, 2, 3, 4}),
            new Sheet(SWARM, "sprites/swarm.png", 16, 16, 0.95f, 15, 15, 20, 15,
                    new int[]{0, 1, 2, 3, 4, 5}, new int[]{0, 1, 2, 3, 4, 5},
                    new int[]{6, 7, 8, 9}, new int[]{10, 11, 12, 13, 14}),
            new Sheet(SPINNER, "sprites/spinner.png", 16, 16, 1.0f, 10, 15, 12, 12,
                    new int[]{0, 0, 0, 0, 0, 1, 0, 1}, new int[]{0, 2, 0, 3},
                    new int[]{0, 4, 5, 0}, new int[]{6, 7, 8, 9}),
            new Sheet(STATUE, "sprites/statue.png", 12, 15, 1.45f, 2, 15, 12, 5,
                    new int[]{0, 0, 0, 0, 0, 1, 1}, new int[]{2, 3, 4, 5, 6, 7},
                    new int[]{8, 9, 10}, new int[]{11, 12, 13, 14, 15, 15}),
            new Sheet(HERMIT_CRAB, "sprites/crab.png", 16, 16, 1.0f, 5, 10, 12, 12,
                    new int[]{16, 17, 16, 18}, new int[]{19, 20, 21, 22}, new int[]{23, 24, 25}, new int[]{26, 27, 28, 29}),
            new Sheet(GREAT_CRAB, "sprites/crab.png", 16, 16, 1.0f, 5, 10, 12, 12,
                    new int[]{32, 33, 32, 34}, new int[]{35, 36, 37, 38}, new int[]{39, 40, 41}, new int[]{42, 43, 44, 45}),
            new Sheet(PHANTOM_PIRANHA, "sprites/piranha.png", 12, 16, 1.05f, 8, 20, 20, 4,
                    new int[]{21, 22, 23, 22}, new int[]{21, 22, 23, 22}, new int[]{24, 25, 26, 27, 28, 29, 30, 31, 32}, new int[]{33, 34, 35}),
            new Sheet(DM201, "sprites/dm200.png", 21, 18, 1.50f, 2, 2, 15, 8,
                    new int[]{12, 13}, new int[]{12, 13}, new int[]{16, 17, 18}, new int[]{21, 22, 23}),
            new Sheet(DM200_VAULT, "sprites/dm200.png", 21, 18, 1.50f, 10, 10, 15, 8,
                    new int[]{24, 25}, new int[]{26, 27}, new int[]{28, 29, 30}, new int[]{33, 34, 35}),
            new Sheet(GOLDEN_MIMIC, "sprites/mimic.png", 16, 16, 1.25f, 5, 10, 10, 5,
                    new int[]{19, 19, 19, 20, 20}, new int[]{19, 20, 21, 22, 22, 21, 20}, new int[]{19, 23, 24, 25}, new int[]{26, 27, 28}),
            new Sheet(CRYSTAL_MIMIC, "sprites/mimic.png", 16, 16, 1.25f, 5, 10, 10, 5,
                    new int[]{35, 35, 35, 36, 36}, new int[]{35, 36, 37, 38, 38, 37, 36}, new int[]{35, 39, 40, 41}, new int[]{42, 43, 44}),
            new Sheet(EBONY_MIMIC, "sprites/mimic.png", 16, 16, 1.25f, 5, 10, 10, 5,
                    new int[]{51, 51, 51, 52, 52}, new int[]{51, 52, 53, 54, 54, 53, 52}, new int[]{51, 55, 56, 57}, new int[]{58, 59, 60}),
            new Sheet(GNOLL_GEOMANCER_ARMORED, "sprites/gnoll_geomancer.png", 12, 16, 1.46f, 1, 12, 12, 12,
                    new int[]{21, 21, 21, 22}, new int[]{25, 26, 27, 28}, new int[]{23, 24, 21}, new int[]{29, 30, 31}),
            new Sheet(ELEMENTAL_NEWBORN, "sprites/elemental.png", 12, 14, 1.32f, 10, 12, 15, 15,
                    new int[]{14, 15, 16}, new int[]{14, 15, 17}, new int[]{18, 19, 20}, new int[]{21, 22, 23, 24, 25, 26, 27, 26}),
            new Sheet(ELEMENTAL_FROST, "sprites/elemental.png", 12, 14, 1.32f, 10, 12, 15, 15,
                    new int[]{28, 29, 30}, new int[]{28, 29, 31}, new int[]{32, 33, 34}, new int[]{35, 36, 37, 38, 39, 40, 41, 40}),
            new Sheet(ELEMENTAL_SHOCK, "sprites/elemental.png", 12, 14, 1.32f, 10, 12, 15, 15,
                    new int[]{42, 43, 44}, new int[]{42, 43, 45}, new int[]{46, 47, 48}, new int[]{49, 50, 51, 52, 53, 54, 55, 54}),
            new Sheet(ELEMENTAL_CHAOS, "sprites/elemental.png", 12, 14, 1.32f, 10, 12, 15, 15,
                    new int[]{56, 57, 58}, new int[]{56, 57, 59}, new int[]{60, 61, 62}, new int[]{63, 64, 65, 66, 67, 68, 69, 68}),
            new Sheet(SHAMAN_BLUE, "sprites/shaman.png", 12, 15, 1.36f, 2, 12, 12, 12,
                    new int[]{21, 21, 21, 22, 21, 21, 22, 22}, new int[]{25, 26, 27, 28}, new int[]{23, 24, 21}, new int[]{29, 30, 31}),
            new Sheet(SHAMAN_PURPLE, "sprites/shaman.png", 12, 15, 1.36f, 2, 12, 12, 12,
                    new int[]{42, 42, 42, 43, 42, 42, 43, 43}, new int[]{46, 47, 48, 49}, new int[]{44, 45, 42}, new int[]{50, 51, 52}),
            new Sheet(SHAMAN_VAULT, "sprites/shaman.png", 12, 15, 1.36f, 2, 12, 12, 12,
                    new int[]{63, 63, 63, 64, 63, 63, 64, 64}, new int[]{67, 68, 69, 70}, new int[]{65, 66, 63}, new int[]{71, 72, 73}),
            new Sheet(CRYSTAL_GUARDIAN_GREEN, "sprites/crystal_guardian.png", 12, 15, 1.45f, 2, 12, 12, 12,
                    new int[]{21, 21, 21, 21, 21, 22, 22}, new int[]{23, 24, 25, 26, 27, 28}, new int[]{29, 30, 31}, new int[]{32, 33, 34, 35, 36, 36}),
            new Sheet(CRYSTAL_GUARDIAN_RED, "sprites/crystal_guardian.png", 12, 15, 1.45f, 2, 12, 12, 12,
                    new int[]{42, 42, 42, 42, 42, 43, 43}, new int[]{44, 45, 46, 47, 48, 49}, new int[]{50, 51, 52}, new int[]{53, 54, 55, 56, 57, 57}),
            new Sheet(CRYSTAL_WISP_GREEN, "sprites/crystal_wisp.png", 12, 14, 1.10f, 1, 12, 16, 15,
                    new int[]{13}, new int[]{13, 13, 13, 14}, new int[]{15, 16, 17, 18}, new int[]{19, 20, 21, 22, 23, 24, 25, 24}),
            new Sheet(CRYSTAL_WISP_RED, "sprites/crystal_wisp.png", 12, 14, 1.10f, 1, 12, 16, 15,
                    new int[]{26}, new int[]{26, 26, 26, 27}, new int[]{28, 29, 30, 31}, new int[]{32, 33, 34, 35, 36, 37, 38, 37}),
            new Sheet(CRYSTAL_SPIRE_GREEN, "sprites/crystal_spire.png", 29, 40, 1.0f, 1, 1, 1, 1,
                    new int[]{8}, new int[]{8}, new int[]{8}, new int[]{12}),
            new Sheet(CRYSTAL_SPIRE_RED, "sprites/crystal_spire.png", 29, 40, 1.0f, 1, 1, 1, 1,
                    new int[]{16}, new int[]{16}, new int[]{16}, new int[]{20}),
            new Sheet(DM300_ENRAGED, "sprites/dm300.png", 25, 22, 1.55f, 15, 15, 15, 20,
                    new int[]{10, 11}, new int[]{10, 12}, new int[]{13, 14, 15}, new int[]{0, 10, 0, 10, 0, 10, 0, 10, 0, 10, 0, 10, 0, 10, 0, 10, 0, 10, 0, 10}),
            new Sheet(SKELETON_VAULT, "sprites/skeleton.png", 12, 16, 1.45f, 12, 15, 15, 12,
                    new int[]{21, 21, 21, 21, 21, 21, 21, 21, 21, 21, 21, 21, 21, 22, 23, 24},
                    new int[]{25, 26, 27, 28, 29, 30}, new int[]{35, 36, 37}, new int[]{31, 32, 33, 34}),
            new Sheet(ROT_LASHER, "sprites/rot_lasher.png", 12, 16, 1.25f, 1, 1, 8, 10,
                    new int[]{0}, new int[]{0}, new int[]{0, 1, 2, 2, 1}, new int[]{3, 4, 5, 6}),
            new Sheet(ROT_HEART, "sprites/rot_heart.png", 16, 16, 1.15f, 1, 1, 1, 10,
                    new int[]{0}, new int[]{0}, new int[]{0}, new int[]{1, 2, 3, 4, 5, 6, 7, 7, 7}),
            new Sheet(YOG_FIST_SOILED, "sprites/yog_fists.png", 24, 17, 1.42f, 2, 3, 4, 10,
                    new int[]{10, 10, 11}, new int[]{10, 11}, new int[]{10}, new int[]{10, 12, 13, 14}),
            new Sheet(YOG_FIST_ROTTING, "sprites/yog_fists.png", 24, 17, 1.42f, 2, 3, 4, 10,
                    new int[]{20, 20, 21}, new int[]{20, 21}, new int[]{20}, new int[]{20, 22, 23, 24}),
            new Sheet(YOG_FIST_RUSTED, "sprites/yog_fists.png", 24, 17, 1.42f, 2, 3, 4, 10,
                    new int[]{30, 30, 31}, new int[]{30, 31}, new int[]{30}, new int[]{30, 32, 33, 34}),
            new Sheet(YOG_FIST_BRIGHT, "sprites/yog_fists.png", 24, 17, 1.42f, 2, 3, 4, 10,
                    new int[]{40, 40, 41}, new int[]{40, 41}, new int[]{40}, new int[]{40, 42, 43, 44}),
            new Sheet(YOG_FIST_DARK, "sprites/yog_fists.png", 24, 17, 1.42f, 2, 3, 4, 10,
                    new int[]{50, 50, 51}, new int[]{50, 51}, new int[]{50}, new int[]{50, 52, 53, 54})
    };

    private FpsEnemySpriteCatalog() {
    }

    public static int idFor(Mob mob) {
        if (mob == null || mob.spriteClass == null) return 0;
        Class<?> spriteClass = mob.spriteClass;
        String sprite = spriteClass.getSimpleName();
        Class<?> enclosing = spriteClass.getEnclosingClass();
        String owner = enclosing == null ? "" : enclosing.getSimpleName();

        if ("GnollGeomancerSprite".equals(sprite)
                && mob.buff(GnollGeomancer.RockArmor.class) != null) return GNOLL_GEOMANCER_ARMORED;
        if (mob instanceof DM300 && ((DM300) mob).isSupercharged()) return DM300_ENRAGED;
        if ("ElementalSprite".equals(owner)) {
            switch (sprite) {
                case "NewbornFire": return ELEMENTAL_NEWBORN;
                case "Frost": return ELEMENTAL_FROST;
                case "Shock": return ELEMENTAL_SHOCK;
                case "Chaos": return ELEMENTAL_CHAOS;
                case "Fire": return ELEMENTAL;
            }
        }
        if ("ShamanSprite".equals(owner)) {
            switch (sprite) {
                case "Blue": return SHAMAN_BLUE;
                case "Purple": return SHAMAN_PURPLE;
                case "Vault": return SHAMAN_VAULT;
                case "Red": return SHAMAN;
            }
        }
        if ("MimicSprite".equals(owner)) {
            switch (sprite) {
                case "Golden": return GOLDEN_MIMIC;
                case "Crystal": return CRYSTAL_MIMIC;
                case "Ebony": return EBONY_MIMIC;
            }
        }
        if ("DM200Sprite".equals(owner) && "Vault".equals(sprite)) return DM200_VAULT;
        if ("SkeletonSprite".equals(owner) && "Vault".equals(sprite)) return SKELETON_VAULT;
        if ("FistSprite".equals(owner)) {
            switch (sprite) {
                case "Soiled": return YOG_FIST_SOILED;
                case "Rotting": return YOG_FIST_ROTTING;
                case "Rusted": return YOG_FIST_RUSTED;
                case "Bright": return YOG_FIST_BRIGHT;
                case "Dark": return YOG_FIST_DARK;
                case "Burning": return YOG_FIST;
            }
        }
        if ("CrystalGuardianSprite".equals(owner)) {
            switch (sprite) {
                case "Green": return CRYSTAL_GUARDIAN_GREEN;
                case "Red": return CRYSTAL_GUARDIAN_RED;
                case "Blue": return CRYSTAL_GUARDIAN;
            }
        }
        if ("CrystalWispSprite".equals(owner)) {
            switch (sprite) {
                case "Green": return CRYSTAL_WISP_GREEN;
                case "Red": return CRYSTAL_WISP_RED;
                case "Blue": return CRYSTAL_WISP;
            }
        }
        if ("CrystalSpireSprite".equals(owner)) {
            switch (sprite) {
                case "Green": return CRYSTAL_SPIRE_GREEN;
                case "Red": return CRYSTAL_SPIRE_RED;
                case "Blue": return CRYSTAL_SPIRE;
            }
        }

        switch (sprite) {
            case "RatSprite": return RAT;
            case "AlbinoSprite": return ALBINO_RAT;
            case "FetidRatSprite": return FETID_RAT;
            case "SnakeSprite": return SNAKE;
            case "GnollSprite": return GNOLL;
            case "GnollGuardSprite": return GNOLL_GUARD;
            case "GnollSapperSprite": return GNOLL_SAPPER;
            case "GnollGeomancerSprite": return GNOLL_GEOMANCER;
            case "GnollTricksterSprite": return GNOLL_TRICKSTER;
            case "CrabSprite": return CRAB;
            case "HermitCrabSprite": return HERMIT_CRAB;
            case "GreatCrabSprite": return GREAT_CRAB;
            case "BatSprite": return BAT;
            case "BeeSprite": return BEE;
            case "BruteSprite": return BRUTE;
            case "GolemSprite": return GOLEM;
            case "SkeletonSprite": return SKELETON;
            case "TormentedSpiritSprite":
            case "WraithSprite": return WRAITH;
            case "GhoulSprite": return GHOUL;
            case "DM100Sprite": return DM100;
            case "DM200Sprite": return DM200;
            case "DM201Sprite": return DM201;
            case "DM300Sprite": return DM300;
            case "SlimeSprite": return SLIME;
            case "CausticSlimeSprite": return CAUSTIC_SLIME;
            case "GooSprite": return GOO;
            case "MimicSprite": return MIMIC;
            case "PiranhaSprite": return PIRANHA;
            case "PhantomPiranhaSprite": return PHANTOM_PIRANHA;
            case "ScorpioSprite": return SCORPIO;
            case "EyeSprite": return EYE;
            case "ThiefSprite":
            case "BanditSprite": return THIEF;
            case "ShamanSprite": return SHAMAN;
            case "NecromancerSprite":
            case "SpectralNecromancerSprite": return NECROMANCER;
            case "WarlockSprite": return WARLOCK;
            case "GuardSprite": return GUARD;
            case "MonkSprite": return MONK;
            case "SuccubusSprite": return SUCCUBUS;
            case "FungalSentrySprite": return FUNGAL_SENTRY;
            case "FungalSpinnerSprite": return FUNGAL_SPINNER;
            case "FungalCoreSprite": return FUNGAL_CORE;
            case "CrystalGuardianSprite": return CRYSTAL_GUARDIAN;
            case "CrystalSpireSprite": return CRYSTAL_SPIRE;
            case "CrystalWispSprite": return CRYSTAL_WISP;
            case "PylonSprite": return PYLON;
            case "RipperSprite": return RIPPER;
            case "SpawnerSprite": return SPAWNER;
            case "KingSprite": return KING;
            case "TenguSprite": return TENGU;
            case "YogSprite": return YOG;
            case "FistSprite": return YOG_FIST;
            case "RotLasherSprite": return ROT_LASHER;
            case "RotHeartSprite": return ROT_HEART;
            case "SwarmSprite": return SWARM;
            case "SpinnerSprite": return SPINNER;
            case "StatueSprite": return STATUE;
            default: return 0;
        }
    }

    public static Sheet get(int id) {
        int index = id - 1;
        if (index < 0 || index >= SHEETS.length || SHEETS[index].id != id) {
            for (Sheet sheet : SHEETS) {
                if (sheet.id == id) {
                    return sheet;
                }
            }
            return null;
        }
        return SHEETS[index];
    }

    public static int count() {
        return SHEETS.length;
    }
}
