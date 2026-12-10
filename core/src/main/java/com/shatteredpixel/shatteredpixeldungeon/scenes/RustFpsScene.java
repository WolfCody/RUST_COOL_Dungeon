package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.badlogic.gdx.Gdx;
import com.badlogic.gdx.Input;
import com.badlogic.gdx.InputAdapter;
import com.badlogic.gdx.graphics.Color;
import com.badlogic.gdx.graphics.GL20;
import com.badlogic.gdx.graphics.Mesh;
import com.badlogic.gdx.graphics.OrthographicCamera;
import com.badlogic.gdx.graphics.VertexAttribute;
import com.badlogic.gdx.graphics.VertexAttributes;
import com.badlogic.gdx.graphics.glutils.ShaderProgram;
import com.badlogic.gdx.graphics.Texture;
import com.badlogic.gdx.graphics.Pixmap;
import com.badlogic.gdx.graphics.glutils.FrameBuffer;
import com.badlogic.gdx.graphics.g2d.BitmapFont;
import com.badlogic.gdx.graphics.g2d.SpriteBatch;
import com.badlogic.gdx.graphics.glutils.ShapeRenderer;
import com.badlogic.gdx.utils.Base64Coder;
import com.shatteredpixel.shatteredpixeldungeon.Assets;
import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.GamesInProgress;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.Hero;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Mob;
import com.shatteredpixel.shatteredpixeldungeon.levels.features.LevelTransition;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsAudio;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustGameModeBridge;
import com.shatteredpixel.shatteredpixeldungeon.Chrome;
import com.shatteredpixel.shatteredpixeldungeon.ShatteredPixelDungeon;
import com.shatteredpixel.shatteredpixeldungeon.scenes.GameScene;
import com.shatteredpixel.shatteredpixeldungeon.ui.StyledButton;
import com.watabou.input.PointerEvent;
import com.watabou.noosa.Camera;
import com.watabou.noosa.Game;
import com.watabou.noosa.PointerArea;
import com.watabou.noosa.Visual;
import com.watabou.noosa.audio.Music;

/**
 * Android first-person renderer for real dungeon floors.
 *
 * Java is deliberately limited to LibGDX input collection, screen navigation
 * and rasterizing screen-space data. Rust owns the demo arena, fixed-step
 * simulation, camera state, collision, AK mesh/material parsing, viewmodel
 * projection, weapon, enemy AI and damage.
 */
public final class RustFpsScene extends PixelScene {

    private static final int VIEW_COLUMNS = 192;
    private static final float FIELD_OF_VIEW = (float)Math.toRadians(100.0);
    private static final float MAX_VIEW_DISTANCE = 24.0f;
    private static final float MOVE_RADIUS = 58.0f;
    private static final float RELOAD_X = 0.68f;
    private static final float RELOAD_TOP = 0.46f;
    private static final float RELOAD_WIDTH = 0.17f;
    private static final float RELOAD_HEIGHT = 0.075f;
    private static final float LIGHT_X = 0.87f;
    private static final float LIGHT_TOP = 0.46f;
    private static final float LIGHT_WIDTH = 0.11f;
    private static final float LIGHT_HEIGHT = 0.075f;
    private static final float PACK_X = 0.84f;
    private static final float PACK_TOP = 0.08f;
    private static final float PACK_WIDTH = 0.14f;
    private static final float PACK_HEIGHT = 0.055f;

    private static FpsLevelSnapshot pendingLevelSnapshot;
    private static boolean launchNewRunOnFirstFloor;
    private static boolean launchFpsAfterGeneratedFloor;

    private FpsLevelSnapshot activeLevelSnapshot;
    private RustFpsBridge bridge;
    private FpsAudio audio;
    private int lastAudioEventFlags;
    private FpsFrameLayer frameLayer;
    private FpsWeaponOverlay weaponOverlay;
    private FpsTouchInput touchInput;
    private BackArea backArea;
    private ReloadArea reloadArea;
    private FlashlightArea flashlightArea;
    private BackpackArea backpackArea;

    private float moveForward;
    private float moveRight;
    private float lookDeltaX;
    private float lookDeltaY;
    private boolean triggerHeld;
    private boolean reloadPressed;
    private boolean flashlightTogglePressed;
    private boolean backpackOpen;
    private RuntimeException runtimeFailure;
    private boolean previousMusicEnabled;
    private boolean musicStateCaptured;
    private boolean campaignStateSynced;

    /** Start a fresh run and switch to FPS after the real first floor is generated. */
    public static void startNewRunFromTitle() {
        launchFpsAfterGeneratedFloor = false;
        if (GamesInProgress.checkAll().isEmpty()) {
            GamesInProgress.selectedClass = null;
            GamesInProgress.curSlot = 1;
            launchNewRunOnFirstFloor = true;
            ShatteredPixelDungeon.switchScene(HeroSelectScene.class);
        } else {
            // The save-slot screen offers a separate FPS new-run action.
            // Do not turn an ordinary continue action into an FPS launch.
            launchNewRunOnFirstFloor = false;
            ShatteredPixelDungeon.switchNoFade(StartScene.class);
        }
    }

    /** Start in a free slot; never overwrite an existing save. */
    public static void startNewRunFromSlotPicker() {
        launchFpsAfterGeneratedFloor = false;
        int slot = GamesInProgress.firstEmpty();
        if (slot <= 0) {
            // Keep the old arena preview available when every save slot is occupied.
            ShatteredPixelDungeon.switchNoFade(RustFpsScene.class);
            return;
        }
        GamesInProgress.selectedClass = null;
        GamesInProgress.curSlot = slot;
        launchNewRunOnFirstFloor = true;
        ShatteredPixelDungeon.switchScene(HeroSelectScene.class);
    }

    public static void cancelPendingNewRun() {
        launchNewRunOnFirstFloor = false;
        launchFpsAfterGeneratedFloor = false;
    }

    /** Called once the real dungeon floor has completed generation. */
    public static boolean consumePendingNewRun() {
        if (!launchNewRunOnFirstFloor && !launchFpsAfterGeneratedFloor) {
            return false;
        }
        launchNewRunOnFirstFloor = false;
        launchFpsAfterGeneratedFloor = false;
        enterFromCurrentLevel();
        return true;
    }

    /** Open an FPS preview built from the active campaign floor. */
    public static void enterFromCurrentLevel() {
        launchNewRunOnFirstFloor = false;
        launchFpsAfterGeneratedFloor = false;
        pendingLevelSnapshot = FpsLevelSnapshot.captureCurrentFloor();
        ShatteredPixelDungeon.switchNoFade(RustFpsScene.class);
    }

    @Override
    public void create() {
        super.create();

        // FPS uses only weapon and world audio. Disable the music service itself
        // so no scene callback can restart a dungeon track while this mode is active.
        previousMusicEnabled = Music.INSTANCE.isEnabled();
        musicStateCaptured = true;
        Music.INSTANCE.end();
        Music.INSTANCE.enable(false);

        if (RustGameModeBridge.currentMode() != RustGameModeBridge.MODE_FPS
                && !RustGameModeBridge.enterFpsMode()) {
            throw new IllegalStateException("Rust refused the FPS mode transition");
        }

        activeLevelSnapshot = pendingLevelSnapshot;
        pendingLevelSnapshot = null;
        bridge = new RustFpsBridge(VIEW_COLUMNS, activeLevelSnapshot);
        audio = new FpsAudio(bridge);

        frameLayer = new FpsFrameLayer();
        frameLayer.camera = Camera.main;
        addToBack(frameLayer);

        float viewWidth = Camera.main.width;
        float viewHeight = Camera.main.height;

        touchInput = new FpsTouchInput();
        Game.inputHandler.addInputProcessor(touchInput);

        backArea = new BackArea(5.0f, 5.0f, 43.0f, 17.0f);
        // Keep the reload touch box well clear of the fire/aim zone on tall screens.
        reloadArea = new ReloadArea(viewWidth * RELOAD_X, viewHeight * RELOAD_TOP,
                viewWidth * RELOAD_WIDTH, viewHeight * RELOAD_HEIGHT);
        flashlightArea = new FlashlightArea(viewWidth * LIGHT_X, viewHeight * LIGHT_TOP,
                viewWidth * LIGHT_WIDTH, viewHeight * LIGHT_HEIGHT);
        backpackArea = new BackpackArea(viewWidth * PACK_X, viewHeight * PACK_TOP,
                viewWidth * PACK_WIDTH, viewHeight * PACK_HEIGHT);
        add(backArea);
        add(reloadArea);
        add(flashlightArea);
        add(backpackArea);

        // The GLES3 world pass now draws the AK and attached wolf paws together
        // in camera space with their own foreground depth clear.
    }

    /**
     * Return the Rust-owned FPS simulation delta to the original campaign
     * actors before switching back to the turn-based GameScene.
     *
     * The original Level, its seed, loot tables, Mob subclasses and Heap objects
     * remain authoritative. Killed original mobs go through Mob.die(hero), so
     * normal XP, loot rolls, badges and death effects are retained.
     */
    private void syncCampaignStateBack() {
        if (campaignStateSynced || bridge == null || activeLevelSnapshot == null
                || Dungeon.level == null || Dungeon.hero == null) {
            return;
        }
        campaignStateSynced = true;

        float[] state = bridge.state();
        if (state == null || state.length < RustFpsBridge.STATE_FLOATS) {
            return;
        }

        Hero hero = Dungeon.hero;
        int heroCell = nearestCampaignWalkableCell(
                state[RustFpsBridge.PLAYER_X], state[RustFpsBridge.PLAYER_Y]);
        if (heroCell >= 0) {
            hero.pos = heroCell;
            if (hero.sprite != null) {
                hero.sprite.place(heroCell);
            }
        }

        int restoredHp = Math.max(0, Math.min(hero.HT,
                Math.round(state[RustFpsBridge.PLAYER_HP])));
        if (state[RustFpsBridge.PLAYER_ALIVE] < 0.5f || restoredHp <= 0) {
            hero.HP = 0;
            hero.die(hero);
            return;
        }
        hero.HP = restoredHp;

        Mob[] originalMobs = activeLevelSnapshot.enemyRefs;
        if (originalMobs == null) {
            return;
        }
        int enemyCount = Math.max(0, Math.min(RustFpsBridge.MAX_ENEMIES,
                (int)state[RustFpsBridge.ENEMY_COUNT]));
        int restoreCount = Math.min(enemyCount, originalMobs.length);
        for (int index = 0; index < restoreCount; index++) {
            Mob mob = originalMobs[index];
            if (mob == null || !mob.isAlive()) {
                continue;
            }

            int base = RustFpsBridge.ENEMY_DATA_START
                    + index * RustFpsBridge.ENEMY_DATA_STRIDE;
            int mobCell = nearestCampaignWalkableCell(state[base], state[base + 1]);
            if (mobCell >= 0) {
                mob.pos = mobCell;
                if (mob.sprite != null) {
                    mob.sprite.place(mobCell);
                }
            }

            int restoredMobHp = Math.max(0, Math.min(mob.HT, Math.round(state[base + 2])));
            if (state[base + 3] < 0.5f || restoredMobHp <= 0) {
                mob.HP = 0;
                mob.die(hero);
            } else {
                mob.HP = restoredMobHp;
            }
        }
    }

