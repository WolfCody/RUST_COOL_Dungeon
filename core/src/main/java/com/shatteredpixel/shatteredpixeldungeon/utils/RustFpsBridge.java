package com.shatteredpixel.shatteredpixeldungeon.utils;

import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;

/**
 * Narrow Android/JNI presentation boundary for the Rust-owned FPS test arena.
 *
 * Gameplay simulation, arena generation, collision, DDA queries, weapon state,
 * damage and AK mesh parsing/projection are owned by Rust. This class only
 * transfers one input snapshot and reusable render buffers per frame.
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
    public static final int BACKPACK_COUNT = 453;
    public static final int BACKPACK_CAPACITY = 454;
    public static final int BACKPACK_DATA_START = 455;
    public static final int BACKPACK_ITEM_STRIDE = 3;
    public static final int MAX_BACKPACK_ITEMS = 32;
    public static final int STATE_FLOATS = BACKPACK_DATA_START + MAX_BACKPACK_ITEMS * BACKPACK_ITEM_STRIDE;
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
    public static final int EVENT_FLAGS = 30;

    public static final int EVENT_SHOT = 1;
    public static final int EVENT_RELOAD_STARTED = 2;
    public static final int EVENT_MAGAZINE_INSERTED = 4;
    public static final int EVENT_BOLT_RELEASED = 8;
    public static final int EVENT_EXIT_REACHED = 16;

    public static final int BOLT_CYCLE = 449;
    public static final int MUZZLE_FLASH = 450;
    public static final int WORLD_MESH_REVISION = 451;
    public static final int GPU_VERTEX_STRIDE = 12;

    public static final int RAY_STRIDE = 6;
    public static final int RAY_DISTANCE = 0;
    public static final int RAY_TEXTURE_U = 1;
    public static final int RAY_SIDE = 2;
    public static final int RAY_SCREEN_LEFT = 3;
    public static final int RAY_SCREEN_RIGHT = 4;
    public static final int RAY_MATERIAL = 5;
    public static final int VIEWMODEL_FLOATS_PER_TRIANGLE = 12;
    public static final int VIEWMODEL_METADATA_FLOATS = 3;

    private final float[] state = new float[STATE_FLOATS];
    private final float[] columns;
    private final float[] ak47Triangles;
    private float[] worldMeshVertices;
    private long worldMeshRevision;
    private final float[] ak47GpuVertices;
    private final String[] backpackNames;
    private long handle;

    public RustFpsBridge(int renderColumns) {
        this(renderColumns, null);
    }

    public RustFpsBridge(int renderColumns, FpsLevelSnapshot levelSnapshot) {
        if (renderColumns <= 0 || renderColumns > 1024) {
            throw new IllegalArgumentException("FPS render columns must be between 1 and 1024");
        }

        RustLibrary.ensureLoaded();
        int triangleCount = nativeAk47TriangleCount();
        if (triangleCount <= 0 || triangleCount > 3_200) {
            throw new IllegalStateException("Rust AK + wolf-paw viewmodel asset failed validation");
        }

        columns = new float[renderColumns * RAY_STRIDE];
        ak47Triangles = new float[triangleCount * VIEWMODEL_FLOATS_PER_TRIANGLE
                + VIEWMODEL_METADATA_FLOATS];
        if (levelSnapshot == null) {
            backpackNames = new String[0];
            handle = nativeCreate();
        } else {
            backpackNames = levelSnapshot.backpackNames.clone();
            handle = nativeCreateFromLevel(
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
                    levelSnapshot.solid,
                    levelSnapshot.tileTypes,
                    levelSnapshot.enemyData,
                    levelSnapshot.itemData,
                    levelSnapshot.backpackData,
                    String.join("\n", levelSnapshot.backpackNames));
        }
        if (handle == 0L) {
            throw new IllegalStateException("Rust FPS runtime did not create a session");
        }

        int worldVertexCount = nativeWorldMeshVertexCount(handle);
        if (worldVertexCount <= 0 || worldVertexCount > 500_000) {
            close();
            throw new IllegalStateException("Rust world mesh is empty or exceeds the GPU vertex budget");
        }
        worldMeshVertices = new float[worldVertexCount * GPU_VERTEX_STRIDE];
        if (!nativeCopyWorldMesh(handle, worldMeshVertices)) {
            close();
            throw new IllegalStateException("Rust world mesh upload snapshot failed");
        }
        worldMeshRevision = 1L;
        ak47GpuVertices = new float[triangleCount * 3 * GPU_VERTEX_STRIDE];
    }

    public float[] state() {
        return state;
    }

    public float[] columns() {
        return columns;
    }

    public float[] worldMeshVertices() {
        return worldMeshVertices;
    }

    public float[] ak47GpuVertices() {
        return ak47GpuVertices;
    }

    public String backpackNameForId(int instanceId) {
        int index = instanceId - 1;
        return index >= 0 && index < backpackNames.length
                ? backpackNames[index] : "Unknown item";
    }

    public int columnCount() {
        return columns.length / RAY_STRIDE;
    }

    public float[] ak47Triangles() {
        return ak47Triangles;
    }

    public int ak47TriangleCount() {
        return (ak47Triangles.length - VIEWMODEL_METADATA_FLOATS)
                / VIEWMODEL_FLOATS_PER_TRIANGLE;
    }

    public float muzzleFlashX() {
        return ak47Triangles[ak47TriangleCount() * VIEWMODEL_FLOATS_PER_TRIANGLE];
    }

    public float muzzleFlashY() {
        return ak47Triangles[ak47TriangleCount() * VIEWMODEL_FLOATS_PER_TRIANGLE + 1];
    }

    public float muzzleFlashIntensity() {
        return ak47Triangles[ak47TriangleCount() * VIEWMODEL_FLOATS_PER_TRIANGLE + 2];
    }

    public void step(float deltaSeconds, float moveForward, float moveRight,
                     float lookX, float lookY, boolean sprint,
                     boolean triggerHeld, boolean reloadPressed,
                     boolean flashlightTogglePressed) {
        requireOpen();
        if (!nativeStep(handle, deltaSeconds, moveForward, moveRight, lookX, lookY,
                sprint, triggerHeld, reloadPressed, flashlightTogglePressed,
                state, ak47GpuVertices)) {
            throw new IllegalStateException("Rust FPS simulation step failed");
        }
        refreshWorldMeshIfChanged(state);
    }

    private void refreshWorldMeshIfChanged(float[] frameState) {
        long revision = (long)frameState[WORLD_MESH_REVISION];
        if (revision == 0L || revision == worldMeshRevision) {
            return;
        }
        int vertexCount = nativeWorldMeshVertexCount(handle);
        if (vertexCount <= 0 || vertexCount > 500_000) {
            throw new IllegalStateException("Updated Rust world mesh exceeds the GPU vertex budget");
        }
        float[] updated = new float[vertexCount * GPU_VERTEX_STRIDE];
        if (!nativeCopyWorldMesh(handle, updated)) {
            throw new IllegalStateException("Updated Rust world mesh copy failed");
        }
        worldMeshVertices = updated;
        worldMeshRevision = revision;
    }

    public void castColumns(float fieldOfViewRadians, float maxDistance) {
        requireOpen();
        if (!nativeCastColumns(handle, fieldOfViewRadians, maxDistance, columns)) {
            throw new IllegalStateException("Rust FPS raycast failed");
        }
    }

    public void renderAk47(float width, float height, float recoil,
                           float bobPhase, float cameraPitch, float cameraYawSway,
                           float reloadProgress, float boltCycle, float muzzleFlash) {
        requireOpen();
        int written = nativeRenderAk47Viewmodel(width, height, recoil, bobPhase,
                cameraPitch, cameraYawSway, reloadProgress, boltCycle, muzzleFlash,
                ak47Triangles);
        if (written != ak47TriangleCount()) {
            throw new IllegalStateException("Rust AK-47 viewmodel projection failed");
        }
    }

    public void resetClock() {
        if (handle != 0L && !nativeResetClock(handle)) {
            throw new IllegalStateException("Rust FPS clock reset failed");
        }
    }

    private static volatile boolean nativeAudioLoadAttempted;
    private static volatile boolean nativeAudioAvailable;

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

    /** Generate a deterministic 22.05 kHz mono WAV fallback in Rust. */
    public byte[] generateFallbackShot() {
        requireOpen();
        byte[] sample = nativeGenerateFallbackShot();
        if (sample == null || sample.length <= 44) {
            throw new IllegalStateException("Rust fallback shot sample generation failed");
        }
        return sample;
    }

    /** 0 = magazine release, 1 = insertion, 2 = bolt release. */
    public byte[] generateFallbackMechanic(int kind) {
        requireOpen();
        byte[] sample = nativeGenerateFallbackMechanic(kind);
        if (sample == null || sample.length <= 44) {
            throw new IllegalStateException("Rust fallback mechanic sample generation failed");
        }
        return sample;
    }

    /** Initialize the API 26+ native Kira/AAudio mixer; false selects LibGDX. */
    public boolean initializeNativeAudio(Object androidContext,
                                          byte[] shotOne, byte[] shotTwo,
                                          byte[] shotThree, byte[] shotFour,
                                          byte[] reload, byte[] insert, byte[] bolt) {
        if (!ensureNativeAudioLibraryLoaded()) {
            return false;
        }
        try {
            return nativeInitializeAudio(androidContext, shotOne, shotTwo, shotThree, shotFour,
                    reload, insert, bolt);
        } catch (LinkageError | RuntimeException error) {
            nativeAudioAvailable = false;
            return false;
        }
    }

    public void playNativeAudioEvents(int flags, float volume) {
        if (!nativeAudioAvailable) {
            return;
        }
        try {
            nativePlayAudioEvents(flags, volume);
        } catch (LinkageError ignored) {
            nativeAudioAvailable = false;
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

    private static native byte[] nativeGenerateFallbackShot();
    private static native byte[] nativeGenerateFallbackMechanic(int kind);
    private static native boolean nativeInitializeAudio(Object context,
            byte[] shotOne, byte[] shotTwo, byte[] shotThree, byte[] shotFour,
            byte[] reload, byte[] insert, byte[] bolt);
    private static native void nativePlayAudioEvents(int flags, float volume);
    private static native void nativeShutdownAudio();
    private static native long nativeCreate();
    private static native long nativeCreateFromLevel(int width, int height,
            int entranceCell, int exitCell, long worldSeed, int depth, int branch,
            float playerX, float playerY, float playerYaw, int playerHp,
            boolean[] solid, int[] tileTypes, int[] enemyData, int[] itemData,
            int[] backpackData, String backpackNames);
    private static native int nativeAk47TriangleCount();
    private static native int nativeWorldMeshVertexCount(long handle);
    private static native boolean nativeCopyWorldMesh(long handle, float[] output);
    private static native int nativeRenderAk47Viewmodel(float width, float height,
            float recoil, float bobPhase, float cameraPitch, float cameraYawSway,
            float reloadProgress, float boltCycle, float muzzleFlash,
            float[] output);
    private static native boolean nativeStep(long handle, float frameSeconds,
            float moveForward, float moveRight, float lookX, float lookY,
            boolean sprint, boolean triggerHeld, boolean reloadPressed,
            boolean flashlightTogglePressed, float[] output, float[] weaponOutput);
    private static native boolean nativeCastColumns(long handle, float fieldOfView,
            float maxDistance, float[] output);
    private static native boolean nativeResetClock(long handle);
    private static native void nativeDestroy(long handle);
}
