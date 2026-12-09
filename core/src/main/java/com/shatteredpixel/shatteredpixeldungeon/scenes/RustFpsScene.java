package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.badlogic.gdx.Gdx;
import com.badlogic.gdx.Input;
import com.badlogic.gdx.graphics.Color;
import com.badlogic.gdx.graphics.GL20;
import com.badlogic.gdx.graphics.OrthographicCamera;
import com.badlogic.gdx.graphics.g2d.BitmapFont;
import com.badlogic.gdx.graphics.g2d.SpriteBatch;
import com.badlogic.gdx.graphics.glutils.ShapeRenderer;
import com.shatteredpixel.shatteredpixeldungeon.ShatteredPixelDungeon;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;
import com.watabou.noosa.Game;

/**
 * Optional first-person Rust test arena.
 *
 * Rust owns the arena, simulation, collision, DDA wall queries, AK mesh parsing,
 * weapon cadence/recoil and damage. LibGDX is used only to rasterize the
 * immutable screen-space snapshot returned through the coarse JNI boundary.
 *
 * This screen intentionally remains separate from the original dungeon mode
 * until live Dungeon.level / Char / Mob snapshots have a production adapter.
 */
public final class RustFpsScene extends PixelScene {

    private static final int VIEW_COLUMNS = 240;
    private static final float FIELD_OF_VIEW = (float) Math.toRadians(90.0);
    private static final float MAX_VIEW_DISTANCE = 24.0f;
    private static final float TOUCH_STICK_RADIUS = 92.0f;
    private static final int MAX_POINTERS = 10;

    private static final int TOUCH_NONE = 0;
    private static final int TOUCH_MOVE = 1;
    private static final int TOUCH_LOOK = 2;
    private static final int TOUCH_FIRE = 3;
    private static final int TOUCH_RELOAD = 4;

    private RustFpsBridge bridge;
    private ShapeRenderer shapes;
    private SpriteBatch batch;
    private BitmapFont font;
    private OrthographicCamera screenCamera;
    private RuntimeException runtimeFailure;

    private final boolean[] pointerWasDown = new boolean[MAX_POINTERS];
    private final int[] pointerRole = new int[MAX_POINTERS];
    private final float[] pointerOriginX = new float[MAX_POINTERS];
    private final float[] pointerOriginY = new float[MAX_POINTERS];
    private final float[] pointerLastX = new float[MAX_POINTERS];
    private final float[] pointerLastRawY = new float[MAX_POINTERS];

    private float viewportWidth = 1.0f;
    private float viewportHeight = 1.0f;
    private float lookDeltaX;
    private float lookDeltaY;
    private float moveForward;
    private float moveRight;
    private float bobPhase;
    private float lastYawSway;
    private boolean reloadPressed;
    private boolean triggerHeld;
import com.shatteredpixel.shatteredpixeldungeon.fps.RustFpsBridge;
import com.shatteredpixel.shatteredpixeldungeon.fps.RustGameModeBridge;
import com.shatteredpixel.shatteredpixeldungeon.ui.Chrome;
import com.shatteredpixel.shatteredpixeldungeon.ui.StyledButton;
import com.watabou.input.PointerEvent;
import com.watabou.noosa.Camera;
import com.watabou.noosa.Game;
import com.watabou.noosa.PointerArea;
import com.watabou.noosa.Visual;
import com.watabou.utils.PointF;

/**
 * Android FPS test mode.
 *
 * Java is deliberately limited to LibGDX input collection, screen navigation
 * and rasterizing screen-space data. Rust owns the demo arena, fixed-step
 * simulation, camera state, collision, AK mesh/material parsing, viewmodel
 * projection, weapon, enemy AI and damage.
 */
public final class RustFpsScene extends PixelScene {

    private static final int VIEW_COLUMNS = 192;
    private static final float FIELD_OF_VIEW = (float)Math.toRadians(90.0);
    private static final float MAX_VIEW_DISTANCE = 24.0f;
    private static final float MOVE_RADIUS = 58.0f;
    private static final float LOOK_SENSITIVITY = 0.0065f;

    private RustFpsBridge bridge;
    private FpsFrameLayer frameLayer;
    private MoveArea moveArea;
    private LookArea lookArea;
    private FireArea fireArea;
    private StyledButton backButton;
    private StyledButton reloadButton;

    private float moveForward;
    private float moveRight;
    private float lookDeltaX;
    private float lookDeltaY;
    private boolean triggerHeld;
    private boolean reloadPressed;
    private RuntimeException runtimeFailure;