    private int nearestCampaignWalkableCell(float worldX, float worldY) {
        if (!isFinite(worldX) || !isFinite(worldY) || activeLevelSnapshot == null) {
            return -1;
        }
        int width = activeLevelSnapshot.width;
        int height = activeLevelSnapshot.height;
        boolean[] solid = activeLevelSnapshot.solid;
        int originX = (int)Math.floor(worldX);
        int originY = (int)Math.floor(worldY);
        if (originX >= 0 && originY >= 0 && originX < width && originY < height) {
            int origin = originY * width + originX;
            if (!solid[origin]) {
                return origin;
            }
        }

        int bestCell = -1;
        float bestDistance = Float.MAX_VALUE;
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
                    float dx = x + 0.5f - worldX;
                    float dy = y + 0.5f - worldY;
                    float distance = dx * dx + dy * dy;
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
        return -1;
    }

    private void leaveMode() {
        syncCampaignStateBack();
        RustGameModeBridge.leaveFpsMode();
        if (activeLevelSnapshot != null) {
            ShatteredPixelDungeon.switchNoFade(GameScene.class);
        } else {
            ShatteredPixelDungeon.switchNoFade(TitleScene.class);
        }
    }

    @Override
    public void update() {
        super.update();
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

        if (Gdx.input.isKeyJustPressed(Input.Keys.I)) {
            backpackOpen = !backpackOpen;
            if (touchInput != null) {
                touchInput.reset();
            }
        }
        boolean flashlightToggle = flashlightTogglePressed
                || Gdx.input.isKeyJustPressed(Input.Keys.F);
        boolean sprint = Gdx.input.isKeyPressed(Input.Keys.SHIFT_LEFT)
                || Gdx.input.isKeyPressed(Input.Keys.SHIFT_RIGHT);
        boolean fire = !backpackOpen && (triggerHeld || Gdx.input.isKeyPressed(Input.Keys.SPACE));
        boolean reload = !backpackOpen && (reloadPressed || Gdx.input.isKeyJustPressed(Input.Keys.R));
        if (backpackOpen) {
            forward = 0.0f;
            right = 0.0f;
            lookDeltaX = 0.0f;
            lookDeltaY = 0.0f;
        }

        try {
            bridge.step(Game.elapsed, forward, right,
                    lookDeltaX, lookDeltaY, sprint, fire, reload, flashlightToggle);
            float[] state = bridge.state();
            int eventFlags = (int)state[RustFpsBridge.EVENT_FLAGS];
            if (activeLevelSnapshot != null
                    && (eventFlags & RustFpsBridge.EVENT_EXIT_REACHED) != 0) {
                transitionThroughDungeonExit();
                return;
            }
            int newEvents = eventFlags & ~lastAudioEventFlags;
            if (audio != null && newEvents != 0) {
                audio.playEvents(newEvents);
            }
            lastAudioEventFlags = eventFlags;
            if (eventFlags == 0) {
                lastAudioEventFlags = 0;
            }
            // The GPU renderer uses full perspective geometry. DDA remains in
            // Rust for gameplay collision, hitscan and enemy line-of-sight only.
        } catch (RuntimeException error) {
            runtimeFailure = error;
        }

        lookDeltaX = 0.0f;
        lookDeltaY = 0.0f;
        reloadPressed = false;
        flashlightTogglePressed = false;
    }

    private void transitionThroughDungeonExit() {
        syncCampaignStateBack();
        if (Dungeon.level == null || Dungeon.hero == null || activeLevelSnapshot == null) {
            runtimeFailure = new IllegalStateException("The active dungeon floor is no longer available");
            return;
        }
        LevelTransition transition = Dungeon.level.getTransition(activeLevelSnapshot.exitCell);
        if (transition == null) {
            transition = Dungeon.level.getTransition(LevelTransition.Type.REGULAR_EXIT);
        }
        if (transition == null) {
            runtimeFailure = new IllegalStateException("This floor has no usable exit transition");
            return;
        }

        RustGameModeBridge.leaveFpsMode();
        if (!Dungeon.hero.isAlive()) {
            return;
        }
        // InterlevelScene consumes this after the original seeded Java level
        // has finished generating, then rebuilds the next floor's 3D snapshot.
        launchFpsAfterGeneratedFloor = true;
        if (!Dungeon.level.activateTransition(Dungeon.hero, transition)) {
            launchFpsAfterGeneratedFloor = false;
            campaignStateSynced = false;
            RustGameModeBridge.enterFpsMode();
            runtimeFailure = new IllegalStateException("The dungeon exit is currently locked");
            return;
        }
        if (bridge != null) {
            bridge.close();
            bridge = null;
        }
    }

    private final class BackArea extends PointerArea {
        BackArea(float x, float y, float width, float height) {
            super(x, y, width, height);
        }

        @Override
        protected void onPointerDown(PointerEvent event) {
            leaveMode();
        }
    }

    private final class ReloadArea extends PointerArea {
        ReloadArea(float x, float y, float width, float height) {
            super(x, y, width, height);
        }

        @Override
        protected void onPointerDown(PointerEvent event) {
            reloadPressed = true;
        }
    }

    private final class FlashlightArea extends PointerArea {
        FlashlightArea(float x, float y, float width, float height) {
            super(x, y, width, height);
        }

        @Override
        protected void onPointerDown(PointerEvent event) {
            flashlightTogglePressed = true;
        }
    }

    private final class BackpackArea extends PointerArea {
        BackpackArea(float x, float y, float width, float height) {
            super(x, y, width, height);
        }

        @Override
        protected void onPointerDown(PointerEvent event) {
            backpackOpen = !backpackOpen;
            if (touchInput != null) {
                touchInput.reset();
            }
        }
    }

    private final class FpsTouchInput extends InputAdapter {
        private int movementPointer = -1;
        private int lookPointer = -1;
        private int firePointer = -1;
        private float movementOriginX;
        private float movementOriginY;
        private float lookLastX;
        private float lookLastY;

        @Override
        public boolean touchDown(int screenX, int screenY, int pointer, int button) {
            if (bridge == null) {
                return false;
            }

            // Noosa handles the action buttons; the touch adapter only owns
            // movement, look and fire. The backpack panel blocks world controls.
            if ((backArea != null && backArea.overlapsScreenPoint(screenX, screenY))
                    || (reloadArea != null && reloadArea.overlapsScreenPoint(screenX, screenY))
                    || (flashlightArea != null && flashlightArea.overlapsScreenPoint(screenX, screenY))
                    || (backpackArea != null && backpackArea.overlapsScreenPoint(screenX, screenY))) {
                return false;
            }
            if (backpackOpen) {
                return true;
            }

            float width = Math.max(1.0f, Gdx.graphics.getWidth());
            float height = Math.max(1.0f, Gdx.graphics.getHeight());
            float density = Math.max(1.0f, Gdx.graphics.getDensity());

            boolean leftMovementZone = screenX < width * 0.43f
                    && screenY > height * 0.20f;
            boolean rightLookZone = screenX >= width * 0.43f
                    && screenY > height * 0.08f
                    && screenY < height * 0.96f;
            boolean rightFireZone = screenX >= width * 0.77f
                    && screenY > height * 0.67f;

            if (leftMovementZone && movementPointer == -1) {
                movementPointer = pointer;
                movementOriginX = screenX;
                movementOriginY = screenY;
                moveForward = 0.0f;
                moveRight = 0.0f;
                return true;
            }

            if (rightFireZone && firePointer == -1) {
                firePointer = pointer;
                triggerHeld = true;
                // One right thumb can aim and fire. A second right-side touch
                // can take over aiming while the first continues holding fire.
                if (lookPointer == -1) {
                    lookPointer = pointer;
                    lookLastX = screenX;
                    lookLastY = screenY;
                }
                return true;
            }

            if (rightLookZone
                    && (lookPointer == -1
                    || (lookPointer == firePointer && pointer != firePointer))) {
                lookPointer = pointer;
                lookLastX = screenX;
                lookLastY = screenY;
                return true;
            }

            return false;
        }

        @Override
        public boolean touchDragged(int screenX, int screenY, int pointer) {
            boolean handled = false;
            float radius = MOVE_RADIUS * Math.max(1.0f, Gdx.graphics.getDensity());

            if (pointer == movementPointer) {
                moveRight = clamp((screenX - movementOriginX) / radius, -1.0f, 1.0f);
                moveForward = clamp((movementOriginY - screenY) / radius, -1.0f, 1.0f);
                handled = true;
            }

            if (pointer == lookPointer) {
                lookDeltaX += screenX - lookLastX;
                lookDeltaY += screenY - lookLastY;
                lookLastX = screenX;
                lookLastY = screenY;
                handled = true;
            }

            return handled || pointer == firePointer;
        }

        @Override
        public boolean touchUp(int screenX, int screenY, int pointer, int button) {
            return releasePointer(pointer);
        }

        @Override
        public boolean touchCancelled(int screenX, int screenY, int pointer, int button) {
            return releasePointer(pointer);
        }

        private boolean releasePointer(int pointer) {
            boolean handled = false;
            if (pointer == movementPointer) {
                movementPointer = -1;
                moveForward = 0.0f;
                moveRight = 0.0f;
                handled = true;
            }
            if (pointer == lookPointer) {
                lookPointer = -1;
                handled = true;
            }
            if (pointer == firePointer) {
                firePointer = -1;
                triggerHeld = false;
                handled = true;
            }
            return handled;
        }

