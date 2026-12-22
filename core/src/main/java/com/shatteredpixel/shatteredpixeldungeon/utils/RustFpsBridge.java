package com.shatteredpixel.shatteredpixeldungeon.utils;

import com.badlogic.gdx.Gdx;
import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.levels.RedMoonLevel;
import com.shatteredpixel.shatteredpixeldungeon.items.KingsCrown;
import com.shatteredpixel.shatteredpixeldungeon.items.scrolls.ScrollOfRemoveCurse;
import com.shatteredpixel.shatteredpixeldungeon.items.Item;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.watabou.utils.RuntimeDiagnostics;

import java.nio.Buffer;
import java.nio.ByteOrder;
import java.nio.FloatBuffer;

/**
 * Narrow Android/JNI boundary for the Rust-owned FPS simulation and GPU data.
 *
 * The original Java Level supplies its generated campaign snapshot. Rust owns
 * fixed-step simulation, collision, gameplay DDA queries, weapon state, enemy
 * brains, item snapshots and GPU-ready world/AK vertex streams. Android sends
 * one input snapshot per frame and uploads mesh revisions only when needed.
 */
public final class RustFpsBridge implements AutoCloseable {

    public static final int ENEMY_COUNT = 31;
    public static final int ENEMY_DATA_START = 32;
    public static final int ENEMY_DATA_STRIDE = 5;
    public static final int MAX_ENEMIES = 32;
    public static final int ITEM_COUNT = 192;
    public static final int ITEM_DATA_START = 193;
    public static final int ITEM_DATA_STRIDE = 4;
    public static final int MAX_ITEMS = 64;
    public static final int FLASHLIGHT_ON = 452;
    public static final int FLASHLIGHT_ENABLED = FLASHLIGHT_ON;
    public static final int BACKPACK_CAPACITY = 453;
    public static final int BACKPACK_COUNT = 454;
    public static final int BACKPACK_ITEM_COUNT = BACKPACK_COUNT;
    public static final int BACKPACK_DATA_START = 455;
    public static final int BACKPACK_ITEMS_START = BACKPACK_DATA_START;
    public static final int BACKPACK_ITEM_STRIDE = 3;
    public static final int MAX_BACKPACK_ITEMS = 32;
    public static final int WF516 = 0;
    public static final int JACK_THE_RIPPER = 5;
    public static final int BERSERK = 6, KATANA = 7;
    public static boolean blade(int slot) { return slot == BERSERK || slot == KATANA; }
    public static final int ACTIVE_WEAPON = BACKPACK_DATA_START + MAX_BACKPACK_ITEMS * BACKPACK_ITEM_STRIDE;
    /** Smoothed player foot elevation; the GLES camera adds the calibrated 0.55 bodycam height. */
    public static final int PLAYER_FLOOR_HEIGHT = ACTIVE_WEAPON + 1;
    public static final int TRACER_END_X = PLAYER_FLOOR_HEIGHT + 1;
    public static final int TRACER_END_Y = TRACER_END_X + 1;
    public static final int TRACER_END_Z = TRACER_END_Y + 1;
    public static final int TRACER_INTENSITY = TRACER_END_Z + 1;
    /** [frame index or elapsed seconds, flip, floor Z, visible, animation kind] per enemy. */
    public static final int ENEMY_RENDER_DATA_START = TRACER_INTENSITY + 1;
    public static final int ENEMY_RENDER_DATA_STRIDE = 5;
    /** [world X, world Y, world Z, remaining intensity] for a short impact spark burst. */
    public static final int IMPACT_FX_DATA_START =
            ENEMY_RENDER_DATA_START + MAX_ENEMIES * ENEMY_RENDER_DATA_STRIDE;
    public static final int IMPACT_FX_DATA_STRIDE = 4;
    /** [floor elevation, typed low-poly prop archetype] for each visible floor heap. */
    public static final int ITEM_RENDER_DATA_START = IMPACT_FX_DATA_START + IMPACT_FX_DATA_STRIDE;
    public static final int ITEM_RENDER_DATA_STRIDE = 2;
    /** Both rat banks are valid only for visible rat slots. Other frames may retain old data. */
    public static final int RAT_BILLBOARD_DATA_START =
            ITEM_RENDER_DATA_START + MAX_ITEMS * ITEM_RENDER_DATA_STRIDE;
    public static final int RAT_BILLBOARD_VERTEX_FLOATS = 6 * 5;
    /** Matching six-vertex ground-shadow quad per rendered rat. */
    public static final int RAT_SHADOW_DATA_START =
            RAT_BILLBOARD_DATA_START + MAX_ENEMIES * RAT_BILLBOARD_VERTEX_FLOATS;
    /** Column-major model matrix for the AK/Saiga and both attached wolf paws, computed in Rust. */
    public static final int VIEWMODEL_MATRIX_START =
            RAT_SHADOW_DATA_START + MAX_ENEMIES * RAT_BILLBOARD_VERTEX_FLOATS;
    public static final int VIEWMODEL_MATRIX_FLOATS = 16;
    /** [world position XYZ, travel direction XYZ, intensity, speed] for up to 16 Rust-owned projectiles. */
    public static final int MAX_PROJECTILE_VISUALS = 16;
    public static final int PROJECTILE_RENDER_DATA_START =
            VIEWMODEL_MATRIX_START + VIEWMODEL_MATRIX_FLOATS;
    public static final int PROJECTILE_RENDER_DATA_STRIDE = 8;
    public static final int RENDER_CAMERA_POSITION_X =
            PROJECTILE_RENDER_DATA_START + MAX_PROJECTILE_VISUALS * PROJECTILE_RENDER_DATA_STRIDE;
    public static final int RENDER_CAMERA_POSITION_Y = RENDER_CAMERA_POSITION_X + 1;
    public static final int RENDER_CAMERA_POSITION_Z = RENDER_CAMERA_POSITION_Y + 1;
    public static final int RENDER_CAMERA_YAW = RENDER_CAMERA_POSITION_Z + 1;
    public static final int RENDER_CAMERA_PITCH = RENDER_CAMERA_YAW + 1;
    public static final int RENDER_CAMERA_ROLL = RENDER_CAMERA_PITCH + 1;
    public static final int RENDER_CAMERA_OFFSET_X = RENDER_CAMERA_ROLL + 1;
    public static final int STATUS_WEAKNESS_SECONDS = RENDER_CAMERA_OFFSET_X + 1;
    public static final int STATUS_VULNERABLE_SECONDS = STATUS_WEAKNESS_SECONDS + 1;
    public static final int STATUS_HEX_SECONDS = STATUS_VULNERABLE_SECONDS + 1;
    public static final int STATUS_DEGRADE_SECONDS = STATUS_HEX_SECONDS + 1;
    public static final int STATUS_CRIPPLE_SECONDS = STATUS_DEGRADE_SECONDS + 1;
    /** [moving tracer head XYZ, muzzle-to-impact direction XYZ, intensity, visual speed]. */
    public static final int SHOT_TRACER_DATA_START = STATUS_CRIPPLE_SECONDS + 1;
    public static final int SHOT_TRACER_DATA_STRIDE = 8;
    /** [world position XYZ, velocity XYZ, remaining-life fraction, hull kind]. */
    public static final int MAX_RENDERED_CASINGS = 12;
    public static final int CASING_RENDER_DATA_START = SHOT_TRACER_DATA_START + SHOT_TRACER_DATA_STRIDE;
    public static final int CASING_RENDER_DATA_STRIDE = 8;
    /** Revision of the persistent model-space weapon vertex array for this Rust session. */
    public static final int WEAPON_GEOMETRY_REVISION = CASING_RENDER_DATA_START
            + MAX_RENDERED_CASINGS * CASING_RENDER_DATA_STRIDE;
    public static final int PLAYER_GROUNDED = WEAPON_GEOMETRY_REVISION + 1;
    public static final int PLAYER_LANDING_X = PLAYER_GROUNDED + 1;
    public static final int PLAYER_LANDING_Y = PLAYER_LANDING_X + 1;
    /** -1 outside a committed fall; otherwise the Rust-owned black cover opacity. */
    public static final int CHASM_DARKNESS = PLAYER_LANDING_Y + 1;
    /** Original pit cell once the completed animation can hand off. */
    public static final int CHASM_DESTINATION = CHASM_DARKNESS + 1;
    public static final int FLASHLIGHT_ORIGIN = CHASM_DESTINATION + 1;
    public static final int FLASHLIGHT_RANGE = FLASHLIGHT_ORIGIN + 3;
    public static final int GROCERY_ACTION = FLASHLIGHT_RANGE + 1;
    public static final int GROCERY_MASK = GROCERY_ACTION + 1;
    public static final int GROCERY_SAFE_CELL = GROCERY_MASK + 1;
    public static final int GROCERY_CLEARED = GROCERY_SAFE_CELL + 1;
    public static final int PARRY_STATUS = GROCERY_CLEARED + 1;
    public static final int LIFT_ACTION = PARRY_STATUS + 1;
    public static final int LIFT_HEIGHT = LIFT_ACTION + 1;
    public static final int LIFT_GATE = LIFT_HEIGHT + 1;
    public static final int COUNTER_STREAK = LIFT_GATE + 1;
    public static final int EXTRA_AUDIO_FLAGS = COUNTER_STREAK + 1;
    public static final int PISTOL_AUDIO_FLAGS = EXTRA_AUDIO_FLAGS;
    public static final int DEBRIS_COUNT = EXTRA_AUDIO_FLAGS + 1;
    public static final int DEBRIS_START = DEBRIS_COUNT + 1;
    public static final int DEBRIS_STRIDE = 6;
    public static final int DEBRIS_CAPACITY = 24;
    /** [count, life] and one XYZ per contact immediately after the live debris records. */
    public static final int PELLET_FX_HEADER = 2;
    public static final int PELLET_FX_STRIDE = 3;
    public static final int MAX_PELLET_IMPACTS = 10;
    public static final int LEGACY_STATE_FLOATS = DEBRIS_START + DEBRIS_STRIDE * DEBRIS_CAPACITY + PELLET_FX_HEADER + MAX_PELLET_IMPACTS * PELLET_FX_STRIDE;
    public static final int REALTIME_BURN_SECONDS = LEGACY_STATE_FLOATS;
    public static final int REALTIME_POISON_SECONDS = REALTIME_BURN_SECONDS + 1;
    public static final int REALTIME_HASTE_SECONDS = REALTIME_POISON_SECONDS + 1;
    public static final int REALTIME_INVIS_SECONDS = REALTIME_HASTE_SECONDS + 1;
    public static final int REALTIME_SLOW_SECONDS = REALTIME_INVIS_SECONDS + 1;
    public static final int LULLABY_DROWSY_SECONDS = REALTIME_SLOW_SECONDS + 1;
    public static final int LULLABY_SLEEP_SECONDS = LULLABY_DROWSY_SECONDS + 1;
    public static final int SCANNER_SECONDS = LULLABY_SLEEP_SECONDS + 1;
    public static final int SCANNER_CONTACTS = SCANNER_SECONDS + 1;
    public static final int NEARBY_SECRET_DOOR = SCANNER_CONTACTS + MAX_ENEMIES;
    public static final int PASSIVE_PICKUP_CELL = NEARBY_SECRET_DOOR + 1;
    public static final int PLAYER_BLINDNESS_SECONDS = PASSIVE_PICKUP_CELL + 1;
    public static final int POTION_VISION_SECONDS = PLAYER_BLINDNESS_SECONDS + 1;
    public static final int POTION_LEVITATION_SECONDS = POTION_VISION_SECONDS + 1;
    public static final int POTION_PARALYSIS_SECONDS = POTION_LEVITATION_SECONDS + 1;
    public static final int POTION_PURITY_SECONDS = POTION_PARALYSIS_SECONDS + 1;
    public static final int POTION_CONFUSION_SECONDS = POTION_PURITY_SECONDS + 1;
    public static final int RAGE_DAMAGE_SOURCE_START = POTION_CONFUSION_SECONDS + 1;
    public static final int EXOTIC_STAMINA_SECONDS = RAGE_DAMAGE_SOURCE_START + MAX_ENEMIES;
    public static final int MIRROR_START = EXOTIC_STAMINA_SECONDS + 1;
    public static final int MIRROR_STRIDE = 4;
    public static final int MIRROR_COUNT = 2;
    public static final int AQUATIC_HEALING_BUDGET = MIRROR_START + MIRROR_COUNT * MIRROR_STRIDE;
    public static final int MIRROR_POSE_START = AQUATIC_HEALING_BUDGET + 1;
    public static final int MIRROR_POSE_STRIDE = 2;
    public static final int PRISM_START = MIRROR_POSE_START + MIRROR_COUNT * MIRROR_POSE_STRIDE;
    public static final int PRISM_HEALTH = PRISM_START + 6;
    public static final int CLEANSING_SECONDS = PRISM_HEALTH + 1;
    public static final int MAGICAL_SIGHT_SECONDS = CLEANSING_SECONDS + 1;
    public static final int BARKSKIN_LEVEL = MAGICAL_SIGHT_SECONDS + 1;
    public static final int ARCANE_ARMOR_LEVEL = BARKSKIN_LEVEL + 1;
    public static final int ARCANE_ARMOR_DECAY = ARCANE_ARMOR_LEVEL + 1;
    public static final int BARRIER_POINTS = ARCANE_ARMOR_DECAY + 1;
    public static final int BARRIER_PARTIAL_LOSS = BARRIER_POINTS + 1;
    public static final int ANTI_MAGIC_SECONDS = BARRIER_PARTIAL_LOSS + 1;
    public static final int DREAD_START = ANTI_MAGIC_SECONDS + 1;
    public static final int ICY_TOUCH_SECONDS = DREAD_START + MAX_ENEMIES;
    public static final int WF516_SIGHT = ICY_TOUCH_SECONDS + 1;
    public static final int SCORE_CUE = WF516_SIGHT + 1;
    public static final int SCORE_GAIN = SCORE_CUE + 1;
    public static final int STATE_FLOATS = SCORE_GAIN + 1;
    public static final int PLAYER_X = 0;
    public static final int PLAYER_Y = 1;
    public static final int PLAYER_YAW = 2;
    public static final int PLAYER_PITCH = 3;
    public static final int PLAYER_HP = 4;
    public static final int MAGAZINE = 5;
    public static final int RESERVE_AMMO = 6;
    public static final int RECOIL = 7;
    public static final int ENEMY_X = 8;
    public static final int ENEMY_Y = 9;
    public static final int ENEMY_HP = 10;
    public static final int INTERPOLATION_ALPHA = 11;
    public static final int DROPPED_SECONDS = 12;
    public static final int FIXED_STEPS = 13;
    public static final int SHOT_FIRED = 14;
    public static final int PLAYER_ALIVE = 15;
    public static final int ENEMY_ALIVE = 16;
    public static final int RELOADING = 17;
    public static final int WEAPON_EMPTY = 18;
    public static final int BOB_PHASE = 19;
    public static final int CAMERA_ROLL = 20;
    public static final int CAMERA_OFFSET_X = 21;
    public static final int CAMERA_OFFSET_Y = 22;
    public static final int CAMERA_YAW_SWAY = 23;
    public static final int LENS_DISTORTION = 24;
    public static final int VIGNETTE = 25;
    public static final int SENSOR_GRAIN = 26;
    public static final int CHROMATIC_ABERRATION = 27;
    public static final int SCANLINE_STRENGTH = 28;
    public static final int RELOAD_PROGRESS = 29;
    /** Slot-specific progress on the same channel, only when ACTIVE_WEAPON is BERSERK. */
    public static final int BLADE_PROGRESS = RELOAD_PROGRESS;
    public static final int BLADE_SWEEP = 6;
    public static final int BLADE_HEAVY = 7;
    public static final int EVENT_FLAGS = 30;

