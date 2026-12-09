package com.shatteredpixel.shatteredpixeldungeon.android;

import com.badlogic.gdx.ApplicationAdapter;
import com.badlogic.gdx.Gdx;
import com.badlogic.gdx.Input;
import com.badlogic.gdx.InputAdapter;
import com.badlogic.gdx.graphics.Color;
import com.badlogic.gdx.graphics.GL20;
import com.badlogic.gdx.graphics.OrthographicCamera;
import com.badlogic.gdx.graphics.g2d.BitmapFont;
import com.badlogic.gdx.graphics.g2d.SpriteBatch;
import com.badlogic.gdx.graphics.glutils.ShapeRenderer;

/**
 * First playable Android FPS shell.
 *
 * This class owns presentation and platform input only. All authoritative
 * movement, collision, weapon timing, hitscan, enemy AI and health updates are
 * advanced by the Rust runtime through one coarse JNI call per rendered frame.
 */
public final class RustFpsGame extends ApplicationAdapter {

    private static final int MAP_WIDTH = 12;
    private static final int MAP_HEIGHT = 12;
    private static final int VIEW_COLUMNS = 240;
    private static final float FIELD_OF_VIEW = (float)Math.toRadians(90.0);
    private static final float MAX_VIEW_DISTANCE = 24.0f;
    private static final float TOUCH_STICK_RADIUS = 92.0f;

    private final boolean[] solid = createTestMap();
    private RustFpsBridge bridge;
    private ShapeRenderer shapes;
    private SpriteBatch batch;
    private BitmapFont font;
    private OrthographicCamera camera;

    private int movePointer = -1;
    private int lookPointer = -1;
    private int firePointer = -1;
    private float moveOriginX;
    private float moveOriginY;
    private float moveForward;
    private float moveRight;
    private float lookDeltaX;
    private float lookDeltaY;
    private float lookLastX;
    private float lookLastY;
    private boolean triggerHeld;
    private boolean reloadPressed;

    private float viewportWidth = 1.0f;
    private float viewportHeight = 1.0f;
    private RuntimeException runtimeFailure;

    @Override
    public void create() {
        shapes = new ShapeRenderer();
        batch = new SpriteBatch();
        font = new BitmapFont();
        font.setColor(Color.WHITE);
        camera = new OrthographicCamera();

        bridge = new RustFpsBridge(
                MAP_WIDTH,
                MAP_HEIGHT,
                solid,
                2.5f,
                2.5f,
                0.0f,
                2.5f,
                7.5f,
                100,
                60,
                VIEW_COLUMNS
        );

        Gdx.input.setInputProcessor(new InputAdapter() {
            @Override
            public boolean touchDown(int screenX, int screenY, int pointer, int button) {
                float x = screenX;
                float y = viewportHeight - screenY;
                if (y < viewportHeight * 0.28f && x > viewportWidth * 0.82f) {
                    firePointer = pointer;
                    triggerHeld = true;
                } else if (y < viewportHeight * 0.28f
                        && x > viewportWidth * 0.63f
                        && x <= viewportWidth * 0.82f) {
                    reloadPressed = true;
                } else if (x < viewportWidth * 0.43f && y < viewportHeight * 0.76f) {
                    movePointer = pointer;
                    moveOriginX = x;
                    moveOriginY = y;
                    updateMovementStick(x, y);
                } else if (y > viewportHeight * 0.25f) {
                    lookPointer = pointer;
                    lookLastX = screenX;
                    lookLastY = screenY;
                }
                return true;
            }

            @Override
            public boolean touchDragged(int screenX, int screenY, int pointer) {
                float x = screenX;
                float y = viewportHeight - screenY;
                if (pointer == movePointer) {
                    updateMovementStick(x, y);
                } else if (pointer == lookPointer) {
                    lookDeltaX += x - lookLastX;
                    lookDeltaY += screenY - lookLastY;
                    lookLastX = x;
                    lookLastY = screenY;
                }
                return true;
            }

            @Override
            public boolean touchUp(int screenX, int screenY, int pointer, int button) {
                if (pointer == movePointer) {
                    movePointer = -1;
                    moveForward = 0.0f;
                    moveRight = 0.0f;
                }
                if (pointer == lookPointer) {
                    lookPointer = -1;
                }
                if (pointer == firePointer) {
                    firePointer = -1;
                    triggerHeld = false;
                }
                return true;
            }
        });

        resize(Gdx.graphics.getWidth(), Gdx.graphics.getHeight());
    }