        void reset() {
            movementPointer = -1;
            lookPointer = -1;
            firePointer = -1;
            moveForward = 0.0f;
            moveRight = 0.0f;
            lookDeltaX = 0.0f;
            lookDeltaY = 0.0f;
            triggerHeld = false;
            flashlightTogglePressed = false;
        }
    }

    private final class FpsFrameLayer extends Visual {
        private static final String BODYCAM_VERTEX_SHADER =
                "attribute vec4 a_position;\n"
                + "attribute vec4 a_color;\n"
                + "attribute vec2 a_texCoord0;\n"
                + "uniform mat4 u_projTrans;\n"
                + "varying vec4 v_color;\n"
                + "varying vec2 v_texCoords;\n"
                + "void main() {\n"
                + "  v_color = a_color;\n"
                + "  v_texCoords = a_texCoord0;\n"
                + "  gl_Position = u_projTrans * a_position;\n"
                + "}\n";

        private static final String BODYCAM_FRAGMENT_SHADER =
                "#ifdef GL_ES\n"
                + "precision mediump float;\n"
                + "#endif\n"
                + "uniform sampler2D u_texture;\n"
                + "uniform vec2 u_resolution;\n"
                + "uniform float u_lens;\n"
                + "uniform float u_chroma;\n"
                + "uniform float u_vignette;\n"
                + "uniform float u_grain;\n"
                + "uniform float u_scanlines;\n"
                + "uniform float u_time;\n"
                + "varying vec4 v_color;\n"
                + "varying vec2 v_texCoords;\n"
                + "float hash(vec2 p) {\n"
                + "  p = fract(p * vec2(123.34, 456.21));\n"
                + "  p += dot(p, p + 45.32);\n"
                + "  return fract(p.x * p.y);\n"
                + "}\n"
                + "void main() {\n"
                + "  float aspect = u_resolution.x / max(1.0, u_resolution.y);\n"
                + "  vec2 centred = (v_texCoords - 0.5) * vec2(aspect, 1.0);\n"
                + "  float radius2 = dot(centred, centred);\n"
                + "  vec2 warped = centred * (1.0 + u_lens * radius2);\n"
                + "  vec2 uv = 0.5 + warped / vec2(aspect, 1.0);\n"
                + "  vec2 direction = normalize(centred + vec2(0.00001));\n"
                + "  vec2 fringe = direction * (u_chroma * radius2) / vec2(aspect, 1.0);\n"
                + "  float red = texture2D(u_texture, uv + fringe).r;\n"
                + "  float green = texture2D(u_texture, uv).g;\n"
                + "  float blue = texture2D(u_texture, uv - fringe).b;\n"
                + "  float inside = step(0.0, uv.x) * step(uv.x, 1.0)\n"
                + "      * step(0.0, uv.y) * step(uv.y, 1.0);\n"
                + "  float vignette = 1.0 - u_vignette * smoothstep(0.08, 0.82, radius2);\n"
                + "  float grain = (hash(gl_FragCoord.xy + u_time) - 0.5) * u_grain;\n"
                + "  float scan = 1.0 - u_scanlines * (0.5 + 0.5 * sin(gl_FragCoord.y * 3.14159));\n"
                + "  vec3 colour = vec3(red, green, blue) * vignette * scan + grain;\n"
                + "  gl_FragColor = vec4(max(colour, vec3(0.0)) * inside, 1.0) * v_color;\n"
                + "}\n";

        private static final String WOLF_HEALTH_ICON_BASE64 =
                "iVBORw0KGgoAAAANSUhEUgAAACgAAAAoCAYAAACM/rhtAAAIKElEQVR42u1YbUxU2Rl+zrkfM/cOCFrRHVQYHAQF2SLRrdpW"
                + "1sS4iT+U1A71c/3o6ibGBLX90bTRO2iq1jbp+qNpxI9fNTXQhjW4uk1YwcSPpiqLWRcXVKCIgBWUkZlh5s695+2PnTFo/ECI"
                + "tE36JpObOfee+z73eZ/zvu85wCjNMAxeWVkpDR0jIvb82H/ciIgnwP1XAGLsWxzt7e1ZRJQJADdv3lQBcCLSg8Fg0dmzZx1D"
                + "nx1rkxRFwb59+36xffv2rxsbG3MAwOl04tcHDvx2186d/7h+/Xp6QgYjdSKPlEAAwjRN56pVq777+d8+z3v48OEfLl++XHfz"
                + "q6/e3bNnj29i2qRw7syZ0wB0AeAAxJhRl2CktrZ28tIPPrgBwHa5XHZubi5lZmYSACszM1Ps379/kyRJ8Pl80lgzCABQVXXy"
                + "YDj8DgAWDoft5uZmxJkSg4ODEoDplmVxxhiN1AcfDUDOuUdRlEkAhCRJnDHGOOcSAAghwDnLBeAAIMZsdSccEdF3duzYcU3T"
                + "NOKcW4wxkWAv/t9csmTJk7q6utWjIeOFIa6srJRKS0sTensanvz8fOb3+9nWrVsZgFBOTs6fCwsL51y5coVzzgURcc45hBDk"
                + "druVgoKCuszMzIbi4mI5NzeXud1u3tTURHl5eQQATU1NrKqqCoZhkN/vp+FKIcHQa4Wt6zrq6+sPLVq0KMY5tzjnAoA1adIk"
                + "8vv9XxNR9nAjMtQ3XjZAREyWZWpoaCiqOV3zUdK4lItlZdvPxHWkn6s55+nu6U526I5/RoJBRzASySei2c3NzVtOnDiRYlmW"
                + "EELQ3Llz+fr162tDodDZCRMmfKPreqcZDk9QNG38okWLWjweTz+AAQDTdu/evc3r9TZu3LixkjEWAkDx37MA42G1GxoaFh7+"
                + "5JM/na+rz3I6nUGvd/rfA48DmmmZKVbM8kSjUY1AfYxIG4xGkx8/foxgMEhCPJvmHA4HS01NRUpKis2APptId6iqrmnaPc75"
                + "Q5fL9TgWi029ffv2rOzsbHvVqlW/KSsr+5Vt22xoqJ9qMC0tLQE288sbN7Lu3esQ6enpSZ2dnT+0rFiMc0kyTVMzTRNJSUkK"
                + "5/xxqqZZgUBgvBACjDEQUeJKsViMJScnW5qm9di2LVmRiDMUCnHLsqZyjomhUBCWZbt6e/vw4MEDqbi4uEiSJDyvQ/YCTaTs"
                + "+vmuqtY7rbk+n+9ATk5OXXd3tzxt2rS5ra1teldXl1xQUPBNLBYL5eTkeGtO1/zy0O8Ovd/R0SEkSYIQgjjn0uqfrO4u21l2"
                + "OBqNfqqqKu7cuTOlv79/yuzZs1tt2w6Ew2EzLS3NffTo0Z0DA08Wbt78041Lly49axgGLy8vF68Trk5EEzjnw0k74zZv3vyZ"
                + "pmnEGIsCEIWFhf319fXLJEkaznyFiCa+zJf8olXFGAsDCAPghmE8vVdeXg6fz8fy8vIoPz+flZaWcgCmEOKRqqqIRCLEGIMq"
                + "KyFd0R/atg3DMFQAViKtJFJM/H2MMRYD0BuPJr1xQn6ZJRpSIkovKSlpAECc8ygAy+v10uHfH94cz6PyaHzxV/R79Io+UCot"
                + "LbWJiPX19eU/evRofPweA0CxWIy67ne5AODMmTOvLXGjqdWv+mp3RUXF6aKion/pui4AiHi5MzVNo7WrV39KREkA2Gj6wTcK"
                + "uWEYMhGpJ0+eXLty5co7brc7kVQTNVhwzmMAaN578x5Vnqx8D8Co2q1h25EjRxQA6O3t/dGKFSvsODCTMWYlAAKwGGM2AHPq"
                + "1KlkGMZ2WZZRXFwsv1Vw8QXBW1pa0rZs2XIxNTVVcM4j8dorGGOCMSamTJlCDoeDAESTk5Npw4cbjhORPJq2blgTq6qqQETs"
                + "+PHjZTU1Nd/v7++3AKiJysEYIyJi69ata8vK8gwC4IODgwgMBGa0t7cnARAj1SEfjvaqqqpsAI7JkyfPIQJxzm0hyE4AFEKI"
                + "rKwsLFy4cK/Xm30TgGxZFoIDwbT79+/ro2qKh5kCOIBo863mjkCg3xZCQNc1edasWTFZli1FUeTvzZt3efny5dXz588/5fF4"
                + "LACkOZ1RXddjbxXgULOEhenTp8v5+fmyz+er3bp16wUAclpaGubOnVurqmpg8eLF571e7xMAICH0aDTqGg3AYa0un8/HJEmy"
                + "T506daaoqEhKT0//oqSk5Itly5Z9ZpomGxgYwK1bzTmKouDu3buTe3t7JwCwWtvbZ1y9erUIQHtTU9Nb3ZM87bKdTufTwW3b"
                + "tv2Fc05z5swZqPhjxY855wgGg+5NmzbVqqoqFixYcK+6urpwNHuS4U6iuB7tSCQibdiwwUlEvKCg4K/p6emIRqOy0+UMCCHg"
                + "crmCpmmGOecsIyPjy5KSkttD3/FWNUhEjIiEx+MxAVBPT09Wf38/JEkatCwrFH9MqKoasiwLfX19GZcuXUoxDIMbhjG2BzTj"
                + "xo3Dx1u2nFMUhdauXVtDROMS5zXHjh1bm5GREZs5c2akpaWleDTnM/KbMpg4ODp48ODPKioqfqCoqnC5XL0AggDkWCxmR6PR"
                + "LpfLZba2tqp79+71NzY2flxYWNgS7zXprYXY7/dLcQczLl68WN7d05OkyDIPBAJzALwDwHI4HAgEAvMB6ADka9euvV9/vv6j"
                + "xPwRrc43/CBx69at5AsXLnzY0dGRrzgcyMnOvrRmzZpKALYkSaK6uvrdtra29Z2dnUlut/uR2+2uXrNmzbWRMDhi4XLOkdhH"
                + "2LYNomf9xndo3yZ4yxrz414WZzNx5c997NBxPiYN6//tf9X+DUm52FAS1+fHAAAAAElFTkSuQmCC";