    public static final int EVENT_SHOT = 1;
    public static final int EVENT_RELOAD_STARTED = 2;
    public static final int EVENT_MAGAZINE_INSERTED = 4;
    public static final int EVENT_BOLT_RELEASED = 8;
    public static final int EVENT_EXIT_REACHED = 16;
    public static final int EVENT_SAIGA_SHOT = 32;
    public static final int EVENT_RIFLE_CASING = 64;
    public static final int EVENT_SHOTGUN_HULL = 128;
    public static final int EVENT_FOOTSTEP = 256;
    public static final int EVENT_WEAPON_JAMMED = 512;
    public static final int EVENT_PARRY = 1 << 20;
    public static final int EVENT_COUNTER = 1 << 21;
    public static final int EVENT_SHELF_HIT = 1 << 12;
    public static final int EVENT_SHELF_BREAK = 1 << 13;
    public static final int EVENT_LIFT_ARRIVE = 1 << 14;
    public static final int EVENT_PERFECT_COUNTER = 1 << 19;
    public static final int EVENT_MK14_SHOT = 1024;
    public static final int EVENT_WEAPON_SWITCH = 2048;
    public static final int EVENT_MK14_RELOAD_END = 1 << 22;
    public static final int EVENT_AK_GAME_REPORT = 1 << 23;

    public static final int BOLT_CYCLE = 449;
    public static final int MUZZLE_FLASH = 450;
    public static final int WORLD_MESH_REVISION = 451;
    public static final int GPU_VERTEX_STRIDE = 12;
    public static final int DOOR_PANEL_FLOAT_STRIDE = 6;
    /** Must match dungeon-render::viewmodel::MAX_VIEWMODEL_TRIANGLES. */
    public static final int MAX_VIEWMODEL_TRIANGLES = 8_192;
    /** Animated socket XYZ followed by ten column-major joint matrices. */
    public static final int GPU_VIEWMODEL_METADATA_FLOATS = 3 + 10 * 16;

    public static volatile boolean profileFrames;
    private final boolean showProfile = SPDSettings.wolfProfiler();
    private final FpsRenderStats renderStats = SPDSettings.wolfDeveloperTools() && (profileFrames || showProfile)
            ? new FpsRenderStats() : null;
    private final float[] profile = renderStats == null ? null : renderStats.buffer;
    private String renderLine, meshLine, memoryLine, hudLine;

    public FpsRenderStats renderStats() { return renderStats; }
    public String renderLine() { return renderLine; }
    public String meshLine() { return meshLine; }
    public String memoryLine() { return memoryLine; }
    public String hudLine() { return hudLine; }
    private String profileLine = showProfile ? "P50 / P95 / P99   ..." : null;
    private String nativeLine;

    public String profileLine() { return profileLine; }
    public String nativeLine() { return nativeLine; }
    private final float[] state = new float[STATE_FLOATS];
    // Compatibility accessor only: the GLES path does not materialize this array.
    private float[] worldMeshVertices;
    private int worldMeshVertexCount;
    private long worldUploadGeneration;
    private boolean directWorldUpload = true;
    // Rust DRAW_BOUNDS_FLOATS, one end offset and six AABB components per record.
    private final float[] worldBounds = new float[64 * 7];
    private static final int[] NO_TILES = new int[0];
    private final FpsLevelSnapshot level;
    private final boolean blackWolfDzek;
    private long visualRevision;
    private int carVertices;

    public int carVertices() { return carVertices; }
    private float[] doorPanelData;
    private long doorPanelVersion = -1L;
    private long fractureRevision = -1L;
    private float[] fractureMeshData = new float[0];
    private int[] fractureSaveData = new int[0];
    private int[] clearedWood = new int[0];
    private float[] fractureDebris = new float[0];
    private int fractureDebrisFloats;
    private boolean fractureDebrisActive;
    private long worldMeshRevision;
    private final float[] ak47GpuVertices;
    private final String[] backpackNames;
    private long handle;
    private boolean dartRoomActive;
    private boolean dartFxVisible;

    public boolean dartRoomActive() { return dartRoomActive; }

    private static native int nativeWorldDarts(long handle, int command, int cell);
    public int townArcade(int action, int cell) {
        requireOpen();
        return nativeTownArcade(handle, action, cell);
    }

    private static native int nativeTownArcade(long handle, int action, int cell);

    public int worldDarts(int command, int cell) {
        int status = handle == 0 ? 0 : nativeWorldDarts(handle, command, cell);
        // Non-poll commands don't consume a pending impact/achievement, even
        // when the room has just been cleared and the projectile is gone.
        dartRoomActive = (status & (1 << 12)) != 0
                || command != 0 && (status & ((1 << 11) | (1 << 14))) != 0;
        dartFxVisible = (status & (1 << 13)) != 0;
        return status;
    }
    // Only stepping or reconciling a campaign snapshot can move/turn this controller.
    private int cachedFacing = Integer.MIN_VALUE;
    private int diagnosticStepCount;

    public RustFpsBridge(FpsLevelSnapshot levelSnapshot) {
        this(levelSnapshot, false);
    }

    public RustFpsBridge(FpsLevelSnapshot levelSnapshot, boolean redMoon) {
        this(levelSnapshot, redMoon, false);
    }

