package com.shatteredpixel.shatteredpixeldungeon.fps;

/**
 * Scene-facing FPS facade.
 *
 * The single JNI boundary is utils.RustFpsBridge, whose symbols and reusable
 * buffers are implemented by dungeon-android. This class exposes the scene API
 * without declaring duplicate JNI entry points under the fps package.
 */
public final class RustFpsBridge implements AutoCloseable {

    public static final int STATE_FLOATS =
            com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge.STATE_FLOATS;
    public static final int BOLT_CYCLE =
            com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge.BOLT_CYCLE;
    public static final int MUZZLE_FLASH =
            com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge.MUZZLE_FLASH;
    public static final int VIEWMODEL_METADATA_FLOATS =
            com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge.VIEWMODEL_METADATA_FLOATS;
    public static final int PLAYER_X =
            com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge.PLAYER_X;
    public static final int PLAYER_Y =
            com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge.PLAYER_Y;
    public static final int PLAYER_YAW =
            com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge.PLAYER_YAW;
    public static final int PLAYER_PITCH =
            com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge.PLAYER_PITCH;
    public static final int PLAYER_HP =
            com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge.PLAYER_HP;
    public static final int MAGAZINE =
            com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge.MAGAZINE;
    public static final int RESERVE_AMMO =
            com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge.RESERVE_AMMO;
    public static final int RECOIL =
            com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge.RECOIL;
    public static final int ENEMY_X =
            com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge.ENEMY_X;
    public static final int ENEMY_Y =
            com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge.ENEMY_Y;
    public static final int ENEMY_HP =
            com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge.ENEMY_HP;
    public static final int INTERPOLATION_ALPHA =
            com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge.INTERPOLATION_ALPHA;
    public static final int DROPPED_SECONDS =
            com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge.DROPPED_SECONDS;
    public static final int FIXED_STEPS =
            com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge.FIXED_STEPS;
    public static final int SHOT_FIRED =
            com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge.SHOT_FIRED;
    public static final int PLAYER_ALIVE =
            com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge.PLAYER_ALIVE;
    public static final int ENEMY_ALIVE =
            com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge.ENEMY_ALIVE;
    public static final int RELOADING =
            com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge.RELOADING;
    public static final int WEAPON_EMPTY =
            com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge.WEAPON_EMPTY;
    public static final int BOB_PHASE =
            com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge.BOB_PHASE;

    public static final int CAMERA_ROLL =
            com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge.CAMERA_ROLL;
    public static final int CAMERA_OFFSET_X =
            com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge.CAMERA_OFFSET_X;
    public static final int CAMERA_OFFSET_Y =
            com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge.CAMERA_OFFSET_Y;
    public static final int CAMERA_YAW_SWAY =
            com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge.CAMERA_YAW_SWAY;
    public static final int LENS_DISTORTION =
            com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge.LENS_DISTORTION;
    public static final int VIGNETTE =
            com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge.VIGNETTE;
    public static final int SENSOR_GRAIN =
            com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge.SENSOR_GRAIN;
    public static final int CHROMATIC_ABERRATION =
            com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge.CHROMATIC_ABERRATION;
    public static final int SCANLINE_STRENGTH =
            com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge.SCANLINE_STRENGTH;

    public static final int RELOAD_PROGRESS =
            com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge.RELOAD_PROGRESS;
    public static final int EVENT_FLAGS =
            com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge.EVENT_FLAGS;
    public static final int EVENT_SHOT =
            com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge.EVENT_SHOT;
    public static final int EVENT_RELOAD_STARTED =
            com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge.EVENT_RELOAD_STARTED;
    public static final int EVENT_MAGAZINE_INSERTED =
            com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge.EVENT_MAGAZINE_INSERTED;
    public static final int EVENT_BOLT_RELEASED =
            com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge.EVENT_BOLT_RELEASED;
    public static final int EVENT_EXIT_REACHED =
            com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge.EVENT_EXIT_REACHED;

    public static final int RAY_STRIDE =
            com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge.RAY_STRIDE;
    public static final int RAY_DISTANCE =
            com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge.RAY_DISTANCE;
    public static final int RAY_TEXTURE_U =
            com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge.RAY_TEXTURE_U;
    public static final int RAY_SIDE =
            com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge.RAY_SIDE;
    public static final int RAY_SCREEN_LEFT =
            com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge.RAY_SCREEN_LEFT;
    public static final int RAY_SCREEN_RIGHT =
            com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge.RAY_SCREEN_RIGHT;
    public static final int RAY_MATERIAL =
            com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge.RAY_MATERIAL;
    public static final int VIEWMODEL_FLOATS_PER_TRIANGLE =
            com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge.VIEWMODEL_FLOATS_PER_TRIANGLE;