        private final ShapeRenderer shapes = new ShapeRenderer();
        private final SpriteBatch batch = new SpriteBatch();
        private final BitmapFont font = new BitmapFont();
        private final OrthographicCamera renderCamera = new OrthographicCamera();
        private final OrthographicCamera hudCamera = new OrthographicCamera();
        private static final int FLOOR_CAST_WIDTH = 192;
        private static final int FLOOR_CAST_HEIGHT = 144;
        private final Texture wallAtlas;
        private final Texture floorCastTexture;
        private final Pixmap floorCastPixmap;
        private final Texture wolfHealthIcon;
        private final Color healthColor = new Color();
        private final FpsGpuRenderer gpuRenderer;
        private FrameBuffer bodycamBuffer;
        private ShaderProgram bodycamShader;
        private int bodycamWidth = -1;
        private int bodycamHeight = -1;
        private int grainFrame;

        FpsFrameLayer() {
            super(0.0f, 0.0f, Camera.main.width, Camera.main.height);

            Texture atlas = null;
            try {
                String atlasPath = activeLevelSnapshot != null
                        && activeLevelSnapshot.wallTexturePath != null
                        ? activeLevelSnapshot.wallTexturePath : Assets.Environment.TILES_PRISON;
                atlas = new Texture(Gdx.files.internal(atlasPath));
                atlas.setFilter(Texture.TextureFilter.Nearest, Texture.TextureFilter.Nearest);
            } catch (RuntimeException ignored) {
                // Keep the solid-color fallback if an optional texture cannot be loaded.
            }
            wallAtlas = atlas;
            floorCastPixmap = new Pixmap(FLOOR_CAST_WIDTH, FLOOR_CAST_HEIGHT,
                    Pixmap.Format.RGBA8888);
            floorCastTexture = new Texture(floorCastPixmap);
            floorCastTexture.setFilter(Texture.TextureFilter.Nearest,
                    Texture.TextureFilter.Nearest);

            Texture healthIcon = null;
            Pixmap healthPixmap = null;
            try {
                byte[] encoded = Base64Coder.decode(WOLF_HEALTH_ICON_BASE64);
                healthPixmap = new Pixmap(encoded, 0, encoded.length);
                healthIcon = new Texture(healthPixmap);
                healthIcon.setFilter(Texture.TextureFilter.Linear, Texture.TextureFilter.Linear);
            } catch (RuntimeException ignored) {
                // The textual HP value and bar remain usable if icon decoding fails.
            } finally {
                if (healthPixmap != null) {
                    healthPixmap.dispose();
                }
            }
            wolfHealthIcon = healthIcon;
            gpuRenderer = new FpsGpuRenderer();
            // FpsGpuRenderer owns the only world target and shared fisheye pass.
        }

        @Override
        public void draw() {
            if (bridge == null) {
                return;
            }

            float width = Gdx.graphics.getWidth();
            float height = Gdx.graphics.getHeight();
            if (runtimeFailure != null) {
                Gdx.gl.glClear(GL20.GL_COLOR_BUFFER_BIT | GL20.GL_DEPTH_BUFFER_BIT);
                drawFailure(width, height);
                return;
            }

            try {
                float[] state = bridge.state();
                // nativeStep already produced the camera snapshot and animated
                // model-space AK + attached wolf-paw vertex stream together.
                gpuRenderer.render(state, bridge.worldMeshVertices(), bridge.ak47GpuVertices());
            } catch (RuntimeException error) {
                runtimeFailure = error;
                drawFailure(width, height);
                return;
            }

            // HUD remains crisp at native display resolution after the shared
            // camera lens warp has been applied to the world and viewmodel.
            hudCamera.setToOrtho(false, width, height);
            shapes.setProjectionMatrix(hudCamera.combined);
            Gdx.gl.glEnable(GL20.GL_BLEND);
            Gdx.gl.glBlendFunc(GL20.GL_SRC_ALPHA, GL20.GL_ONE_MINUS_SRC_ALPHA);
            shapes.begin(ShapeRenderer.ShapeType.Filled);
            drawCrosshair(width, height);
            drawTouchHints(width, height);
            shapes.end();

            drawHud(width, height);
            Gdx.gl.glDisable(GL20.GL_BLEND);
        }

        private FrameBuffer ensureBodycamBuffer(int width, int height) {
            if (width <= 0 || height <= 0) {
                return null;
            }
            if (bodycamBuffer != null && width == bodycamWidth && height == bodycamHeight) {
                return bodycamBuffer;
            }
            if (bodycamBuffer != null) {
                bodycamBuffer.dispose();
                bodycamBuffer = null;
            }
            try {
                bodycamBuffer = new FrameBuffer(Pixmap.Format.RGBA8888, width, height, false);
                bodycamWidth = width;
                bodycamHeight = height;
                bodycamBuffer.getColorBufferTexture().setFilter(
                        Texture.TextureFilter.Linear, Texture.TextureFilter.Linear);
                return bodycamBuffer;
            } catch (RuntimeException error) {
                Gdx.app.error("RustFpsScene", "Unable to allocate bodycam framebuffer", error);
                bodycamWidth = -1;
                bodycamHeight = -1;
                return null;
            }
        }

        private void drawBodycamPostProcess(float width, float height, float[] state) {
            hudCamera.setToOrtho(false, width, height);
            batch.setProjectionMatrix(hudCamera.combined);
            batch.setShader(bodycamShader);
            batch.disableBlending();
            batch.begin();
            bodycamShader.setUniformi("u_texture", 0);
            bodycamShader.setUniformf("u_resolution", width, height);
            bodycamShader.setUniformf("u_lens",
                    clamp(state[RustFpsBridge.LENS_DISTORTION] * 0.50f, -0.15f, 0.22f));
            bodycamShader.setUniformf("u_chroma",
                    clamp(state[RustFpsBridge.CHROMATIC_ABERRATION] * 1.65f, 0.0f, 0.06f));
            bodycamShader.setUniformf("u_vignette",
                    clamp(state[RustFpsBridge.VIGNETTE] * 1.15f, 0.0f, 0.72f));
            bodycamShader.setUniformf("u_grain",
                    clamp(state[RustFpsBridge.SENSOR_GRAIN] * 0.72f, 0.0f, 0.08f));
            bodycamShader.setUniformf("u_scanlines",
                    clamp(state[RustFpsBridge.SCANLINE_STRENGTH] * 0.52f, 0.0f, 0.035f));
            bodycamShader.setUniformf("u_time", ++grainFrame * 0.016f);
            // FrameBuffer textures are vertically inverted relative to screen space.
            batch.draw(bodycamBuffer.getColorBufferTexture(), 0.0f, 0.0f, width, height,
                    0.0f, 1.0f, 1.0f, 0.0f);
            batch.end();
            batch.setShader(null);
            batch.enableBlending();
        }

        private void drawFloorAndCeiling(float width, float height) {
            float[] state = bridge.state();
            float playerX = state[RustFpsBridge.PLAYER_X];
            float playerY = state[RustFpsBridge.PLAYER_Y];
            float yaw = state[RustFpsBridge.PLAYER_YAW];
            float horizon = cameraHorizon(height, state[RustFpsBridge.PLAYER_PITCH]);
            int[] tiles = activeLevelSnapshot == null ? null : activeLevelSnapshot.tileTypes;

            for (int py = 0; py < FLOOR_CAST_HEIGHT; py++) {
                float screenY = (py + 0.5f) * height / FLOOR_CAST_HEIGHT;
                float verticalOffset = Math.abs(screenY - horizon);
                boolean floor = screenY < horizon;
                float rowDistance = Math.min(MAX_VIEW_DISTANCE,
                        0.38f * height / Math.max(1.0f, verticalOffset));
                for (int px = 0; px < FLOOR_CAST_WIDTH; px++) {
                    float normalized = (px + 0.5f) / FLOOR_CAST_WIDTH;
                    float angle = yaw + (normalized - 0.5f) * FIELD_OF_VIEW;
                    float worldX = playerX + (float)Math.sin(angle) * rowDistance;
                    float worldY = playerY + (float)Math.cos(angle) * rowDistance;
                    float fx = worldX - (float)Math.floor(worldX);
                    float fy = worldY - (float)Math.floor(worldY);
                    int cellX = (int)Math.floor(worldX);
                    int cellY = (int)Math.floor(worldY);
                    int tile = -1;
                    if (tiles != null && cellX >= 0 && cellY >= 0
                            && cellX < activeLevelSnapshot.width
                            && cellY < activeLevelSnapshot.height) {
                        tile = tiles[cellY * activeLevelSnapshot.width + cellX];
                    }

                    float grain = ((int)(Math.floor(worldX * 11.0f)
                            + Math.floor(worldY * 7.0f)) & 1) == 0 ? 0.94f : 1.0f;
                    float mortar = (fx < 0.035f || fy < 0.035f) ? 0.60f : 1.0f;
                    float red;
                    float green;
                    float blue;
                    if (floor) {
                        if (tile == 29) {
                            red = 0.035f; green = 0.095f; blue = 0.105f;
                        } else if (tile == 2 || tile == 15 || tile == 30) {
                            red = 0.055f; green = 0.105f; blue = 0.060f;
                        } else {
                            red = 0.105f; green = 0.095f; blue = 0.075f;
                        }
                        float puddle = (float)Math.sin(worldX * 2.7f + worldY * 1.9f);
                        if (tile == 29) {
                            blue += Math.max(0.0f, puddle) * 0.025f;
                            green += Math.max(0.0f, puddle) * 0.018f;
                        } else if (puddle > 0.72f) {
                            green += 0.018f;
                        }
                    } else {
                        float seam = (fx < 0.045f || fy < 0.045f) ? 0.58f : 1.0f;
                        red = 0.080f * seam;
                        green = 0.078f * seam;
                        blue = 0.065f * seam;
                        if (((int)Math.floor(worldX * 0.5f)
                                + (int)Math.floor(worldY * 0.5f)) % 3 == 0) {
                            green *= 1.12f;
                        }
                    }

                    float fog = clamp(1.0f - rowDistance / 30.0f, 0.10f, 1.0f);
                    float ambient = floor ? 1.0f : 0.82f;
                    floorCastPixmap.setColor(
                            clamp(red * grain * mortar * fog * ambient, 0.0f, 1.0f),
                            clamp(green * grain * mortar * fog * ambient, 0.0f, 1.0f),
                            clamp(blue * grain * mortar * fog * ambient, 0.0f, 1.0f),
                            1.0f);
                    floorCastPixmap.drawPixel(px, py);
                }
            }

            floorCastTexture.draw(floorCastPixmap, 0, 0);
            batch.setProjectionMatrix(renderCamera.combined);
            batch.setColor(Color.WHITE);
            batch.begin();
            batch.draw(floorCastTexture, 0.0f, 0.0f, width, height);
            batch.end();
        }