    public RustFpsBridge(FpsLevelSnapshot levelSnapshot, boolean redMoon, boolean blackWolfDzek) {
        if (!SPDSettings.wolfDeveloperTools() && (redMoon || levelSnapshot == null)) {
            throw new IllegalStateException("Standalone FPS arenas are unavailable in the public build");
        }
        level = levelSnapshot;
        this.blackWolfDzek = blackWolfDzek;
        RuntimeDiagnostics.mark("RustFpsBridge: ensure Rust library loaded");
        RustLibrary.ensureLoaded();
        RuntimeDiagnostics.mark("RustFpsBridge: native viewmodel triangle count");
        int triangleCount = nativeAk47TriangleCount();
        RuntimeDiagnostics.mark("RustFpsBridge: native viewmodel triangle count=" + triangleCount);
        if (triangleCount <= 0 || triangleCount > MAX_VIEWMODEL_TRIANGLES) {
            throw new IllegalStateException(
                    "Rust viewmodel triangle count is invalid: "
                            + triangleCount + " (expected 1.." + MAX_VIEWMODEL_TRIANGLES + ")");
        }

        if (levelSnapshot == null) {
            backpackNames = new String[0];
            RuntimeDiagnostics.mark("RustFpsBridge: nativeCreate training arena");
            handle = redMoon ? nativeCreateRedMoon() : nativeCreateV2(SPDSettings.wolfLive());
        } else {
            backpackNames = levelSnapshot.backpackNames.clone();
            RuntimeDiagnostics.mark("RustFpsBridge: nativeCreateFromLevel campaign snapshot");
            handle = nativeCreateFromLevelV2(
                    levelSnapshot.width,
                    levelSnapshot.height,
                    levelSnapshot.entranceCell,
                    levelSnapshot.exitCell,
                    levelSnapshot.worldSeed,
                    levelSnapshot.depth,
                    levelSnapshot.branch,
                    levelSnapshot.playerX,
                    levelSnapshot.playerY,
                    levelSnapshot.playerYaw,
                    levelSnapshot.playerHp,
                    levelSnapshot.playerMaxHp,
                    levelSnapshot.floorHeights,
                    levelSnapshot.ceilingHeights,
                    levelSnapshot.stairDirections,
                    levelSnapshot.stairStepCounts,
                    levelSnapshot.stairRisePerSteps,
                    levelSnapshot.solid,
                    levelSnapshot.ballisticaSolid,
                    levelSnapshot.passable,
                    levelSnapshot.avoid,
                    levelSnapshot.staticOccupiedCells,
                    levelSnapshot.tileTypes,
                    levelSnapshot.enemyData,
                    levelSnapshot.itemData,
                    levelSnapshot.backpackData,
                    String.join("\n", levelSnapshot.backpackNames),
                    levelSnapshot.playerStatusEffects, SPDSettings.wolfLive());
            state[STATUS_CRIPPLE_SECONDS] = levelSnapshot.initialCrippleSeconds();
        }
        if (handle == 0L) {
            throw new IllegalStateException("Rust FPS runtime did not create a session");
        }

        if (blackWolfDzek && !nativeSetBlackWolfDzek(handle, true)) {
            close();
            throw new IllegalStateException("Could not bind black_Wolf_Dzek viewmodel");
        }

        if (level != null && level.isCurrentFloor() && Dungeon.level instanceof RedMoonLevel) {
            moonLevel = (RedMoonLevel)Dungeon.level;
            if (!nativeEnterMoon(handle, moonLevel.defeated(), moonLevel.bossState())) {
                close();
                throw new IllegalStateException("Invalid Red Moon campaign court");
            }
            if (!moonLevel.defeated()) moonSave = new int[32];
        }
        if (moonLevel != null || (level == null && redMoon)) {
            moonFrame = new float[MOON_SCABBARD_MATRIX + 16];
            try {
                readMoon(0);
            } catch (RuntimeException error) {
                close();
                throw error;
            }
        }

        long initialDoorVersion = nativeDoorPanelVersion(handle);
        int doorPanelFloatCount = initialDoorVersion < 0 ? -1 : (int)initialDoorVersion;
        if (doorPanelFloatCount < 0 || doorPanelFloatCount % DOOR_PANEL_FLOAT_STRIDE != 0
                || doorPanelFloatCount > 65_536 * DOOR_PANEL_FLOAT_STRIDE) {
            close();
            throw new IllegalStateException("Rust door panel transform array has an invalid size");
        }
        doorPanelData = new float[doorPanelFloatCount];
        if (!nativeCopyDoorPanelData(handle, doorPanelData)) {
            close();
            throw new IllegalStateException("Rust door panel transform snapshot failed");
        }
        doorPanelVersion = initialDoorVersion;
        refreshFractureMeshData();

        RuntimeDiagnostics.mark("RustFpsBridge: read initial world mesh layout");
        try {
            refreshWorldMesh(1L);
        } catch (RuntimeException error) {
            close();
            throw error;
        }
        ak47GpuVertices = new float[
                triangleCount * 3 * GPU_VERTEX_STRIDE + GPU_VIEWMODEL_METADATA_FLOATS];
    }

    // Ten column-major matrices followed by the presentation state.
    public static final int MOON_HP = 160, MOON_PHASE = 161, MOON_LINE = 162,
            MOON_ACTION = 163, MOON_PROGRESS = 164, MOON_DEFEATED = 165, MOON_GLOW = 166,
            MOON_CINEMATIC = 167, MOON_DUST = 168, MOON_X = 169,
            MOON_Y = 170, MOON_Z = 171, MOON_YAW = 172, MOON_TIME = 173,
            MOON_SEALED = 174, MOON_LETTERBOX = 175, MOON_GOLD = 176, MOON_STEP = 177, MOON_CUT = 178, MOON_BORROWED = 179;
    public static final int MOON_KATANA_MATRIX = 180, MOON_SCABBARD_MATRIX = 196;
    public static final int MOON_FX_FLOATS = 3072 * 7;
    private RedMoonLevel moonLevel;
    private int[] moonSave;
    private float[] moonFrame;

    private static native int nativeYogGate(long handle, int cell, float delta, float[] frame);
    private float[] gateFrame;

    public int advanceYogGate(int cell, float delta) {
        if (gateFrame == null) gateFrame = new float[9];
        int status = handle == 0 ? 0 : nativeYogGate(handle, cell, delta, gateFrame);
        if (status != 1) gateFrame = null;
        return status;
    }

    public float[] yogGateFrame() { return gateFrame; }

    private static native int nativeScore(long handle);
    private boolean scoreReady;
    public int score() {
        if (handle == 0) return 0;
        // Restores and dialogue choices may be inspected before the next step.
        return scoreReady ? (int)state[SCORE_CUE] : nativeScore(handle);
    }

    // Called only when arriving on a campaign floor or opening the field radio.
    public static native int watchArchive(int deepest, boolean amulet);
    private static native boolean nativeEnterMoon(long handle, boolean cleared, int[] saved);
    private static native boolean nativeMoonFrame(long handle, int choice, float[] frame, int[] saved);
    private static native float[] nativeMoonVertices();
    public static native float[] nativeMoonWeaponVertices(int part);
    public static native float[] nativeMoonCapeVertices();
    public static native boolean nativeMoonCapePose(float[] boss, int action, float progress, float time, float[] out);

    public static native boolean nativeFreeDzekPose(float x, float y, float z, float time, float[] out);
    public static float[] freeDzekVertices() { return nativeMoonVertices(); }
    private static native int nativeMoonFx(long handle, float x, float y, float z, float[] vp, float aspect, float[] cuts, float[] output);

    private static native int nativeWaygate(int depth, int branch, int flags, int anchor, boolean sealed);
    public static native int nativeGateFx(float x, float y, float z, float time, float[] output);
    private int gateFlags = -1, gateAnchor = -1, gateDestination = -1;
    private boolean gateSealed;

    public int waygate() {
        if (handle == 0 || level == null || !level.isCurrentFloor() || Dungeon.hero == null) return -1;
        int flags = com.shatteredpixel.shatteredpixeldungeon.Badges.fpsBossFlags();
        int anchor = Dungeon.hero.fpsReturnGate;
        boolean sealed = Dungeon.level.locked || com.shatteredpixel.shatteredpixeldungeon.Statistics.amuletObtained;
        if (flags != gateFlags || anchor != gateAnchor || sealed != gateSealed) {
            gateFlags = flags;
            gateAnchor = anchor;
            gateSealed = sealed;
            gateDestination = nativeWaygate(level.depth, level.branch, flags, anchor, sealed);
        }
        return gateDestination;
    }

    public boolean moonCinematic() {
        return moonFrame != null && moonFrame[MOON_CINEMATIC] > 0f;
    }
    public boolean moonSealed() {
        return moonFrame != null && moonFrame[MOON_SEALED] > 0f;
    }
    public float moonLetterbox() {
        return moonFrame == null ? 0f : moonFrame[MOON_LETTERBOX];
    }
    public int moonFx(float x, float y, float z, float[] out) {
        return moonFx(x,y,z,null,1f,null,out);
    }

    public int moonFx(float x,float y,float z,float[] vp,float aspect,float[] cuts,float[] out) {
        if (moonFrame == null || handle == 0 || moonFrame[MOON_DEFEATED] != 0f) return 0;
        if (moonFrame[MOON_CUT] > 0) return nativeMoonFx(handle,x,y,z,vp,aspect,cuts,out);
        float action = moonFrame[MOON_ACTION];
        return action < 8f || (action > 13f && action < 18f) ? 0 : nativeMoonFx(handle,x,y,z,null,aspect,null,out);
    }

    // Coalesce inventory changes across fixed ticks and dialogue callbacks.
    private boolean moonInventoryChanged;

    public boolean takeMoonInventoryChange() {
        boolean changed = moonInventoryChanged;
        moonInventoryChanged = false;
        return changed;
    }

    private void readMoon(int choice) {
        if (choice != 0) scoreReady = false;
        if (!nativeMoonFrame(handle, choice, moonFrame, moonSave))
            throw new IllegalStateException("Red Moon pose unavailable");
        if (moonSave != null && level.isCurrentFloor()) {
            boolean cleared = moonFrame[MOON_DEFEATED] != 0;
            if (moonSealed() && moonFrame[MOON_DUST] > 0f)
                moonInventoryChanged |= moonLevel.syncRitual(Dungeon.hero, true);
            moonLevel.syncBossState(moonSave, cleared);
            if (cleared) {
                moonSave = null;
                int action = (int)moonFrame[MOON_ACTION];
                if (action == 38 || action == 39 || action == 49) {
                    int gold = (int)moonFrame[MOON_GOLD];
                    if (gold > 0) {
                        Dungeon.gold += gold;
                        com.shatteredpixel.shatteredpixeldungeon.Statistics.goldCollected += gold;
                        com.shatteredpixel.shatteredpixeldungeon.Badges.validateGoldCollected();
                    }
                    moonLevel.receiveAmulet(Dungeon.hero);
                }
            }
        }
    }

    public boolean hasMoonCleanse() {
        return moonFrame != null && moonFrame[MOON_ACTION] == 37 && (moonLevel == null || (Dungeon.hero != null
                && Dungeon.hero.belongings.getItem(ScrollOfRemoveCurse.class) != null));
    }

    private KingsCrown carriedCrown() {
        if (moonLevel == null || moonSave == null || !level.isCurrentFloor()
                || Dungeon.hero == null || !Dungeon.hero.isAlive()) return null;
        KingsCrown crown = Dungeon.hero.belongings.getItem(KingsCrown.class);
        return crown != null && crown.quantity() > 0 && Dungeon.hero.belongings.backpack.contains(crown)
                ? crown : null;
    }

    public boolean hasMoonCrown() {
        return moonFrame != null && moonFrame[MOON_ACTION] == 1
                && (moonLevel == null || carriedCrown() != null);
    }

    public void chooseMoonReply(int choice) {
        if (moonFrame == null || handle == 0) return;
        if (choice == 3) {
            if (!hasMoonCrown()) return;
            KingsCrown crown = carriedCrown();
            readMoon(choice);
            if (crown != null && moonFrame[MOON_ACTION] == 47) {
                crown.detachAll(Dungeon.hero.belongings.backpack);
                moonInventoryChanged = true;
                Item.updateQuickslot();
            }
            return;
        }
        // The Rust offer is held until a choice is committed. LAB has one
        // virtual scroll; the real campaign must debit a real carried item.
        if (choice == 2 && moonFrame[MOON_ACTION] == 37 && moonLevel != null) {
            if (!level.isCurrentFloor() || Dungeon.hero == null || moonFrame[MOON_PROGRESS] < 1f) return;
            ScrollOfRemoveCurse scroll = Dungeon.hero.belongings.getItem(ScrollOfRemoveCurse.class);
            if (scroll == null || scroll.quantity() <= 0) return;
            readMoon(choice);
            if (moonFrame[MOON_ACTION] == 38) {
                scroll.identify();
                scroll.detach(Dungeon.hero.belongings.backpack);
                moonInventoryChanged = true;
                Item.updateQuickslot();
            }
        } else {
            readMoon(choice);
        }
    }

    public float[] moonBossFrame() { return moonFrame; }
    public float[] moonBossPalette() {
        return moonFrame != null && moonFrame[MOON_DEFEATED] == 0 ? moonFrame : null;
    }
    public float[] moonBossVertices() {
        return moonBossPalette() == null ? null : nativeMoonVertices();
    }

    public boolean usesBlackWolfDzek() { return blackWolfDzek; }
    // Separate cold-path packet: camera XYZ/yaw/pitch, 16-float body matrix,
    // model-only and flight flags. Normal gameplay frame ABI remains unchanged.
    public static final int DZEK_INSPECTOR_FLIGHT = 22;
    private final float[] dzekInspectorFrame = new float[DZEK_INSPECTOR_FLIGHT + 1];
    private boolean dzekInspecting;
    private int fieldOperator;
    public int bladeProfile() {
        return moonFrame != null && moonFrame[MOON_BORROWED] > 0f ? 0 : fieldOperator;
    }