    private static boolean[] createTestMap() {
        boolean[] map = new boolean[MAP_WIDTH * MAP_HEIGHT];
        for (int y = 0; y < MAP_HEIGHT; y++) {
            for (int x = 0; x < MAP_WIDTH; x++) {
                map[y * MAP_WIDTH + x] = x == 0 || y == 0
                        || x == MAP_WIDTH - 1 || y == MAP_HEIGHT - 1;
            }
        }
        // A short industrial divider leaves a clear approach to the first enemy.
        for (int y = 4; y <= 8; y++) {
            if (y != 7) {
                map[y * MAP_WIDTH + 6] = true;
            }
        }
        return map;
    }

    private void updateMovementStick(float x, float y) {
        moveRight = clamp((x - moveOriginX) / TOUCH_STICK_RADIUS, -1.0f, 1.0f);
        moveForward = clamp((y - moveOriginY) / TOUCH_STICK_RADIUS, -1.0f, 1.0f);
    }

    private static float clamp(float value, float min, float max) {
        return Math.max(min, Math.min(max, value));
    }

    @Override
    public void render() {
        if (runtimeFailure != null) {
            renderFailure();
            return;
        }

        float delta = Gdx.graphics.getDeltaTime();
        float forward = moveForward;
        float right = moveRight;
        if (Gdx.input.isKeyPressed(Input.Keys.W) || Gdx.input.isKeyPressed(Input.Keys.UP)) {
            forward = 1.0f;
        } else if (Gdx.input.isKeyPressed(Input.Keys.S) || Gdx.input.isKeyPressed(Input.Keys.DOWN)) {
            forward = -1.0f;
        }
        if (Gdx.input.isKeyPressed(Input.Keys.D) || Gdx.input.isKeyPressed(Input.Keys.RIGHT)) {
            right = 1.0f;
        } else if (Gdx.input.isKeyPressed(Input.Keys.A) || Gdx.input.isKeyPressed(Input.Keys.LEFT)) {
            right = -1.0f;
        }

        boolean sprint = Gdx.input.isKeyPressed(Input.Keys.SHIFT_LEFT)
                || Gdx.input.isKeyPressed(Input.Keys.SHIFT_RIGHT);
        boolean fire = triggerHeld || Gdx.input.isKeyPressed(Input.Keys.SPACE);
        boolean reload = reloadPressed || Gdx.input.isKeyJustPressed(Input.Keys.R);

        try {
            bridge.step(delta, forward, right, lookDeltaX, lookDeltaY, sprint, fire, reload);
            bridge.castColumns(FIELD_OF_VIEW, MAX_VIEW_DISTANCE);
        } catch (RuntimeException error) {
            runtimeFailure = error;
            renderFailure();
            return;
        }

        lookDeltaX = 0.0f;
        lookDeltaY = 0.0f;
        reloadPressed = false;

        Gdx.gl.glClearColor(0.025f, 0.027f, 0.032f, 1.0f);
        Gdx.gl.glClear(GL20.GL_COLOR_BUFFER_BIT | GL20.GL_DEPTH_BUFFER_BIT);
        drawWorld();
        drawEnemyBillboard();
        drawWeaponViewmodel();
        drawHud();
        drawTouchControls();
    }