        private void drawRoom(float width, float height) {
            float pitch = bridge.state()[RustFpsBridge.PLAYER_PITCH];
            float horizon = cameraHorizon(height, pitch);

            float[] rays = bridge.columns();
            int columns = bridge.columnCount();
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
                float left = rays[base + RustFpsBridge.RAY_SCREEN_LEFT] * width;
                float right = rays[base + RustFpsBridge.RAY_SCREEN_RIGHT] * width;
                float columnWidth = Math.max(1.0f, right - left);
                float bottom = horizon - wallHeight * 0.5f;

                shapes.setColor(red, green, blue, 1.0f);
                shapes.rect(left, bottom, columnWidth + 1.0f, wallHeight);

                if (((int)(textureU * 18.0f) % 5) == 0) {
                    shapes.setColor(0.018f, 0.020f, 0.021f, 0.52f);
                    shapes.rect(left, bottom, Math.max(1.0f, columnWidth * 0.20f), wallHeight);
                }
            }
        }

        private void drawWallTextures(float width, float height) {
            if (wallAtlas == null) {
                return;
            }

            float[] rays = bridge.columns();
            int columns = bridge.columnCount();
            float pitch = bridge.state()[RustFpsBridge.PLAYER_PITCH];
            float horizon = cameraHorizon(height, pitch);

            batch.setProjectionMatrix(renderCamera.combined);
            batch.begin();
            for (int column = 0; column < columns; column++) {
                int base = column * RustFpsBridge.RAY_STRIDE;
                float distance = rays[base + RustFpsBridge.RAY_DISTANCE];
                if (distance < 0.0f) {
                    continue;
                }

                float corrected = Math.max(0.14f, distance);
                float wallHeight = Math.min(height * 1.8f, height * 0.76f / corrected);
                float left = rays[base + RustFpsBridge.RAY_SCREEN_LEFT] * width;
                float right = rays[base + RustFpsBridge.RAY_SCREEN_RIGHT] * width;
                float columnWidth = Math.max(1.0f, right - left);
                float bottom = horizon - wallHeight * 0.5f;

                float shade = clamp(1.0f - corrected / MAX_VIEW_DISTANCE, 0.13f, 0.92f);
                if (rays[base + RustFpsBridge.RAY_SIDE] > 0.5f) {
                    shade *= 0.76f;
                }

                float u = rays[base + RustFpsBridge.RAY_TEXTURE_U];
                int material = (int)rays[base + RustFpsBridge.RAY_MATERIAL];
                int atlasTile = wallAtlasTileIndex(material);
                int sourceX = (atlasTile % 16) * 16
                        + 1 + Math.min(13, Math.max(0, (int)(u * 14.0f)));
                int sourceY = (atlasTile / 16) * 16;
                float materialShade = material == 12 || material == 33 || material == 34
                        ? 0.78f : (material == 10 || material == 31 || material == 38
                        ? 0.84f : 0.96f);
                batch.setColor(shade * materialShade, shade * materialShade,
                        shade * materialShade, 0.98f);
                batch.draw(wallAtlas, left, bottom, columnWidth + 0.8f, wallHeight,
                        sourceX, sourceY, 2, 16, false, false);
            }
            batch.end();
            batch.setColor(Color.WHITE);
            Gdx.gl.glEnable(GL20.GL_BLEND);
            Gdx.gl.glBlendFunc(GL20.GL_SRC_ALPHA, GL20.GL_ONE_MINUS_SRC_ALPHA);
        }

        private void drawFloorItems(float width, float height) {
            if (activeLevelSnapshot == null || activeLevelSnapshot.itemData == null) {
                return;
            }
            int[] items = activeLevelSnapshot.itemData;
            float[] state = bridge.state();
            float[] rays = bridge.columns();
            int count = Math.min(activeLevelSnapshot.totalItemHeaps,
                    items.length / FpsLevelSnapshot.ITEM_STRIDE);

            for (int index = 0; index < count; index++) {
                int base = index * FpsLevelSnapshot.ITEM_STRIDE;
                float itemX = items[base] + 0.5f;
                float itemY = items[base + 1] + 0.5f;
                float dx = itemX - state[RustFpsBridge.PLAYER_X];
                float dy = itemY - state[RustFpsBridge.PLAYER_Y];
                float distance = (float)Math.sqrt(dx * dx + dy * dy);
                if (distance < 0.12f || distance > MAX_VIEW_DISTANCE) {
                    continue;
                }

                float angle = (float)Math.atan2(dx, dy) - state[RustFpsBridge.PLAYER_YAW];
                angle = (float)Math.atan2(Math.sin(angle), Math.cos(angle));
                if (Math.abs(angle) >= FIELD_OF_VIEW * 0.5f) {
                    continue;
                }
                int column = clampToColumn((int)((angle / FIELD_OF_VIEW + 0.5f)
                        * bridge.columnCount()));
                float wallDistance = rays[column * RustFpsBridge.RAY_STRIDE
                        + RustFpsBridge.RAY_DISTANCE];
                if (wallDistance >= 0.0f && distance >= wallDistance) {
                    continue;
                }

                float centerX = width * (0.5f
                        + (float)Math.tan(angle) / (float)Math.tan(FIELD_OF_VIEW * 0.5f) * 0.5f);
                float size = clamp(height * 0.11f / distance, 2.0f, height * 0.16f);
                float horizon = cameraHorizon(height, state[RustFpsBridge.PLAYER_PITCH]);
                float groundY = horizon - height * 0.20f / distance;
                int heapType = items[base + 2];
                int amount = Math.max(1, items[base + 3]);

                if (heapType >= 2 && heapType <= 4) {
                    shapes.setColor(0.28f, 0.20f, 0.10f, 1.0f);
                    shapes.rect(centerX - size * 0.48f, groundY,
                            size * 0.96f, size * 0.62f);
                    if (heapType == 4) {
                        shapes.setColor(0.28f, 0.58f, 0.68f, 1.0f);
                    } else {
                        shapes.setColor(0.12f, 0.09f, 0.07f, 1.0f);
                    }
                    shapes.rect(centerX - size * 0.38f, groundY + size * 0.10f,
                            size * 0.76f, size * 0.40f);
                } else if (heapType >= 5) {
                    shapes.setColor(0.22f, 0.20f, 0.16f, 1.0f);
                    shapes.circle(centerX, groundY + size * 0.20f, size * 0.38f, 7);
                    shapes.setColor(0.44f, 0.36f, 0.25f, 1.0f);
                    shapes.rect(centerX - size * 0.30f, groundY + size * 0.10f,
                            size * 0.60f, size * 0.16f);
                } else {
                    shapes.setColor(0.30f, 0.23f, 0.13f, 1.0f);
                    shapes.rect(centerX - size * 0.32f, groundY,
                            size * 0.64f, size * 0.34f);
                    shapes.setColor(0.62f, 0.47f, 0.24f, 1.0f);
                    shapes.circle(centerX, groundY + size * 0.36f, size * 0.16f, 8);
                }
                if (amount > 1) {
                    shapes.setColor(0.82f, 0.76f, 0.60f, 0.95f);
                    shapes.circle(centerX + size * 0.38f, groundY + size * 0.46f,
                            Math.max(1.0f, size * 0.08f), 6);
                }
            }
        }

        /**
         * Resolve a Terrain ID to the corresponding 16x16 flat-wall tile in
         * the region's active DungeonTileSheet atlas.
         */
        private int wallAtlasTileIndex(int terrain) {
            switch (terrain) {
                case 12: return 49; // WALL_DECO
                case 13: return 65; // BARRICADE
                case 27: return 50; // BOOKSHELF
                case 5: return 56;  // DOOR
                case 6: return 57;  // OPEN_DOOR
                case 10:
                case 38: return 58; // LOCKED_DOOR / HERO_LKD_DR
                case 31: return 59; // CRYSTAL_DOOR
                case 21: return 61; // LOCKED_EXIT
                case 22: return 60; // UNLOCKED_EXIT
                case 25: return 72; // STATUE
                case 26: return 73; // STATUE_SP
                case 33: return 74; // REGION_DECO
                case 34: return 75; // REGION_DECO_ALT
                case 35:
                case 36: return 76; // MINE_CRYSTAL / MINE_BOULDER
                default: return 48; // WALL / SECRET_DOOR and fallback
            }
        }

        private void drawEnemy(float width, float height) {
            float[] state = bridge.state();
            int enemyCount = Math.max(0, Math.min(RustFpsBridge.MAX_ENEMIES,
                    (int)state[RustFpsBridge.ENEMY_COUNT]));
            int[] drawOrder = new int[enemyCount];
            float[] distances = new float[enemyCount];

            for (int i = 0; i < enemyCount; i++) {
                int base = RustFpsBridge.ENEMY_DATA_START + i * RustFpsBridge.ENEMY_DATA_STRIDE;
                float dx = state[base] - state[RustFpsBridge.PLAYER_X];
                float dy = state[base + 1] - state[RustFpsBridge.PLAYER_Y];
                distances[i] = dx * dx + dy * dy;
                drawOrder[i] = i;
            }

            // Painter order: distant billboards first, near ones last.
            for (int i = 0; i < enemyCount - 1; i++) {
                for (int j = i + 1; j < enemyCount; j++) {
                    if (distances[drawOrder[i]] < distances[drawOrder[j]]) {
                        int swap = drawOrder[i];
                        drawOrder[i] = drawOrder[j];
                        drawOrder[j] = swap;
                    }
                }
            }

            for (int index : drawOrder) {
                int base = RustFpsBridge.ENEMY_DATA_START
                        + index * RustFpsBridge.ENEMY_DATA_STRIDE;
                drawEnemyBillboard(width, height, state, state[base], state[base + 1],
                        state[base + 2], state[base + 3] > 0.5f, index);
            }
        }

