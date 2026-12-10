package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.badlogic.gdx.Gdx;
import com.badlogic.gdx.Input;
import com.badlogic.gdx.InputAdapter;
import com.badlogic.gdx.graphics.Color;
import com.badlogic.gdx.graphics.GL20;
import com.badlogic.gdx.graphics.OrthographicCamera;
import com.badlogic.gdx.graphics.Texture;
import com.badlogic.gdx.graphics.Pixmap;
import com.badlogic.gdx.graphics.g2d.BitmapFont;
import com.badlogic.gdx.graphics.g2d.SpriteBatch;
import com.badlogic.gdx.graphics.glutils.ShapeRenderer;
import com.badlogic.gdx.utils.Base64Coder;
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
 * Android first-person scene for the original seeded campaign.
 *
 * The original Java Level remains the generator and campaign authority.
 * Rust owns the fixed-step FPS simulation, collision, weapon, hitscan, enemy
 * profiles, item snapshot, world mesh and animated model-space AK viewmodel.
 * FpsGpuRenderer submits the resulting meshes through the existing LibGDX
 * GLES3/EGL context; this scene owns input, HUD and campaign hand-off.
 */
public final class RustFpsScene extends PixelScene {

    private static final float MOVE_RADIUS = 58.0f;
    private static final float RELOAD_X = 0.68f;
    private static final float RELOAD_TOP = 0.46f;
    private static final float RELOAD_WIDTH = 0.18f;
    private static final float RELOAD_HEIGHT = 0.075f;
    private static final float FLASHLIGHT_X = 0.82f;
    private static final float FLASHLIGHT_TOP = 0.60f;
    private static final float FLASHLIGHT_WIDTH = 0.12f;
    private static final float FLASHLIGHT_HEIGHT = 0.065f;
    private static final float BACKPACK_X = 0.055f;
    private static final float BACKPACK_TOP = 0.60f;
    private static final float BACKPACK_WIDTH = 0.14f;
    private static final float BACKPACK_HEIGHT = 0.065f;

    private static FpsLevelSnapshot pendingLevelSnapshot;
    private static boolean launchNewRunOnFirstFloor;
    private static boolean launchFpsAfterGeneratedFloor;

    private FpsLevelSnapshot activeLevelSnapshot;
    private RustFpsBridge bridge;
    private FpsAudio audio;
    private int lastAudioEventFlags;
    private FpsFrameLayer frameLayer;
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
    private boolean inventoryOpen;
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
        bridge = new RustFpsBridge(activeLevelSnapshot);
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
        flashlightArea = new FlashlightArea(viewWidth * FLASHLIGHT_X, viewHeight * FLASHLIGHT_TOP,
                viewWidth * FLASHLIGHT_WIDTH, viewHeight * FLASHLIGHT_HEIGHT);
        backpackArea = new BackpackArea(viewWidth * BACKPACK_X, viewHeight * BACKPACK_TOP,
                viewWidth * BACKPACK_WIDTH, viewHeight * BACKPACK_HEIGHT);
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