    public boolean hasFieldOperator() { return fieldOperator != 0; }
    public boolean canInspectOperator() {
        return SPDSettings.wolfDeveloperTools() && (blackWolfDzek || hasFieldOperator());
    }

    public boolean dzekInspect(int action, float dx, float dy) {
        if (handle == 0L || !canInspectOperator()) return false;
        boolean ok = nativeDzekInspect(handle, action, dx, dy, dzekInspectorFrame);
        if (ok) dzekInspecting = action >= 0;
        return ok;
    }

    public float[] dzekInspectorFrame() {
        return dzekInspecting ? dzekInspectorFrame : null;
    }

    public float[] dzekBodyVertices() {
        return dzekInspecting && handle != 0L ? nativeDzekBody(handle) : null;
    }

    public boolean dzekFly(float seconds, float forward, float right, float up, float dx, float dy) {
        return handle != 0L && dzekInspecting
                && nativeDzekFly(handle, seconds, forward, right, up, dx, dy, dzekInspectorFrame);
    }

    private static native boolean nativeDzekFly(long handle, float seconds, float forward,
                                                float right, float up, float dx, float dy, float[] frame);

    private static native boolean nativeDzekInspect(long handle, int action, float dx, float dy, float[] frame);
    private static native float[] nativeDzekBody(long handle);


    public int[] campaignLoadout() {
        return handle != 0L ? nativeCampaignLoadout(handle) : null;
    }

    private static native int[] nativeFieldTreePreview(int operatorId);

    /** Read-only training metadata for the roster. No live session or Hero required. */
    public static int[] previewFieldTree(int operatorId) {
        RustLibrary.ensureLoaded();
        int[] result = nativeFieldTreePreview(operatorId);
        if (result == null || result.length != 109) {
            throw new IllegalArgumentException("Invalid field training profile " + operatorId);
        }
        return result;
    }

    private static native int[] nativeFieldTree(long handle, int level, int saved, int buy);

    public int[] fieldTree(com.shatteredpixel.shatteredpixeldungeon.actors.hero.Hero owner, int buy) {
        if (owner == null || handle == 0 || fieldOperator != owner.heroClass.operatorId) return null;
        int[] result = nativeFieldTree(handle, owner.lvl, owner.fpsTraining, buy);
        if (result == null || result.length != 109) return null;
        owner.fpsTraining = result[0];
        return result;
    }

    private static native boolean nativeOperator(long handle, int operatorId, boolean fresh);

    public void bindOperator(int operatorId, int[] snapshot) {
        if (handle == 0 || !nativeOperator(handle, operatorId, snapshot == null)) {
            throw new IllegalStateException("Invalid campaign operator " + operatorId);
        }
        fieldOperator = operatorId;
        restoreCampaignLoadout(snapshot);
        if (moonFrame != null) readMoon(0);
    }

    public void restoreCampaignLoadout(int[] snapshot) {
        if (handle != 0L && snapshot != null) nativeRestoreCampaignLoadout(handle, snapshot);
    }

    private static native int[] nativeCampaignLoadout(long handle);
    private static native boolean nativeRestoreCampaignLoadout(long handle, int[] snapshot);

    private int tavernImpairment;
    private float tavernRollScale = 1f;

    public void setTavernRollScale(float scale) {
        requireOpen();
        scale = Math.max(0f, Math.min(1f, scale));
        if (scale == tavernRollScale) return;
        if (!nativeSetTavernRollScale(handle, scale)) {
            throw new IllegalStateException("Rust tavern roll scale update failed");
        }
        tavernRollScale = scale;
    }

    /** Change the native modifier only when its strength changes. */
    public void setTavernImpairment(int strength) {
        requireOpen();
        strength = Math.max(0, Math.min(2, strength));
        if (strength == tavernImpairment) return;
        if (!nativeSetTavernImpairment(handle, strength)) {
            throw new IllegalStateException("Rust tavern modifier update failed");
        }
        tavernImpairment = strength;
    }

    /** One cold-path command per item action; the frame ABI stays unchanged. */
    public int tacticalDrink(int[] potions, int[] scrolls, int appearance, int quantity,
                             boolean noHealing, int heroLevel) {
        requireOpen();
        long receipt = nativeTacticalDrink(handle, potions, scrolls, appearance, quantity,
                noHealing, heroLevel);
        if (receipt <= 0) return 0;
        state[PLAYER_HP] = receipt >>> 8;
        int identity = (int)(receipt & 255L);
        if (identity == 2) {
            state[STATUS_WEAKNESS_SECONDS] = 0f;
            state[STATUS_VULNERABLE_SECONDS] = 0f;
            state[STATUS_CRIPPLE_SECONDS] = 0f;
        }
        return identity;
    }

    /** Reserve a drink; existing receipt polling completes it at contact. */
    public long beginTacticalDrink(int[] potions, int[] scrolls, int appearance, int quantity,
                                   boolean noHealing, int heroLevel) {
        requireOpen();
        return nativeTacticalUse(handle, potions, scrolls, 2, appearance, quantity,
                -1, noHealing ? 1 : 0, Math.max(1, Math.min(30, heroLevel)));
    }

    /** Start a cast for an item owned and validated by the campaign inventory. */
    public long beginCampaignTargetScroll(int[] potions, int[] scrolls, int appearance, int quantity) {
        requireOpen();
        return nativeTacticalUse(handle, potions, scrolls, 1, appearance, quantity, -2, -1, 0);
    }

    public long tacticalUse(int[] potions, int[] scrolls, int family, int appearance,
                            int quantity, int targetFamily, int targetAppearance, int targetQuantity) {
        requireOpen();
        return nativeTacticalUse(handle, potions, scrolls, family, appearance, quantity,
                targetFamily, targetAppearance, targetQuantity);
    }

    /** 0 = waiting, 1 = committed, -1 = canceled; action 1 acknowledges, 2 cancels. */
    /** Cached by the FPS scene at initialization; never called per frame. */
    public static float[] fieldHudLayout(boolean blade) {
        try {
            if (blade) {
                float[] styled = new float[88];
                if (nativeFieldHudLayout(true, styled)) return styled;
            }
            float[] packet = new float[84];
            if (nativeFieldHudLayout(blade, packet)) return packet;
            packet = new float[80];
            return nativeFieldHudLayout(blade, packet) ? packet : null;
        } catch (UnsatisfiedLinkError oldNativeLibrary) {
            return null;
        }
    }

    public static float[] clawLayout(int width, int height, int left, int top, int right,
                                     int bottom, float scale, float alpha) {
        // Negotiate once per viewport change, including older JNI libraries.
        try {
            for (int size : new int[]{144, 140, 116, 112}) {
                float[] packet = new float[size];
                if (nativeClawLayout(width, height, left, top, right, bottom, scale, alpha, packet)) return packet;
            }
            return null;
        } catch (UnsatisfiedLinkError oldNativeLibrary) {
            return null;
        }
    }

    public static int clawTouch(float[] packet, float x, float y, int enabled, int occupied) {
        return nativeClawTouch(packet, x, y, enabled, occupied);
    }

    /** No session access; called only when quick-slot visibility or texture kinds change. */
    public static int hotbarPlan(int visible, int sources) {
        try {
            return nativeHotbarPlan(visible, sources);
        } catch (UnsatisfiedLinkError ignored) {
            return -1;
        }
    }

    private static native int nativeHotbarPlan(int visible, int sources);

    public static long clawStick(float right, float forward, boolean sprint) {
        return nativeClawStick(right, forward, sprint);
    }

    public int operatorHealthMesh(float[] output) {
        return hasFieldOperator() ? nativeOperatorHealthMesh(fieldOperator, output) : wolfHealthMesh(output);
    }

    private static native int nativeOperatorHealthMesh(int id, float[] output);

    public static int wolfHealthMesh(float[] output) {
        try {
            return nativeWolfHealthMesh(output);
        } catch (UnsatisfiedLinkError oldNativeLibrary) {
            return 0;
        }
    }

    public static long wolfHealthStyle(float ratio, float flash) {
        return nativeWolfHealthStyle(ratio, flash);
    }

    public static int tacticalWheelChoice(int mask, float x, float y) {
        return nativeTacticalWheelChoice(mask, x, y);
    }

    public static int tacticalGesture(float seconds, float dx, float dy, int mask, int selected) {
        return nativeTacticalGesture(seconds, dx, dy, mask, selected);
    }

    public boolean devPreview(boolean enabled, int label, int tint) {
        if (!SPDSettings.wolfDeveloperTools()) return false;
        requireOpen();
        return nativeDevPreview(handle, enabled, label, tint);
    }

    public static int devGrant(boolean enabled, boolean alive, int family, int code, int count) {
        if (!SPDSettings.wolfDeveloperTools()) return 0;
        return nativeDevGrant(enabled, alive, family, code, count);
    }

    public int sirenTarget() {
        requireOpen();
        return nativeSirenTarget(handle);
    }

    public boolean commitSiren(long token, int slot, int[] immunity) {
        requireOpen();
        return nativeCommitSiren(handle, token, slot, immunity);
    }

    private static native int nativeSirenTarget(long handle);
    private static native boolean nativeCommitSiren(long handle, long token, int slot, int[] immunity);

    public long reserveExoticScroll(int directCode, int visualLabel, int quantity, float[] psionicResistance) {
        if (handle == 0) return 0;
        return nativeReserveExoticScroll(handle, directCode, visualLabel, quantity, psionicResistance);
    }

    public boolean renewPrism(long token, int level) {
        return handle != 0 && nativeRenewPrism(handle, token, level);
    }

    private static native boolean nativeRenewPrism(long handle, long token, int level);

    public boolean confirmDread(long token, int sight, float[] policies) {
        return handle != 0 && nativeConfirmDread(handle, token, sight, policies, state);
    }

    public boolean restoreDread(int sight, float[] remaining) {
        return handle != 0 && nativeRestoreDread(handle, sight, remaining, state);
    }

    private static native boolean nativeConfirmDread(long handle, long token, float sight, float[] policies, float[] state);
    private static native boolean nativeRestoreDread(long handle, float sight, float[] remaining, float[] state);

    private static native long nativeReserveExoticScroll(long handle, int directCode,
                                                        int visualLabel, int quantity, float[] psionicResistance);

    public long reserveExoticDrink(int directCode, int visualLabel, int quantity) {
        requireOpen();
        return nativeReserveExoticDrink(handle, directCode, visualLabel, quantity);
    }

    private static native long nativeReserveExoticDrink(long handle, int directCode,
                                                        int visualLabel, int quantity);

    public long reserveTargetedExoticDrink(int directCode, int visualLabel, int quantity) {
        requireOpen();
        return nativeReserveTargetedExoticDrink(handle, directCode, visualLabel, quantity);
    }

    private static native long nativeReserveTargetedExoticDrink(long handle, int directCode,
                                                                int visualLabel, int quantity);

    public long reserveAquaticElixir(int quantity, boolean noHealing, int heroLevel) {
        requireOpen();
        return nativeReserveAquaticElixir(handle, quantity, noHealing, heroLevel);
    }

    private static native long nativeReserveAquaticElixir(long handle, int quantity,
                                                           boolean noHealing, int heroLevel);

    public long reserveHoneyedElixir(int quantity, boolean noHealing, int heroLevel) {
        requireOpen();
        return nativeReserveHoneyedElixir(handle, quantity, noHealing, heroLevel);
    }

    private static native long nativeReserveHoneyedElixir(long handle, int quantity,
                                                           boolean noHealing, int heroLevel);

    public long reserveEarthenArmor(int quantity, int appearance, int heroLevel) {
        requireOpen();
        return nativeReserveEarthenArmor(handle, quantity, appearance, heroLevel);
    }