        private void drawEnemyBillboard(float width, float height, float[] state,
                                        float enemyX, float enemyY, float enemyHp,
                                        boolean alive, int variant) {
            if (!alive) {
                return;
            }

            float dx = enemyX - state[RustFpsBridge.PLAYER_X];
            float dy = enemyY - state[RustFpsBridge.PLAYER_Y];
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
            float normalizedX = centerX / width * 2.0f - 1.0f;
            float distortion = state[RustFpsBridge.LENS_DISTORTION];
            normalizedX *= 1.0f + distortion * (normalizedX * normalizedX - 1.0f);
            centerX = (normalizedX + 1.0f) * width * 0.5f;
            float horizon = cameraHorizon(height, state[RustFpsBridge.PLAYER_PITCH]);
            float bottom = horizon - enemyHeight * 0.5f;

            float shade = variant == 0 ? 0.0f : (variant == 1 ? 0.025f : 0.045f);
            shapes.setColor(0.035f + shade, 0.033f + shade * 0.72f,
                    0.030f + shade * 0.45f, 1.0f);
            shapes.rect(centerX - enemyWidth * 0.28f, bottom,
                    enemyWidth * 0.56f, enemyHeight * 0.68f);
            shapes.triangle(centerX - enemyWidth * 0.28f, bottom + enemyHeight * 0.68f,
                    centerX + enemyWidth * 0.28f, bottom + enemyHeight * 0.68f,
                    centerX, bottom + enemyHeight);
            shapes.setColor(0.20f + shade, 0.16f + shade * 0.8f,
                    0.12f + shade * 0.55f, 1.0f);
            shapes.circle(centerX, bottom + enemyHeight * 0.82f, enemyWidth * 0.22f, 8);
            if (variant == 0) {
                shapes.setColor(0.52f, 0.07f, 0.035f, 1.0f);
            } else if (variant == 1) {
                shapes.setColor(0.50f, 0.30f, 0.06f, 1.0f);
            } else {
                shapes.setColor(0.32f, 0.34f, 0.20f, 1.0f);
            }
            shapes.rect(centerX - enemyWidth * 0.09f, bottom + enemyHeight * 0.82f,
                    enemyWidth * 0.18f, Math.max(2.0f, enemyHeight * 0.018f));
        }

        private void drawMuzzleFlash(float width, float height) {
            // The muzzle position is projected by Rust from the glTF
            // muzzle_socket. The flash lasts 45 ms and follows recoil/sway.
            float intensity = bridge.muzzleFlashIntensity();
            if (intensity <= 0.01f) {
                return;
            }

            float x = bridge.muzzleFlashX();
            float y = bridge.muzzleFlashY();
            if (!isFinite(x) || !isFinite(y)) {
                return;
            }
            x = clamp(x, width * 0.74f, width * 0.99f);
            y = clamp(y, height * 0.10f, height * 0.42f);
            float scale = 0.82f + intensity * 0.42f;
            float bloom = Math.max(width, height) * 0.022f * scale;

            // Layered translucent discs act as a compact point-light bloom
            // on the nearby wall while retaining the crisp, low-poly core.
            shapes.setColor(0.96f, 0.39f, 0.12f, 0.045f * intensity);
            shapes.circle(x, y, bloom * 2.6f, 14);
            shapes.setColor(0.98f, 0.56f, 0.20f, 0.085f * intensity);
            shapes.circle(x, y, bloom * 1.55f, 12);
            shapes.setColor(1.0f, 0.69f, 0.31f, 0.20f * intensity);
            shapes.circle(x, y, bloom * 0.82f, 10);

            // Cross-shaped pair of planar triangles creates the hot muzzle flash.
            shapes.setColor(1.0f, 0.70f, 0.28f, 0.88f * intensity);
            shapes.triangle(x - bloom * 0.20f, y - bloom * 0.15f,
                    x + bloom * 1.40f, y + bloom * 0.46f,
                    x + bloom * 0.12f, y + bloom * 1.72f);
            shapes.triangle(x - bloom * 0.16f, y - bloom * 0.08f,
                    x - bloom * 0.58f, y + bloom * 1.62f,
                    x - bloom * 1.45f, y + bloom * 0.48f);
            shapes.setColor(1.0f, 0.94f, 0.73f, 0.92f * intensity);
            shapes.circle(x, y, bloom * 0.34f, 8);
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

            // Reload, flashlight and field-pack buttons use the same muted
            // bodycam panel treatment without changing the world post-process.
            float[] state = bridge.state();
            drawActionButton(width * RELOAD_X, height * (1.0f - RELOAD_TOP - RELOAD_HEIGHT),
                    width * RELOAD_WIDTH, height * RELOAD_HEIGHT, false);
            drawActionButton(width * LIGHT_X, height * (1.0f - LIGHT_TOP - LIGHT_HEIGHT),
                    width * LIGHT_WIDTH, height * LIGHT_HEIGHT,
                    state[RustFpsBridge.FLASHLIGHT_ENABLED] > 0.5f);
            drawActionButton(width * PACK_X, height * (1.0f - PACK_TOP - PACK_HEIGHT),
                    width * PACK_WIDTH, height * PACK_HEIGHT, backpackOpen);

            // Visible reload target; its hitbox is the matching ReloadArea above.
            float buttonX = width * RELOAD_X;
            float buttonY = height * (1.0f - RELOAD_TOP - RELOAD_HEIGHT);
            float buttonWidth = width * RELOAD_WIDTH;
            float buttonHeight = height * RELOAD_HEIGHT;
            shapes.setColor(0.62f, 0.58f, 0.48f, 0.52f);
            shapes.rect(buttonX - 2.0f, buttonY - 2.0f,
                    buttonWidth + 4.0f, buttonHeight + 4.0f);
            shapes.setColor(0.045f, 0.047f, 0.048f, 0.86f);
            shapes.rect(buttonX, buttonY, buttonWidth, buttonHeight);
            shapes.setColor(0.72f, 0.66f, 0.52f, 0.66f);
            shapes.rect(buttonX, buttonY + buttonHeight - 2.0f, buttonWidth, 2.0f);
        }

        private void drawActionButton(float x, float y, float width, float height, boolean active) {
            shapes.setColor(active ? 0.66f : 0.43f, active ? 0.58f : 0.43f,
                    active ? 0.38f : 0.37f, active ? 0.82f : 0.50f);
            shapes.rect(x - 2.0f, y - 2.0f, width + 4.0f, height + 4.0f);
            shapes.setColor(active ? 0.075f : 0.045f, active ? 0.073f : 0.047f,
                    active ? 0.060f : 0.048f, 0.90f);
            shapes.rect(x, y, width, height);
            shapes.setColor(active ? 0.82f : 0.62f, active ? 0.72f : 0.58f,
                    active ? 0.48f : 0.48f, 0.78f);
            shapes.rect(x, y + height - 2.0f, width, 2.0f);
        }

        private void drawVignette(float width, float height) {
            float strength = bridge.state()[RustFpsBridge.VIGNETTE];
            for (int layer = 0; layer < 7; layer++) {
                float falloff = (7.0f - layer) / 7.0f;
                float alpha = strength * falloff * 0.12f;
                float horizontal = width * (0.008f + layer * 0.007f);
                float vertical = height * (0.010f + layer * 0.008f);
                shapes.setColor(0.0f, 0.0f, 0.0f, alpha);
                shapes.rect(0.0f, 0.0f, horizontal, height);
                shapes.rect(width - horizontal, 0.0f, horizontal, height);
                shapes.rect(0.0f, 0.0f, width, vertical);
                shapes.rect(0.0f, height - vertical, width, vertical);
            }
        }

        private void drawBodycamArtifacts(float width, float height) {
            float[] state = bridge.state();
            float grain = state[RustFpsBridge.SENSOR_GRAIN];
            float chromatic = state[RustFpsBridge.CHROMATIC_ABERRATION];
            float scanlines = state[RustFpsBridge.SCANLINE_STRENGTH];

            // Fine scanlines stay intentionally subtle so the image remains sharp.
            shapes.setColor(0.72f, 0.74f, 0.75f, scanlines * 0.24f);
            int lineCount = Math.max(20, (int)(height / 28.0f));
            for (int line = 0; line < lineCount; line++) {
                float y = line * height / lineCount;
                shapes.rect(0.0f, y, width, 1.0f);
            }

            // Red/blue edge separation imitates a small wide-angle sensor fringe.
            float fringeWidth = Math.max(1.0f, width * 0.006f);
            shapes.setColor(0.18f, 0.39f, 0.56f, chromatic * 0.75f);
            shapes.rect(0.0f, height * 0.08f, fringeWidth, height * 0.84f);
            shapes.setColor(0.58f, 0.24f, 0.18f, chromatic * 0.75f);
            shapes.rect(width - fringeWidth, height * 0.08f, fringeWidth, height * 0.84f);

            // Deterministic low-amplitude sensor grain, refreshed per frame.
            int seed = 0x6D2B79F5 ^ (++grainFrame * 0x9E3779B9);
            for (int dot = 0; dot < 112; dot++) {
                seed ^= seed << 13;
                seed ^= seed >>> 17;
                seed ^= seed << 5;
                float x = (seed & 0x7fffffff) % Math.max(1, (int)width);
                seed ^= seed << 13;
                seed ^= seed >>> 17;
                seed ^= seed << 5;
                float y = (seed & 0x7fffffff) % Math.max(1, (int)height);
                float alpha = grain * (0.18f + ((seed >>> 8) & 0xff) / 255.0f * 0.42f);
                if ((seed & 1) == 0) {
                    shapes.setColor(0.92f, 0.88f, 0.78f, alpha);
                } else {
                    shapes.setColor(0.12f, 0.14f, 0.17f, alpha);
                }
                shapes.rect(x, y, 1.5f, 1.5f);
            }
        }