    @Override
    public void create() {
        super.create();

        shapes = new ShapeRenderer();
        batch = new SpriteBatch();
        font = new BitmapFont();
        font.setColor(Color.WHITE);
        screenCamera = new OrthographicCamera();

        try {
            bridge = new RustFpsBridge(VIEW_COLUMNS);
        } catch (RuntimeException error) {
            runtimeFailure = error;
        }

        resize(Gdx.graphics.getWidth(), Gdx.graphics.getHeight());
        if (RustGameModeBridge.currentMode() != RustGameModeBridge.MODE_FPS
                && !RustGameModeBridge.enterFpsMode()) {
            throw new IllegalStateException("Rust refused the FPS mode transition");
        }

        bridge = new RustFpsBridge(VIEW_COLUMNS);

        frameLayer = new FpsFrameLayer();
        frameLayer.camera = Camera.main;
        addToBack(frameLayer);

        float viewWidth = Camera.main.width;
        float viewHeight = Camera.main.height;

        moveArea = new MoveArea(0.0f, viewHeight * 0.22f,
                viewWidth * 0.43f, viewHeight * 0.78f);
        lookArea = new LookArea(viewWidth * 0.43f, 0.0f,
                viewWidth * 0.57f, viewHeight * 0.67f);
        fireArea = new FireArea(viewWidth * 0.77f, viewHeight * 0.67f,
                viewWidth * 0.23f, viewHeight * 0.33f);
        add(moveArea);
        add(lookArea);
        add(fireArea);

        backButton = new StyledButton(Chrome.Type.GREY_BUTTON_TR, "BACK") {
            @Override
            protected void onClick() {
                leaveMode();
            }
        };
        backButton.setRect(5.0f, 5.0f, 43.0f, 17.0f);
        add(backButton);

        reloadButton = new StyledButton(Chrome.Type.GREY_BUTTON_TR, "RELOAD") {
            @Override
            protected void onClick() {
                reloadPressed = true;
            }
        };
        reloadButton.setRect(viewWidth * 0.62f, viewHeight - 25.0f, 54.0f, 17.0f);
        add(reloadButton);
    }

    private void leaveMode() {
        RustGameModeBridge.leaveFpsMode();
        ShatteredPixelDungeon.switchScene(TitleScene.class);
    }

    @Override
    public void update() {
        super.update();
        int screenWidth = Gdx.graphics.getWidth();
        int screenHeight = Gdx.graphics.getHeight();
        if (screenWidth != (int) viewportWidth || screenHeight != (int) viewportHeight) {
            resize(screenWidth, screenHeight);
        }
        if (runtimeFailure != null || bridge == null) {
            return;
        }

        try {
            collectInput();
            float forward = moveForward;
            float right = moveRight;

            if (Gdx.input.isKeyPressed(Input.Keys.W) || Gdx.input.isKeyPressed(Input.Keys.UP)) {
                forward = 1.0f;
            } else if (Gdx.input.isKeyPressed(Input.Keys.S)
                    || Gdx.input.isKeyPressed(Input.Keys.DOWN)) {
                forward = -1.0f;
            }
            if (Gdx.input.isKeyPressed(Input.Keys.D) || Gdx.input.isKeyPressed(Input.Keys.RIGHT)) {
                right = 1.0f;
            } else if (Gdx.input.isKeyPressed(Input.Keys.A)
                    || Gdx.input.isKeyPressed(Input.Keys.LEFT)) {
                right = -1.0f;
            }

            boolean sprint = Gdx.input.isKeyPressed(Input.Keys.SHIFT_LEFT)
                    || Gdx.input.isKeyPressed(Input.Keys.SHIFT_RIGHT);
            boolean fire = triggerHeld || Gdx.input.isKeyPressed(Input.Keys.SPACE);
            boolean reload = reloadPressed || Gdx.input.isKeyJustPressed(Input.Keys.R);
            float frameSeconds = Math.max(0.0f, Game.elapsed);

            bridge.step(frameSeconds, forward, right, lookDeltaX, lookDeltaY,
                    sprint, fire, reload);
            bridge.castColumns(FIELD_OF_VIEW, MAX_VIEW_DISTANCE);

            float movementAmount = Math.min(1.0f, Math.abs(forward) + Math.abs(right));
            bobPhase += frameSeconds * movementAmount * 8.0f;
            lastYawSway = clamp(lookDeltaX * 0.002f, -0.4f, 0.4f);
            float[] state = bridge.state();
            float normalizedRecoil = clamp(state[RustFpsBridge.RECOIL] / 0.30f, 0.0f, 1.0f);
            bridge.renderAk47(viewportWidth, viewportHeight, normalizedRecoil,
                    bobPhase, state[RustFpsBridge.PLAYER_PITCH], lastYawSway);

            lookDeltaX = 0.0f;
            lookDeltaY = 0.0f;
            reloadPressed = false;
        } catch (RuntimeException error) {
            runtimeFailure = error;
        }
    }