    private void drawWorld() {
        float width = viewportWidth;
        float height = viewportHeight;
        float horizon = height * (0.54f - bridge.state()[RustFpsBridge.PLAYER_PITCH] * 0.16f);
        float[] rays = bridge.columns();
        int columns = bridge.columnCount();
        float columnWidth = width / columns;

        shapes.setProjectionMatrix(camera.combined);
        shapes.begin(ShapeRenderer.ShapeType.Filled);
        shapes.setColor(0.035f, 0.039f, 0.047f, 1.0f);
        shapes.rect(0.0f, horizon, width, height - horizon);
        shapes.setColor(0.075f, 0.068f, 0.061f, 1.0f);
        shapes.rect(0.0f, 0.0f, width, horizon);

        for (int column = 0; column < columns; column++) {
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
            float mortar = ((int)(textureU * 12.0f) % 3 == 0) ? 0.92f : 1.0f;
            float verticalShade = side > 0.5f ? 0.78f : 1.0f;
            float red = (0.22f + (1.0f - shade) * 0.12f) * shade * verticalShade * mortar;
            float green = (0.23f + (1.0f - shade) * 0.10f) * shade * verticalShade * mortar;
            float blue = (0.24f + (1.0f - shade) * 0.08f) * shade * verticalShade * mortar;
            float x = column * columnWidth;
            shapes.setColor(red, green, blue, 1.0f);
            shapes.rect(x, horizon - wallHeight * 0.5f, columnWidth + 1.0f, wallHeight);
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
        float distance = (float)Math.sqrt(dx * dx + dy * dy);
        if (distance < 0.1f) {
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

        float enemyHeight = Math.min(viewportHeight * 0.72f, viewportHeight * 0.52f / distance);
        float enemyWidth = enemyHeight * 0.42f;
        float centerX = viewportWidth * (0.5f + (float)Math.tan(angle) / (float)Math.tan(FIELD_OF_VIEW * 0.5f) * 0.5f);
        float bottom = viewportHeight * 0.52f - enemyHeight * 0.5f;

        shapes.begin(ShapeRenderer.ShapeType.Filled);
        shapes.setColor(0.055f, 0.045f, 0.042f, 1.0f);
        shapes.rect(centerX - enemyWidth * 0.30f, bottom, enemyWidth * 0.60f, enemyHeight * 0.68f);
        shapes.setColor(0.19f, 0.12f, 0.10f, 1.0f);
        shapes.circle(centerX, bottom + enemyHeight * 0.79f, enemyWidth * 0.28f, 12);
        shapes.setColor(0.72f, 0.08f, 0.055f, 1.0f);
        shapes.rect(centerX - enemyWidth * 0.10f, bottom + enemyHeight * 0.79f,
                enemyWidth * 0.20f, Math.max(2.0f, enemyHeight * 0.025f));
        shapes.end();
    }

    private int clampToColumn(int value) {
        return Math.max(0, Math.min(bridge.columnCount() - 1, value));
    }

    private void drawWeaponViewmodel() {
        float w = viewportWidth;
        float h = viewportHeight;
        float baseX = w * 0.68f;
        float baseY = h * 0.055f;
        float recoil = bridge.state()[RustFpsBridge.RECOIL];
        float shift = Math.min(h * 0.035f, Math.max(0.0f, recoil) * h * 0.01f);

        shapes.begin(ShapeRenderer.ShapeType.Filled);
        shapes.setColor(0.035f, 0.038f, 0.04f, 1.0f);
        shapes.rect(baseX, baseY - shift, w * 0.27f, h * 0.095f);
        shapes.setColor(0.16f, 0.17f, 0.16f, 1.0f);
        shapes.rect(baseX + w * 0.035f, baseY + h * 0.055f - shift, w * 0.20f, h * 0.055f);
        shapes.setColor(0.075f, 0.08f, 0.075f, 1.0f);
        shapes.rect(baseX + w * 0.12f, baseY + h * 0.11f - shift, w * 0.19f, h * 0.022f);
        shapes.rect(baseX + w * 0.025f, baseY - h * 0.055f - shift, w * 0.075f, h * 0.12f);
        shapes.setColor(0.31f, 0.25f, 0.17f, 1.0f);
        shapes.rect(baseX + w * 0.08f, baseY + h * 0.02f - shift, w * 0.035f, h * 0.07f);
        shapes.end();
    }

    private void drawHud() {
        float[] state = bridge.state();
        batch.setProjectionMatrix(camera.combined);
        batch.begin();
        font.setColor(Color.WHITE);
        font.draw(batch, "HP " + (int)state[RustFpsBridge.PLAYER_HP],
                18.0f, viewportHeight - 22.0f);
        font.draw(batch, "AMMO " + (int)state[RustFpsBridge.MAGAZINE]
                        + " / " + (int)state[RustFpsBridge.RESERVE_AMMO],
                18.0f, viewportHeight - 48.0f);
        font.draw(batch, "RUST FPS  |  120 Hz simulation",
                18.0f, viewportHeight - 74.0f);
        if (state[RustFpsBridge.RELOADING] > 0.5f) {
            font.draw(batch, "RELOADING", viewportWidth * 0.5f - 42.0f, viewportHeight * 0.31f);
        }
        if (state[RustFpsBridge.SHOT_FIRED] > 0.5f) {
            font.draw(batch, "HIT", viewportWidth * 0.5f + 18.0f, viewportHeight * 0.57f);
        }
        if (state[RustFpsBridge.PLAYER_ALIVE] < 0.5f) {
            font.draw(batch, "YOU DIED  -  RESTART REQUIRED",
                    viewportWidth * 0.5f - 120.0f, viewportHeight * 0.44f);
        }
        batch.end();

        shapes.begin(ShapeRenderer.ShapeType.Line);
        shapes.setColor(0.90f, 0.88f, 0.80f, 0.9f);
        float cx = viewportWidth * 0.5f;
        float cy = viewportHeight * 0.54f;
        shapes.line(cx - 9.0f, cy, cx - 3.0f, cy);
        shapes.line(cx + 3.0f, cy, cx + 9.0f, cy);
        shapes.line(cx, cy - 9.0f, cx, cy - 3.0f);
        shapes.line(cx, cy + 3.0f, cx, cy + 9.0f);
        shapes.end();
    }

    private void drawTouchControls() {
        shapes.begin(ShapeRenderer.ShapeType.Filled);
        shapes.setColor(0.65f, 0.68f, 0.68f, 0.12f);
        shapes.circle(viewportWidth * 0.18f, viewportHeight * 0.19f, 60.0f, 24);
        shapes.setColor(0.85f, 0.86f, 0.82f, 0.30f);
        shapes.circle(viewportWidth * 0.18f + moveRight * 34.0f,
                viewportHeight * 0.19f + moveForward * 34.0f, 22.0f, 20);
        shapes.setColor(0.65f, 0.68f, 0.68f, 0.25f);
        shapes.circle(viewportWidth * 0.89f, viewportHeight * 0.17f, 48.0f, 24);
        shapes.circle(viewportWidth * 0.72f, viewportHeight * 0.17f, 35.0f, 24);
        shapes.end();

        batch.begin();
        font.setColor(Color.WHITE);
        font.draw(batch, "FIRE", viewportWidth * 0.89f - 16.0f, viewportHeight * 0.18f + 5.0f);
        font.draw(batch, "R", viewportWidth * 0.72f - 4.0f, viewportHeight * 0.18f + 5.0f);
        batch.end();
    }

    private void renderFailure() {
        Gdx.gl.glClearColor(0.08f, 0.02f, 0.02f, 1.0f);
        Gdx.gl.glClear(GL20.GL_COLOR_BUFFER_BIT);
        batch.begin();
        font.setColor(Color.WHITE);
        font.draw(batch, "Rust FPS runtime error: " + runtimeFailure.getMessage(),
                24.0f, viewportHeight * 0.5f);
        batch.end();
    }

    @Override
    public void resize(int width, int height) {
        viewportWidth = Math.max(1, width);
        viewportHeight = Math.max(1, height);
        camera.setToOrtho(false, viewportWidth, viewportHeight);
    }

    @Override
    public void pause() {
        if (bridge != null) {
            bridge.resetClock();
        }
    }

    @Override
    public void resume() {
        if (bridge != null) {
            bridge.resetClock();
        }
    }

    @Override
    public void dispose() {
        Gdx.input.setInputProcessor(null);
        if (bridge != null) {
            bridge.close();
            bridge = null;
        }
        if (font != null) font.dispose();
        if (batch != null) batch.dispose();
        if (shapes != null) shapes.dispose();
    }
}