        private void drawHud(float width, float height) {
            float[] state = bridge.state();
            int hp = Math.max(0, (int)state[RustFpsBridge.PLAYER_HP]);
            int maxHp = activeLevelSnapshot == null ? 100 : activeLevelSnapshot.playerMaxHp;
            float healthRatio = clamp(hp / (float)maxHp, 0.0f, 1.0f);
            float barWidth = Math.min(150.0f, Math.max(104.0f, width * 0.22f));
            float barX = 78.0f;
            float barY = height - 52.0f;

            hudCamera.setToOrtho(false, width, height);
            shapes.setProjectionMatrix(hudCamera.combined);
            shapes.begin(ShapeRenderer.ShapeType.Filled);
            shapes.setColor(0.025f, 0.028f, 0.032f, 0.96f);
            shapes.rect(barX, barY, barWidth, 9.0f);
            // Smooth green -> amber -> red gradient. Full health is green;
            // damage changes colour continuously instead of stepping at thresholds.
            if (healthRatio >= 0.5f) {
                float blend = (healthRatio - 0.5f) * 2.0f;
                healthColor.set(0.68f, 0.45f, 0.09f, 1.0f)
                        .lerp(0.13f, 0.42f, 0.24f, 1.0f, blend);
            } else {
                float blend = healthRatio * 2.0f;
                healthColor.set(0.66f, 0.095f, 0.085f, 1.0f)
                        .lerp(0.68f, 0.45f, 0.09f, 1.0f, blend);
            }
            shapes.setColor(healthColor);
            shapes.rect(barX + 1.0f, barY + 1.0f,
                    Math.max(0.0f, (barWidth - 2.0f) * healthRatio), 7.0f);
            shapes.end();

            shapes.begin(ShapeRenderer.ShapeType.Line);
            shapes.setColor(0.48f, 0.49f, 0.47f, 0.92f);
            shapes.rect(barX, barY, barWidth, 9.0f);
            shapes.end();

            batch.setProjectionMatrix(hudCamera.combined);
            batch.begin();
            if (wolfHealthIcon != null) {
                batch.draw(wolfHealthIcon, 14.0f, height - 72.0f, 56.0f, 56.0f);
            }
            font.setColor(new Color(0.90f, 0.89f, 0.84f, 1.0f));
            font.draw(batch, "HP  " + hp + " / " + maxHp, barX, height - 27.0f);
            font.setColor(new Color(0.83f, 0.82f, 0.76f, 1.0f));
            font.draw(batch, "AK-102  " + (int)state[RustFpsBridge.MAGAZINE]
                    + " / " + (int)state[RustFpsBridge.RESERVE_AMMO], barX, height - 76.0f);
            font.setColor(new Color(0.50f, 0.50f, 0.46f, 1.0f));
            font.draw(batch, activeLevelSnapshot == null
                    ? "FPS TRAINING / STONE HALLS"
                    : "CAMPAIGN FLOOR / FPS PREVIEW", barX, height - 100.0f);

            int hostilesRemaining = 0;
            int enemyCount = Math.max(0, Math.min(RustFpsBridge.MAX_ENEMIES,
                    (int)state[RustFpsBridge.ENEMY_COUNT]));
            for (int i = 0; i < enemyCount; i++) {
                int base = RustFpsBridge.ENEMY_DATA_START
                        + i * RustFpsBridge.ENEMY_DATA_STRIDE;
                if (state[base + 3] > 0.5f) {
                    hostilesRemaining++;
                }
            }
            String hostileLabel = activeLevelSnapshot == null
                    ? "HOSTILES  " + hostilesRemaining
                    : "TRACKED  " + hostilesRemaining + " / "
                            + activeLevelSnapshot.totalEnemies;
            font.draw(batch, hostileLabel, width * 0.68f, height - 26.0f);
            font.setColor(new Color(0.88f, 0.83f, 0.70f, 0.96f));
            font.draw(batch, state[RustFpsBridge.RELOADING] > 0.5f ? "RELOADING" : "RELOAD",
                    width * (RELOAD_X + 0.012f),
                    height * (1.0f - RELOAD_TOP - RELOAD_HEIGHT * 0.35f));
            font.draw(batch, state[RustFpsBridge.FLASHLIGHT_ENABLED] > 0.5f ? "LIGHT  ON" : "LIGHT",
                    width * (LIGHT_X + 0.012f),
                    height * (1.0f - LIGHT_TOP - LIGHT_HEIGHT * 0.35f));
            font.draw(batch, backpackOpen ? "CLOSE PACK" : "PACK",
                    width * (PACK_X + 0.012f),
                    height * (PACK_TOP + PACK_HEIGHT * 0.68f));
            if (state[RustFpsBridge.RELOADING] > 0.5f) {
                font.draw(batch, "RELOADING  "
                        + (int)(state[RustFpsBridge.RELOAD_PROGRESS] * 100.0f) + "%",
                        width * (RELOAD_X - 0.015f),
                        height * (1.0f - RELOAD_TOP - RELOAD_HEIGHT - 0.04f));
            }
            if (state[RustFpsBridge.PLAYER_ALIVE] < 0.5f) {
                font.setColor(Color.WHITE);
                font.draw(batch, "YOU DIED  -  BACK TO MENU", width * 0.35f, height * 0.48f);
            }
            batch.end();

            if (backpackOpen) {
                drawBackpackPanel(width, height, state);
            }
        }

        private void drawBackpackPanel(float width, float height, float[] state) {
            final int columns = 4;
            final int rows = 5;
            int count = Math.max(0, Math.min(RustFpsBridge.MAX_BACKPACK_ITEMS,
                    (int)state[RustFpsBridge.BACKPACK_ITEM_COUNT]));
            int capacity = Math.max(0, (int)state[RustFpsBridge.BACKPACK_CAPACITY]);
            float panelWidth = width * 0.62f;
            float panelHeight = height * 0.70f;
            float panelX = (width - panelWidth) * 0.5f;
            float panelY = height * 0.15f;
            float padding = Math.max(8.0f, width * 0.012f);
            float headerHeight = Math.max(32.0f, panelHeight * 0.12f);
            float gap = Math.max(5.0f, width * 0.006f);
            float cellWidth = (panelWidth - padding * 2.0f - gap * (columns - 1)) / columns;
            float cellHeight = (panelHeight - headerHeight - padding * 2.0f - gap * (rows - 1)) / rows;

            shapes.setProjectionMatrix(hudCamera.combined);
            shapes.begin(ShapeRenderer.ShapeType.Filled);
            shapes.setColor(0.014f, 0.016f, 0.018f, 0.94f);
            shapes.rect(panelX, panelY, panelWidth, panelHeight);
            shapes.setColor(0.18f, 0.18f, 0.16f, 0.92f);
            shapes.rect(panelX, panelY + panelHeight - 2.0f, panelWidth, 2.0f);
            for (int index = 0; index < columns * rows; index++) {
                int column = index % columns;
                int row = index / columns;
                float x = panelX + padding + column * (cellWidth + gap);
                float y = panelY + padding + row * (cellHeight + gap);
                shapes.setColor(index < count ? 0.055f : 0.030f,
                        index < count ? 0.058f : 0.032f,
                        index < count ? 0.060f : 0.034f, 0.96f);
                shapes.rect(x, y, cellWidth, cellHeight);
                shapes.setColor(0.19f, 0.19f, 0.17f, 0.85f);
                shapes.rect(x, y, cellWidth, 1.0f);
            }
            shapes.end();

            batch.setProjectionMatrix(hudCamera.combined);
            batch.begin();
            font.setColor(new Color(0.82f, 0.78f, 0.68f, 1.0f));
            font.draw(batch, "FIELD PACK   " + count + " / " + capacity,
                    panelX + padding, panelY + panelHeight - padding);
            font.setColor(new Color(0.50f, 0.51f, 0.48f, 1.0f));
            font.draw(batch, "Rust-owned session inventory  /  I to close",
                    panelX + padding, panelY + panelHeight - headerHeight * 0.55f);
            for (int index = 0; index < count; index++) {
                int column = index % columns;
                int row = index / columns;
                float x = panelX + padding + column * (cellWidth + gap);
                float y = panelY + padding + (rows - 1 - row) * (cellHeight + gap);
                int base = RustFpsBridge.BACKPACK_ITEMS_START
                        + index * RustFpsBridge.BACKPACK_ITEM_STRIDE;
                int type = (int)state[base];
                int quantity = (int)state[base + 1];
                font.setColor(new Color(0.86f, 0.84f, 0.78f, 1.0f));
                font.draw(batch, backpackItemLabel(type), x + 7.0f,
                        y + cellHeight * 0.62f);
                font.setColor(new Color(0.57f, 0.58f, 0.54f, 1.0f));
                font.draw(batch, "QTY  " + quantity, x + 7.0f,
                        y + cellHeight * 0.30f);
            }
            batch.end();
        }