    private void collectInput() {
        moveForward = 0.0f;
        moveRight = 0.0f;
        boolean fireDown = false;

        for (int pointer = 0; pointer < MAX_POINTERS; pointer++) {
            boolean down = Gdx.input.isTouched(pointer);
            if (down && !pointerWasDown[pointer]) {
                float x = Gdx.input.getX(pointer);
                float rawY = Gdx.input.getY(pointer);
                float y = viewportHeight - rawY;

                if (y < viewportHeight * 0.28f && x > viewportWidth * 0.82f) {
                    pointerRole[pointer] = TOUCH_FIRE;
                } else if (y < viewportHeight * 0.28f
                        && x > viewportWidth * 0.63f
                        && x <= viewportWidth * 0.82f) {
                    pointerRole[pointer] = TOUCH_RELOAD;
                    reloadPressed = true;
                } else if (x < viewportWidth * 0.43f && y < viewportHeight * 0.76f) {
                    pointerRole[pointer] = TOUCH_MOVE;
                    pointerOriginX[pointer] = x;
                    pointerOriginY[pointer] = y;
                } else {
                    pointerRole[pointer] = TOUCH_LOOK;
                }

                pointerLastX[pointer] = x;
                pointerLastRawY[pointer] = rawY;
            }

            if (down) {
                float x = Gdx.input.getX(pointer);
                float rawY = Gdx.input.getY(pointer);
                float y = viewportHeight - rawY;

                if (pointerRole[pointer] == TOUCH_MOVE) {
                    moveRight = clamp((x - pointerOriginX[pointer]) / TOUCH_STICK_RADIUS,
                            -1.0f, 1.0f);
                    moveForward = clamp((y - pointerOriginY[pointer]) / TOUCH_STICK_RADIUS,
                            -1.0f, 1.0f);
                } else if (pointerRole[pointer] == TOUCH_LOOK) {
                    lookDeltaX += x - pointerLastX[pointer];
                    lookDeltaY += rawY - pointerLastRawY[pointer];
                } else if (pointerRole[pointer] == TOUCH_FIRE) {
                    fireDown = true;
                }

                pointerLastX[pointer] = x;
                pointerLastRawY[pointer] = rawY;
            } else if (pointerWasDown[pointer]) {
                pointerRole[pointer] = TOUCH_NONE;
            }

            pointerWasDown[pointer] = down;
        }

        triggerHeld = fireDown;
    }

    private static float clamp(float value, float min, float max) {
        return Math.max(min, Math.min(max, value));
    }

    @Override
    public synchronized void draw() {
        Gdx.gl.glViewport(0, 0, Gdx.graphics.getWidth(), Gdx.graphics.getHeight());
        Gdx.gl.glClearColor(0.018f, 0.020f, 0.024f, 1.0f);
        Gdx.gl.glClear(GL20.GL_COLOR_BUFFER_BIT | GL20.GL_DEPTH_BUFFER_BIT);
        super.draw();

        if (runtimeFailure != null || bridge == null) {
            drawFailure();
            return;
        }

        drawWorld();
        drawEnemyBillboard();
        drawAk47Viewmodel();
        drawHud();
        drawTouchControls();
    }

    private void drawWorld() {
        float width = viewportWidth;
        float height = viewportHeight;
        float[] state = bridge.state();
        float horizon = height * (0.54f - state[RustFpsBridge.PLAYER_PITCH] * 0.16f);
        float[] rays = bridge.columns();
        float columnWidth = width / bridge.columnCount();

        shapes.setProjectionMatrix(screenCamera.combined);
        shapes.begin(ShapeRenderer.ShapeType.Filled);

        // Dirty concrete ceiling and dark, worn industrial floor.
        shapes.setColor(0.075f, 0.066f, 0.059f, 1.0f);
        shapes.rect(0.0f, horizon, width, height - horizon);
        shapes.setColor(0.028f, 0.030f, 0.034f, 1.0f);
        shapes.rect(0.0f, 0.0f, width, horizon);

        // A few broad floor seams provide depth cues without busy textures.
        shapes.setColor(0.052f, 0.047f, 0.043f, 1.0f);
        for (int line = 1; line <= 5; line++) {
            float y = horizon * line / 6.0f;
            shapes.rect(0.0f, y, width, Math.max(1.0f, height * 0.0012f));
        }

        for (int column = 0; column < bridge.columnCount(); column++) {
            int base = column * RustFpsBridge.RAY_STRIDE;
            float distance = rays[base + RustFpsBridge.RAY_DISTANCE];
            if (distance < 0.0f) {
                continue;
            }

            float correctedDistance = Math.max(0.12f, distance);
            float wallHeight = Math.min(height * 1.65f, height * 0.72f / correctedDistance);
            float shade = clamp(1.0f - correctedDistance / 30.0f, 0.12f, 0.92f);
            float textureU = rays[base + RustFpsBridge.RAY_TEXTURE_U];
            float side = rays[base + RustFpsBridge.RAY_SIDE];
            float joint = ((int) (textureU * 12.0f) % 3 == 0) ? 0.90f : 1.0f;
            float sideShade = side > 0.5f ? 0.76f : 1.0f;
            float red = (0.22f + (1.0f - shade) * 0.10f) * shade * sideShade * joint;
            float green = (0.22f + (1.0f - shade) * 0.09f) * shade * sideShade * joint;
            float blue = (0.21f + (1.0f - shade) * 0.07f) * shade * sideShade * joint;
            float x = column * columnWidth;

            shapes.setColor(red, green, blue, 1.0f);
            shapes.rect(x, horizon - wallHeight * 0.5f, columnWidth + 1.0f, wallHeight);

            // Sparse horizontal panel seams, shaded by the same wall distance.
            shapes.setColor(red * 0.62f, green * 0.61f, blue * 0.58f, 1.0f);
            shapes.rect(x, horizon - wallHeight * 0.13f, columnWidth + 1.0f,
                    Math.max(1.0f, wallHeight * 0.008f));
        }
        shapes.end();
    }