    private static native long nativeReserveEarthenArmor(long handle, int quantity,
                                                         int appearance, int heroLevel);

    public int tacticalScroll(long token, int action) {
        requireOpen();
        return nativeTacticalScroll(handle, token, action);
    }

    /** Acknowledge an applied Upgrade or Remove Curse and clear Degrade in the current frame. */
    public void confirmCampaignCleanse(long token) {
        if (tacticalScroll(token, 10) == 1) {
            state[STATUS_DEGRADE_SECONDS] = 0f;
        } else {
            tacticalScroll(token, 1);
        }
    }

    public static final int LEGACY_REALTIME_STATUS_WORDS = 21;
    // Original status, lullaby, potion timers, blindness, wand recharge, stamina and aquatic budget.
    public static final int ARTIFACT_RECHARGE_START = LEGACY_REALTIME_STATUS_WORDS + 1 + 5 + 1 + 2 + 1 + 2;
    public static final int PRISM_RESERVE_WORD = ARTIFACT_RECHARGE_START + 2;
    public static final int CLEANSING_SAVE_WORD = PRISM_RESERVE_WORD + 1;
    public static final int MAGICAL_SIGHT_SAVE_WORD = CLEANSING_SAVE_WORD + 1;
    public static final int BARKSKIN_SAVE_WORD = MAGICAL_SIGHT_SAVE_WORD + 1;
    public static final int ARCANE_ARMOR_SAVE_WORD = BARKSKIN_SAVE_WORD + 1;
    public static final int BARRIER_SAVE_WORD = ARCANE_ARMOR_SAVE_WORD + 1;
    public static final int ANTI_MAGIC_SAVE_WORD = BARRIER_SAVE_WORD + 2;
    public static final int ICY_TOUCH_SAVE_WORD = ANTI_MAGIC_SAVE_WORD + 1;
    public static final int REALTIME_STATUS_WORDS = ICY_TOUCH_SAVE_WORD + 1;

    public long[] realtimeStatus() {
        requireOpen();
        long[] words = new long[REALTIME_STATUS_WORDS];
        return nativeRealtimeStatus(handle, words, false) ? words : null;
    }

    public boolean claimDivineInspiration(long token, int tier, int boosted) {
        return handle != 0 && nativeClaimDivineInspiration(handle, token, tier, boosted);
    }

    private static native boolean nativeClaimDivineInspiration(long handle, long token, int tier, int boosted);

    public boolean confirmArcaneArmor(long token, int level) {
        if (handle == 0 || !nativeConfirmArcaneArmor(handle, token, level)) return false;
        long[] words = realtimeStatus();
        if (words != null) updateArcaneArmorReadout(words[ARCANE_ARMOR_SAVE_WORD]);
        return true;
    }

    private static native boolean nativeConfirmArcaneArmor(long handle, long token, int level);

    public boolean confirmShielding(long token, boolean noHealing, int level) {
        if (handle == 0 || !nativeConfirmShielding(handle, token, noHealing, level)) return false;
        long[] words = realtimeStatus();
        if (words != null) updateBarrierReadout(words);
        return true;
    }

    private static native boolean nativeConfirmShielding(long handle, long token, boolean noHealing, int level);

    public boolean reconcileBarrier(int points, float loss) {
        if (handle == 0 || !nativeReconcileBarrier(handle, points, loss)) return false;
        state[BARRIER_POINTS] = points;
        state[BARRIER_PARTIAL_LOSS] = points > 0 ? loss : 0f;
        return true;
    }

    private static native boolean nativeReconcileBarrier(long handle, int points, float loss);

    private void updateBarrierReadout(long[] words) {
        boolean present = words.length >= BARRIER_SAVE_WORD + 2;
        state[BARRIER_POINTS] = present ? words[BARRIER_SAVE_WORD] : 0;
        state[BARRIER_PARTIAL_LOSS] = present ? Float.intBitsToFloat((int)words[BARRIER_SAVE_WORD + 1]) : 0f;
        state[ANTI_MAGIC_SECONDS] = words.length > ANTI_MAGIC_SAVE_WORD
                ? (float)Double.longBitsToDouble(words[ANTI_MAGIC_SAVE_WORD]) : 0f;
    }

    private void updateArcaneArmorReadout(long word) {
        state[ARCANE_ARMOR_LEVEL] = word >>> 32;
        state[ARCANE_ARMOR_DECAY] = Float.intBitsToFloat((int) word);
    }

    public boolean icyTouchPolicy(long token, float[] resistances) {
        if (handle == 0L || !nativeIcyTouchPolicy(handle, token, resistances)) return false;
        if (token > 0L) state[ICY_TOUCH_SECONDS] = 50f;
        return true;
    }

    private static native boolean nativeIcyTouchPolicy(long handle, long token, float[] resistances);

    public boolean restoreRealtimeStatus(long[] words) {
        requireOpen();
        if (words == null || !nativeRealtimeStatus(handle, words, true)) return false;
        state[CLEANSING_SECONDS] = words.length > CLEANSING_SAVE_WORD
                ? (float)Double.longBitsToDouble(words[CLEANSING_SAVE_WORD]) : 0f;
        updateArcaneArmorReadout(words.length > ARCANE_ARMOR_SAVE_WORD ? words[ARCANE_ARMOR_SAVE_WORD] : 0L);
        state[MAGICAL_SIGHT_SECONDS] = words.length > MAGICAL_SIGHT_SAVE_WORD
                ? (float)Double.longBitsToDouble(words[MAGICAL_SIGHT_SAVE_WORD]) : 0f;
        state[ICY_TOUCH_SECONDS] = words.length > ICY_TOUCH_SAVE_WORD
                ? (float)Double.longBitsToDouble(words[ICY_TOUCH_SAVE_WORD]) : 0f;
        updateBarrierReadout(words);
        state[BARKSKIN_LEVEL] = words.length > BARKSKIN_SAVE_WORD ? (int)(words[BARKSKIN_SAVE_WORD] >>> 32) : 0;
        return true;
    }

    public int magicalSightSpans(int cell, int[] spans) {
        requireOpen();
        return nativeMagicalSightSpans(handle, cell, spans);
    }

    private static native int nativeMagicalSightSpans(long handle, int cell, int[] spans);

    /** 1: start, 0: contact status, 2: release reservation/acknowledge. */
    public int waterskin(int command) {
        requireOpen();
        try {
            return nativeWaterskin(handle, command);
        } catch (UnsatisfiedLinkError olderNativeLibrary) {
            return -1;
        }
    }

    private static native int nativeWaterskin(long handle, int command);

    public void syncPotionVitals(int hp, int maxHp) {
        requireOpen();
        if (nativeSyncPotionVitals(handle, hp, maxHp)) state[PLAYER_HP] = hp;
    }

    private static native boolean nativeSyncPotionVitals(long handle, int hp, int maxHp);

    public float[] state() {
        return state;
    }

    /** Return the map cell in front of the live Rust controller, or -1 if outside the map. */
    public int facingCell() {
        requireOpen();
        if (cachedFacing == Integer.MIN_VALUE) cachedFacing = nativeFacingCell(handle);
        return cachedFacing;
    }

    /** Purchase supply ammunition for the currently active Rust weapon. */
    public int addReserveAmmo(int amount) {
        requireOpen();
        int added = nativeAddReserveAmmo(handle, Math.max(0, amount));
        if (added > 0) {
            state[RESERVE_AMMO] += added;
        }
        return Math.max(0, added);
    }

    /** Heal Rust-owned player HP without reviving a dead operator. */
    public int useMedkit(int amount) {
        requireOpen();
        int result = nativeUseMedkit(handle, amount);
        if (result > 0) state[PLAYER_HP] += result;
        if (moonFrame != null && result != 0) readMoon(0);
        return result;
    }

    public int healPlayer(int amount) {
        requireOpen();
        int healed = nativeHealPlayer(handle, Math.max(0, amount));
        if (healed > 0) {
            state[PLAYER_HP] += healed;
        }
        return Math.max(0, healed);
    }

    public float[] worldBounds() {
        return worldBounds;
    }

    private boolean throwVisible;
    private boolean potionFieldVisible;
    private boolean potionImpactReveals;
    public boolean potionImpactReveals() { return potionImpactReveals; }
    public boolean sceneFxVisible() { return throwVisible || potionFieldVisible || dartFxVisible; }
    public boolean throwVisible() { return throwVisible; }

    public int throwAllowance(boolean claimed) {
        requireOpen();
        return nativeThrowAllowance(handle, claimed);
    }

    public int reserveThrow(int count) {
        requireOpen();
        return nativeReserveThrow(handle, count);
    }

    public int reserveCorrosiveThrow(int appearance, int count, int depth, long immunity) {
        requireOpen();
        return nativeReserveCorrosiveThrow(handle, appearance, count, depth, immunity);
    }

    public boolean confirmCorrosiveDrink(long token, int depth, long immunity) {
        requireOpen();
        return nativeConfirmCorrosiveDrink(handle, token, depth, immunity);
    }

    private static native int nativeReserveCorrosiveThrow(long handle, int appearance, int count, int depth, long immunity);
    private static native boolean nativeConfirmCorrosiveDrink(long handle, long token, int depth, long immunity);

    public int reservePotionThrow(int[] potions, int[] scrolls, int appearance, int count) {
        requireOpen();
        return nativeReservePotionThrow(handle, potions, scrolls, appearance, count);
    }

    public boolean confirmThrow(int token, boolean consumed) {
        requireOpen();
        boolean accepted = nativeConfirmThrow(handle, token, consumed);
        if (accepted) throwVisible = true;
        return accepted;
    }

    public boolean pollThrowSound() {
        if (!throwVisible && !potionFieldVisible) return false;
        int status = nativeThrowStatus(handle);
        throwVisible = (status & 1) != 0;
        potionFieldVisible = (status & 4) != 0;
        potionImpactReveals = (status & 8) != 0;
        return (status & 2) != 0;
    }

    public int pollPotionPurity(int[] cells) {
        requireOpen();
        return nativePollPotionPurity(handle, cells);
    }

    private static native int nativePollPotionPurity(long handle, int[] cells);

    public boolean shelfOverlay(boolean reset, int[] cells) {
        requireOpen();
        return nativeShelfOverlay(handle, reset, cells);
    }

    private static native int nativeThrowAllowance(long handle, boolean claimed);
    public int reserveBomb(int count, int effect) {
        requireOpen();
        return nativeReserveBomb(handle, count, effect);
    }

    private static native int nativeReserveBomb(long handle, int count, int effect);
    private static native int nativeReserveThrow(long handle, int count);
    private static native int nativeReservePotionThrow(long handle, int[] potions, int[] scrolls,
            int appearance, int count);
    private static native boolean nativeConfirmThrow(long handle, int token, boolean consumed);
    private static native int nativeThrowStatus(long handle);
    public static native int nativeThrowModel(float[] out);
    private static native boolean nativeShelfOverlay(long handle, boolean reset, int[] cells);

    public int campaignLift(int command, int cell, float seconds) {
        requireOpen();
        return nativeCampaignLift(handle, command, cell, seconds);
    }

    public int copySceneFx(float[] out) {
        requireOpen();
        return nativeCopySceneFx(handle, out);
    }

    private static native int nativeCampaignLift(long handle, int command, int cell, float seconds);
    private static native int nativeCopySceneFx(long handle, float[] out);

    public float[] worldMeshVertices() {
        if (worldMeshVertices == null && worldMeshVertexCount > 0 && handle != 0L) {
            worldMeshVertices = readLegacyWorld();
        }
        return worldMeshVertices;
    }

    public int worldMeshVertexCount() { return worldMeshVertexCount; }
    public long worldUploadGeneration() { return worldUploadGeneration; }