        private String backpackItemLabel(int type) {
            switch (type) {
                case 1: return "AK-102";
                case 2: return "5.56 NATO";
                case 3: return "MEDKIT";
                case 4: return "LIGHT CELL";
                default: return "UNKNOWN";
            }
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
            gpuRenderer.close();
            font.dispose();
            batch.dispose();
            shapes.dispose();
            if (wallAtlas != null) {
                wallAtlas.dispose();
            }
            floorCastTexture.dispose();
            floorCastPixmap.dispose();
            if (wolfHealthIcon != null) {
                wolfHealthIcon.dispose();
            }
            if (bodycamBuffer != null) {
                bodycamBuffer.dispose();
                bodycamBuffer = null;
            }
            if (bodycamShader != null) {
                bodycamShader.dispose();
                bodycamShader = null;
            }
            super.destroy();
        }
    }

    /**
     * Foreground-only AK renderer. Keeping the viewmodel in a final scene layer
     * prevents world, vignette, sensor and HUD passes from covering the weapon.
     */
    /**
     * Foreground AK + black-wolf paw renderer. Rust supplies screen-space
     * vertices with per-vertex perspective depth; this pass owns a fresh depth
     * buffer and uses a minimal GLES2 mesh shader, independent of world/HUD state.
     */
    private final class FpsWeaponOverlay extends Visual {
        private static final String WEAPON_VERTEX_SHADER =
                "attribute vec3 a_position;\n"
                + "attribute vec4 a_color;\n"
                + "varying vec4 v_color;\n"
                + "void main() {\n"
                + "  gl_Position = vec4(a_position, 1.0);\n"
                + "  v_color = a_color;\n"
                + "}\n";

        private static final String WEAPON_FRAGMENT_SHADER =
                "#ifdef GL_ES\n"
                + "precision mediump float;\n"
                + "#endif\n"
                + "varying vec4 v_color;\n"
                + "void main() { gl_FragColor = v_color; }\n";

        private static final int RUST_TRIANGLE_STRIDE = 12;
        private static final int FLOATS_PER_VERTEX = 7;

        private final ShapeRenderer weaponShapes = new ShapeRenderer();
        private final OrthographicCamera fallbackCamera = new OrthographicCamera();
        private final Mesh weaponMesh;
        private final ShaderProgram weaponShader;
        private final float[] meshVertices;

        FpsWeaponOverlay() {
            super(0.0f, 0.0f, Camera.main.width, Camera.main.height);
            int triangleCapacity = Math.max(1, bridge == null ? 1 : bridge.ak47TriangleCount());
            weaponMesh = new Mesh(
                    false,
                    triangleCapacity * 3,
                    0,
                    new VertexAttribute(
                            VertexAttributes.Usage.Position, 3, ShaderProgram.POSITION_ATTRIBUTE),
                    new VertexAttribute(
                            VertexAttributes.Usage.ColorUnpacked, 4, ShaderProgram.COLOR_ATTRIBUTE));
            meshVertices = new float[triangleCapacity * 3 * FLOATS_PER_VERTEX];
            weaponShader = new ShaderProgram(WEAPON_VERTEX_SHADER, WEAPON_FRAGMENT_SHADER);
        }

        @Override
        public void draw() {
            if (bridge == null) {
                return;
            }

            float width = Gdx.graphics.getWidth();
            float height = Gdx.graphics.getHeight();
            if (width <= 0.0f || height <= 0.0f) {
                return;
            }

            fallbackCamera.setToOrtho(false, width, height);
            weaponShapes.setProjectionMatrix(fallbackCamera.combined);

            boolean depthWasEnabled = Gdx.gl.glIsEnabled(GL20.GL_DEPTH_TEST);
            boolean cullWasEnabled = Gdx.gl.glIsEnabled(GL20.GL_CULL_FACE);
            boolean blendWasEnabled = Gdx.gl.glIsEnabled(GL20.GL_BLEND);
            boolean scissorWasEnabled = Gdx.gl.glIsEnabled(GL20.GL_SCISSOR_TEST);

            try {
                int vertexCount = buildMeshVertices(width, height);
                if (vertexCount == 0 || !weaponShader.isCompiled()) {
                    drawFallbackWeapon(width, height);
                    return;
                }

                // The world is painter-ordered pseudo-3D, so its depth values
                // must not leak into the independent weapon viewmodel.
                Gdx.gl.glDisable(GL20.GL_BLEND);
                Gdx.gl.glDisable(GL20.GL_SCISSOR_TEST);
                Gdx.gl.glDepthMask(true);
                Gdx.gl.glClearDepthf(1.0f);
                Gdx.gl.glClear(GL20.GL_DEPTH_BUFFER_BIT);
                Gdx.gl.glEnable(GL20.GL_DEPTH_TEST);
                Gdx.gl.glDepthFunc(GL20.GL_LEQUAL);
                Gdx.gl.glEnable(GL20.GL_CULL_FACE);
                Gdx.gl.glCullFace(GL20.GL_BACK);
                Gdx.gl.glFrontFace(GL20.GL_CCW);

                weaponMesh.setVertices(meshVertices, 0, vertexCount * FLOATS_PER_VERTEX);
                weaponShader.begin();
                try {
                    weaponMesh.render(weaponShader, GL20.GL_TRIANGLES, 0, vertexCount);
                } finally {
                    weaponShader.end();
                }
            } finally {
                Gdx.gl.glDepthMask(true);
                Gdx.gl.glDepthFunc(GL20.GL_LESS);
                Gdx.gl.glFrontFace(GL20.GL_CCW);
                Gdx.gl.glCullFace(GL20.GL_BACK);
                restoreGlState(GL20.GL_DEPTH_TEST, depthWasEnabled);
                restoreGlState(GL20.GL_CULL_FACE, cullWasEnabled);
                restoreGlState(GL20.GL_BLEND, blendWasEnabled);
                restoreGlState(GL20.GL_SCISSOR_TEST, scissorWasEnabled);
            }
        }

        /**
         * Convert Rust's (x, y, depth) x3 + RGB record to interleaved
         * clip-space position/color vertices. Rust already culls back faces
         * and normalizes the surviving screen winding to CCW.
         */
        private int buildMeshVertices(float width, float height) {
            float[] triangles = bridge.ak47Triangles();
            float[] cameraState = bridge.state();
            int triangleCount = Math.min(
                    bridge.ak47TriangleCount(), triangles.length / RUST_TRIANGLE_STRIDE);
            float lens = clamp(
                    cameraState[RustFpsBridge.LENS_DISTORTION] * 0.50f, -0.15f, 0.22f);
            float aspect = width / Math.max(1.0f, height);
            int vertexCount = 0;

            for (int triangleIndex = 0; triangleIndex < triangleCount; triangleIndex++) {
                int source = triangleIndex * RUST_TRIANGLE_STRIDE;
                float x1 = triangles[source];
                float y1 = triangles[source + 1];
                float x2 = triangles[source + 3];
                float y2 = triangles[source + 4];
                float x3 = triangles[source + 6];
                float y3 = triangles[source + 7];
                float red = triangles[source + 9];
                float green = triangles[source + 10];
                float blue = triangles[source + 11];
                float depth0 = triangles[source + 2];
                float depth1 = triangles[source + 5];
                float depth2 = triangles[source + 8];
                if (!isFinite(x1) || !isFinite(y1)
                        || !isFinite(x2) || !isFinite(y2)
                        || !isFinite(x3) || !isFinite(y3)
                        || !isFinite(red) || !isFinite(green) || !isFinite(blue)
                        || !isFinite(depth0) || !isFinite(depth1) || !isFinite(depth2)) {
                    continue;
                }

                float area = (x2 - x1) * (y3 - y1) - (y2 - y1) * (x3 - x1);
                if (area < 0.1f) {
                    continue;
                }

                for (int corner = 0; corner < 3; corner++) {
                    float x = corner == 0 ? x1 : (corner == 1 ? x2 : x3);
                    float y = corner == 0 ? y1 : (corner == 1 ? y2 : y3);
                    float depth = corner == 0 ? depth0 : (corner == 1 ? depth1 : depth2);
                    // Match the bodycam post-process radial lens warp so the
                    // first-person weapon is not an unwarped overlay on the world.
                    float centredX = x / width - 0.5f;
                    float centredY = y / height - 0.5f;
                    float radius2 = centredX * centredX * aspect * aspect
                            + centredY * centredY;
                    float lensScale = 1.0f + lens * radius2;
                    float warpedX = (0.5f + centredX * lensScale) * width;
                    float warpedY = (0.5f + centredY * lensScale) * height;

                    int target = vertexCount * FLOATS_PER_VERTEX;
                    meshVertices[target] = warpedX / width * 2.0f - 1.0f;
                    meshVertices[target + 1] = warpedY / height * 2.0f - 1.0f;
                    meshVertices[target + 2] = clamp(depth, 0.0f, 1.0f) * 2.0f - 1.0f;
                    meshVertices[target + 3] = clamp(red, 0.0f, 1.0f);
                    meshVertices[target + 4] = clamp(green, 0.0f, 1.0f);
                    meshVertices[target + 5] = clamp(blue, 0.0f, 1.0f);
                    meshVertices[target + 6] = 1.0f;
                    vertexCount++;
                }
            }
            return vertexCount;
        }

        private void restoreGlState(int capability, boolean wasEnabled) {
            if (wasEnabled) {
                Gdx.gl.glEnable(capability);
            } else {
                Gdx.gl.glDisable(capability);
            }
        }

        /** Keep a readable silhouette if the GLES shader cannot be created. */
        private void drawFallbackWeapon(float width, float height) {
            weaponShapes.begin(ShapeRenderer.ShapeType.Filled);
            weaponShapes.setColor(0.10f, 0.11f, 0.11f, 1.0f);
            weaponShapes.rect(width * 0.43f, height * 0.18f, width * 0.34f, height * 0.045f);
            weaponShapes.rect(width * 0.69f, height * 0.195f, width * 0.23f, height * 0.012f);
            weaponShapes.rect(width * 0.45f, height * 0.12f, width * 0.075f, height * 0.075f);
            weaponShapes.setColor(0.31f, 0.18f, 0.09f, 1.0f);
            weaponShapes.rect(width * 0.38f, height * 0.19f, width * 0.09f, height * 0.035f);
            weaponShapes.setColor(0.025f, 0.028f, 0.033f, 1.0f);
            weaponShapes.rect(width * 0.64f, height * 0.05f, width * 0.075f, height * 0.14f);
            weaponShapes.rect(width * 0.48f, height * 0.05f, width * 0.075f, height * 0.14f);
            weaponShapes.end();
        }

        @Override
        public void destroy() {
            weaponMesh.dispose();
            weaponShader.dispose();
            weaponShapes.dispose();
            super.destroy();
        }
    }

    private static float cameraHorizon(float height, float pitchRadians) {
        // Match the room's pitch projection so actors shift with the world when the player looks up/down.
        return height * (0.54f - pitchRadians * 0.10f);
    }

    private static boolean isFinite(float value) {
        return !Float.isNaN(value) && !Float.isInfinite(value);
    }

    private static float clamp(float value, float min, float max) {
        return Math.max(min, Math.min(max, value));
    }

    @Override
    public void destroy() {
        syncCampaignStateBack();
        if (touchInput != null) {
            touchInput.reset();
            Game.inputHandler.removeInputProcessor(touchInput);
            touchInput = null;
        }
        if (audio != null) {
            audio.close();
            audio = null;
        }
        if (bridge != null) {
            bridge.close();
            bridge = null;
        }
        RustGameModeBridge.leaveFpsMode();
        if (musicStateCaptured) {
            Music.INSTANCE.enable(previousMusicEnabled);
            musicStateCaptured = false;
        }
        super.destroy();
    }
}