    private final com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge delegate;
    private float previousYaw;
    private boolean hasPreviousYaw;

    /** Compatibility constructor for the scene's fixed Rust-generated 12x12 test arena. */
    public RustFpsBridge(int renderColumns) {
        this(12, 12, renderColumns);
    }

    public RustFpsBridge(int width, int height, int renderColumns) {
        if (width != 12 || height != 12) {
            throw new IllegalArgumentException(
                    "The Rust FPS test arena currently uses a 12x12 map");
        }
        delegate = new com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge(renderColumns);
    }

    public float[] state() {
        return delegate.state();
    }

    public float[] columns() {
        return delegate.columns();
    }

    public float[] viewmodelTriangles() {
        return delegate.ak47Triangles();
    }

    public int columnCount() {
        return delegate.columnCount();
    }

    public int viewmodelTriangleCount() {
        return delegate.ak47TriangleCount();
    }

    /** Legacy scene-facing name for the Rust-projected AK viewmodel buffer. */
    public float[] ak47Triangles() {
        return delegate.ak47Triangles();
    }

    public int ak47TriangleCount() {
        return delegate.ak47TriangleCount();
    }

    public float muzzleFlashX() {
        return delegate.muzzleFlashX();
    }

    public float muzzleFlashY() {
        return delegate.muzzleFlashY();
    }

    public float muzzleFlashIntensity() {
        return delegate.muzzleFlashIntensity();
    }

    public void step(float deltaSeconds, float moveForward, float moveRight,
                     float lookX, float lookY, boolean sprint,
                     boolean triggerHeld, boolean reloadPressed) {
        delegate.step(deltaSeconds, moveForward, moveRight, lookX, lookY,
                sprint, triggerHeld, reloadPressed);
    }

    public void castColumns(float fieldOfViewRadians, float maxDistance) {
        delegate.castColumns(fieldOfViewRadians, maxDistance);
    }

    /** Backwards-compatible render overload for callers without reload animation state. */
    public void renderAk47(float viewportWidth, float viewportHeight, float recoil,
                           float bobPhase, float cameraPitch, float cameraYawSway) {
        renderAk47(viewportWidth, viewportHeight, recoil, bobPhase,
                cameraPitch, cameraYawSway, 0.0f, 0.0f, 0.0f);
    }

    /** Render the Rust viewmodel with reload, firing-bolt and muzzle-flash state. */
    public void renderAk47(float viewportWidth, float viewportHeight, float recoil,
                           float bobPhase, float cameraPitch, float cameraYawSway,
                           float reloadProgress) {
        renderAk47(viewportWidth, viewportHeight, recoil, bobPhase, cameraPitch,
                cameraYawSway, reloadProgress, 0.0f, 0.0f);
    }

    public void renderAk47(float viewportWidth, float viewportHeight, float recoil,
                           float bobPhase, float cameraPitch, float cameraYawSway,
                           float reloadProgress, float boltCycle, float muzzleFlash) {
        delegate.renderAk47(viewportWidth, viewportHeight, recoil, bobPhase,
                cameraPitch, cameraYawSway, reloadProgress, boltCycle, muzzleFlash);
    }

    public void renderAkViewmodel(float viewportWidth, float viewportHeight) {
        float[] state = delegate.state();
        float yaw = state[PLAYER_YAW];
        float yawDelta = hasPreviousYaw ? normalizeAngle(yaw - previousYaw) : 0.0f;
        previousYaw = yaw;
        hasPreviousYaw = true;

        float yawSway = clamp(yawDelta * 3.5f, -0.4f, 0.4f);
        float recoil = clamp(state[RECOIL] / 0.045f, 0.0f, 1.0f);
        delegate.renderAk47(viewportWidth, viewportHeight, recoil,
                state[BOB_PHASE], state[PLAYER_PITCH], yawSway,
                state[RELOAD_PROGRESS], state[BOLT_CYCLE], state[MUZZLE_FLASH]);
    }

    public void resetClock() {
        delegate.resetClock();
        hasPreviousYaw = false;
    }

    private static float normalizeAngle(float angle) {
        return (float) Math.atan2(Math.sin(angle), Math.cos(angle));
    }

    private static float clamp(float value, float min, float max) {
        return Math.max(min, Math.min(max, value));
    }

    @Override
    public void close() {
        delegate.close();
    }
}