    private int[] floorTiles() { return level == null || moonLevel != null ? NO_TILES : level.floorTileVisuals; }
    private int[] wallTiles() { return level == null || moonLevel != null ? NO_TILES : level.wallTileVisuals; }

    private float[] readLegacyWorld() {
        float[] vertices = new float[worldMeshVertexCount * GPU_VERTEX_STRIDE];
        int car = nativeCopyWorldUpload(handle, vertices, worldBounds, floorTiles(), wallTiles());
        if (car != carVertices) throw new IllegalStateException("Rust world mesh transfer failed");
        return vertices;
    }

    /** Synchronous render-thread transfer. Buffers belong to LibGDX; JNI never retains them. */
    public void copyWorldUpload(FloatBuffer terrain, FloatBuffer car) {
        int terrainFloats = (worldMeshVertexCount - carVertices) * GPU_VERTEX_STRIDE;
        int carFloats = carVertices * GPU_VERTEX_STRIDE;
        if (terrainFloats <= 0 || !writable(terrain, terrainFloats)
                || (carFloats == 0 ? car != null : !writable(car, carFloats))) {
            throw new IllegalArgumentException("Invalid world vertex buffers");
        }
        ((Buffer) terrain).clear();
        if (car != null) ((Buffer) car).clear();
        boolean copied = false;
        if (directWorldUpload && nativeOrder(terrain) && (car == null || nativeOrder(car))) {
            try {
                copied = nativeCopyWorldUploadDirect(handle, terrain, car, floorTiles(), wallTiles())
                        == carVertices;
            } catch (UnsatisfiedLinkError ignored) {
                directWorldUpload = false;
            }
        }
        if (!copied) {
            // Some VMs don't expose direct FloatBuffer views through JNI.
            // The old array path remains usable; do not retain a new large array.
            float[] vertices = worldMeshVertices == null ? readLegacyWorld() : worldMeshVertices;
            terrain.put(vertices, 0, terrainFloats);
            if (car != null) car.put(vertices, terrainFloats, carFloats);
        }
        ((Buffer) terrain).position(0);
        ((Buffer) terrain).limit(terrainFloats);
        if (car != null) {
            ((Buffer) car).position(0);
            ((Buffer) car).limit(carFloats);
        }
    }

    private static boolean writable(FloatBuffer buffer, int count) {
        return buffer != null && !buffer.isReadOnly() && buffer.capacity() >= count;
    }

    private static boolean nativeOrder(FloatBuffer buffer) {
        return buffer.isDirect() && buffer.order() == ByteOrder.nativeOrder();
    }

    public float[] fractureDebris() { return fractureDebris; }
    public int fractureDebrisFloats() { return fractureDebrisFloats; }

    public int[] fractureSaveData() { return fractureSaveData; }

    public int[] clearedWood() { return clearedWood; }

    public static final int FRACTURE_PROJECTION_WIDTH = 12;
    public static final int FRACTURE_PROJECTION_HEIGHT = 14;

    public static int[] projectFracture(long worldSeed, int[] saved) {
        RustLibrary.ensureLoaded();
        int[] pixels = nativeFractureProjection(worldSeed, saved);
        int expected = saved.length / 7 * FRACTURE_PROJECTION_WIDTH * FRACTURE_PROJECTION_HEIGHT;
        if (pixels == null || pixels.length != expected) {
            throw new IllegalStateException("Invalid fracture projection");
        }
        return pixels;
    }

    public boolean restoreFractureData(int[] data) {
        requireOpen();
        if (data.length == 0) return true;
        if (!nativeRestoreFractureData(handle, data)) return false;
        refreshDoorPanelData(nativeDoorPanelVersion(handle));
        return true;
    }

    public float[] fractureMeshData() {
        return fractureMeshData;
    }

    public float[] doorPanelData() {
        return doorPanelData;
    }

    /** Read-only view of a persistent array; Rust rewrites it when the mesh revision changes. */
    public float[] ak47GpuVertices() {
        return ak47GpuVertices;
    }

    private boolean sightRequested;

    public void requestSight(boolean requested) {
        sightRequested = requested;
    }

    /** One JNI call advances Rust simulation and returns all per-frame GPU state. */
    public void step(float deltaSeconds, float moveForward, float moveRight,
                     float lookX, float lookY, float leanAxis, boolean sprint,
                     boolean triggerHeld, boolean reloadPressed,
                     boolean flashlightTogglePressed, boolean weaponSwitchPressed,
                     int playerDefenseSkill, float playerDefenseRollMultiplier,
                     float[] enemyAttackRollMultipliers) {
        step(deltaSeconds, moveForward, moveRight, lookX, lookY, leanAxis, sprint,
                triggerHeld, reloadPressed, flashlightTogglePressed, weaponSwitchPressed,
                false, false, false, false, false, playerDefenseSkill, playerDefenseRollMultiplier,
                enemyAttackRollMultipliers);
    }

    public void step(float deltaSeconds, float moveForward, float moveRight,
                     float lookX, float lookY, float leanAxis, boolean sprint,
                     boolean triggerHeld, boolean reloadPressed, boolean flashlightTogglePressed,
                     boolean weaponSwitchPressed, boolean jumpPressed, boolean allowChasm,
                     boolean parry, boolean lift, boolean shelf,
                     int playerDefenseSkill, float playerDefenseRollMultiplier,
                     float[] enemyAttackRollMultipliers) {
        requireOpen();
        final int verticalInput = (sightRequested ? 32 : 0) | (jumpPressed ? 1 : 0) | (allowChasm ? 2 : 0)
                | (parry ? 4 : 0) | (lift ? 8 : 0) | (shelf ? 16 : 0);
        int diagnosticStep = diagnosticStepCount + 1;
        boolean checkpoint = diagnosticStep <= 8;
        if (checkpoint) {
            RuntimeDiagnostics.mark("RustFpsBridge: nativeStep " + diagnosticStep + " begin");
        }
        cachedFacing = Integer.MIN_VALUE;
        long doorVersion = nativeStepV2(handle, deltaSeconds, moveForward, moveRight,
                lookX, lookY, leanAxis, sprint, triggerHeld, reloadPressed,
                flashlightTogglePressed, weaponSwitchPressed, verticalInput, playerDefenseSkill,
                playerDefenseRollMultiplier, enemyAttackRollMultipliers,
                state, ak47GpuVertices, profile);
        if (checkpoint) {
            diagnosticStepCount = diagnosticStep;
        }
        if (doorVersion < 0L) {
            throw new IllegalStateException("Rust FPS simulation step failed");
        }
        scoreReady = true;
        updateChallengeReadout((int)state[FIXED_STEPS]);
        if (checkpoint) {
            RuntimeDiagnostics.mark("RustFpsBridge: nativeStep " + diagnosticStep + " complete");
        }
        if (moonFrame != null) readMoon(0);
        if (checkpoint) RuntimeDiagnostics.mark("RustFpsBridge: world mesh refresh begin");
        refreshWorldMesh((long)state[WORLD_MESH_REVISION]);
        if (checkpoint) RuntimeDiagnostics.mark("RustFpsBridge: door panel refresh begin");
        refreshDoorPanelData(doorVersion);
        refreshFractureDebris();
        if (profile != null && profile[0] > 0f) {
            float devP95 = renderStats.devP95();
            hudLine = renderStats.hudBreakdown();
            int stall = FpsRenderStats.STALL_REPORT;
            int droppedFrames = (int)profile[stall];
            if (showProfile) {
                profileLine = String.format(java.util.Locale.ROOT, "P50/95/99  %.1f / %.1f / %.1f ms",
                        profile[0], profile[1], profile[2]);
                nativeLine = droppedFrames == 0
                        ? String.format(java.util.Locale.ROOT, "Rust P95 %.2f ms   drop %.1f ms",
                                profile[4], profile[7])
                        : String.format(java.util.Locale.ROOT, "Rust %.2f  drop %.1f (%dx)  gap %.0f ms",
                                profile[4], profile[7], droppedFrames, profile[stall + 2]);
                renderLine = profile[15] > 0 ? String.format(java.util.Locale.ROOT,
                        "CPU P95 (ms)  3D %.2f  HUD %.2f  DEV %.2f", profile[9], profile[10], devP95) : null;
                meshLine = profile[15] > 0 ? String.format(java.util.Locale.ROOT,
                        "Static %.0f%%  %.1f draws  Mesh peak %.0f KiB",
                        profile[11], profile[12], profile[13] / 1024f) : null;
                Runtime vm = Runtime.getRuntime();
                long committed = vm.totalMemory();
                memoryLine = String.format(java.util.Locale.ROOT, "Java heap %d/%d MiB / %d render frames",
                        (committed - vm.freeMemory()) >> 20, committed >> 20, (int)profile[15]);
            }
            if (profileFrames) Gdx.app.log("WolfFrame", "240 intervals p50/p95/p99 ms "
                    + profile[0] + "/" + profile[1] + "/" + profile[2]
                    + " native ms " + profile[3] + "/" + profile[4] + "/" + profile[5]
                    + " ticks " + (int)profile[6] + " dropped ms " + profile[7]
                    + " drop frames " + droppedFrames
                    + " worst drop/gap/input/previous JNI ms " + profile[stall + 1]
                    + "/" + profile[stall + 2] + "/" + profile[stall + 3] + "/" + profile[stall + 4]
                    + " step payload bytes " + (long)profile[8]
                    + " render frames " + (int)profile[15]
                    + " CPU 3D/HUD/DEV p95 ms " + profile[9] + "/" + profile[10] + "/" + devP95
                    + (hudLine == null ? "" : " | " + hudLine)
                    + " static submitted % " + profile[11] + " draws/frame " + profile[12]
                    + " mesh write peak/mean bytes " + (long)profile[13] + "/" + (long)profile[14]);
            renderStats.reset();
        }
        if (checkpoint) RuntimeDiagnostics.mark("RustFpsBridge: mesh refresh complete");
    }

    private void refreshDoorPanelData(long version) {
        if (version >= 0L && version == doorPanelVersion) return;
        int requiredFloats = version < 0L ? -1 : (int)version;
        if (requiredFloats < 0 || requiredFloats % DOOR_PANEL_FLOAT_STRIDE != 0
                || requiredFloats > 65_536 * DOOR_PANEL_FLOAT_STRIDE) {
            throw new IllegalStateException("Updated Rust door panel data has an invalid size");
        }
        if (doorPanelData == null || doorPanelData.length != requiredFloats) {
            doorPanelData = new float[requiredFloats];
        }
        if (!nativeCopyDoorPanelData(handle, doorPanelData)) {
            throw new IllegalStateException("Updated Rust door panel transform copy failed");
        }
        doorPanelVersion = version;
        refreshFractureMeshData();
    }

    private void refreshFractureDebris() {
        if (!fractureDebrisActive) return;
        if (fractureDebris.length == 0) fractureDebris = new float[4096];
        int count = nativeCopyFractureDebris(handle, fractureDebris);
        final int limit = 16 * 1200 * 12;
        if (count > fractureDebris.length && count <= limit) {
            fractureDebris = new float[Math.min(limit, Math.max(count, fractureDebris.length * 2))];
            count = nativeCopyFractureDebris(handle, fractureDebris);
        }
        if (count < 0 || count > fractureDebris.length || count % 36 != 0) {
            throw new IllegalStateException("Invalid Rust fracture debris snapshot");
        }
        fractureDebrisFloats = count;
        fractureDebrisActive = count > 0;
    }

