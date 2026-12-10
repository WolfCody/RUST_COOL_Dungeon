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
import com.shatteredpixel.shatteredpixeldungeon.levels.Level;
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
    private float lastCampaignWorldX;
    private float lastCampaignWorldY;
    private boolean campaignPositionInitialized;
    private boolean campaignCellTeleported;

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
        if (activeLevelSnapshot != null) {
            lastCampaignWorldX = activeLevelSnapshot.playerX;
            lastCampaignWorldY = activeLevelSnapshot.playerY;
            campaignPositionInitialized = true;
        }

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
        syncRustActorsToCampaign(bridge.state());
    }

    /**
     * Apply the Rust-owned actor snapshot to the original campaign objects.
     * Dead mobs are finalized through Mob.die(hero) exactly once, preserving
     * their XP, loot, badge and death callbacks while FPS is still active.
     */
    private boolean syncRustActorsToCampaign(float[] state) {
        if (state == null || state.length < RustFpsBridge.STATE_FLOATS
                || activeLevelSnapshot == null || Dungeon.level == null
                || Dungeon.hero == null) {
            return false;
        }

        Hero hero = Dungeon.hero;
        boolean campaignContentChanged = false;
        Mob[] originalMobs = activeLevelSnapshot.enemyRefs;
        if (originalMobs != null) {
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
                int restoredMobHp = Math.max(0, Math.min(mob.HT,
                        Math.round(state[base + 2])));
                if (state[base + 3] < 0.5f || restoredMobHp <= 0) {
                    mob.HP = 0;
                    mob.die(hero);
                    campaignContentChanged = true;
                    continue;
                }

                int mobCell = nearestCampaignWalkableCell(state[base], state[base + 1]);
                if (mobCell >= 0) {
                    mob.pos = mobCell;
                    if (mob.sprite != null) {
                        mob.sprite.place(mobCell);
                    }
                }
                mob.HP = restoredMobHp;
            }
        }

        int restoredHp = Math.max(0, Math.min(hero.HT,
                Math.round(state[RustFpsBridge.PLAYER_HP])));
        boolean rustPlayerAlive = state[RustFpsBridge.PLAYER_ALIVE] >= 0.5f
                && restoredHp > 0;
        if (!rustPlayerAlive) {
            boolean wasAlive = hero.isAlive();
            hero.HP = 0;
            if (wasAlive) {
                hero.die(hero);
            }
            return campaignContentChanged;
        }

        int heroCell = nearestCampaignWalkableCell(
                state[RustFpsBridge.PLAYER_X], state[RustFpsBridge.PLAYER_Y]);
        if (heroCell >= 0) {
            hero.pos = heroCell;
            if (hero.sprite != null) {
                hero.sprite.place(heroCell);
            }
        }
        hero.HP = restoredHp;
        return campaignContentChanged;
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

    /**
     * Walk every grid cell crossed by the continuous Rust movement segment and
     * invoke the original campaign cell-entry callback once per newly entered cell.
     * This restores trap, plant, web, water, grass, well and door interactions
     * without copying their legacy gameplay rules into the FPS runtime.
     */
    private boolean processCampaignCellEntries(float startX, float startY,
                                               float endX, float endY) {
        Level level = Dungeon.level;
        Hero hero = Dungeon.hero;
        if (level == null || hero == null || !hero.isAlive()
                || !isFinite(startX) || !isFinite(startY)
                || !isFinite(endX) || !isFinite(endY)) {
            return false;
        }

        int width = level.width();
        int height = level.height();
        int cellX = (int)Math.floor(startX);
        int cellY = (int)Math.floor(startY);
        int endCellX = (int)Math.floor(endX);
        int endCellY = (int)Math.floor(endY);
        if (cellX < 0 || cellY < 0 || cellX >= width || cellY >= height
                || endCellX < 0 || endCellY < 0
                || endCellX >= width || endCellY >= height) {
            return false;
        }
        if (cellX == endCellX && cellY == endCellY) {
            return false;
        }

        double deltaX = endX - startX;
        double deltaY = endY - startY;
        int stepX = deltaX > 0.0 ? 1 : deltaX < 0.0 ? -1 : 0;
        int stepY = deltaY > 0.0 ? 1 : deltaY < 0.0 ? -1 : 0;
        double infinity = Double.POSITIVE_INFINITY;
        double deltaTimeX = stepX == 0 ? infinity : Math.abs(1.0 / deltaX);
        double deltaTimeY = stepY == 0 ? infinity : Math.abs(1.0 / deltaY);
        double boundaryX = stepX > 0 ? cellX + 1.0 : cellX;
        double boundaryY = stepY > 0 ? cellY + 1.0 : cellY;
        double maxTimeX = stepX == 0 ? infinity : (boundaryX - startX) / deltaX;
        double maxTimeY = stepY == 0 ? infinity : (boundaryY - startY) / deltaY;

        boolean enteredCell = false;
        campaignCellTeleported = false;
        int maxSteps = width + height + 4;
        for (int step = 0; step < maxSteps
                && (cellX != endCellX || cellY != endCellY); step++) {
            if (maxTimeX < maxTimeY) {
                cellX += stepX;
                maxTimeX += deltaTimeX;
            } else if (maxTimeY < maxTimeX) {
                cellY += stepY;
                maxTimeY += deltaTimeY;
            } else {
                // A corner crossing enters the diagonal cell directly; it does
                // not synthesize visits to the two side-adjacent cells.
                cellX += stepX;
                cellY += stepY;
                maxTimeX += deltaTimeX;
                maxTimeY += deltaTimeY;
            }

            if (cellX < 0 || cellY < 0 || cellX >= width || cellY >= height) {
                break;
            }

            int cell = cellY * width + cellX;
            hero.pos = cell;
            if (hero.sprite != null) {
                hero.sprite.place(cell);
            }
            level.occupyCell(hero);
            enteredCell = true;

            if (!hero.isAlive()) {
                break;
            }
            if (hero.pos != cell) {
                // Original traps/plant effects may relocate the Hero. Stop
                // walking the stale segment and let Rust adopt the new cell.
                campaignCellTeleported = true;
                break;
            }
        }
        return enteredCell;
    }

    /** Transfer all changes made by the original Level callbacks back to Rust. */
    private void syncCampaignChangesToRust(float playerX, float playerY) {
        if (bridge == null || activeLevelSnapshot == null
                || Dungeon.level == null || Dungeon.hero == null) {
            return;
        }
        int[] tileTypes = activeLevelSnapshot.captureCurrentTileTypes();
        boolean[] solid = activeLevelSnapshot.captureCurrentSolid();
        int[] enemyData = activeLevelSnapshot.captureCurrentEnemyData();
        int[] itemData = activeLevelSnapshot.captureCurrentItemData();

        // Keep the adapter's walkability cache current for the next actor sync.
        System.arraycopy(tileTypes, 0, activeLevelSnapshot.tileTypes, 0, tileTypes.length);
        System.arraycopy(solid, 0, activeLevelSnapshot.solid, 0, solid.length);

        Hero hero = Dungeon.hero;
        bridge.syncCampaignSnapshot(playerX, playerY, Math.max(0, hero.HP),
                hero.isAlive(), tileTypes, solid, enemyData, itemData);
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

            if (activeLevelSnapshot != null && Dungeon.level != null && Dungeon.hero != null) {
                // Mirror Rust-owned combat results into the original actor objects
                // before invoking a legacy cell callback. This allows traps/plants
                // to see the current HP and position of nearby campaign mobs.
                boolean campaignContentChanged = syncRustActorsToCampaign(state);
                float endX = state[RustFpsBridge.PLAYER_X];
                float endY = state[RustFpsBridge.PLAYER_Y];

                if (campaignPositionInitialized && Dungeon.hero.isAlive()) {
                    boolean enteredCell = processCampaignCellEntries(
                            lastCampaignWorldX, lastCampaignWorldY, endX, endY);
                    if (enteredCell) {
                        float syncX = endX;
                        float syncY = endY;
                        if (campaignCellTeleported && Dungeon.hero.pos >= 0
                                && Dungeon.hero.pos < activeLevelSnapshot.width
                                * activeLevelSnapshot.height) {
                            syncX = Dungeon.hero.pos % activeLevelSnapshot.width + 0.5f;
                            syncY = Dungeon.hero.pos / activeLevelSnapshot.width + 0.5f;
                        }
                        syncCampaignChangesToRust(syncX, syncY);
                        state = bridge.state();
                        endX = state[RustFpsBridge.PLAYER_X];
                        endY = state[RustFpsBridge.PLAYER_Y];
                        campaignContentChanged = false;
                    }
                }

                // A Rust kill invokes the original Mob.die hook above. Refresh
                // Rust's heap/enemy snapshot even when the player did not enter
                // another cell during this frame.
                if (campaignContentChanged) {
                    syncCampaignChangesToRust(endX, endY);
                    state = bridge.state();
                    endX = state[RustFpsBridge.PLAYER_X];
                    endY = state[RustFpsBridge.PLAYER_Y];
                }

                lastCampaignWorldX = endX;
                lastCampaignWorldY = endY;
                campaignPositionInitialized = true;
            }

            int eventFlags = (int)state[RustFpsBridge.EVENT_FLAGS];
            if (activeLevelSnapshot != null
                    && Dungeon.hero != null && Dungeon.hero.isAlive()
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