    private void drawEnemyBillboard() {
        float[] state = bridge.state();
        if (state[RustFpsBridge.ENEMY_ALIVE] < 0.5f) {
            return;
        }

        float dx = state[RustFpsBridge.ENEMY_X] - state[RustFpsBridge.PLAYER_X];
        float dy = state[RustFpsBridge.ENEMY_Y] - state[RustFpsBridge.PLAYER_Y];
        float distance = (float) Math.sqrt(dx * dx + dy * dy);
        if (distance < 0.1f) {
            return;
        }

        float angle = (float) Math.atan2(dx, dy) - state[RustFpsBridge.PLAYER_YAW];
        angle = (float) Math.atan2(Math.sin(angle), Math.cos(angle));
        if (Math.abs(angle) >= FIELD_OF_VIEW * 0.5f) {
            return;
        }

        int column = clampToColumn((int) ((angle / FIELD_OF_VIEW + 0.5f) * bridge.columnCount()));
        float wallDistance = bridge.columns()[column * RustFpsBridge.RAY_STRIDE];
        if (wallDistance >= 0.0f && distance >= wallDistance) {
            return;
        }

        float enemyHeight = Math.min(viewportHeight * 0.72f, viewportHeight * 0.52f / distance);
        float enemyWidth = enemyHeight * 0.42f;
        float centerX = viewportWidth * (0.5f
                + (float) Math.tan(angle) / (float) Math.tan(FIELD_OF_VIEW * 0.5f) * 0.5f);
        float bottom = viewportHeight * 0.52f - enemyHeight * 0.5f;

        shapes.begin(ShapeRenderer.ShapeType.Filled);
        shapes.setColor(0.030f, 0.027f, 0.025f, 1.0f);
        shapes.rect(centerX - enemyWidth * 0.30f, bottom, enemyWidth * 0.60f,
                enemyHeight * 0.68f);
        shapes.setColor(0.16f, 0.12f, 0.10f, 1.0f);
        shapes.circle(centerX, bottom + enemyHeight * 0.79f, enemyWidth * 0.28f, 12);
        shapes.setColor(0.64f, 0.055f, 0.04f, 1.0f);
        shapes.rect(centerX - enemyWidth * 0.10f, bottom + enemyHeight * 0.79f,
                enemyWidth * 0.20f, Math.max(2.0f, enemyHeight * 0.025f));
        shapes.end();
    }

    private int clampToColumn(int value) {
        return Math.max(0, Math.min(bridge.columnCount() - 1, value));
    }

    /**
     * Rasterizes a real low-poly OBJ mesh. Rust parses its OBJ/MTL data,
     * applies per-triangle flat shading, perspective depth, sway and recoil.
     */
    private void drawAk47Viewmodel() {
        float[] triangles = bridge.ak47Triangles();
        shapes.begin(ShapeRenderer.ShapeType.Filled);
        for (int base = 0; base < triangles.length; base += RustFpsBridge.VIEWMODEL_FLOATS_PER_TRIANGLE) {
            shapes.setColor(triangles[base + 6], triangles[base + 7],
                    triangles[base + 8], 1.0f);
            shapes.triangle(
                    triangles[base], triangles[base + 1],
                    triangles[base + 2], triangles[base + 3],
                    triangles[base + 4], triangles[base + 5]
            );
        }
        shapes.end();
    }