    private void refreshFractureMeshData() {
        long revision = nativeFractureRevision(handle);
        if (revision < 0 || revision == fractureRevision) return;
        float[] data = nativeFractureMeshData(handle);
        if (data == null) throw new IllegalStateException("Rust fracture mesh copy failed");
        int[] saved = nativeFractureSaveData(handle);
        if (saved == null) throw new IllegalStateException("Rust fracture state copy failed");
        int[] wood = nativeClearedWood(handle);
        if (wood == null || wood.length % 3 != 0 || wood.length > 65_536 * 3) {
            throw new IllegalStateException("Invalid cleared wooden props snapshot");
        }
        fractureSaveData = saved;
        fractureMeshData = data;
        clearedWood = wood;
        fractureDebrisActive |= data.length > 0 || wood.length > 0;
        fractureRevision = revision;
    }

    private void refreshWorldMesh(long revision) {
        long visuals = level == null ? 0 : level.tileVisualRevision();
        if (revision == 0L || (revision == worldMeshRevision && visuals == visualRevision)) return;

        int vertexCount = worldMeshVertexCount;
        int car = carVertices;
        float[] legacy = null;
        if (revision != worldMeshRevision) {
            long layout = -1L;
            if (directWorldUpload) {
                try {
                    layout = nativeWorldUploadLayout(handle, worldBounds);
                } catch (UnsatisfiedLinkError ignored) {
                    directWorldUpload = false;
                }
            }
            if (layout >= 0L) {
                vertexCount = (int) (layout >>> 32);
                car = (int) layout;
            } else {
                vertexCount = nativeWorldMeshVertexCount(handle);
                if (vertexCount <= 0 || vertexCount > 500_000) {
                    throw new IllegalStateException("Invalid world mesh size");
                }
                legacy = new float[vertexCount * GPU_VERTEX_STRIDE];
                car = nativeCopyWorldUpload(handle, legacy, worldBounds, floorTiles(), wallTiles());
            }
        }
        if (vertexCount <= 0 || vertexCount > 500_000 || vertexCount % 3 != 0
                || car < 0 || car >= vertexCount || car % 3 != 0) {
            throw new IllegalStateException("Invalid Rust world mesh layout");
        }
        worldMeshVertexCount = vertexCount;
        carVertices = car;
        worldMeshVertices = legacy;
        visualRevision = visuals;
        worldMeshRevision = revision;
        // Atlas-only changes must still invalidate the GLES geometry.
        worldUploadGeneration++;
    }

    /**
     * Merge cell-entry effects resolved by the original campaign into Rust.
     * This is intentionally called only after Java's Level.occupyCell callbacks,
     * never once per rendered frame.
     */
    public void syncCampaignSnapshot(float playerX, float playerY, int playerHp,
                                     boolean playerAlive, int[] tileTypes, boolean[] solid,
                                     boolean[] ballisticaSolid, boolean[] passable, boolean[] avoid,
                                     int[] staticOccupiedCells, int[] enemyData, int[] itemData) {
        requireOpen();
        RuntimeDiagnostics.mark("RustFpsBridge: nativeSyncCampaignSnapshot");
        cachedFacing = Integer.MIN_VALUE;
        if (!nativeSyncCampaignSnapshot(handle, playerX, playerY, playerHp, playerAlive,
                tileTypes, solid, ballisticaSolid, passable, avoid,
                staticOccupiedCells, enemyData, itemData, state)) {
            throw new IllegalStateException("Rust FPS campaign snapshot reconciliation failed");
        }
        refreshWorldMesh((long)state[WORLD_MESH_REVISION]);
        refreshDoorPanelData(nativeDoorPanelVersion(handle));
    }

    /** Cold edge: import a legacy trap, scripted hit or cure into Rust's timer. */
    public void reconcileCampaignCripple(float remaining) {
        requireOpen();
        if (state[STATUS_CRIPPLE_SECONDS] == remaining) return;
        if (!nativeReconcileCampaignCripple(handle, remaining)) {
            throw new IllegalStateException("Rust FPS campaign Cripple reconciliation failed");
        }
        state[STATUS_CRIPPLE_SECONDS] = remaining;
    }

    private static native boolean nativeReconcileCampaignCripple(long handle, float remaining);

    private static final float[] NO_CHALLENGE_MESH = new float[0];
    private float[] challengeMesh = NO_CHALLENGE_MESH;
    private float challengeSeconds;
    private int challengeReadoutSteps;

    public boolean confirmChallenge(long token, boolean[] losBlocking) {
        if (handle == 0 || !nativeConfirmChallenge(handle, token, losBlocking)) return false;
        loadChallengeReadout();
        return true;
    }

    public int[] challengeSnapshot() {
        return handle == 0 || challengeSeconds <= 0f ? null : nativeChallengeSnapshot(handle);
    }

    public boolean restoreChallenge(int[] packet) {
        if (handle == 0 || packet == null || !nativeRestoreChallenge(handle, packet)) return false;
        loadChallengeReadout();
        return true;
    }

    public float challengeSeconds() { return challengeSeconds; }
    public float[] challengeMesh() { return challengeMesh; }
    public boolean challengeProtects(int cell) {
        // Cold original Java damage/hunger callbacks, not frame updates.
        return handle != 0 && cell >= 0 && challengeSeconds > 0f
                && nativeChallengeStatus(handle, cell) > 0f;
    }

    private void loadChallengeReadout() {
        challengeSeconds = nativeChallengeStatus(handle, -1);
        float[] vertices = nativeChallengeMesh(handle);
        challengeMesh = vertices == null ? NO_CHALLENGE_MESH : vertices;
        challengeReadoutSteps = 0;
    }

    private void updateChallengeReadout(int steps) {
        if (challengeSeconds <= 0f || steps <= 0) return;
        challengeReadoutSteps += steps;
        if (challengeReadoutSteps >= 12) {
            // Presentation polls only while active (~10Hz); Rust timers and
            // mitigation never depend on this cached HUD/mesh readout.
            challengeSeconds = nativeChallengeStatus(handle, -1);
            challengeReadoutSteps = 0;
            if (challengeSeconds <= 0f) challengeMesh = NO_CHALLENGE_MESH;
        }
    }

    private static native boolean nativeConfirmChallenge(long handle, long token, boolean[] losBlocking);
    private static native boolean nativeRestoreChallenge(long handle, int[] packet);
    private static native float nativeChallengeStatus(long handle, int cell);
    private static native int[] nativeChallengeSnapshot(long handle);
    private static native float[] nativeChallengeMesh(long handle);

    public String backpackNameForId(int instanceId) {
        int index = instanceId - 1;
        return index >= 0 && index < backpackNames.length
                ? backpackNames[index] : "Unknown item";
    }

    public void resetClock() {
        if (renderStats != null) renderStats.reset();
        renderLine = meshLine = memoryLine = hudLine = null;
        if (showProfile) {
            profileLine = "P50 / P95 / P99   ...";
            nativeLine = null;
        }
        if (handle != 0L && !nativeResetClock(handle)) {
            throw new IllegalStateException("Rust FPS clock reset failed");
        }
    }

    private static volatile boolean nativeAudioLoadAttempted;
    private static volatile boolean nativeAudioAvailable;
    private static volatile boolean nativeVehicleAudioAvailable = true;

    /**
     * Kira's Android CPAL backend uses AAudio (API 26+). Load it dynamically so
     * the main gameplay library continues to support the app's API 21 minimum.
     */
    private static synchronized boolean ensureNativeAudioLibraryLoaded() {
        if (nativeAudioLoadAttempted) {
            return nativeAudioAvailable;
        }
        nativeAudioLoadAttempted = true;
        if (!supportsNativeAndroidAudio()) {
            return false;
        }
        try {
            System.loadLibrary("dungeon_audio_android");
            nativeAudioAvailable = true;
        } catch (LinkageError | RuntimeException error) {
            nativeAudioAvailable = false;
            if (Gdx.app != null) {
                Gdx.app.error("RustFpsBridge", "Could not load the Android FPS audio library", error);
            }
        }
        return nativeAudioAvailable;
    }

    /**
     * core is also compiled by the desktop Java module, so keep Android SDK
     * references reflective and select the native backend only on API 26+.
     */
    private static boolean supportsNativeAndroidAudio() {
        try {
            Class<?> version = Class.forName("android.os.Build$VERSION");
            return version.getField("SDK_INT").getInt(null) >= 26;
        } catch (ReflectiveOperationException | LinkageError error) {
            return false;
        }
    }

    /** Generate the dedicated Saiga-12 report in Rust. */
    public byte[] generateSaigaShot() {
        requireOpen();
        byte[] sample = nativeGenerateSaigaShot();
        if (sample == null || sample.length <= 44) {
            throw new IllegalStateException("Rust Saiga-12 sample generation failed");
        }
        return sample;
    }

    /** 0 = rifle casing, 1 = shotgun hull. */
    public byte[] generateCasing(int kind) {
        requireOpen();
        byte[] sample = nativeGenerateCasing(kind);
        if (sample == null || sample.length <= 44) {
            throw new IllegalStateException("Rust casing sample generation failed");
        }
        return sample;
    }

    /** Generate one of three deterministic stone-floor footstep variations. */
    public byte[] generateFootstep(int variation) {
        requireOpen();
        byte[] sample = nativeGenerateFootstep(variation);
        if (sample == null || sample.length <= 44) {
            throw new IllegalStateException("Rust footstep sample generation failed");
        }
        return sample;
    }

    /** Initialize the API 26+ native Kira/AAudio mixer; false leaves FPS SFX silent. */
    public boolean initializeNativeAudio(Object androidContext,
                                          byte[] shotOne, byte[] shotTwo,
                                          byte[] shotThree, byte[] shotFour,
                                          byte[] saigaShot,
                                          byte[] footstepOne,
                                          byte[] footstepTwo, byte[] footstepThree,
                                          byte[] footstepFour, byte[] footstepFive,
                                          byte[] footstepSix, byte[] reload,
                                          byte[] mechanicalClick) {
        if (!ensureNativeAudioLibraryLoaded()) {
            return false;
        }
        // A native mixer startup exception is reported by FpsAudio. Do not
        // treat a failed scene initialization as a permanent library failure.
        try {
            // The reserved JNI argument slots keep the ABI stable; casing audio
            // is disabled and the Rust mixer never reads these arrays.
            byte[] mutedCasing = new byte[0];
            boolean ok = nativeInitializeAudio(androidContext, shotOne, shotTwo, shotThree, shotFour,
                    saigaShot, mutedCasing, mutedCasing, mutedCasing, mutedCasing,
                    mutedCasing, mutedCasing, footstepOne, footstepTwo, footstepThree, footstepFour,
                    footstepFive, footstepSix, reload, mechanicalClick);
            if (ok && hasFieldOperator()) nativeFitBoots(fieldOperator);
            return ok;
        } catch (LinkageError error) {
            nativeAudioAvailable = false;
            if (Gdx.app != null) {
                Gdx.app.error("RustFpsBridge", "FPS audio JNI linkage failed", error);
            }
            return false;
        }
    }

    private static native void nativeFitBoots(int id);

    /** Optional bundled CC0 cues; failure leaves the original mixer active. */
    public boolean installNativeCc0WeaponAudio(byte[] report, byte[] alternate, byte[] switchCue, byte[] mechanical) {
        if (!nativeAudioAvailable || report == null || alternate == null || switchCue == null) {
            return false;
        }
        try {
            return nativeInstallCc0WeaponAudioV3(report, alternate, switchCue, mechanical);
        } catch (LinkageError | RuntimeException error) {
            if (Gdx.app != null) {
                Gdx.app.error("RustFpsBridge", "Optional CC0 weapon audio unavailable", error);
            }
            return false;
        }
    }

