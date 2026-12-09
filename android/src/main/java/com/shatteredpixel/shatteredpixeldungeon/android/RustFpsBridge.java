package com.shatteredpixel.shatteredpixeldungeon.android;

import com.shatteredpixel.shatteredpixeldungeon.utils.RustLibrary;

/**
 * Thin Android presentation/input boundary for the Rust-owned FPS runtime.
 * The world, fixed-step simulation, weapon, AI, hitscan, health, camera pose,
 * viewmodel mesh projection and active mode all live on the Rust side.
 */
public final class RustFpsBridge implements AutoCloseable {

    static final int STATE_FLOATS = 20;
    static final int PLAYER_X = 0;
    static final int PLAYER_Y = 1;
    static final int PLAYER_YAW = 2;
    static final int PLAYER_PITCH = 3;
    static final int PLAYER_HP = 4;
    static final int MAGAZINE = 5;
    static final int RESERVE_AMMO = 6;
    static final int RECOIL = 7;
    static final int ENEMY_X = 8;
    static final int ENEMY_Y = 9;
    static final int ENEMY_HP = 10;
    static final int INTERPOLATION_ALPHA = 11;
    static final int DROPPED_SECONDS = 12;
    static final int FIXED_STEPS = 13;
    static final int SHOT_FIRED = 14;
    static final int PLAYER_ALIVE = 15;
    static final int ENEMY_ALIVE = 16;
    static final int RELOADING = 17;
    static final int WEAPON_EMPTY = 18;
    static final int BOB_PHASE = 19;

    static final int RAY_STRIDE = 3;
    static final int RAY_DISTANCE = 0;
    static final int RAY_TEXTURE_U = 1;
    static final int RAY_SIDE = 2;

    private static final int VIEWMODEL_FLOATS_PER_TRIANGLE = 9;

    private final float[] state = new float[STATE_FLOATS];
    private final float[] columns;
    private final float[] viewmodelTriangles;
    private final int expectedViewmodelTriangles;
    private long handle;

    public RustFpsBridge(int width, int height, float playerX, float playerY, float playerYaw,
                         float enemyX, float enemyY, int playerHp, int enemyHp,
                         int renderColumns) {
        if (renderColumns <= 0 || renderColumns > 1024) {
            throw new IllegalArgumentException("FPS render column count must be between 1 and 1024");
        }
        RustLibrary.ensureLoaded();
        columns = new float[renderColumns * RAY_STRIDE];
        expectedViewmodelTriangles = nativeViewmodelTriangleCount();
        if (expectedViewmodelTriangles <= 0 || expectedViewmodelTriangles > 4096) {
            throw new IllegalStateException("Rust AK viewmodel mesh has an invalid triangle count");
        }
        viewmodelTriangles = new float[expectedViewmodelTriangles * VIEWMODEL_FLOATS_PER_TRIANGLE];

        handle = nativeCreate(width, height, playerX, playerY, playerYaw,
                enemyX, enemyY, playerHp, enemyHp);
        if (handle == 0L) {
            throw new IllegalStateException("Rust FPS runtime did not create a session");
        }
    }

    public float[] state() {
        return state;
    }

    public float[] columns() {
        return columns;
    }

    public float[] viewmodelTriangles() {
        return viewmodelTriangles;
    }

    public int columnCount() {
        return columns.length / RAY_STRIDE;
    }

    public int viewmodelTriangleCount() {
        return expectedViewmodelTriangles;
    }

    public void step(float deltaSeconds, float moveForward, float moveRight,
                     float lookX, float lookY, boolean sprint,
                     boolean triggerHeld, boolean reloadPressed) {
        requireOpen();
        if (!nativeStep(handle, deltaSeconds, moveForward, moveRight, lookX, lookY,
                sprint, triggerHeld, reloadPressed, state)) {
            throw new IllegalStateException("Rust FPS simulation step failed");
        }
    }

    public void castColumns(float fieldOfViewRadians, float maxDistance) {
        requireOpen();
        if (!nativeCastColumns(handle, fieldOfViewRadians, maxDistance, columns)) {
            throw new IllegalStateException("Rust FPS raycast failed");
        }
    }

    public void renderAkViewmodel(float viewportWidth, float viewportHeight) {
        requireOpen();
        int written = nativeRenderViewmodel(
                viewportWidth,
                viewportHeight,
                state[RECOIL],
                state[BOB_PHASE],
                state[PLAYER_PITCH],
                state[PLAYER_YAW],
                viewmodelTriangles);
        if (written != expectedViewmodelTriangles) {
            throw new IllegalStateException("Rust AK viewmodel returned an incomplete triangle set");
        }
    }

    public void resetClock() {
        if (handle != 0L && !nativeResetClock(handle)) {
            throw new IllegalStateException("Rust FPS clock reset failed");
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

    private static native long nativeCreate(int width, int height,
                                            float playerX, float playerY, float playerYaw,
                                            float enemyX, float enemyY,
                                            int playerHp, int enemyHp);

    private static native boolean nativeStep(long handle, float frameSeconds,
                                             float moveForward, float moveRight,
                                             float lookX, float lookY,
                                             boolean sprint, boolean triggerHeld,
                                             boolean reloadPressed, float[] output);

    private static native boolean nativeCastColumns(long handle, float fieldOfView,
                                                     float maxDistance, float[] output);

    private static native boolean nativeResetClock(long handle);

    private static native void nativeDestroy(long handle);

    private static native int nativeViewmodelTriangleCount();

    private static native int nativeRenderViewmodel(float width, float height,
                                                    float recoil, float bobPhase,
                                                    float cameraPitch, float cameraYaw,
                                                    float[] output);
}