    private void drawHud() {
        float[] state = bridge.state();
        batch.setProjectionMatrix(screenCamera.combined);
        batch.begin();
        font.setColor(Color.WHITE);
        font.draw(batch, "HP " + (int) state[RustFpsBridge.PLAYER_HP],
                18.0f, viewportHeight - 22.0f);
        font.draw(batch, "AK  " + (int) state[RustFpsBridge.MAGAZINE]
                        + " / " + (int) state[RustFpsBridge.RESERVE_AMMO],
                18.0f, viewportHeight - 48.0f);
        font.draw(batch, "RUST FPS TEST ARENA",
                18.0f, viewportHeight - 74.0f);

        if (state[RustFpsBridge.RELOADING] > 0.5f) {
            font.draw(batch, "RELOADING",
                    viewportWidth * 0.5f - 42.0f, viewportHeight * 0.31f);
        }
        if (state[RustFpsBridge.SHOT_FIRED] > 0.5f) {
            font.setColor(0.85f, 0.12f, 0.08f, 1.0f);
            font.draw(batch, "HIT",
                    viewportWidth * 0.5f + 18.0f, viewportHeight * 0.57f);
        }
        if (state[RustFpsBridge.PLAYER_ALIVE] < 0.5f) {
            font.setColor(0.92f, 0.18f, 0.12f, 1.0f);
            font.draw(batch, "YOU DIED - RETURN TO MENU",
                    viewportWidth * 0.5f - 110.0f, viewportHeight * 0.44f);
        }
        batch.end();

        shapes.begin(ShapeRenderer.ShapeType.Line);
        shapes.setColor(0.88f, 0.86f, 0.78f, 0.92f);
        float cx = viewportWidth * 0.5f;
        float cy = viewportHeight * 0.54f;
        shapes.line(cx - 9.0f, cy, cx - 3.0f, cy);
        shapes.line(cx + 3.0f, cy, cx + 9.0f, cy);
        shapes.line(cx, cy - 9.0f, cx, cy - 3.0f);
        shapes.line(cx, cy + 3.0f, cx, cy + 9.0f);
        shapes.end();
    }

    private void drawTouchControls() {
        Gdx.gl.glEnable(GL20.GL_BLEND);
        Gdx.gl.glBlendFunc(GL20.GL_SRC_ALPHA, GL20.GL_ONE_MINUS_SRC_ALPHA);
        shapes.begin(ShapeRenderer.ShapeType.Filled);
        shapes.setColor(0.62f, 0.65f, 0.66f, 0.10f);
        shapes.circle(viewportWidth * 0.18f, viewportHeight * 0.19f, 60.0f, 24);
        shapes.setColor(0.82f, 0.83f, 0.80f, 0.28f);
        shapes.circle(viewportWidth * 0.18f + moveRight * 34.0f,
                viewportHeight * 0.19f + moveForward * 34.0f, 22.0f, 20);
        shapes.setColor(0.62f, 0.65f, 0.66f, 0.22f);
        shapes.circle(viewportWidth * 0.89f, viewportHeight * 0.17f, 48.0f, 24);
        shapes.circle(viewportWidth * 0.72f, viewportHeight * 0.17f, 35.0f, 24);
        shapes.end();

        batch.begin();
        font.setColor(Color.WHITE);
        font.draw(batch, "FIRE", viewportWidth * 0.89f - 16.0f,
                viewportHeight * 0.18f + 5.0f);
        font.draw(batch, "R", viewportWidth * 0.72f - 4.0f,
                viewportHeight * 0.18f + 5.0f);
        batch.end();
        Gdx.gl.glDisable(GL20.GL_BLEND);
    }

    private void drawFailure() {
        if (batch == null || font == null) {
            return;
        }
        batch.setProjectionMatrix(screenCamera.combined);
        batch.begin();
        font.setColor(0.95f, 0.88f, 0.82f, 1.0f);
        font.draw(batch, "Rust FPS unavailable",
                24.0f, viewportHeight * 0.55f);
        font.setColor(0.80f, 0.65f, 0.60f, 1.0f);
        String message = runtimeFailure == null ? "Unknown error" : runtimeFailure.getMessage();
        font.draw(batch, message == null ? "Native runtime error" : message,
                24.0f, viewportHeight * 0.49f);
        batch.end();
    }

    /**
     * Refresh the screen-space projection when the device rotates or the
     * Android surface changes size. Scene itself has no resize callback.
     */
    private void resize(int width, int height) {
        viewportWidth = Math.max(1, width);
        viewportHeight = Math.max(1, height);
        if (screenCamera != null) {
            screenCamera.setToOrtho(false, viewportWidth, viewportHeight);
            screenCamera.update();
        }
    }

    @Override
    public void onPause() {
        super.onPause();
        if (bridge != null) {
            bridge.resetClock();
        }
    }

    @Override
    public void onResume() {
        super.onResume();
        if (bridge != null) {
            bridge.resetClock();
        }
    }