    /** Optional pistol bank: failure must not disable the existing native mixer. */
    public boolean installNativePistolAudio(byte[][] samples) {
        if (!nativeAudioAvailable || samples == null || samples.length != 6) return false;
        try {
            return nativeInstallPistolAudio(samples[0], samples[1], samples[2],
                    samples[3], samples[4], samples[5]);
        } catch (LinkageError | RuntimeException error) {
            if (Gdx.app != null) Gdx.app.error("RustFpsBridge", "Optional pistol audio unavailable", error);
            return false;
        }
    }

    /** Refresh Kira's listener independently from one-shot sound events. */
    public void updateNativeAudioListenerPose(float playerX, float playerY, float playerYaw) {
        if (!nativeAudioAvailable) {
            return;
        }
        try {
            nativeUpdateAudioListenerPose(playerX, playerY, playerYaw);
        } catch (LinkageError ignored) {
            nativeAudioAvailable = false;
        }
    }

    /** Refresh the Rust-owned room/occlusion grid when level doors or walls change. */
    public void updateNativeAudioAcousticGrid(int width, int height, boolean[] solid) {
        if (!nativeAudioAvailable || solid == null) {
            return;
        }
        try {
            nativeUpdateAudioAcousticGrid(width, height, solid);
        } catch (LinkageError ignored) {
            nativeAudioAvailable = false;
        }
    }

    public void playNativeAudioEvents(long flags, float volume,
                                      float playerX, float playerY, float playerYaw) {
        if (!nativeAudioAvailable) {
            return;
        }
        try {
            nativePlayAudioEvents(flags, volume, playerX, playerY, playerYaw);
        } catch (LinkageError ignored) {
            nativeAudioAvailable = false;
        }
    }

    public void updateNativeVehicleAudio(boolean driving, float speed, float maxSpeed,
                                         float throttle, boolean impact, float volume) {
        if (!nativeAudioAvailable || !nativeVehicleAudioAvailable) {
            return;
        }
        try {
            nativeUpdateVehicleAudio(driving, speed, maxSpeed, throttle, impact, volume);
        } catch (LinkageError ignored) {
            // Missing optional vehicle symbols must not silence weapon/footstep audio.
            nativeVehicleAudioAvailable = false;
        }
    }

    public void suspendNativeVehicleAudio() {
        if (!nativeAudioAvailable || !nativeVehicleAudioAvailable) {
            return;
        }
        try {
            nativeSuspendVehicleAudio();
        } catch (LinkageError ignored) {
            nativeVehicleAudioAvailable = false;
        }
    }

    public void shutdownNativeAudio() {
        if (!nativeAudioAvailable) {
            return;
        }
        try {
            nativeShutdownAudio();
        } catch (LinkageError ignored) {
            nativeAudioAvailable = false;
        }
    }

    private void requireOpen() {
        if (handle == 0L) {
            throw new IllegalStateException("Rust FPS session is closed");
        }
    }

    @Override
    public void close() {
        if (handle != 0L) {
            nativeDestroy(handle);
            handle = 0L;
        }
    }

    private static native byte[] nativeGenerateSaigaShot();
    private static native byte[] nativeGenerateCasing(int kind);
    private static native byte[] nativeGenerateFootstep(int variation);
    private static native boolean nativeInitializeAudio(Object context,
            byte[] shotOne, byte[] shotTwo, byte[] shotThree, byte[] shotFour,
            byte[] saigaShot, byte[] casingOne, byte[] casingTwo,
            byte[] casingThree, byte[] casingFour, byte[] casingFive,
            byte[] shotgunCasing, byte[] footstepOne, byte[] footstepTwo, byte[] footstepThree,
            byte[] footstepFour, byte[] footstepFive, byte[] footstepSix,
            byte[] reload, byte[] mechanicalClick);
    private static native boolean nativeInstallPistolAudio(byte[] pm, byte[] reload,
            byte[] de, byte[] alternate, byte[] last, byte[] slide);
    private static native boolean nativeInstallCc0WeaponAudioV3(byte[] report, byte[] alternate, byte[] switchCue, byte[] mechanical);
    private static native void nativeUpdateAudioAcousticGrid(
            int width, int height, boolean[] solid);
    private static native void nativeUpdateAudioListenerPose(
            float playerX, float playerY, float playerYaw);
    private static native void nativePlayAudioEvents(long flags, float volume,
            float playerX, float playerY, float playerYaw);
    private static native void nativeUpdateVehicleAudio(boolean driving, float speed,
            float maxSpeed, float throttle, boolean impact, float volume);
    private static native void nativeSuspendVehicleAudio();
    private static native void nativeShutdownAudio();
    private static native long nativeCreateV2(boolean live);
    private static native long nativeCreateRedMoon();
    private static native long nativeCreateFromLevelV2(int width, int height,
            int entranceCell, int exitCell, long worldSeed, int depth, int branch,
            float playerX, float playerY, float playerYaw, int playerHp, int playerMaxHp,
            float[] floorHeights, float[] ceilingHeights,
            int[] stairDirections, int[] stairStepCounts, float[] stairRisePerSteps,
            boolean[] solid, boolean[] ballisticaSolid, boolean[] passable, boolean[] avoid,
            int[] staticOccupiedCells, int[] tileTypes, int[] enemyData, int[] itemData,
            int[] backpackData, String backpackNames, float[] playerStatusEffects, boolean live);
    private static native int nativeAk47TriangleCount();
    private static native int nativeCopyFractureDebris(long handle, float[] output);
    private static native int[] nativeFractureProjection(long worldSeed, int[] data);
    private static native int[] nativeFractureSaveData(long handle);
    private static native int[] nativeClearedWood(long handle);
    private static native boolean nativeRestoreFractureData(long handle, int[] data);
    private static native long nativeFractureRevision(long handle);
    private static native float[] nativeFractureMeshData(long handle);
    private static native long nativeDoorPanelVersion(long handle);
    private static native boolean nativeCopyDoorPanelData(long handle, float[] output);
    private static native int nativeWorldMeshVertexCount(long handle);
    private static native long nativeWorldUploadLayout(long handle, float[] bounds);
    private static native int nativeCopyWorldUploadDirect(long handle, FloatBuffer terrain, FloatBuffer car,
            int[] floorTiles, int[] wallTiles);
    private static native int nativeCopyWorldUpload(long handle, float[] output, float[] bounds,
            int[] floorTiles, int[] wallTiles);
    private static native long nativeStepV2(long handle, float frameSeconds,
            float moveForward, float moveRight, float lookX, float lookY, float leanAxis,
            boolean sprint, boolean triggerHeld, boolean reloadPressed,
            boolean flashlightTogglePressed, boolean weaponSwitchPressed, int verticalInput,
            int playerDefenseSkill, float playerDefenseRollMultiplier,
            float[] enemyAttackRollMultipliers, float[] output, float[] weaponOutput, float[] profile);
    private static native boolean nativeSyncCampaignSnapshot(long handle,
            float playerX, float playerY, int playerHp, boolean playerAlive,
            int[] tileTypes, boolean[] solid, boolean[] ballisticaSolid,
            boolean[] passable, boolean[] avoid, int[] staticOccupiedCells,
            int[] enemyData, int[] itemData, float[] output);
    // x, y, heading (+X), signed speed, camera XYZ/yaw/pitch, max speed, impact pulse.
    // Original 11 floats followed by count, four XYZ-like (X, Y, stage) records
    // and a count-bounded debris prefix. The on-foot state layout is unchanged.
    public static final int VEHICLE_CRATE_COUNT = 11;
    public static final int VEHICLE_CRATE_START = VEHICLE_CRATE_COUNT + 1;
    public static final int VEHICLE_CRATE_CAPACITY = 4;
    public static final int VEHICLE_CRATE_STRIDE = 3;
    public static final int VEHICLE_DEBRIS_COUNT =
            VEHICLE_CRATE_START + VEHICLE_CRATE_CAPACITY * VEHICLE_CRATE_STRIDE;
    public static final int VEHICLE_FRAME_LENGTH =
            VEHICLE_DEBRIS_COUNT + 1 + DEBRIS_CAPACITY * DEBRIS_STRIDE;
    public static final int VEHICLE_SPEED = 3, VEHICLE_CAMERA_X = 4, VEHICLE_CAMERA_Y = 5,
            VEHICLE_CAMERA_Z = 6, VEHICLE_CAMERA_YAW = 7, VEHICLE_CAMERA_PITCH = 8,
            VEHICLE_TOP_SPEED = 9, VEHICLE_IMPACT = 10;

    public boolean beginSurfaceVehicle(boolean[] blocked) {
        return handle != 0 && nativeBeginSurfaceVehicle(handle, blocked);
    }

    public boolean stepSurfaceVehicle(float seconds, float pedal, float steer,
                                      boolean brake, boolean hood, float[] output) {
        return handle != 0 && nativeStepSurfaceVehicle(handle, seconds, pedal, steer, brake, hood, output);
    }

    public void endSurfaceVehicle() {
        if (handle != 0) nativeEndSurfaceVehicle(handle);
    }

    private static native boolean nativeBeginSurfaceVehicle(long handle, boolean[] blocked);
    private static native boolean nativeStepSurfaceVehicle(long handle, float seconds, float pedal,
            float steer, boolean brake, boolean hood, float[] output);
    private static native void nativeEndSurfaceVehicle(long handle);
    private static native boolean nativeResetClock(long handle);
    public void restoreShelves(int mask, int[] cleared) {
        requireOpen();
        state[GROCERY_MASK] = nativeRestoreShelves(handle, mask, cleared);
    }
    private static native int nativeRestoreShelves(long handle, int mask, int[] cleared);
    private static native int nativeFacingCell(long handle);
    private static native int nativeAddReserveAmmo(long handle, int amount);
    private static native int nativeUseMedkit(long handle, int amount);
    private static native int nativeHealPlayer(long handle, int amount);
    private static native boolean nativeRealtimeStatus(long handle, long[] words, boolean restore);
    private static native long nativeTacticalDrink(long handle, int[] potions, int[] scrolls,
            int appearance, int quantity, boolean noHealing, int heroLevel);
    private static native long nativeTacticalUse(long handle, int[] potions, int[] scrolls,
            int family, int appearance, int quantity, int targetFamily, int targetAppearance,
            int targetQuantity);
    public int bossIntro(int kind, boolean engaged, long nowNs, float[] packet) {
        return handle == 0 ? -1 : nativeBossIntro(handle, kind, engaged, nowNs, false, packet);
    }

    public void dismissBossIntro(int kind, float[] packet) {
        if (handle != 0) nativeBossIntro(handle, kind, false, 0L, true, packet);
    }

    private static native int nativeBossIntro(long handle, int kind, boolean engaged,
            long nowNs, boolean dismiss, float[] packet);

    private static native int nativeTacticalScroll(long handle, long token, int action);
    private static native int nativeTacticalGesture(float seconds, float dx, float dy, int mask, int selected);
    private static native int nativeTacticalWheelChoice(int mask, float x, float y);
    private static native boolean nativeFieldHudLayout(boolean blade, float[] output);
    private static native boolean nativeClawLayout(int width, int height, int left, int top, int right,
                                                   int bottom, float scale, float alpha, float[] output);
    private static native int nativeClawTouch(float[] packet, float x, float y, int enabled, int occupied);
    private static native long nativeClawStick(float right, float forward, boolean sprint);
    private static native int nativeWolfHealthMesh(float[] output);
    private static native long nativeWolfHealthStyle(float ratio, float flash);
    private static native int nativeDevGrant(boolean enabled, boolean alive, int family, int code, int count);
    private static native boolean nativeDevPreview(long handle, boolean enabled, int label, int tint);
    private static native boolean nativeSetBlackWolfDzek(long handle, boolean enabled);
    private static native boolean nativeSetTavernImpairment(long handle, int strength);
    private static native boolean nativeSetTavernRollScale(long handle, float scale);
    private static native void nativeDestroy(long handle);
}
