package com.shatteredpixel.shatteredpixeldungeon.fps;

import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Mob;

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

    private static final Sheet[] SHEETS = new Sheet[] {
            new Sheet(RAT, "sprites/rat.png", 16, 15, 0.46f, 2, 10, 15, 10,
                    new int[]{0, 0, 0, 1}, new int[]{6, 7, 8, 9, 10},
                    new int[]{2, 3, 4, 5, 0}, new int[]{11, 12, 13, 14}),
            new Sheet(ALBINO_RAT, "sprites/rat.png", 16, 15, 0.46f, 2, 10, 15, 10,
                    new int[]{16, 16, 16, 17}, new int[]{22, 23, 24, 25, 26},
                    new int[]{18, 19, 20, 21}, new int[]{27, 28, 29, 30}),
            new Sheet(FETID_RAT, "sprites/rat.png", 16, 15, 0.46f, 2, 10, 15, 10,
                    new int[]{32, 32, 32, 33}, new int[]{38, 39, 40, 41, 42},
                    new int[]{34, 35, 36, 37, 32}, new int[]{43, 44, 45, 46}),
            new Sheet(SNAKE, "sprites/snake.png", 12, 11, 0.82f, 10, 8, 15, 10,
                    new int[]{0, 1, 2, 1}, new int[]{4, 5, 6, 7},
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
                    new int[]{0, 10}),
            new Sheet(SLIME, "sprites/slime.png", 14, 12, 1.10f, 3, 10, 15, 10,
                    new int[]{0, 1, 1, 0}, new int[]{0, 2, 3, 3, 2, 0},
                    new int[]{2, 3, 4, 6, 5}, new int[]{0, 5, 6, 7}),
            new Sheet(CAUSTIC_SLIME, "sprites/slime.png", 14, 12, 1.10f, 3, 10, 15, 10,
                    new int[]{8, 9, 9, 8}, new int[]{8, 10, 11, 11, 10, 8},
                    new int[]{10, 11, 12, 14, 13}, new int[]{8, 13, 14, 15}),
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
            new Sheet(FUNGAL_SPINNER, "sprites/fungal_spinner.png", 16, 16, 1.0f, 1, 1, 1, 1,
                    new int[]{0}, new int[]{0}, new int[]{0}, new int[]{0}),
            new Sheet(FUNGAL_CORE, "sprites/fungal_core.png", 27, 27, 1.0f, 1, 1, 24, 12,
                    new int[]{0}, new int[]{0}, new int[]{0}, new int[]{0}),
            new Sheet(CRYSTAL_GUARDIAN, "sprites/crystal_guardian.png", 12, 15, 1.45f, 2, 12, 12, 12,
                    new int[]{0, 0, 0, 1}, new int[]{2, 3, 4, 5},
                    new int[]{6, 7, 8}, new int[]{9, 10, 11}),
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
                    new int[]{8, 9, 10}, new int[]{11, 12, 13, 14, 15, 15})
    };

    private FpsEnemySpriteCatalog() {
    }

    public static int idFor(Mob mob) {
        if (mob == null || mob.spriteClass == null) {
            return 0;
        }
        String sprite = mob.spriteClass.getSimpleName();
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
            case "CrabSprite":
            case "GreatCrabSprite":
            case "HermitCrabSprite": return CRAB;
            case "BatSprite": return BAT;
            case "BeeSprite": return BEE;
            case "BruteSprite": return BRUTE;
            case "GolemSprite": return GOLEM;
            case "SkeletonSprite": return SKELETON;
            case "WraithSprite": return WRAITH;
            case "GhoulSprite": return GHOUL;
            case "DM100Sprite": return DM100;
            case "DM200Sprite":
            case "DM201Sprite": return DM200;
            case "DM300Sprite": return DM300;
            case "SlimeSprite": return SLIME;
            case "CausticSlimeSprite": return CAUSTIC_SLIME;
            case "GooSprite": return GOO;
            case "MimicSprite": return MIMIC;
            case "PiranhaSprite":
            case "PhantomPiranhaSprite": return PIRANHA;
            case "ScorpioSprite": return SCORPIO;
            case "EyeSprite": return EYE;
            case "ThiefSprite":
            case "BanditSprite": return THIEF;
            case "ElementalSprite":
            case "NewbornElementalSprite": return ELEMENTAL;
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