    @Override
    protected void onBackPressed() {
        ShatteredPixelDungeon.switchNoFade(TitleScene.class);
        if (bridge == null || runtimeFailure != null) {
            return;
        }

        float forward = moveForward;
        float right = moveRight;
        if (Gdx.input.isKeyPressed(Input.Keys.W) || Gdx.input.isKeyPressed(Input.Keys.UP)) {
            forward = 1.0f;
        } else if (Gdx.input.isKeyPressed(Input.Keys.S)
                || Gdx.input.isKeyPressed(Input.Keys.DOWN)) {
            forward = -1.0f;
        }
        if (Gdx.input.isKeyPressed(Input.Keys.D) || Gdx.input.isKeyPressed(Input.Keys.RIGHT)) {
            right = 1.0f;
        } else if (Gdx.input.isKeyPressed(Input.Keys.A)
                || Gdx.input.isKeyPressed(Input.Keys.LEFT)) {
            right = -1.0f;
        }

        boolean sprint = Gdx.input.isKeyPressed(Input.Keys.SHIFT_LEFT)
                || Gdx.input.isKeyPressed(Input.Keys.SHIFT_RIGHT);
        boolean fire = triggerHeld || Gdx.input.isKeyPressed(Input.Keys.SPACE);
        boolean reload = reloadPressed || Gdx.input.isKeyJustPressed(Input.Keys.R);

        try {
            bridge.step(Game.elapsed, forward, right,
                    lookDeltaX, lookDeltaY, sprint, fire, reload);
            bridge.castColumns(FIELD_OF_VIEW, MAX_VIEW_DISTANCE);
            float[] state = bridge.state();
            bridge.renderAk47(
                    Gdx.graphics.getWidth(),
                    Gdx.graphics.getHeight(),
                    state[RustFpsBridge.RECOIL],
                    state[RustFpsBridge.BOB_PHASE],
                    state[RustFpsBridge.PLAYER_PITCH],
                    state[RustFpsBridge.PLAYER_YAW]);
        } catch (RuntimeException error) {
            runtimeFailure = error;
        }

        lookDeltaX = 0.0f;
        lookDeltaY = 0.0f;
        reloadPressed = false;
    }

    private final class MoveArea extends PointerArea {
        private float originX;
        private float originY;

        MoveArea(float x, float y, float width, float height) {
            super(x, y, width, height);
            blockLevel = NEVER_BLOCK;
        }

        @Override
        protected void onPointerDown(PointerEvent event) {
            originX = event.current.x;
            originY = event.current.y;
            moveForward = 0.0f;
            moveRight = 0.0f;
        }

        @Override
        protected void onDrag(PointerEvent event) {
            moveRight = clamp((event.current.x - originX) / MOVE_RADIUS, -1.0f, 1.0f);
            moveForward = clamp((originY - event.current.y) / MOVE_RADIUS, -1.0f, 1.0f);
        }

        @Override
        protected void onPointerUp(PointerEvent event) {
            moveForward = 0.0f;
            moveRight = 0.0f;
        }
    }

    private final class LookArea extends PointerArea {
        private float lastX;
        private float lastY;

        LookArea(float x, float y, float width, float height) {
            super(x, y, width, height);
            blockLevel = NEVER_BLOCK;
        }

        @Override
        protected void onPointerDown(PointerEvent event) {
            lastX = event.current.x;
            lastY = event.current.y;
        }

        @Override
        protected void onDrag(PointerEvent event) {
            float dx = event.current.x - lastX;
            float dy = event.current.y - lastY;
            lookDeltaX += dx * LOOK_SENSITIVITY;
            lookDeltaY -= dy * LOOK_SENSITIVITY * 0.72f;
            lastX = event.current.x;
            lastY = event.current.y;
        }
    }

    private final class FireArea extends PointerArea {
        FireArea(float x, float y, float width, float height) {
            super(x, y, width, height);
            blockLevel = ALWAYS_BLOCK;
        }

        @Override
        protected void onPointerDown(PointerEvent event) {
            triggerHeld = true;
        }

        @Override
        protected void onPointerUp(PointerEvent event) {
            triggerHeld = false;
        }
    }

    private final class FpsFrameLayer extends Visual {
        private final ShapeRenderer shapes = new ShapeRenderer();
        private final SpriteBatch batch = new SpriteBatch();
        private final BitmapFont font = new BitmapFont();
        private final OrthographicCamera renderCamera = new OrthographicCamera();

        FpsFrameLayer() {
            super(0.0f, 0.0f, Camera.main.width, Camera.main.height);
        }

        @Override
        public void draw() {
            if (bridge == null) {
                return;
            }

            float width = Gdx.graphics.getWidth();
            float height = Gdx.graphics.getHeight();
            renderCamera.setToOrtho(false, width, height);
            shapes.setProjectionMatrix(renderCamera.combined);
            batch.setProjectionMatrix(renderCamera.combined);

            Gdx.gl.glClearColor(0.025f, 0.026f, 0.028f, 1.0f);
            Gdx.gl.glClear(GL20.GL_COLOR_BUFFER_BIT | GL20.GL_DEPTH_BUFFER_BIT);

            if (runtimeFailure != null) {
                drawFailure(width, height);
                return;
            }

            shapes.begin(ShapeRenderer.ShapeType.Filled);
            drawRoom(width, height);
            drawEnemy(width, height);
            drawWeapon();
            drawMuzzleFlash(width, height);
            drawCrosshair(width, height);
            drawTouchHints(width, height);
            drawVignette(width, height);
            shapes.end();

            drawHud(width, height);
        }