        boolean sprint = Gdx.input.isKeyPressed(Input.Keys.SHIFT_LEFT)
                || Gdx.input.isKeyPressed(Input.Keys.SHIFT_RIGHT);
        if (Gdx.input.isKeyJustPressed(Input.Keys.I)) {
            inventoryOpen = !inventoryOpen;
            if (touchInput != null) {
                touchInput.reset();
            }
        }
        boolean flashlightToggle = flashlightTogglePressed
                || Gdx.input.isKeyJustPressed(Input.Keys.F);
        boolean fire = !inventoryOpen
                && (triggerHeld || Gdx.input.isKeyPressed(Input.Keys.SPACE));
        boolean reload = !inventoryOpen
                && (reloadPressed || Gdx.input.isKeyJustPressed(Input.Keys.R));
        if (inventoryOpen) {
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
            inventoryOpen = !inventoryOpen;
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
            if (bridge == null || inventoryOpen) {
                return false;
            }

            // Let the Noosa pointer areas handle all fixed action buttons.
            if ((backArea != null && backArea.overlapsScreenPoint(screenX, screenY))
                    || (reloadArea != null && reloadArea.overlapsScreenPoint(screenX, screenY))
                    || (flashlightArea != null && flashlightArea.overlapsScreenPoint(screenX, screenY))
                    || (backpackArea != null && backpackArea.overlapsScreenPoint(screenX, screenY))) {
                return false;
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


        private static final String WOLF_HEALTH_ICON_BASE64 =
                "iVBORw0KGgoAAAANSUhEUgAAADAAAAAwCAMAAABg3Am1AAADAFBMVEUYFhf08/Lx8e4mJSQKCAnr6+kQDg42NTUgHR4RDxBH"
                + "RkZnZ2a6urnZ2dghHyAyMihXVlaHh4aqqqnJycgiIx2ZmZh3d3YyLCzw7+1GRTgREQ1mFBMMDxAJEBArCgoxFRU/QDJAPz+g"
                + "oJ7Q0M0zIB8yLzBUOzhQT09QUUBgX19gYF+UHBybIByUMC2Rj4+RkY+0HRyzNjTAv77Qz87g394AAAAAAAAAAAAAAAAAAAAA"
                + "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"
                + "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"
                + "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"
                + "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"
                + "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"
                + "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"
                + "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"
                + "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAACCvWWdAAAB"
                + "AHRSTlP/////////////////////////////////////////////////////////////////////////////////////////"
                + "////////////////////////////////////////////////////////////////////////////////////////////////"
                + "////////////////////////////////////////////////////////////////////////////////////////////////"
                + "//////////////////////////////////////////////////////////8AU/cHJQAAAwdJREFUeNqVVgly2zAMBElQtxRJ"
                + "jmW3uSZJj+n0bv//NhcLUocVOZPSdiyHuwQWl0Sn/1y09U+DZa03byFYQCO+Iu7M6wQf4cbiuyCi2tjLhEdvvMC9Bcmbnon4"
                + "M5gXCMSFWPDPAINTsHPEPX5tEnCeq41PO2EcRQGTEChV8kuCSVl2mXbmB6c9jHwJBN7LtawVwdRMB8GDkTK3tamJMgeGE5dm"
                + "xkToOUtlVxhly46p79QATAwainOCN4MoxHkCYFYiKUFkQwWELAjiZYuQuISmJQzg5YzkjzlqPicCTkhh4aMevFgObnIZ4qyM"
                + "SDDeSZBkm/ncxuHQBNlLAgrB63ZGKwMHmMiQvJExEmriZO2PMpQgPvmom0J9ghCik5+xkiAiRR7ULxAE76EhRChf29C/VdW1"
                + "XsuQYrtUL5Czck2NdAYqRAn+uW85oQsrUbMiI9QHiYTdUEhZML2yuIBQvOkUmDu3gjTnfnmjzWhBCJqXHlCooyWjGxsRBLHR"
                + "8piz7IJPgw4Ga0HwpuNmtZ8wuTlOeBeVt6MGcaiZwp7kAXR3K6nXQg/hYHS8aoABl3AeDr7lO93Obu6/HhapcMXehyjBQM5F"
                + "Gbrm0839g6Le/f51EwWpic6HwNIJ80e6ftBzsuL7twfgpDk+TCrUuDoEl06mLeU6JE5wGTXycW7sWEmJJJrLWhOG0vAVaqlJ"
                + "GUkQkODdEo/j0506ZGK1ytR6qqpRHsXjI6WRCOeHytqZcIRvZh/DykwLfCYvHJPW5ggNoeOE7EvtH03XjOexvNtdKKVFT1dP"
                + "+0FEcOPOHIpTSky0UD1ODRVUBdnRwtRso+5S8SMBNn62Wq1BApxb1CHLSDbzXAolbspFmgTfZIv+qTFfF7MVLrXB2TwXtxNM"
                + "7uXwGHbGnk1vvxcnxjmQJJK98xbc/7WnFaFsU41jgqIVeLaSbNZ3IFk1bc2OROu4eHmP8/Uj5xuzg99LDDbvor0j3ho2V1fX"
                + "F+7Tzl1vzTHnLj8JzC05Xsjn9WeNqeljkK/f8jQTu+Jqa/Mf+S9PcRq1dKMAAAAASUVORK5CYII="
                ;

        private final ShapeRenderer shapes = new ShapeRenderer();
        private final SpriteBatch batch = new SpriteBatch();
        private final BitmapFont font = new BitmapFont();
        private final OrthographicCamera hudCamera = new OrthographicCamera();
        private final Texture wolfHealthIcon;
        private final Color healthColor = new Color();
        private final FpsGpuRenderer gpuRenderer;

        FpsFrameLayer() {
            super(0.0f, 0.0f, Camera.main.width, Camera.main.height);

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
            drawBackpackPanel(width, height);
            Gdx.gl.glDisable(GL20.GL_BLEND);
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

            drawActionButton(width, height, BACKPACK_X, BACKPACK_TOP,
                    BACKPACK_WIDTH, BACKPACK_HEIGHT);
            drawActionButton(width, height, FLASHLIGHT_X, FLASHLIGHT_TOP,
                    FLASHLIGHT_WIDTH, FLASHLIGHT_HEIGHT);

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

        private void drawActionButton(float width, float height, float left, float top,
                                      float widthRatio, float heightRatio) {
            float x = width * left;
            float y = height * (1.0f - top - heightRatio);
            float w = width * widthRatio;
            float h = height * heightRatio;
            shapes.setColor(0.54f, 0.52f, 0.46f, 0.48f);
            shapes.rect(x - 1.5f, y - 1.5f, w + 3.0f, h + 3.0f);
            shapes.setColor(0.035f, 0.038f, 0.040f, 0.88f);
            shapes.rect(x, y, w, h);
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
            font.setColor(new Color(0.78f, 0.80f, 0.69f, 0.96f));
            font.draw(batch, "WOLF OPERATIVE", barX, height - 12.0f);
            font.setColor(new Color(0.90f, 0.89f, 0.84f, 1.0f));
            font.draw(batch, "HP  " + hp + " / " + maxHp, barX, height - 27.0f);
            font.setColor(new Color(0.83f, 0.82f, 0.76f, 1.0f));
            font.draw(batch, "AK-102  " + (int)state[RustFpsBridge.MAGAZINE]
                    + " / " + (int)state[RustFpsBridge.RESERVE_AMMO], barX, height - 76.0f);
            font.setColor(new Color(0.76f, 0.73f, 0.64f, 0.92f));
            font.draw(batch, state[RustFpsBridge.FLASHLIGHT_ON] > 0.5f
                    ? "WEAPON LIGHT  ON" : "WEAPON LIGHT  OFF",
                    width * (FLASHLIGHT_X + 0.005f),
                    height * (1.0f - FLASHLIGHT_TOP - FLASHLIGHT_HEIGHT * 0.34f));
            font.setColor(new Color(0.76f, 0.73f, 0.64f, 0.92f));
            font.draw(batch, "PACK",
                    width * (BACKPACK_X + 0.012f),
                    height * (1.0f - BACKPACK_TOP - BACKPACK_HEIGHT * 0.34f));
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
                    width * (RELOAD_X + 0.015f),
                    height * (1.0f - RELOAD_TOP - RELOAD_HEIGHT * 0.35f));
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
        }

        private void drawBackpackPanel(float width, float height) {
            if (!inventoryOpen || bridge == null) {
                return;
            }
            float[] state = bridge.state();
            int count = Math.max(0, Math.min(RustFpsBridge.MAX_BACKPACK_ITEMS,
                    (int)state[RustFpsBridge.BACKPACK_COUNT]));
            int capacity = Math.max(0, (int)state[RustFpsBridge.BACKPACK_CAPACITY]);
            float panelWidth = Math.min(width * 0.66f, 520.0f);
            float panelHeight = Math.min(height * 0.68f, 560.0f);
            float panelX = (width - panelWidth) * 0.5f;
            float panelY = (height - panelHeight) * 0.5f;

            hudCamera.setToOrtho(false, width, height);
            shapes.setProjectionMatrix(hudCamera.combined);
            shapes.begin(ShapeRenderer.ShapeType.Filled);
            shapes.setColor(0.012f, 0.014f, 0.016f, 0.94f);
            shapes.rect(panelX, panelY, panelWidth, panelHeight);
            shapes.end();
            shapes.begin(ShapeRenderer.ShapeType.Line);
            shapes.setColor(0.47f, 0.45f, 0.39f, 0.90f);
            shapes.rect(panelX, panelY, panelWidth, panelHeight);
            shapes.end();

            batch.setProjectionMatrix(hudCamera.combined);
            batch.begin();
            font.setColor(new Color(0.86f, 0.83f, 0.74f, 1.0f));
            font.draw(batch, "FIELD PACK   " + count + " / " + capacity,
                    panelX + 22.0f, panelY + panelHeight - 28.0f);
            font.setColor(new Color(0.51f, 0.52f, 0.50f, 1.0f));
            font.draw(batch, "RUST INVENTORY   /   TAP PACK OR PRESS I TO CLOSE",
                    panelX + 22.0f, panelY + panelHeight - 52.0f);
            for (int i = 0; i < count; i++) {
                int base = RustFpsBridge.BACKPACK_DATA_START
                        + i * RustFpsBridge.BACKPACK_ITEM_STRIDE;
                String name = bridge.backpackNameForId((int)state[base]);
                if (name.length() > 30) {
                    name = name.substring(0, 27) + "...";
                }
                int quantity = Math.max(1, (int)state[base + 1]);
                boolean bag = state[base + 2] > 0.5f;
                float rowY = panelY + panelHeight - 84.0f - i * 22.0f;
                if (rowY < panelY + 18.0f) {
                    break;
                }
                font.setColor(new Color(0.75f, 0.75f, 0.70f, 0.94f));
                font.draw(batch, String.format(java.util.Locale.ROOT, "%02d", i + 1),
                        panelX + 22.0f, rowY);
                font.setColor(new Color(0.84f, 0.82f, 0.76f, 1.0f));
                font.draw(batch, name + (bag ? "  [BAG]" : "")
                        + (quantity > 1 ? "  x" + quantity : ""),
                        panelX + 62.0f, rowY);
            }
            if (count == 0) {
                font.setColor(new Color(0.58f, 0.59f, 0.56f, 0.92f));
                font.draw(batch, "EMPTY", panelX + 22.0f, panelY + panelHeight - 88.0f);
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

        

        @Override
        public void destroy() {
            gpuRenderer.close();
            font.dispose();
            batch.dispose();
            shapes.dispose();
            if (wolfHealthIcon != null) {
                wolfHealthIcon.dispose();
            }
            super.destroy();
        }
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