        private void drawRoom(float width, float height) {
            float pitch = bridge.state()[RustFpsBridge.PLAYER_PITCH];
            float horizon = height * (0.54f - pitch * 0.10f);

            shapes.setColor(0.045f, 0.046f, 0.050f, 1.0f);
            shapes.rect(0.0f, horizon, width, height - horizon);
            shapes.setColor(0.075f, 0.067f, 0.056f, 1.0f);
            shapes.rect(0.0f, 0.0f, width, horizon);

            // Low-contrast floor seams and ceiling ribs create a restrained,
            // dirty industrial room rather than a bright arcade corridor.
            for (int i = 1; i <= 8; i++) {
                float y = horizon * (i / 9.0f);
                float alpha = 0.025f + i * 0.003f;
                shapes.setColor(0.28f, 0.25f, 0.20f, alpha);
                shapes.rect(0.0f, y, width, Math.max(1.0f, height * 0.0012f));
            }

            float[] rays = bridge.columns();
            int columns = bridge.columnCount();
            float columnWidth = width / columns;
            for (int column = 0; column < columns; column++) {
                int base = column * RustFpsBridge.RAY_STRIDE;
                float distance = rays[base + RustFpsBridge.RAY_DISTANCE];
                if (distance < 0.0f) {
                    continue;
                }

                float corrected = Math.max(0.14f, distance);
                float wallHeight = Math.min(height * 1.8f, height * 0.76f / corrected);
                float shade = clamp(1.0f - corrected / 24.0f, 0.10f, 0.90f);
                float side = rays[base + RustFpsBridge.RAY_SIDE];
                float textureU = rays[base + RustFpsBridge.RAY_TEXTURE_U];
                float mortar = ((int)(textureU * 10.0f) % 4 == 0) ? 0.76f : 1.0f;
                float sideShade = side > 0.5f ? 0.72f : 1.0f;
                float red = (0.18f + shade * 0.10f) * shade * sideShade * mortar;
                float green = (0.17f + shade * 0.09f) * shade * sideShade * mortar;
                float blue = (0.15f + shade * 0.08f) * shade * sideShade * mortar;
                float left = column * columnWidth;
                float bottom = horizon - wallHeight * 0.5f;

                shapes.setColor(red, green, blue, 1.0f);
                shapes.rect(left, bottom, columnWidth + 1.0f, wallHeight);

                if (((int)(textureU * 18.0f) % 5) == 0) {
                    shapes.setColor(0.018f, 0.020f, 0.021f, 0.52f);
                    shapes.rect(left, bottom, Math.max(1.0f, columnWidth * 0.20f), wallHeight);
                }
            }
        }

        private void drawEnemy(float width, float height) {
            float[] state = bridge.state();
            if (state[RustFpsBridge.ENEMY_ALIVE] < 0.5f) {
                return;
            }

            float dx = state[RustFpsBridge.ENEMY_X] - state[RustFpsBridge.PLAYER_X];
            float dy = state[RustFpsBridge.ENEMY_Y] - state[RustFpsBridge.PLAYER_Y];
            float distance = (float)Math.sqrt(dx * dx + dy * dy);
            if (distance < 0.10f) {
                return;
            }

            float angle = (float)Math.atan2(dx, dy) - state[RustFpsBridge.PLAYER_YAW];
            angle = (float)Math.atan2(Math.sin(angle), Math.cos(angle));
            if (Math.abs(angle) >= FIELD_OF_VIEW * 0.5f) {
                return;
            }

            int column = clampToColumn((int)((angle / FIELD_OF_VIEW + 0.5f) * bridge.columnCount()));
            float wallDistance = bridge.columns()[column * RustFpsBridge.RAY_STRIDE];
            if (wallDistance >= 0.0f && distance >= wallDistance) {
                return;
            }

            float enemyHeight = Math.min(height * 0.70f, height * 0.58f / distance);
            float enemyWidth = enemyHeight * 0.40f;
            float centerX = width * (0.5f
                    + (float)Math.tan(angle) / (float)Math.tan(FIELD_OF_VIEW * 0.5f) * 0.5f);
            float bottom = height * 0.51f - enemyHeight * 0.5f;

            shapes.setColor(0.035f, 0.033f, 0.030f, 1.0f);
            shapes.rect(centerX - enemyWidth * 0.28f, bottom, enemyWidth * 0.56f, enemyHeight * 0.68f);
            shapes.triangle(centerX - enemyWidth * 0.28f, bottom + enemyHeight * 0.68f,
                    centerX + enemyWidth * 0.28f, bottom + enemyHeight * 0.68f,
                    centerX, bottom + enemyHeight);
            shapes.setColor(0.20f, 0.16f, 0.12f, 1.0f);
            shapes.circle(centerX, bottom + enemyHeight * 0.82f, enemyWidth * 0.22f, 8);
            shapes.setColor(0.52f, 0.07f, 0.035f, 1.0f);
            shapes.rect(centerX - enemyWidth * 0.09f, bottom + enemyHeight * 0.82f,
                    enemyWidth * 0.18f, Math.max(2.0f, enemyHeight * 0.018f));
        }

        private void drawWeapon() {
            float[] triangles = bridge.ak47Triangles();
            for (int i = 0; i + 8 < triangles.length; i += 9) {
                shapes.setColor(triangles[i + 6], triangles[i + 7], triangles[i + 8], 1.0f);
                shapes.triangle(
                        triangles[i], triangles[i + 1],
                        triangles[i + 2], triangles[i + 3],
                        triangles[i + 4], triangles[i + 5]);
            }
        }

        private void drawMuzzleFlash(float width, float height) {
            if (bridge.state()[RustFpsBridge.SHOT_FIRED] < 0.5f) {
                return;
            }
            shapes.setColor(0.95f, 0.61f, 0.22f, 0.86f);
            float x = width * 0.92f;
            float y = height * 0.34f;
            shapes.triangle(x, y, x + width * 0.035f, y + height * 0.06f,
                    x - width * 0.01f, y + height * 0.08f);
            shapes.setColor(0.95f, 0.83f, 0.52f, 0.72f);
            shapes.circle(x, y + height * 0.035f, height * 0.012f, 7);
        }

        private void drawCrosshair(float width, float height) {
            shapes.setColor(0.83f, 0.80f, 0.70f, 0.88f);
            float x = width * 0.5f;
            float y = height * 0.54f;
            float gap = Math.max(3.0f, width * 0.004f);
            float arm = Math.max(7.0f, width * 0.009f);
            shapes.rect(x - gap - arm, y, arm, 1.7f);
            shapes.rect(x + gap, y, arm, 1.7f);
            shapes.rect(x, y - gap - arm, 1.7f, arm);
            shapes.rect(x, y + gap, 1.7f, arm);
        }

        private void drawTouchHints(float width, float height) {
            shapes.setColor(0.65f, 0.65f, 0.60f, 0.13f);
            shapes.circle(width * 0.15f, height * 0.18f, height * 0.070f, 24);
            shapes.setColor(0.80f, 0.79f, 0.72f, 0.30f);
            shapes.circle(width * 0.15f + moveRight * width * 0.035f,
                    height * 0.18f + moveForward * height * 0.035f,
                    height * 0.024f, 16);
            shapes.setColor(0.58f, 0.58f, 0.52f, 0.24f);
            shapes.circle(width * 0.88f, height * 0.16f, height * 0.052f, 24);
        }

        private void drawVignette(float width, float height) {
            shapes.setColor(0.0f, 0.0f, 0.0f, 0.11f);
            shapes.rect(0.0f, 0.0f, width, height * 0.035f);
            shapes.rect(0.0f, height * 0.965f, width, height * 0.035f);
            shapes.rect(0.0f, 0.0f, width * 0.022f, height);
            shapes.rect(width * 0.978f, 0.0f, width * 0.022f, height);
        }

        private void drawHud(float width, float height) {
            float[] state = bridge.state();
            batch.begin();
            font.setColor(new Color(0.83f, 0.82f, 0.76f, 1.0f));
            font.draw(batch, "HP  " + (int)state[RustFpsBridge.PLAYER_HP], 18.0f, height - 26.0f);
            font.draw(batch, "AK  " + (int)state[RustFpsBridge.MAGAZINE]
                    + " / " + (int)state[RustFpsBridge.RESERVE_AMMO], 18.0f, height - 52.0f);
            font.setColor(new Color(0.50f, 0.50f, 0.46f, 1.0f));
            font.draw(batch, "RUST FPS TEST ARENA", 18.0f, height - 78.0f);
            if (state[RustFpsBridge.RELOADING] > 0.5f) {
                font.draw(batch, "RELOADING", width * 0.47f, height * 0.34f);
            }
            if (state[RustFpsBridge.PLAYER_ALIVE] < 0.5f) {
                font.setColor(Color.WHITE);
                font.draw(batch, "YOU DIED  -  BACK TO MENU", width * 0.35f, height * 0.48f);
            }
            batch.end();
        }

        private void drawFailure(float width, float height) {
            Gdx.gl.glClearColor(0.075f, 0.018f, 0.018f, 1.0f);
            Gdx.gl.glClear(GL20.GL_COLOR_BUFFER_BIT);
            batch.begin();
            font.setColor(Color.WHITE);
            font.draw(batch, "RUST FPS ERROR: " + runtimeFailure.getMessage(),
                    width * 0.06f, height * 0.5f);
            batch.end();
        }

        private int clampToColumn(int value) {
            return Math.max(0, Math.min(bridge.columnCount() - 1, value));
        }

        @Override
        public void destroy() {
            font.dispose();
            batch.dispose();
            shapes.dispose();
            super.destroy();
        }
    }

    private static float clamp(float value, float min, float max) {
        return Math.max(min, Math.min(max, value));
    }

    @Override
    public void destroy() {
        if (bridge != null) {
            bridge.close();
            bridge = null;
        }
        if (font != null) {
            font.dispose();
            font = null;
        }
        if (batch != null) {
            batch.dispose();
            batch = null;
        }
        if (shapes != null) {
            shapes.dispose();
            shapes = null;
        }
        RustGameModeBridge.leaveFpsMode();
        super.destroy();
    }
}
