package com.shatteredpixel.shatteredpixeldungeon.scenes;
import com.shatteredpixel.shatteredpixeldungeon.QuickSlot;
import com.badlogic.gdx.graphics.Pixmap;
import com.badlogic.gdx.files.FileHandle;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;

import com.badlogic.gdx.Gdx;
import com.badlogic.gdx.audio.Sound;
import com.badlogic.gdx.Input;
import com.badlogic.gdx.InputAdapter;
import com.badlogic.gdx.graphics.Color;
import com.badlogic.gdx.graphics.GL20;
import com.badlogic.gdx.graphics.OrthographicCamera;
import com.badlogic.gdx.graphics.Texture;
import com.badlogic.gdx.graphics.g2d.BitmapFont;
import com.badlogic.gdx.graphics.g2d.SpriteBatch;
import com.badlogic.gdx.graphics.glutils.ShapeRenderer;
import com.badlogic.gdx.utils.Align;
import com.watabou.glscripts.Script;
import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.items.Gold;
import com.shatteredpixel.shatteredpixeldungeon.items.food.Food;
import com.shatteredpixel.shatteredpixeldungeon.items.Heap;
import com.shatteredpixel.shatteredpixeldungeon.items.Item;
import com.shatteredpixel.shatteredpixeldungeon.items.bags.Bag;
import com.shatteredpixel.shatteredpixeldungeon.items.OperatorRadio;
import com.shatteredpixel.shatteredpixeldungeon.items.RadioMedkit;
import com.shatteredpixel.shatteredpixeldungeon.items.EquipableItem;
import com.shatteredpixel.shatteredpixeldungeon.items.KindOfWeapon;
import com.shatteredpixel.shatteredpixeldungeon.items.KindofMisc;
import com.shatteredpixel.shatteredpixeldungeon.items.armor.Armor;
import com.shatteredpixel.shatteredpixeldungeon.GamesInProgress;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.AscensionChallenge;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Buff;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Cripple;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Degrade;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.FlavourBuff;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Hex;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Vulnerable;
import com.shatteredpixel.shatteredpixeldungeon.actors.Char;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Weakness;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.Hero;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.HeroClass;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.HeroSubClass;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Mob;
import com.shatteredpixel.shatteredpixeldungeon.items.Amulet;
import com.shatteredpixel.shatteredpixeldungeon.levels.HallsBossLevel;
import com.shatteredpixel.shatteredpixeldungeon.levels.Level;
import com.shatteredpixel.shatteredpixeldungeon.levels.SewerLevel;
import com.shatteredpixel.shatteredpixeldungeon.levels.VaultLevel;
import com.shatteredpixel.shatteredpixeldungeon.levels.Terrain;
import com.shatteredpixel.shatteredpixeldungeon.levels.features.LevelTransition;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsAudio;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustGameModeBridge;
import com.shatteredpixel.shatteredpixeldungeon.Chrome;
import com.shatteredpixel.shatteredpixeldungeon.ShatteredPixelDungeon;
import com.shatteredpixel.shatteredpixeldungeon.scenes.GameScene;
import com.shatteredpixel.shatteredpixeldungeon.sprites.HeroSprite;
import com.shatteredpixel.shatteredpixeldungeon.ui.StyledButton;
import com.shatteredpixel.shatteredpixeldungeon.ui.RenderedTextBlock;
import com.watabou.input.PointerEvent;
import com.watabou.noosa.Camera;
import com.watabou.noosa.Game;
import com.watabou.noosa.PointerArea;
import com.watabou.noosa.Visual;
import com.watabou.noosa.audio.Music;

import java.io.PrintWriter;
import java.io.StringWriter;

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
    private static final float FPS_QUICKSLOT_LEFT = 0.325f;
    private static final float FPS_QUICKSLOT_TOP = 0.035f;
    private static final float FPS_QUICKSLOT_WIDTH = 0.052f;
    private static final float FPS_QUICKSLOT_HEIGHT = 0.075f;
    private static final float FPS_QUICKSLOT_GAP = 0.007f;
    private static final float RADIO_AMMO_LEFT = 0.405f;
    private static final float RADIO_AMMO_TOP = 0.505f;
    private static final float RADIO_MEDKIT_LEFT = 0.405f;
    private static final float RADIO_MEDKIT_TOP = 0.615f;
    private static final float RADIO_OFFER_WIDTH = 0.205f;
    private static final float RADIO_OFFER_HEIGHT = 0.072f;
    private static final float RADIO_CLOSE_LEFT = 0.615f;
    private static final float RADIO_CLOSE_TOP = 0.275f;


    private static final float MOVE_RADIUS = 58.0f;
    // Keep action controls in the side margins so the centre of the FPS view
    // remains clear. These same normalized bounds drive drawing and touch input.
    private static final float RELOAD_X = 0.845f;
    private static final float RELOAD_TOP = 0.055f;
    private static final float RELOAD_WIDTH = 0.115f;
    private static final float RELOAD_HEIGHT = 0.070f;
    private static final float WEAPON_X = 0.705f;
    private static final float WEAPON_TOP = 0.055f;
    private static final float WEAPON_WIDTH = 0.115f;
    private static final float WEAPON_HEIGHT = 0.070f;
    private static final float FLASHLIGHT_X = 0.845f;
    private static final float FLASHLIGHT_TOP = 0.145f;
    private static final float FLASHLIGHT_WIDTH = 0.115f;
    private static final float FLASHLIGHT_HEIGHT = 0.065f;
    private static final float INTERACT_X = 0.705f;
    private static final float INTERACT_TOP = 0.145f;
    private static final float INTERACT_WIDTH = 0.115f;
    private static final float INTERACT_HEIGHT = 0.065f;
    private static final float BACKPACK_X = 0.035f;
    private static final float BACKPACK_TOP = 0.055f;
    private static final float BACKPACK_WIDTH = 0.105f;
    private static final float BACKPACK_HEIGHT = 0.065f;
    private static final float LEAN_LEFT_X = 0.155f;
    private static final float LEAN_RIGHT_X = 0.245f;
    private static final float LEAN_TOP = 0.155f;
    private static final float LEAN_WIDTH = 0.075f;
    private static final float LEAN_HEIGHT = 0.060f;
    private static final float FIRE_X = 0.035f;
    private static final float FIRE_TOP = 0.145f;
    private static final float FIRE_WIDTH = 0.105f;
    private static final float FIRE_HEIGHT = 0.075f;
    // Explicit, visible exit for returning to the same legacy 2D campaign floor.
    private static final float RETURN_2D_X = 0.035f;
    private static final float RETURN_2D_TOP = 0.245f;
    private static final float RETURN_2D_WIDTH = 0.115f;
    private static final float RETURN_2D_HEIGHT = 0.055f;
    private static FpsLevelSnapshot pendingLevelSnapshot;
    private static RustFpsScene activeCampaignScene;
    private boolean radioShopOpen;
    private String radioShopStatus = "CHANNEL 03 / ENCRYPTED FIELD SUPPLY";

    private static boolean launchNewRunOnFirstFloor;
    private static boolean launchFpsAfterGeneratedFloor;

    private FpsLevelSnapshot activeLevelSnapshot;
    private int[] currentItemSpriteIds = new int[0];
    private RustFpsBridge bridge;
    private FpsAudio audio;
    private FpsFrameLayer frameLayer;
    private RenderedTextBlock interactionLabel;
    private FpsTouchInput touchInput;
    private BackArea backArea;

    private float moveForward;
    private float moveRight;
    private float lookDeltaX;
    private float lookDeltaY;
    private boolean triggerHeld;
    private boolean reloadPressed;
    private boolean weaponSwitchPressed;
    private boolean flashlightTogglePressed;
    private boolean interactPressed;
    private boolean leanLeftHeld;
    private boolean leanRightHeld;
    private boolean inventoryOpen;
    private int backpackScrollOffset;
    private Bag backpackView;
    private final java.util.ArrayList<Bag> backpackBagStack = new java.util.ArrayList<>();
    private int selectedBackpackIndex = -1;
    private String backpackStatus = "SELECT AN ITEM";
    private Item assigningQuickSlotItem;
    private String fpsHudFeedback;
    private float fpsHudFeedbackSeconds;
    // Short-lived tactical HUD feedback; gameplay state remains Rust-authoritative.
    private float previousHudHp = -1.0f;
    private final float[] previousEnemyHp = new float[RustFpsBridge.MAX_ENEMIES];
    private float damageFlashSeconds;
    private float hitMarkerSeconds;
    private int confirmedKills;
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

    /** Preserve FPS mode when the original campaign transitions through a Chasm fall. */
    public static void notifyCampaignFloorFall() {
        RustFpsScene scene = activeCampaignScene;
        if (scene != null && scene.bridge != null && scene.activeLevelSnapshot != null) {
            launchFpsAfterGeneratedFloor = true;
        }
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
    /** Open the campaign radio from its backpack item or quick slot. */
    public static void openRadioShop() {
        RustFpsScene scene = activeCampaignScene;
        if (scene == null || scene.bridge == null) {
            return;
        }
        scene.radioShopOpen = true;
        scene.setInventoryOpen(false);
        scene.radioShopStatus = "LINK ESTABLISHED / CHANNEL 03";
        if (scene.frameLayer != null) {
            scene.frameLayer.playRadioStatic();
        }
    }

    /** Use a field medkit through the Rust-owned health state. */
    public static void useRadioMedkit(RadioMedkit medkit) {
        RustFpsScene scene = activeCampaignScene;
        if (scene != null) {
            scene.useRadioMedkitInternal(medkit);
        }
    }

    private void useRadioMedkitInternal(RadioMedkit medkit) {
        if (medkit == null) {
            radioShopStatus = "NO FIELD MEDKIT SELECTED";
            return;
        }
        if (bridge == null || Dungeon.hero == null || Dungeon.hero.belongings == null
                || Dungeon.hero.belongings.backpack == null) {
            radioShopStatus = "MEDKIT REQUIRES AN ACTIVE FPS CAMPAIGN";
            return;
        }
        if (medkit.quantity() <= 0) {
            radioShopStatus = "FIELD MEDKIT EMPTY";
            return;
        }

        int healed = bridge.healPlayer(40);
        if (healed <= 0) {
            radioShopStatus = "MEDKIT NOT USED / HP FULL OR OPERATOR DOWN";
            return;
        }

        // Rust owns real-time HP during FPS play; mirror its accepted result to
        // the original Hero before the item is detached or the next campaign tick.
        Dungeon.hero.HP = Math.max(0, Math.min(Dungeon.hero.HT,
                (int)bridge.state()[RustFpsBridge.PLAYER_HP]));
        if (medkit.quantity() > 1) {
            medkit.quantity(medkit.quantity() - 1);
        } else {
            medkit.detach(Dungeon.hero.belongings.backpack);
        }
        medkit.updateQuickslot();
        radioShopStatus = "FIELD MEDKIT USED / +" + healed + " HP";
    }

    private void buyRadioAmmo() {
        if (bridge == null || Dungeon.hero == null) {
            radioShopStatus = "NO RUST SESSION";
            return;
        }
        final int price = 25;
        if (Dungeon.gold < price) {
            radioShopStatus = "INSUFFICIENT GOLD / 25 REQUIRED";
            return;
        }
        int added = bridge.addReserveAmmo(30);
        if (added <= 0) {
            radioShopStatus = "RESERVE FULL / PURCHASE CANCELLED";
            return;
        }
        Dungeon.gold -= price;
        radioShopStatus = "SUPPLY RECEIVED / +" + added + " ROUNDS";
    }

    private void buyRadioMedkit() {
        if (Dungeon.hero == null) {
            radioShopStatus = "NO OPERATOR INVENTORY";
            return;
        }
        final int price = 35;
        if (Dungeon.gold < price) {
            radioShopStatus = "INSUFFICIENT GOLD / 35 REQUIRED";
            return;
        }
        RadioMedkit medkit = new RadioMedkit();
        if (!medkit.collect(Dungeon.hero.belongings.backpack)) {
            radioShopStatus = "PACK FULL / PURCHASE CANCELLED";
            return;
        }
        Dungeon.gold -= price;
        RadioMedkit ownedMedkit = (RadioMedkit)Dungeon.hero.belongings.getItem(RadioMedkit.class);
        if (ownedMedkit == null) ownedMedkit = medkit;
        if (Dungeon.quickslot.getItem(1) == null) {
            Dungeon.quickslot.setSlot(1, ownedMedkit);
        } else {
            for (int slot = 0; slot < QuickSlot.SIZE; slot++) {
                if (Dungeon.quickslot.getItem(slot) == null) {
                    Dungeon.quickslot.setSlot(slot, ownedMedkit);
                    break;
                }
            }
        }
        medkit.updateQuickslot();
        radioShopStatus = "FIELD MEDKIT ADDED TO BACKPACK";
    }

    private void closeRadioShop() {
        radioShopOpen = false;
        setInventoryOpen(false);
        if (frameLayer != null) {
            frameLayer.stopRadioStatic();
        }
    }

    public static void enterFromCurrentLevel() {
        launchNewRunOnFirstFloor = false;
        launchFpsAfterGeneratedFloor = false;
        pendingLevelSnapshot = FpsLevelSnapshot.captureCurrentFloor();
        ShatteredPixelDungeon.switchNoFade(RustFpsScene.class);
    }

    @Override
    public void create() {
        com.watabou.utils.RuntimeDiagnostics.mark("RustFpsScene.create: begin");
        super.create();
        com.watabou.utils.RuntimeDiagnostics.mark("RustFpsScene.create: after super.create");

        // FPS uses only weapon and world audio. Disable the music service itself
        // so no scene callback can restart a dungeon track while this mode is active.
        previousMusicEnabled = Music.INSTANCE.isEnabled();
        musicStateCaptured = true;
        Music.INSTANCE.end();
        Music.INSTANCE.enable(false);

        com.watabou.utils.RuntimeDiagnostics.mark("RustFpsScene.create: Rust game mode transition");
        if (RustGameModeBridge.currentMode() != RustGameModeBridge.MODE_FPS
                && !RustGameModeBridge.enterFpsMode()) {
            throw new IllegalStateException("Rust refused the FPS mode transition");
        }

        activeLevelSnapshot = pendingLevelSnapshot;
        pendingLevelSnapshot = null;
        com.watabou.utils.RuntimeDiagnostics.mark("RustFpsScene.create: constructing RustFpsBridge");
        bridge = new RustFpsBridge(activeLevelSnapshot);
        currentItemSpriteIds = activeLevelSnapshot == null
                ? new int[0] : activeLevelSnapshot.captureCurrentItemSpriteIds();
        com.watabou.utils.RuntimeDiagnostics.mark("RustFpsScene.create: initializing FPS audio");
        audio = new FpsAudio(bridge,
                activeLevelSnapshot == null ? 0 : activeLevelSnapshot.width,
                activeLevelSnapshot == null ? 0 : activeLevelSnapshot.height,
                activeLevelSnapshot == null ? null : activeLevelSnapshot.solid);
        com.watabou.utils.RuntimeDiagnostics.mark("RustFpsScene.create: FPS audio initialized");

        // The FPS renderer draws heaps directly from Level data; the normal
        // GameScene ItemSprites are not part of this scene. Replace stale or
        // missing UI sprites with safe no-op handles before gameplay.
        if (Dungeon.level != null && Dungeon.level.heaps != null) {
            for (Heap heap : Dungeon.level.heaps.valueList()) {
                if (heap != null) {
                    heap.sprite = new Heap.NoopItemSprite(heap);
                }
            }
        }
        if (activeLevelSnapshot != null) {
            activeCampaignScene = this;
            lastCampaignWorldX = activeLevelSnapshot.playerX;
            lastCampaignWorldY = activeLevelSnapshot.playerY;
            campaignPositionInitialized = true;
        }

        com.watabou.utils.RuntimeDiagnostics.mark("RustFpsScene.create: constructing GPU frame layer");
        frameLayer = new FpsFrameLayer();
        com.watabou.utils.RuntimeDiagnostics.mark("RustFpsScene.create: GPU frame layer ready");
        frameLayer.camera = Camera.main;
        addToBack(frameLayer);

        // The default LibGDX BitmapFont is ASCII-only. Use the project's
        // system-font text renderer so the contextual action stays Russian.
        interactionLabel = PixelScene.renderTextBlock("", 4);
        interactionLabel.hardlight(0xE6D9C2);
        interactionLabel.camera = Camera.main;
        add(interactionLabel);

        touchInput = new FpsTouchInput();
        // InputHandler owns LibGDX's InputMultiplexer; insert FPS first so it
        // captures each complete touch sequence before inherited Noosa input.
        Game.inputHandler.addInputProcessor(touchInput);

        backArea = new BackArea(5.0f, 5.0f, 43.0f, 17.0f);
        add(backArea);

        // The GLES3 world pass now draws the AK and attached wolf paws together
        // in camera space with their own foreground depth clear.
    }

    private void clearInputState() {
        moveForward = 0.0f;
        moveRight = 0.0f;
        lookDeltaX = 0.0f;
        lookDeltaY = 0.0f;
        triggerHeld = false;
        reloadPressed = false;
        weaponSwitchPressed = false;
        flashlightTogglePressed = false;
        interactPressed = false;
        leanLeftHeld = false;
        leanRightHeld = false;
        if (touchInput != null) {
            touchInput.clearPointers();
        }
    }

    @Override
    public void onPause() {
        super.onPause();
    }

    @Override
    public void onResume() {
        clearInputState();
        super.onResume();
    }

    /**
     * Return the Rust-owned FPS simulation delta to the original campaign
     * actors before switching back to the turn-based GameScene.
     *
     * The original Level, its seed, loot tables, Mob subclasses and Heap objects
     * remain authoritative. Killed original mobs go through Mob.die(hero), so
     * normal XP, loot rolls, badges and death effects are retained.
     */
    private static boolean isHudHit(int screenX, int screenY, int screenWidth, int screenHeight,
                                    float left, float top, float width, float height) {
        float x = screenX / (float)Math.max(1, screenWidth);
        float y = screenY / (float)Math.max(1, screenHeight);
        return x >= left && x <= left + width && y >= top && y <= top + height;
    }

    private int quickSlotAt(int screenX, int screenY, int screenWidth, int screenHeight) {
        for (int slot = 0; slot < QuickSlot.SIZE; slot++) {
            float left = FPS_QUICKSLOT_LEFT + slot * (FPS_QUICKSLOT_WIDTH + FPS_QUICKSLOT_GAP);
            if (isHudHit(screenX, screenY, screenWidth, screenHeight, left,
                    FPS_QUICKSLOT_TOP, FPS_QUICKSLOT_WIDTH, FPS_QUICKSLOT_HEIGHT)) {
                return slot;
            }
        }
        return -1;
    }

    private void setInventoryOpen(boolean open) {
        inventoryOpen = open;
        assigningQuickSlotItem = null;
        if (open) {
            backpackView = Dungeon.hero != null && Dungeon.hero.belongings != null
                    ? Dungeon.hero.belongings.backpack : null;
            backpackBagStack.clear();
            selectedBackpackIndex = -1;
            backpackScrollOffset = 0;
            backpackStatus = "SELECT AN ITEM";
        } else {
            backpackBagStack.clear();
            backpackView = null;
            selectedBackpackIndex = -1;
        }
        clearInputState();
    }

    private void useFpsQuickSlot(int slot) {
        if (slot < 0 || slot >= QuickSlot.SIZE || Dungeon.hero == null) {
            return;
        }
        Item item = Dungeon.quickslot.getItem(slot);
        if (item instanceof OperatorRadio) {
            if (radioShopOpen) {
                closeRadioShop();
            } else {
                openRadioShop();
            }
            showFpsHudFeedback("FIELD RADIO");
        } else if (item instanceof RadioMedkit) {
            useRadioMedkitInternal((RadioMedkit)item);
            showFpsHudFeedback(radioShopStatus);
        } else if (item instanceof Food) {
            if (((Food)item).useForFps(Dungeon.hero)) {
                Item.updateQuickslot();
                radioShopStatus = "FOOD CONSUMED";
                syncCampaignWorldAfterInventoryMutation();
            } else {
                radioShopStatus = "THIS FOOD REQUIRES A SPECIAL FPS ADAPTER";
            }
            showFpsHudFeedback(radioShopStatus);
        } else if (item instanceof EquipableItem) {
            equipCampaignItem((EquipableItem)item);
            radioShopStatus = backpackStatus;
            showFpsHudFeedback(backpackStatus);
        } else if (item instanceof Bag && isCampaignItemOwned(item)) {
            setInventoryOpen(true);
            openSelectedQuickSlotBag((Bag)item);
        } else if (item != null) {
            radioShopStatus = "NO SAFE FPS ACTION FOR THIS QUICK SLOT ITEM";
            showFpsHudFeedback(radioShopStatus);
        }
    }

    private void showFpsHudFeedback(String message) {
        if (message == null || message.isEmpty()) return;
        fpsHudFeedback = message;
        fpsHudFeedbackSeconds = 1.65f;
    }

    private void syncCampaignStateBack() {
        if (campaignStateSynced || bridge == null || activeLevelSnapshot == null
                || !activeLevelSnapshot.isCurrentFloor() || Dungeon.hero == null) {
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
                || activeLevelSnapshot == null || !activeLevelSnapshot.isCurrentFloor()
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
                    int deathCell = mob.pos;
                    mob.HP = 0;
                    mob.die(hero);
                    dropFpsSalvageGold(mob, deathCell);
                    campaignContentChanged = true;
                    continue;
                }

                int mobCell = nearestCampaignWalkableCell(state[base], state[base + 1]);
                if (mobCell >= 0) {
                    mob.pos = mobCell;
                    if (GameScene.isGameSceneActive() && mob.sprite != null) {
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
            if (GameScene.isGameSceneActive() && hero.sprite != null) {
                hero.sprite.place(heroCell);
            }
        }
        hero.HP = restoredHp;
        applyFpsStatusEffects(hero, state);
        return campaignContentChanged;
    }

    /**
     * FPS kills leave a small, guaranteed salvage cache in the original
     * campaign heap. The reward is deterministic (no extra RNG consumption),
     * scales with enemy threat, and is skipped for summoned boss minions.
     * Gold remains a real campaign item: normal pickup updates Dungeon.gold,
     * statistics, badges and the radio's supply balance.
     */
    private static void dropFpsSalvageGold(Mob mob, int deathCell) {
        if (mob == null || Dungeon.level == null || deathCell < 0
                || deathCell >= Dungeon.level.length()
                || mob.properties().contains(Char.Property.BOSS_MINION)) {
            return;
        }

        int amount;
        if (mob.properties().contains(Char.Property.BOSS)) {
            amount = 15 + Math.min(10, mob.HT / 25);
        } else if (mob.properties().contains(Char.Property.MINIBOSS)) {
            amount = 7 + Math.min(5, mob.HT / 30);
        } else {
            amount = Math.max(1, Math.min(5, 1 + mob.HT / 30));
        }

        Dungeon.level.drop(new Gold(amount), deathCell);
    }

    /**
     * Reattach status effects accumulated during the Rust FPS session to the
     * original Hero before returning to the turn-based campaign. The Rust
     * snapshot stores remaining durations, while Buff.prolong preserves any
     * matching effect that was already active in the paused Java campaign.
     */
    private static void applyFpsStatusEffects(Hero hero, float[] state) {
        applyFpsStatusEffect(hero, state, RustFpsBridge.STATUS_WEAKNESS_SECONDS, Weakness.class);
        applyFpsStatusEffect(hero, state, RustFpsBridge.STATUS_VULNERABLE_SECONDS, Vulnerable.class);
        applyFpsStatusEffect(hero, state, RustFpsBridge.STATUS_HEX_SECONDS, Hex.class);
        applyFpsStatusEffect(hero, state, RustFpsBridge.STATUS_DEGRADE_SECONDS, Degrade.class);
        applyFpsStatusEffect(hero, state, RustFpsBridge.STATUS_CRIPPLE_SECONDS, Cripple.class);
    }

    private static <T extends FlavourBuff> void applyFpsStatusEffect(
            Hero hero, float[] state, int stateIndex, Class<T> buffClass) {
        float remainingSeconds = state[stateIndex];
        if (Float.isNaN(remainingSeconds) || Float.isInfinite(remainingSeconds)
                || remainingSeconds <= 0.0f) {
            return;
        }
        Buff.prolong(hero, buffClass, remainingSeconds);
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
            int previousCell = hero.pos;
            if (activeLevelSnapshot != null && previousCell >= 0
                    && previousCell < level.map.length
                    && level.map[previousCell] == Terrain.OPEN_DOOR) {
                activeLevelSnapshot.closeDoorForFps(previousCell);
            }

            hero.pos = cell;
            if (GameScene.isGameSceneActive() && hero.sprite != null) {
                hero.sprite.place(cell);
            }
            // Door.enter() calls GameScene.updateMap()/Dungeon.observe(), which
            // can dereference legacy CharSprite objects while the FPS scene owns
            // the render loop. Update only the authoritative Level data here.
            if (activeLevelSnapshot != null && level.map[cell] == Terrain.DOOR) {
                activeLevelSnapshot.openDoorForFps(cell);
            } else {
                level.occupyCell(hero);
            }
            enteredCell = true;

            if (launchFpsAfterGeneratedFloor) {
                // The original Chasm transition owns the next floor generation.
                // Do not send this old-floor state to the next Rust session.
                break;
            }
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

    /**
     * Release the current Rust session after the original campaign requested a
     * floor transition. InterlevelScene will create/load the next original floor
     * and consume the one-shot FPS hand-off flag.
     */
    private void handoffToGeneratedCampaignFloor() {
        campaignStateSynced = true;
        RustGameModeBridge.leaveFpsMode();
        if (bridge != null) {
            bridge.close();
            bridge = null;
        }
    }

    /** Transfer all changes made by the original Level callbacks back to Rust. */
    private void syncCampaignChangesToRust(float playerX, float playerY) {
        if (bridge == null || activeLevelSnapshot == null
                || !activeLevelSnapshot.isCurrentFloor() || Dungeon.hero == null) {
            return;
        }
        int[] tileTypes = activeLevelSnapshot.captureCurrentTileTypes();
        boolean[] solid = activeLevelSnapshot.captureCurrentSolid();
        boolean[][] ballisticaFlags = activeLevelSnapshot.captureCurrentBallisticaFlags();
        int[] staticOccupiedCells = activeLevelSnapshot.captureCurrentStaticOccupiedCells();
        int[] enemyData = activeLevelSnapshot.captureCurrentEnemyData();
        int[] itemData = activeLevelSnapshot.captureCurrentItemData();
        int[] itemSpriteIds = activeLevelSnapshot.captureCurrentItemSpriteIds();
        activeLevelSnapshot.refreshCurrentTileVisuals();
        currentItemSpriteIds = itemSpriteIds;

        // Keep the adapter's walkability cache current for the next actor sync.
        System.arraycopy(tileTypes, 0, activeLevelSnapshot.tileTypes, 0, tileTypes.length);
        System.arraycopy(solid, 0, activeLevelSnapshot.solid, 0, solid.length);
        System.arraycopy(ballisticaFlags[0], 0, activeLevelSnapshot.ballisticaSolid, 0, solid.length);
        System.arraycopy(ballisticaFlags[1], 0, activeLevelSnapshot.passable, 0, solid.length);
        System.arraycopy(ballisticaFlags[2], 0, activeLevelSnapshot.avoid, 0, solid.length);
        activeLevelSnapshot.staticOccupiedCells = staticOccupiedCells;

        Hero hero = Dungeon.hero;
        bridge.syncCampaignSnapshot(playerX, playerY, Math.max(0, hero.HP),
                hero.isAlive(), tileTypes, solid, ballisticaFlags[0], ballisticaFlags[1],
                ballisticaFlags[2], staticOccupiedCells, enemyData, itemData);

        // Rust may relocate the player to the nearest free cell if a campaign
        // callback has just made the traversed cell blocked (for example, a
        // trap or terrain effect). Mirror that safe position into the original
        // Hero before the next legacy callback or interaction runs.
        if (hero.isAlive()) {
            float[] reconciled = bridge.state();
            int safeCell = nearestCampaignWalkableCell(
                    reconciled[RustFpsBridge.PLAYER_X],
                    reconciled[RustFpsBridge.PLAYER_Y]);
            if (safeCell >= 0 && hero.pos != safeCell) {
                hero.pos = safeCell;
                if (GameScene.isGameSceneActive() && hero.sprite != null) {
                    hero.sprite.place(safeCell);
                }
            }
        }
    }


    private static final int INTERACTION_PICKUP = 1;
    private static final int INTERACTION_OPEN = 2;
    private static final int INTERACTION_DOOR = 3;
    private static final int INTERACTION_TRANSITION = 4;
    private static final int INTERACTION_UNLOCK = 5;

    private static final class FpsInteractionTarget {
        final int cell;
        final int kind;
        final String label;
        final LevelTransition transition;

        FpsInteractionTarget(int cell, int kind, String label, LevelTransition transition) {
            this.cell = cell;
            this.kind = kind;
            this.label = label;
            this.transition = transition;
        }
    }

    /**
     * Resolve only interactions backed by the original campaign Level. Prefer
     * the cell in front of the current yaw, then fall back to the hero's cell.
     * World axes are X/Y and yaw zero faces +Y in the FPS controller.
     */
    private FpsInteractionTarget currentInteractionTarget(float[] state) {
        if (activeLevelSnapshot == null || state == null
                || state.length < RustFpsBridge.STATE_FLOATS
                || Dungeon.level == null || Dungeon.hero == null
                || !activeLevelSnapshot.isCurrentFloor()) {
            return null;
        }

        // Rust's grid-DDA is authoritative for the first cell crossed by
        // the camera ray. Do not approximate this again with a Java look-ahead
        // distance: that can select the player's own cell near tile boundaries.
        if (bridge != null) {
            int frontCell = bridge.facingCell();
            long cellCount = (long)activeLevelSnapshot.width * activeLevelSnapshot.height;
            if (frontCell >= 0 && (long)frontCell < cellCount) {
                FpsInteractionTarget target = interactionTargetAt(frontCell);
                if (target != null) {
                    return target;
                }
            }
        }
        // A wide stair landing or a heap under the player's feet can still be
        // activated when no supported target occupies the forward cell.
        return interactionTargetAt(Dungeon.hero.pos);
    }

    private FpsInteractionTarget interactionTargetAt(int cell) {
        Level level = Dungeon.level;
        if (level == null || cell < 0 || cell >= level.map.length) {
            return null;
        }

        Heap heap = level.heaps.get(cell);
        if (heap != null && !heap.hidden) {
            if (heap.type == Heap.Type.HEAP && heap.size() > 0
                    && isFpsSafePickup(heap.peek())) {
                return new FpsInteractionTarget(cell, INTERACTION_PICKUP, "ПОДНЯТЬ", null);
            }
            // Empty chests are still real world objects. Use Hero's original key,
            // cursed-key and Heap.open rules; never spawn Java-only Wraiths here.
            if (Dungeon.hero.canOpenChestForFps(cell)) {
                return new FpsInteractionTarget(cell, INTERACTION_OPEN, "ОТКРЫТЬ", null);
            }
        }

        int terrain = level.map[cell];
        if ((terrain == Terrain.LOCKED_DOOR || terrain == Terrain.HERO_LKD_DR
                || terrain == Terrain.CRYSTAL_DOOR || terrain == Terrain.LOCKED_EXIT)
                && Dungeon.hero.canUnlockDoorForFps(cell)) {
            return new FpsInteractionTarget(cell, INTERACTION_UNLOCK, "ОТКРЫТЬ", null);
        }

        LevelTransition transition = level.getTransition(cell);
        // Locked floors deliberately hide exits until their normal campaign
        // conditions are met; never send the player into a failed scene handoff.
        if (transition != null && !level.locked
                && supportsDirectFpsTransition(level, transition) && transition.inside(cell)) {
            String label = transition.type == LevelTransition.Type.REGULAR_EXIT
                    || transition.type == LevelTransition.Type.BRANCH_EXIT ? "ВНИЗ"
                    : transition.type == LevelTransition.Type.SURFACE ? "НАРУЖУ" : "ВВЕРХ";
            return new FpsInteractionTarget(cell, INTERACTION_TRANSITION, label, transition);
        }
        if (level.map[cell] == Terrain.DOOR) {
            return new FpsInteractionTarget(cell, INTERACTION_DOOR, "ОТКРЫТЬ", null);
        }
        return null;
    }

    /**
     * Restrict pickup to the normal Item/EquipableItem pipeline and the small
     * set of special overrides audited for sprite-null safety. Unreviewed
     * one-off pickup overrides stay hidden until their presentation effects
     * have their own null guards.
     */
    private boolean isFpsSafePickup(Item item) {
        if (item == null) {
            return false;
        }
        try {
            Class<?> owner = item.getClass()
                    .getMethod("doPickUp", Hero.class, int.class)
                    .getDeclaringClass();
            if (owner == Item.class || owner == EquipableItem.class) {
                return true;
            }
            String name = owner.getName();
            return name.equals("com.shatteredpixel.shatteredpixeldungeon.items.Gold")
                    || name.equals("com.shatteredpixel.shatteredpixeldungeon.items.Dewdrop")
                    || name.equals("com.shatteredpixel.shatteredpixeldungeon.items.EnergyCrystal")
                    || name.equals("com.shatteredpixel.shatteredpixeldungeon.items.LostBackpack")
                    || name.equals("com.shatteredpixel.shatteredpixeldungeon.items.bombs.Bomb$DoubleBomb")
                    || name.equals("com.shatteredpixel.shatteredpixeldungeon.items.keys.Key")
                    || name.equals("com.shatteredpixel.shatteredpixeldungeon.items.journal.Guidebook")
                    || name.equals("com.shatteredpixel.shatteredpixeldungeon.items.journal.DocumentPage")
                    || name.equals("com.shatteredpixel.shatteredpixeldungeon.items.quest.DwarfToken");
        } catch (NoSuchMethodException error) {
            return false;
        }
    }


    private void updateInteractionLabel(float[] state) {
        if (interactionLabel == null) {
            return;
        }
        FpsInteractionTarget target = currentInteractionTarget(state);
        if (target == null) {
            interactionLabel.text("");
            return;
        }

        if (!target.label.equals(interactionLabel.text())) {
            interactionLabel.text(target.label);
        }
        float uiWidth = Camera.main.width;
        float uiHeight = Camera.main.height;
        float buttonWidth = uiWidth * INTERACT_WIDTH;
        float buttonHeight = uiHeight * INTERACT_HEIGHT;
        float buttonLeft = uiWidth * INTERACT_X;
        float buttonBottom = uiHeight * (1.0f - INTERACT_TOP - INTERACT_HEIGHT);
        interactionLabel.maxWidth(Math.max(1, (int)(buttonWidth - 6.0f)));
        interactionLabel.align(RenderedTextBlock.CENTER_ALIGN);
        interactionLabel.setPos(
                buttonLeft + (buttonWidth - interactionLabel.width()) * 0.5f,
                buttonBottom + (buttonHeight - interactionLabel.height()) * 0.5f);
    }

    private boolean performFpsInteraction(FpsInteractionTarget target) {
        if (target == null || Dungeon.level == null || Dungeon.hero == null
                || activeLevelSnapshot == null || !Dungeon.hero.isAlive()
                || !activeLevelSnapshot.isCurrentFloor()) {
            return false;
        }

        if (target.kind == INTERACTION_PICKUP) {
            Heap heap = Dungeon.level.heaps.get(target.cell);
            if (heap == null || heap.type != Heap.Type.HEAP || heap.size() <= 0) {
                return false;
            }
            Item item = heap.peek();
            if (!isFpsSafePickup(item) || !item.doPickUp(Dungeon.hero, target.cell)) {
                return false;
            }
            heap.pickUp();
            return true;
        }

        if (target.kind == INTERACTION_OPEN) {
            return Dungeon.hero.openChestForFps(target.cell);
        }

        if (target.kind == INTERACTION_DOOR) {
            return activeLevelSnapshot.openDoorForFps(target.cell);
        }

        if (target.kind == INTERACTION_UNLOCK) {
            return Dungeon.hero.unlockDoorForFps(target.cell);
        }

        if (target.kind == INTERACTION_TRANSITION) {
            return activateCampaignTransition(target.cell);
        }
        return false;
    }

    private void openSelectedQuickSlotBag(Bag bag) {
        if (bag == null || Dungeon.hero == null || Dungeon.hero.belongings == null
                || !isCampaignItemOwned(bag) || backpackView == null) {
            backpackStatus = "CONTAINER IS NO LONGER AVAILABLE";
            return;
        }
        backpackBagStack.add(backpackView);
        backpackView = bag;
        selectedBackpackIndex = -1;
        backpackScrollOffset = 0;
        assigningQuickSlotItem = null;
        clearInputState();
        backpackStatus = "OPENED " + bag.name().toUpperCase(java.util.Locale.ROOT);
    }

    private boolean isRootBackpackView() {
        return Dungeon.hero != null && Dungeon.hero.belongings != null
                && backpackView == Dungeon.hero.belongings.backpack
                && backpackBagStack.isEmpty();
    }

    private boolean isCampaignGearEquipped(Item item) {
        if (item == null || Dungeon.hero == null || Dungeon.hero.belongings == null) {
            return false;
        }
        return Dungeon.hero.belongings.weapon == item
                || Dungeon.hero.belongings.armor == item
                || Dungeon.hero.belongings.artifact == item
                || Dungeon.hero.belongings.misc == item
                || Dungeon.hero.belongings.ring == item
                || Dungeon.hero.belongings.secondWep == item;
    }

    private boolean isCampaignItemOwned(Item item) {
        if (item == null || Dungeon.hero == null || Dungeon.hero.belongings == null
                || Dungeon.hero.belongings.backpack == null) {
            return false;
        }
        return Dungeon.hero.belongings.backpack.contains(item) || isCampaignGearEquipped(item);
    }

    private int equippedItemCount() {
        if (!isRootBackpackView()) return 0;
        int count = 0;
        if (Dungeon.hero.belongings.weapon != null) count++;
        if (Dungeon.hero.belongings.armor != null) count++;
        if (Dungeon.hero.belongings.artifact != null) count++;
        if (Dungeon.hero.belongings.misc != null) count++;
        if (Dungeon.hero.belongings.ring != null) count++;
        if (Dungeon.hero.belongings.secondWep != null) count++;
        return count;
    }

    private Item equippedItemAt(int index) {
        if (!isRootBackpackView() || index < 0) return null;
        int current = 0;
        Item[] equipment = {
                Dungeon.hero.belongings.weapon,
                Dungeon.hero.belongings.armor,
                Dungeon.hero.belongings.artifact,
                Dungeon.hero.belongings.misc,
                Dungeon.hero.belongings.ring,
                Dungeon.hero.belongings.secondWep
        };
        for (Item item : equipment) {
            if (item != null) {
                if (current == index) return item;
                current++;
            }
        }
        return null;
    }

    private int backpackDisplayCount() {
        return backpackView == null ? 0 : backpackView.items.size() + equippedItemCount();
    }

    private Item backpackDisplayItemAt(int index) {
        if (backpackView == null || index < 0) return null;
        int worn = equippedItemCount();
        if (index < worn) return equippedItemAt(index);
        int bagIndex = index - worn;
        return bagIndex < backpackView.items.size() ? backpackView.items.get(bagIndex) : null;
    }

    private boolean runCampaignGearMutationWithoutTurn(Hero hero,
            java.util.function.BooleanSupplier mutation) {
        com.shatteredpixel.shatteredpixeldungeon.actors.Actor.FpsTurnState schedulerState =
                hero.captureFpsTurnState();
        boolean wasReady = hero.ready;
        try {
            return mutation.getAsBoolean();
        } finally {
            // Keep the campaign item/effect changes, but discard Hero.spend(),
            // spendAndNext() and next() side effects from the old turn queue.
            hero.restoreFpsTurnState(schedulerState);
            hero.ready = wasReady;
        }
    }

    private void syncCampaignWorldAfterInventoryMutation() {
        if (bridge == null) return;
        float[] state = bridge.state();
        syncCampaignChangesToRust(state[RustFpsBridge.PLAYER_X],
                state[RustFpsBridge.PLAYER_Y]);
    }

    private boolean assignSelectedItemToQuickSlot(int slot) {
        Item item = selectedBackpackItem();
        if (slot < 0 || slot >= QuickSlot.SIZE || item == null
                || Dungeon.hero == null || Dungeon.hero.belongings == null
                || !isCampaignItemOwned(item)) {
            backpackStatus = "ITEM IS NO LONGER IN YOUR INVENTORY";
            assigningQuickSlotItem = null;
            return false;
        }
        Dungeon.quickslot.setSlot(slot, item);
        Item.updateQuickslot();
        assigningQuickSlotItem = null;
        backpackStatus = "ASSIGNED TO QUICK SLOT " + (slot + 1);
        showFpsHudFeedback(backpackStatus);
        return true;
    }

    private void equipSelectedBackpackItem() {
        Item item = selectedBackpackItem();
        if (!(item instanceof EquipableItem) || Dungeon.hero == null) {
            backpackStatus = "SELECT EQUIPMENT FIRST";
            return;
        }
        equipCampaignItem((EquipableItem)item);
    }

    /**
     * Use only direct campaign equipment APIs that do not open legacy choice
     * windows. The old turn queue is not ticked while Rust owns the FPS scene.
     */
    private boolean equipCampaignItem(EquipableItem item) {
        Hero hero = Dungeon.hero;
        if (item == null || hero == null || hero.belongings == null
                || Dungeon.level == null || !hero.isAlive()
                || !isCampaignItemOwned(item)) {
            backpackStatus = "NO ACTIVE CAMPAIGN OPERATOR";
            return false;
        }

        int ownQuickSlot = Dungeon.quickslot.getSlot(item);
        int replacedQuickSlot = -1;
        boolean success;
        if (isCampaignGearEquipped(item)) {
            success = runCampaignGearMutationWithoutTurn(hero,
                    () -> item.doUnequip(hero, true, false));
            if (!success) {
                backpackStatus = "CANNOT UNEQUIP / CURSED OR SLOT BLOCKED";
                return false;
            }
            if (ownQuickSlot >= 0 && isCampaignItemOwned(item)) {
                Dungeon.quickslot.setSlot(ownQuickSlot, item);
            }
            Item.updateQuickslot();
            backpackStatus = hero.belongings.backpack.contains(item)
                    ? "EQUIPMENT STORED IN FIELD PACK" : "EQUIPMENT DROPPED / PACK FULL";
            showFpsHudFeedback(backpackStatus);
            selectedBackpackIndex = -1;
            assigningQuickSlotItem = null;
            syncCampaignWorldAfterInventoryMutation();
            return true;
        }

        if (item instanceof KindOfWeapon) {
            KindOfWeapon weapon = (KindOfWeapon)item;
            if (hero.subClass == HeroSubClass.CHAMPION) {
                if (hero.belongings.weapon == null) {
                    success = runCampaignGearMutationWithoutTurn(hero,
                            () -> weapon.doEquip(hero));
                } else if (hero.belongings.secondWep == null) {
                    success = runCampaignGearMutationWithoutTurn(hero,
                            () -> weapon.equipSecondary(hero));
                } else {
                    backpackStatus = "BOTH WEAPON SLOTS FULL / UNEQUIP ONE FIRST";
                    return false;
                }
            } else {
                replacedQuickSlot = hero.belongings.weapon == null
                        ? -1 : Dungeon.quickslot.getSlot(hero.belongings.weapon);
                success = runCampaignGearMutationWithoutTurn(hero,
                        () -> weapon.doEquip(hero));
            }
        } else if (item instanceof Armor) {
            Armor armor = (Armor)item;
            Armor oldArmor = hero.belongings.armor;
            if (!(hero.sprite instanceof HeroSprite)) {
                backpackStatus = "ARMOR CANNOT BE EQUIPPED WITHOUT CAMPAIGN SPRITE";
                return false;
            }
            // Armor.doEquip may open a seal-transfer WndOptions window. FPS mode
            // has no turn-based window stack, so refuse that one special case.
            if (hero.heroClass == HeroClass.WARRIOR && armor.checkSeal() == null
                    && oldArmor != null && oldArmor.checkSeal() != null) {
                backpackStatus = "SEAL TRANSFER REQUIRES THE 2D INVENTORY";
                return false;
            }
            replacedQuickSlot = oldArmor == null ? -1 : Dungeon.quickslot.getSlot(oldArmor);
            success = runCampaignGearMutationWithoutTurn(hero,
                    () -> armor.doEquip(hero));
        } else if (item instanceof KindofMisc) {
            KindofMisc misc = (KindofMisc)item;
            boolean wouldOpenSwapWindow = false;
            if (misc instanceof com.shatteredpixel.shatteredpixeldungeon.items.artifacts.Artifact) {
                wouldOpenSwapWindow = hero.belongings.artifact != null
                        && hero.belongings.misc != null
                        && !(hero.belongings.misc instanceof com.shatteredpixel.shatteredpixeldungeon.items.rings.Ring
                        && hero.belongings.ring == null);
            } else if (misc instanceof com.shatteredpixel.shatteredpixeldungeon.items.rings.Ring) {
                wouldOpenSwapWindow = hero.belongings.misc != null
                        && hero.belongings.ring != null
                        && !(hero.belongings.misc instanceof com.shatteredpixel.shatteredpixeldungeon.items.artifacts.Artifact
                        && hero.belongings.artifact == null);
            }
            if (wouldOpenSwapWindow) {
                backpackStatus = "MISC SLOT FULL / REARRANGE IN 2D INVENTORY";
                return false;
            }
            success = runCampaignGearMutationWithoutTurn(hero,
                    () -> misc.doEquip(hero));
        } else {
            backpackStatus = "THIS EQUIPMENT TYPE HAS NO FPS ADAPTER";
            return false;
        }

        if (!success) {
            backpackStatus = "EQUIP FAILED / CHECK CURSE OR SLOT";
            return false;
        }
        if (ownQuickSlot >= 0 && isCampaignItemOwned(item)) {
            Dungeon.quickslot.setSlot(ownQuickSlot, item);
        } else if (replacedQuickSlot >= 0 && isCampaignItemOwned(item)
                && item.defaultAction() != null) {
            Dungeon.quickslot.setSlot(replacedQuickSlot, item);
        }
        Item.updateQuickslot();
        selectedBackpackIndex = -1;
        assigningQuickSlotItem = null;
        backpackStatus = "EQUIPPED: " + item.name().toUpperCase(java.util.Locale.ROOT);
        showFpsHudFeedback(backpackStatus);
        syncCampaignWorldAfterInventoryMutation();
        return true;
    }

    private boolean handleBackpackTap(int screenX, int screenY, float width, float height) {
        if (Dungeon.hero == null || Dungeon.hero.belongings == null
                || Dungeon.level == null || backpackView == null) {
            return false;
        }
        float uiScale = Math.max(1.0f, height / 360.0f);
        float panelWidth = Math.min(width * 0.72f, 560.0f * uiScale);
        float panelHeight = Math.min(height * 0.76f, 580.0f * uiScale);
        float panelX = (width - panelWidth) * 0.5f;
        float panelY = (height - panelHeight) * 0.5f;
        float bottomY = height - screenY;
        if (screenX < panelX || screenX > panelX + panelWidth
                || bottomY < panelY || bottomY > panelY + panelHeight) {
            return false;
        }

        float buttonY = panelY + panelHeight - 96.0f * uiScale;
        float buttonHeight = 29.0f * uiScale;
        if (bottomY >= buttonY && bottomY <= buttonY + buttonHeight) {
            float relativeX = (screenX - panelX) / panelWidth;
            if (relativeX < 0.20f) {
                useSelectedBackpackItem();
            } else if (relativeX < 0.40f) {
                equipSelectedBackpackItem();
            } else if (relativeX < 0.60f) {
                dropSelectedBackpackItem();
            } else if (relativeX < 0.80f) {
                Item selected = selectedBackpackItem();
                if (selected == null || !isCampaignItemOwned(selected)) {
                    backpackStatus = "SELECT AN ITEM FIRST";
                } else {
                    assigningQuickSlotItem = selected;
                    backpackStatus = "TAP QUICK SLOT 1-" + QuickSlot.SIZE;
                }
            } else if (selectedBackpackItem() instanceof Bag
                    && backpackView.items.contains(selectedBackpackItem())) {
                openSelectedBackpackBag();
            } else if (!backpackBagStack.isEmpty()) {
                backpackView = backpackBagStack.remove(backpackBagStack.size() - 1);
                selectedBackpackIndex = -1;
                backpackScrollOffset = 0;
                assigningQuickSlotItem = null;
                backpackStatus = "RETURNED TO " + backpackView.name().toUpperCase(java.util.Locale.ROOT);
            } else {
                inventoryOpen = false;
                assigningQuickSlotItem = null;
                backpackBagStack.clear();
                backpackView = null;
                selectedBackpackIndex = -1;
                clearInputState();
                backpackStatus = "FIELD PACK CLOSED";
            }
            return true;
        }

        float rowHeight = 27.0f * uiScale;
        float firstRowY = panelY + panelHeight - 126.0f * uiScale;
        int row = (int)Math.floor((firstRowY + 17.0f * uiScale - bottomY) / rowHeight);
        int index = backpackScrollOffset + row;
        if (row >= 0 && index >= 0 && index < backpackDisplayCount()) {
            selectedBackpackIndex = index;
            Item selected = backpackDisplayItemAt(index);
            assigningQuickSlotItem = null;
            backpackStatus = selected == null ? "SELECT AN ITEM" : selected.name().toUpperCase(java.util.Locale.ROOT);
            return true;
        }
        return true;
    }

    private Item selectedBackpackItem() {
        if (backpackView == null || selectedBackpackIndex < 0
                || selectedBackpackIndex >= backpackDisplayCount()) {
            return null;
        }
        return backpackDisplayItemAt(selectedBackpackIndex);
    }

    private void useSelectedBackpackItem() {
        Item item = selectedBackpackItem();
        if (item == null || Dungeon.hero == null) {
            backpackStatus = "SELECT AN ITEM FIRST";
        } else if (item instanceof OperatorRadio) {
            openRadioShop();
            backpackStatus = "FIELD RADIO OPENED";
        } else if (item instanceof RadioMedkit) {
            useRadioMedkitInternal((RadioMedkit)item);
            selectedBackpackIndex = -1;
            backpackStatus = radioShopStatus;
        } else if (item instanceof Food) {
            if (((Food)item).useForFps(Dungeon.hero)) {
                selectedBackpackIndex = -1;
                Item.updateQuickslot();
                backpackStatus = "FOOD CONSUMED";
                showFpsHudFeedback(backpackStatus);
                syncCampaignWorldAfterInventoryMutation();
            } else {
                backpackStatus = "THIS FOOD REQUIRES A SPECIAL FPS ADAPTER";
            }
        } else {
            // Legacy potions, wands and thrown items can open targeting windows,
            // play 2D-only effects, or spend an actor turn. They stay gated until an
            // item-specific real-time adapter is implemented.
            backpackStatus = "NO SAFE FPS USE ACTION FOR THIS ITEM";
        }
    }

    private void dropSelectedBackpackItem() {
        Item item = selectedBackpackItem();
        if (item == null || Dungeon.hero == null || backpackView == null) {
            backpackStatus = "SELECT AN ITEM FIRST";
            return;
        }
        Hero hero = Dungeon.hero;
        if (!item.actions(hero).contains(Item.AC_DROP)) {
            backpackStatus = "THIS ITEM CANNOT BE DROPPED";
            return;
        }
        if (item instanceof EquipableItem && isCampaignGearEquipped(item)) {
            boolean unequipped = runCampaignGearMutationWithoutTurn(hero,
                    () -> ((EquipableItem)item).doUnequip(hero, true, false));
            if (!unequipped) {
                backpackStatus = "CANNOT DROP / CURSED EQUIPMENT";
                return;
            }
        }

        // A full backpack causes EquipableItem.doUnequip() to place the item
        // directly on the floor. Do not detach or drop it a second time.
        if (backpackView.items.contains(item)) {
            Item dropped = item.detachAll(backpackView);
            if (dropped == null) {
                backpackStatus = "ITEM COULD NOT BE DETACHED";
                return;
            }
            Heap heap = Dungeon.level.drop(dropped, hero.pos);
            if (heap != null && heap.sprite != null) {
                heap.sprite.drop(hero.pos);
            }
            backpackStatus = "ITEM DROPPED";
        } else {
            backpackStatus = "ITEM DROPPED / PACK WAS FULL";
        }
        selectedBackpackIndex = -1;
        assigningQuickSlotItem = null;
        Item.updateQuickslot();
        syncCampaignWorldAfterInventoryMutation();
    }

    private void openSelectedBackpackBag() {
        Item item = selectedBackpackItem();
        if (!(item instanceof Bag) || backpackView == null || !backpackView.items.contains(item)) {
            backpackStatus = "SELECT A CONTAINER";
            return;
        }
        Bag bag = (Bag)item;
        backpackBagStack.add(backpackView);
        backpackView = bag;
        selectedBackpackIndex = -1;
        backpackScrollOffset = 0;
        assigningQuickSlotItem = null;
        backpackStatus = "OPENED " + bag.name().toUpperCase(java.util.Locale.ROOT);
    }

    private void leaveMode() {
        clearInputState();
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
        if (!radioShopOpen && Gdx.input.isKeyJustPressed(Input.Keys.I)) {
            setInventoryOpen(!inventoryOpen);
        }
        boolean flashlightToggle = flashlightTogglePressed
                || Gdx.input.isKeyJustPressed(Input.Keys.F);
        boolean interactionRequested = !inventoryOpen
                && (interactPressed || Gdx.input.isKeyJustPressed(Input.Keys.G)
                || Gdx.input.isKeyJustPressed(Input.Keys.ENTER));
        interactPressed = false;
        boolean fire = !inventoryOpen
                && (triggerHeld || Gdx.input.isKeyPressed(Input.Keys.SPACE));
        boolean reload = !inventoryOpen
                && (reloadPressed || Gdx.input.isKeyJustPressed(Input.Keys.R));
        boolean weaponSwitch = !inventoryOpen
                && (weaponSwitchPressed || Gdx.input.isKeyJustPressed(Input.Keys.T));
        boolean leanLeft = !inventoryOpen
                && (leanLeftHeld || Gdx.input.isKeyPressed(Input.Keys.Q));
        boolean leanRight = !inventoryOpen
                && (leanRightHeld || Gdx.input.isKeyPressed(Input.Keys.E));
        float leanAxis = (leanRight ? 1.0f : 0.0f) - (leanLeft ? 1.0f : 0.0f);
        if (inventoryOpen) {
            forward = 0.0f;
            right = 0.0f;
            lookDeltaX = 0.0f;
            lookDeltaY = 0.0f;
        }

        try {
            int playerDefenseSkill = Dungeon.hero != null ? Dungeon.hero.fpsDefenseSkill() : 5;
            float playerDefenseRollMultiplier = Dungeon.hero != null
                    ? Dungeon.hero.fpsDefenseRollMultiplier() : 1.0f;
            float[] enemyAttackRollMultipliers = activeLevelSnapshot != null
                    && activeLevelSnapshot.isCurrentFloor()
                    ? activeLevelSnapshot.captureCurrentEnemyAttackRollMultipliers()
                    : new float[0];
            bridge.step(Game.elapsed, forward, right,
                    lookDeltaX, lookDeltaY, leanAxis, sprint, fire, reload,
                    flashlightToggle, weaponSwitch, playerDefenseSkill,
                    playerDefenseRollMultiplier, enemyAttackRollMultipliers);
            float[] state = bridge.state();
            // Capture this step's one-shot Rust events before campaign resynchronization.
            int audioEventFlags = (int)state[RustFpsBridge.EVENT_FLAGS];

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
                    if (launchFpsAfterGeneratedFloor) {
                        handoffToGeneratedCampaignFloor();
                        return;
                    }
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

                if (interactionRequested && Dungeon.hero.isAlive()) {
                    FpsInteractionTarget target = currentInteractionTarget(state);
                    if (target != null && performFpsInteraction(target)) {
                        if (target.kind == INTERACTION_TRANSITION) {
                            if (bridge == null || launchFpsAfterGeneratedFloor) {
                                return;
                            }
                        } else {
                            // Push heap/terrain changes through the original campaign
                            // snapshot so Rust's world mesh and item billboards refresh.
                            syncCampaignChangesToRust(endX, endY);
                            state = bridge.state();
                            endX = state[RustFpsBridge.PLAYER_X];
                            endY = state[RustFpsBridge.PLAYER_Y];
                        }
                    }
                }

                lastCampaignWorldX = endX;
                lastCampaignWorldY = endY;
                campaignPositionInitialized = true;
            }
            updateInteractionLabel(state);

            // The listener must keep following camera motion while old shot
            // tails are still audible, even when this frame emitted no SFX.
            if (audio != null) {
                audio.updateListenerPose(
                        state[RustFpsBridge.PLAYER_X],
                        state[RustFpsBridge.PLAYER_Y],
                        state[RustFpsBridge.PLAYER_YAW]);
                if (activeLevelSnapshot != null) {
                    audio.updateAcousticGrid(activeLevelSnapshot.width,
                            activeLevelSnapshot.height, activeLevelSnapshot.solid);
                }
            }

            // Level changes are explicit Java campaign interactions. Rust's
            // legacy single-exit proximity event is intentionally not authoritative.
            // Rust clears the event mask each presentation step. Consecutive
            // frames may legitimately contain the same event (e.g. automatic fire).
            if (audio != null && audioEventFlags != 0) {
                audio.playEvents(audioEventFlags,
                        state[RustFpsBridge.PLAYER_X],
                        state[RustFpsBridge.PLAYER_Y],
                        state[RustFpsBridge.PLAYER_YAW]);
            }
            // The GPU renderer uses full perspective geometry. DDA remains in
            // Rust for gameplay collision, hitscan and enemy line-of-sight only.
        } catch (RuntimeException error) {
            runtimeFailure = error;
            if (Gdx.app != null) {
                Gdx.app.error("RustFpsScene", "Campaign FPS update failed", error);
            }
        }

        lookDeltaX = 0.0f;
        lookDeltaY = 0.0f;
        reloadPressed = false;
        weaponSwitchPressed = false;
        flashlightTogglePressed = false;
        interactPressed = false;
    }

    /**
     * Find an actual legacy transition in the tile directly ahead, then fall
     * back to the player's current tile. Rust yaw=0 faces +Y, matching the
     * PlayerController forward vector (sin(yaw), cos(yaw)).
     */
    private int campaignTransitionTargetCell() {
        Level level = Dungeon.level;
        if (bridge == null || activeLevelSnapshot == null || level == null
                || Dungeon.hero == null || !Dungeon.hero.isAlive() || level.locked
                || !activeLevelSnapshot.isCurrentFloor()) {
            return -1;
        }

        int width = level.width();
        int height = level.height();
        long cellCount = (long)width * height;

        // The Rust controller owns yaw, recoil and the exact forward-vector convention.
        int facingCell = bridge.facingCell();
        if (facingCell >= 0 && (long)facingCell < cellCount
                && supportsDirectFpsTransition(level, level.getTransition(facingCell))) {
            return facingCell;
        }

        // When no transition is ahead, allow interaction with the transition
        // cell under the player's feet (e.g. a wide landing or a centered stair).
        float[] state = bridge.state();
        float playerX = state[RustFpsBridge.PLAYER_X];
        float playerY = state[RustFpsBridge.PLAYER_Y];
        if (!isFinite(playerX) || !isFinite(playerY)
                || playerX < 0.0f || playerY < 0.0f
                || playerX >= width || playerY >= height) {
            return -1;
        }

        int currentX = (int)Math.floor(playerX);
        int currentY = (int)Math.floor(playerY);
        if (currentX >= 0 && currentY >= 0 && currentX < width && currentY < height) {
            int currentCell = currentY * width + currentX;
            if (supportsDirectFpsTransition(level, level.getTransition(currentCell))) {
                return currentCell;
            }
        }
        return -1;
    }

    /**
     * Quest branch portals and special vault transitions open legacy GameScene
     * dialogs or require a crystal. They are deliberately not advertised as a
     * one-tap FPS action until those modal flows have a dedicated FPS adapter.
     */
    private boolean supportsDirectFpsTransition(Level level, LevelTransition transition) {
        Hero hero = Dungeon.hero;
        if (level == null || hero == null || transition == null || level instanceof VaultLevel) {
            return false;
        }

        switch (transition.type) {
            case REGULAR_EXIT:
                return true;
            case REGULAR_ENTRANCE:
                // The final ascent asks for confirmation through a GameScene window.
                return !(level instanceof HallsBossLevel
                        && hero.belongings.getItem(Amulet.class) != null
                        && hero.buff(AscensionChallenge.class) == null);
            case SURFACE:
                // Surface is floor 0 unless the Amulet triggers the original victory ending.
                return level instanceof SewerLevel;
            case BRANCH_EXIT:
            case BRANCH_ENTRANCE:
            default:
                return false;
        }
    }

    private String transitionActionLabel(LevelTransition transition) {
        if (transition == null) return "USE";
        switch (transition.type) {
            case REGULAR_EXIT:
                return "DOWN";
            case REGULAR_ENTRANCE:
                return "UP";
            case SURFACE:
                return "SURFACE";
            case BRANCH_EXIT:
            case BRANCH_ENTRANCE:
            default:
                return "TRAVEL";
        }
    }

    /**
     * Activate the exact original LevelTransition selected by the player.
     * Java remains authoritative for level locks, branch rules, save/load,
     * destination depth and the next floor's generated entrance.
     */
    private boolean activateCampaignTransition(int cell) {
        Level level = Dungeon.level;
        Hero hero = Dungeon.hero;
        int width = level == null ? 0 : level.width();
        int height = level == null ? 0 : level.height();
        long cellCount = (long)width * height;
        if (bridge == null || activeLevelSnapshot == null || level == null || hero == null
                || !hero.isAlive() || level.locked || !activeLevelSnapshot.isCurrentFloor()
                || width <= 0 || height <= 0 || cell < 0 || (long)cell >= cellCount) {
            return false;
        }

        LevelTransition transition = level.getTransition(cell);
        if (!supportsDirectFpsTransition(level, transition) || !transition.inside(cell)) {
            return false;
        }

        float[] state = bridge.state();
        float playerWorldX = state[RustFpsBridge.PLAYER_X];
        float playerWorldY = state[RustFpsBridge.PLAYER_Y];
        if (!isFinite(playerWorldX) || !isFinite(playerWorldY)) {
            return false;
        }
        int currentCell = -1;
        if (playerWorldX >= 0.0f && playerWorldY >= 0.0f
                && playerWorldX < width && playerWorldY < height) {
            int playerX = (int)Math.floor(playerWorldX);
            int playerY = (int)Math.floor(playerWorldY);
            currentCell = playerY * width + playerX;
        }

        // Revalidate at activation time: the selected cell must still be the
        // Rust-computed forward tile or the tile directly under the player.
        int facingCell = bridge.facingCell();
        if (cell != facingCell && cell != currentCell) {
            return false;
        }
        syncCampaignStateBack();
        if (!hero.isAlive() || !activeLevelSnapshot.isCurrentFloor()) {
            return false;
        }

        int previousCell = hero.pos;
        if (cell != previousCell) {
            if (level.solid == null || cell >= level.solid.length || level.solid[cell]
                    || (level.pit != null && cell < level.pit.length && level.pit[cell])) {
                campaignStateSynced = false;
                return false;
            }
            // Match the legacy transition action: Hero must stand inside the
            // transition region before Level.activateTransition is called.
            hero.pos = cell;
            if (hero.sprite != null) {
                hero.sprite.place(cell);
            }
        }

        RustGameModeBridge.leaveFpsMode();
        // InterlevelScene consumes this one-shot flag only after the original
        // Java generator has loaded the real destination floor.
        // A non-victory surface transition loads playable floor 0 and returns to FPS.
        launchFpsAfterGeneratedFloor = transition.type != LevelTransition.Type.SURFACE
                || hero.belongings.getItem(Amulet.class) == null;
        if (!level.activateTransition(hero, transition)) {
            launchFpsAfterGeneratedFloor = false;
            hero.pos = previousCell;
            if (GameScene.isGameSceneActive() && hero.sprite != null) {
                hero.sprite.place(previousCell);
            }
            campaignStateSynced = false;
            RustGameModeBridge.enterFpsMode();
            return false;
        }
        if (bridge != null) {
            bridge.close();
            bridge = null;
        }
        return true;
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

    private final class FpsTouchInput extends InputAdapter {
        private static final int MAX_POINTERS = 20;
        private final boolean[] consumedPointers = new boolean[MAX_POINTERS];
        private int movementPointer = -1;
        private int lookPointer = -1;
        private int firePointer = -1;
        private float movementOriginX, movementOriginY;
        private float lookLastX, lookLastY;
        private float fireLastX, fireLastY;
        private int leanLeftPointer = -1;
        private int leanRightPointer = -1;
        private int backpackScrollPointer = -1;
        private float backpackScrollLastY;

        private void consumePointer(int pointer) {
            if (pointer >= 0 && pointer < consumedPointers.length) consumedPointers[pointer] = true;
        }

        private boolean isConsumedPointer(int pointer) {
            return pointer >= 0 && pointer < consumedPointers.length && consumedPointers[pointer];
        }

        private boolean hitHudButton(int sx, int sy, float sw, float sh,
                                     float left, float top, float w, float h) {
            if (sw <= 0.0f || sh <= 0.0f) return false;
            // Gdx touch coords originate top-left; HUD draw positions are bottom-left.
            float nx = sx / sw;
            float ny = sy / sh;
            return nx >= left && nx < left + w && ny >= top && ny < top + h;
        }

        @Override
        public boolean touchDown(int screenX, int screenY, int pointer, int button) {
            int fpsRadioTouchWidth = Gdx.graphics.getWidth();
            int fpsRadioTouchHeight = Gdx.graphics.getHeight();
            if (radioShopOpen) {
                int radioSlot = quickSlotAt(screenX, screenY, fpsRadioTouchWidth, fpsRadioTouchHeight);
                if (radioSlot >= 0 && Dungeon.quickslot.getItem(radioSlot) instanceof OperatorRadio) {
                    closeRadioShop();
                } else if (isHudHit(screenX, screenY, fpsRadioTouchWidth, fpsRadioTouchHeight,
                        0.405f, 0.505f, 0.205f, 0.072f)) {
                    buyRadioAmmo();
                } else if (isHudHit(screenX, screenY, fpsRadioTouchWidth, fpsRadioTouchHeight,
                        0.405f, 0.615f, 0.205f, 0.072f)) {
                    buyRadioMedkit();
                } else if (isHudHit(screenX, screenY, fpsRadioTouchWidth, fpsRadioTouchHeight,
                        0.325f, 0.895f, 0.052f, 0.075f)) {
                    closeRadioShop();
                }
                return true;
            }
            int quickSlot = quickSlotAt(screenX, screenY, fpsRadioTouchWidth, fpsRadioTouchHeight);
            if (quickSlot >= 0) {
                if (inventoryOpen) {
                    if (assigningQuickSlotItem != null) {
                        assignSelectedItemToQuickSlot(quickSlot);
                    } else {
                        backpackStatus = "CLOSE FIELD PACK TO USE QUICK SLOTS";
                    }
                } else {
                    useFpsQuickSlot(quickSlot);
                }
                return true;
            }

            if (pointer < 0 || pointer >= MAX_POINTERS) return true;
            consumedPointers[pointer] = false;

            if (backArea != null && backArea.overlapsScreenPoint(screenX, screenY)) {
                consumePointer(pointer);
                leaveMode();
                return true;
            }
            if (hitHudButton(screenX, screenY, Math.max(1.0f, Gdx.graphics.getWidth()),
                    Math.max(1.0f, Gdx.graphics.getHeight()),
                    RETURN_2D_X, RETURN_2D_TOP, RETURN_2D_WIDTH, RETURN_2D_HEIGHT)) {
                consumePointer(pointer);
                leaveMode();
                return true;
            }
            if (bridge == null) {
                consumePointer(pointer);
                return true;
            }

            float width = Math.max(1.0f, Gdx.graphics.getWidth());
            float height = Math.max(1.0f, Gdx.graphics.getHeight());

            if (hitHudButton(screenX, screenY, width, height,
                    BACKPACK_X, BACKPACK_TOP, BACKPACK_WIDTH, BACKPACK_HEIGHT)) {
                setInventoryOpen(!inventoryOpen);
                consumePointer(pointer);
                return true;
            }
            if (inventoryOpen) {
                if (handleBackpackTap(screenX, screenY,
                        Math.max(1.0f, Gdx.graphics.getWidth()),
                        Math.max(1.0f, Gdx.graphics.getHeight()))) {
                    if (backpackScrollPointer == -1) {
                        backpackScrollPointer = pointer;
                        backpackScrollLastY = screenY;
                    }
                    consumePointer(pointer);
                    return true;
                }
                if (backpackScrollPointer == -1) {
                    backpackScrollPointer = pointer;
                    backpackScrollLastY = screenY;
                }
                consumePointer(pointer);
                return true;
            }
            if (hitHudButton(screenX, screenY, width, height,
                    FIRE_X, FIRE_TOP, FIRE_WIDTH, FIRE_HEIGHT) && firePointer == -1) {
                firePointer = pointer;
                fireLastX = screenX;
                fireLastY = screenY;
                triggerHeld = true;
                return true;
            }
            int transitionCell = campaignTransitionTargetCell();
            if (transitionCell >= 0 && hitHudButton(screenX, screenY, width, height,
                    INTERACT_X, INTERACT_TOP, INTERACT_WIDTH, INTERACT_HEIGHT)) {
                consumePointer(pointer);
                activateCampaignTransition(transitionCell);
                return true;
            }
            if (hitHudButton(screenX, screenY, width, height,
                    LEAN_LEFT_X, LEAN_TOP, LEAN_WIDTH, LEAN_HEIGHT)) {
                leanLeftHeld = true;
                leanLeftPointer = pointer;
                consumePointer(pointer);
                return true;
            }
            if (hitHudButton(screenX, screenY, width, height,
                    LEAN_RIGHT_X, LEAN_TOP, LEAN_WIDTH, LEAN_HEIGHT)) {
                leanRightHeld = true;
                leanRightPointer = pointer;
                consumePointer(pointer);
                return true;
            }
            if (hitHudButton(screenX, screenY, width, height,
                    INTERACT_X, INTERACT_TOP, INTERACT_WIDTH, INTERACT_HEIGHT)
                    && currentInteractionTarget(bridge.state()) != null) {
                interactPressed = true;
                consumePointer(pointer);
                return true;
            }
            if (hitHudButton(screenX, screenY, width, height,
                    FLASHLIGHT_X, FLASHLIGHT_TOP, FLASHLIGHT_WIDTH, FLASHLIGHT_HEIGHT)) {
                flashlightTogglePressed = true;
                consumePointer(pointer);
                return true;
            }
            if (hitHudButton(screenX, screenY, width, height,
                    WEAPON_X, WEAPON_TOP, WEAPON_WIDTH, WEAPON_HEIGHT)) {
                weaponSwitchPressed = true;
                consumePointer(pointer);
                return true;
            }
            if (hitHudButton(screenX, screenY, width, height,
                    RELOAD_X, RELOAD_TOP, RELOAD_WIDTH, RELOAD_HEIGHT)) {
                reloadPressed = true;
                consumePointer(pointer);
                return true;
            }

            // Four-finger claw layout: index fingers own the two drag zones;
            // middle fingers reach the dedicated fire pad and right-side actions.
            // The bottom 20% is deliberately left clear for the user's supporting thumbs.
            boolean leftMovementZone = screenX < width * 0.46f
                    && screenY > height * 0.22f && screenY < height * 0.78f;
            boolean rightLookZone = screenX >= width * 0.48f
                    && screenY > height * 0.22f && screenY < height * 0.78f;

            if (leftMovementZone && movementPointer == -1) {
                movementPointer = pointer;
                movementOriginX = screenX;
                movementOriginY = screenY;
                moveForward = 0.0f;
                moveRight = 0.0f;
                return true;
            }
            if (rightLookZone && (lookPointer == -1
                    || (lookPointer == firePointer && pointer != firePointer))) {
                lookPointer = pointer;
                lookLastX = screenX;
                lookLastY = screenY;
                return true;
            }

            consumePointer(pointer);
            return true;
        }

        @Override
        public boolean touchDragged(int screenX, int screenY, int pointer) {
            if (inventoryOpen && pointer == backpackScrollPointer) {
                float screenHeight = Math.max(1.0f, Gdx.graphics.getHeight());
                float uiScale = Math.max(1.0f, screenHeight / 360.0f);
                float delta = backpackScrollLastY - screenY;
                if (Math.abs(delta) >= 8.0f * uiScale) {
                    int rows = Math.round(delta / (22.0f * uiScale));
                    if (rows == 0) rows = delta > 0.0f ? 1 : -1;
                    backpackScrollOffset = Math.max(0, backpackScrollOffset + rows);
                    backpackScrollLastY = screenY;
                }
                return true;
            }
            if (pointer < 0 || pointer >= MAX_POINTERS || isConsumedPointer(pointer)) return true;
            boolean handled = false;
            float screenHeight = Math.max(1.0f, Gdx.graphics.getHeight());
            float uiScale = Math.max(1.0f, screenHeight / 360.0f);
            float radius = MOVE_RADIUS * Math.max(uiScale, Gdx.graphics.getDensity());

            if (pointer == movementPointer) {
                moveRight = clamp((screenX - movementOriginX) / radius, -1.0f, 1.0f);
                moveForward = clamp((movementOriginY - screenY) / radius, -1.0f, 1.0f);
                handled = true;
            }
            if (pointer == firePointer) {
                fireLastX = screenX;
                fireLastY = screenY;
                handled = true;
            }
            if (pointer == lookPointer) {
                lookDeltaX += screenX - lookLastX;
                lookDeltaY += screenY - lookLastY;
                lookLastX = screenX;
                lookLastY = screenY;
                handled = true;
            }
            return handled;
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
            if (pointer < 0 || pointer >= MAX_POINTERS) return true;
            if (pointer == backpackScrollPointer) {
                backpackScrollPointer = -1;
                if (isConsumedPointer(pointer)) {
                    consumedPointers[pointer] = false;
                    return true;
                }
            }
            if (pointer == leanLeftPointer) {
                leanLeftPointer = -1;
                leanLeftHeld = false;
            }
            if (pointer == leanRightPointer) {
                leanRightPointer = -1;
                leanRightHeld = false;
            }
            if (isConsumedPointer(pointer)) {
                consumedPointers[pointer] = false;
                return true;
            }
            boolean handled = false;
            if (pointer == movementPointer) {
                movementPointer = -1;
                moveForward = 0.0f;
                moveRight = 0.0f;
                handled = true;
            }
            if (pointer == lookPointer) {
                if (firePointer != -1 && firePointer != pointer) {
                    lookPointer = firePointer;
                    lookLastX = fireLastX;
                    lookLastY = fireLastY;
                } else {
                    lookPointer = -1;
                }
                handled = true;
            }
            if (pointer == firePointer) {
                firePointer = -1;
                triggerHeld = false;
                if (lookPointer == pointer) lookPointer = -1;
                handled = true;
            }
            return handled;
        }

        private void clearPointers() {
            movementPointer = -1;
            lookPointer = -1;
            firePointer = -1;
            movementOriginX = movementOriginY = 0.0f;
            lookLastX = lookLastY = 0.0f;
            fireLastX = fireLastY = 0.0f;
            leanLeftPointer = leanRightPointer = -1;
            backpackScrollPointer = -1;
            for (int i = 0; i < consumedPointers.length; i++) consumedPointers[i] = true;
        }
    }

    private final class FpsFrameLayer extends Visual {
        private final SpriteBatch radioUiBatch = new SpriteBatch();
        private final ShapeRenderer radioUiShapes = new ShapeRenderer();
        private final BitmapFont radioUiFont = new BitmapFont();
        private final Texture radioTexture = createRadioTexture();
        private final Sound radioStaticSound = createRadioStaticSound();



        private final ShapeRenderer shapes = new ShapeRenderer();
        private final SpriteBatch batch = new SpriteBatch();
        private final BitmapFont font = new BitmapFont();
        private final OrthographicCamera hudCamera = new OrthographicCamera();
        private final Texture wolfHealthIcon;
        private final Color healthColor = new Color();
        private final FpsGpuRenderer gpuRenderer;

        FpsFrameLayer() {
            super(0.0f, 0.0f, Camera.main.width, Camera.main.height);
            com.watabou.utils.RuntimeDiagnostics.mark("RustFpsScene.FpsFrameLayer: begin");

            Texture healthIcon = null;
            try {
                healthIcon = new Texture(Gdx.files.internal("sprites/wolf_operator_portrait.png"));
                healthIcon.setFilter(Texture.TextureFilter.Linear, Texture.TextureFilter.Linear);
            } catch (RuntimeException ignored) {
                // Text HUD remains usable if the optional operator portrait cannot be loaded.
            }
            wolfHealthIcon = healthIcon;
            com.watabou.utils.RuntimeDiagnostics.mark("RustFpsScene.FpsFrameLayer: constructing FpsGpuRenderer");
            gpuRenderer = new FpsGpuRenderer(activeLevelSnapshot);
            com.watabou.utils.RuntimeDiagnostics.mark("RustFpsScene.FpsFrameLayer: FpsGpuRenderer ready");
            // FpsGpuRenderer owns the only world target and shared fisheye pass.
        }

        @Override
        public void draw() {
            if (bridge == null) {
                return;
            }

            float width = Math.max(1.0f, Gdx.graphics.getWidth());
            float height = Math.max(1.0f, Gdx.graphics.getHeight());
            if (width <= height) {
                return;
            }

            try {
                float uiScale = Math.max(1.0f, height / 360.0f);
                // The virtual 360 px baseline keeps the original restrained HUD design
                // readable on high-density landscape displays without changing its style.
                font.getData().setScale(uiScale);
                if (runtimeFailure != null) {
                    Gdx.gl.glClear(GL20.GL_COLOR_BUFFER_BIT | GL20.GL_DEPTH_BUFFER_BIT);
                    drawFailure(width, height);
                    return;
                }

                try {
                    float[] state = bridge.state();
                    // nativeStep already produced the camera snapshot and animated
                    // model-space AK + attached wolf-paw vertex stream together.
                    int[] floorVisuals = activeLevelSnapshot == null
                            ? new int[0] : activeLevelSnapshot.floorTileVisuals;
                    int[] wallVisuals = activeLevelSnapshot == null
                            ? new int[0] : activeLevelSnapshot.wallTileVisuals;
                    gpuRenderer.render(state, bridge.worldMeshVertices(), bridge.ak47GpuVertices(),
                            bridge.doorPanelData(), floorVisuals, wallVisuals, currentItemSpriteIds,
                            activeLevelSnapshot == null ? 0 : activeLevelSnapshot.width,
                            activeLevelSnapshot == null ? null : activeLevelSnapshot.wallTexturePath);
                } catch (RuntimeException error) {
                    runtimeFailure = error;
                    Gdx.app.error("RustFpsScene", "FPS GPU render failed", error);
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
                // LibGDX SpriteBatch/ShapeRenderer used by the radio HUD also
                // changes the shared EGL bindings. Keep it inside this scope so
                // Noosa state is restored only after every FPS overlay has drawn.
                drawRadioUi(Gdx.graphics.getWidth(), Gdx.graphics.getHeight());
            } finally {
                // FpsGpuRenderer and the LibGDX HUD share Noosa's EGL context.
                // Restore the complete 2D baseline after the final overlay draw.
                restore2DRendererState();
            }
}

        private void restore2DRendererState() {
            GL20 gl = Gdx.gl20;
            if (gl == null) {
                return;
            }

            // LibGDX SpriteBatch/ShapeRenderer bypass Noosa's cached state. Clear
            // those caches before the next Noosa text/quad draw so its shader and
            // texture bindings are re-applied even when the radio shop is closed.
            Script.unuse();
            com.watabou.glwrap.Texture.clear();

            // The FPS renderer uses LibGDX Mesh/VBO objects in this shared EGL
            // context. Noosa's legacy renderer passes direct FloatBuffers to
            // glVertexAttribPointer, which is only safe with the default VAO and
            // no GL_ARRAY_BUFFER bound. Restore those bindings before returning
            // control to the 2D scene (especially after an inter-floor teardown).
            if (Gdx.gl30 != null) {
                Gdx.gl30.glBindVertexArray(0);
            }
            gl.glBindBuffer(GL20.GL_ARRAY_BUFFER, 0);
            gl.glBindBuffer(GL20.GL_ELEMENT_ARRAY_BUFFER, 0);
            com.watabou.glwrap.Quad.bindIndices();

            gl.glBindFramebuffer(GL20.GL_FRAMEBUFFER, 0);
            gl.glViewport(0, 0,
                    Math.max(1, Gdx.graphics.getWidth()),
                    Math.max(1, Gdx.graphics.getHeight()));
            gl.glDisable(GL20.GL_DEPTH_TEST);
            gl.glDepthMask(true);
            gl.glDisable(GL20.GL_CULL_FACE);
            gl.glColorMask(true, true, true, true);
            gl.glDisable(GL20.GL_SCISSOR_TEST);
            gl.glEnable(GL20.GL_BLEND);
            gl.glBlendFunc(GL20.GL_SRC_ALPHA, GL20.GL_ONE_MINUS_SRC_ALPHA);
            // Game.render() clears the backbuffer without setting this value.
            gl.glClearColor(0.0f, 0.0f, 0.0f, 1.0f);
        }

        private void drawCrosshair(float width, float height) {
            shapes.setColor(0.83f, 0.80f, 0.70f, 0.88f);
            float x = width * 0.5f;
            // The rendered camera and authoritative aim ray use the exact viewport center.
            float y = height * 0.5f;
            float uiScale = Math.max(1.0f, height / 360.0f);
            float gap = Math.max(3.0f, width * 0.004f);
            float arm = Math.max(7.0f, width * 0.009f);
            float line = 1.7f * uiScale;
            shapes.rect(x - gap - arm, y, arm, line);
            shapes.rect(x + gap, y, arm, line);
            shapes.rect(x, y - gap - arm, line, arm);
            shapes.rect(x, y + gap, line, arm);
        }

        private void drawTouchHints(float width, float height) {
            // Compact drag feedback stays in the upper control band; lower corners
            // remain visually and interactively clear for the supporting thumbs.
            shapes.setColor(0.65f, 0.65f, 0.60f, 0.13f);
            shapes.circle(width * 0.22f, height * 0.58f, height * 0.055f, 24);
            shapes.setColor(0.80f, 0.79f, 0.72f, 0.30f);
            shapes.circle(width * 0.22f + moveRight * width * 0.028f,
                    height * 0.58f + moveForward * height * 0.028f,
                    height * 0.020f, 16);
            shapes.setColor(0.58f, 0.58f, 0.52f, 0.18f);
            shapes.circle(width * 0.78f, height * 0.58f, height * 0.040f, 24);
            drawActionButton(width, height, FIRE_X, FIRE_TOP, FIRE_WIDTH, FIRE_HEIGHT);

            drawActionButton(width, height, BACKPACK_X, BACKPACK_TOP,
                    BACKPACK_WIDTH, BACKPACK_HEIGHT);
            drawActionButton(width, height, RETURN_2D_X, RETURN_2D_TOP,
                    RETURN_2D_WIDTH, RETURN_2D_HEIGHT);
            if (campaignTransitionTargetCell() >= 0) {
                drawActionButton(width, height, INTERACT_X, INTERACT_TOP,
                        INTERACT_WIDTH, INTERACT_HEIGHT);
            }
            drawActionButton(width, height, FLASHLIGHT_X, FLASHLIGHT_TOP,
                    FLASHLIGHT_WIDTH, FLASHLIGHT_HEIGHT);
            if (bridge != null) {
                FpsInteractionTarget target = currentInteractionTarget(bridge.state());
                if (target != null) {
                    drawActionButton(width, height, INTERACT_X, INTERACT_TOP,
                            INTERACT_WIDTH, INTERACT_HEIGHT);
                }
            }
            drawActionButton(width, height, WEAPON_X, WEAPON_TOP,
                    WEAPON_WIDTH, WEAPON_HEIGHT);

            // Visible reload target; touch uses the same normalized HUD rectangle.
            float buttonX = width * RELOAD_X;
            float buttonY = height * (1.0f - RELOAD_TOP - RELOAD_HEIGHT);
            float buttonWidth = width * RELOAD_WIDTH;
            float buttonHeight = height * RELOAD_HEIGHT;
            shapes.setColor(0.62f, 0.58f, 0.48f, 0.52f);
            float uiScale = Math.max(1.0f, height / 360.0f);
            float border = 2.0f * uiScale;
            shapes.rect(buttonX - border, buttonY - border,
                    buttonWidth + border * 2.0f, buttonHeight + border * 2.0f);
            shapes.setColor(0.045f, 0.047f, 0.048f, 0.86f);
            shapes.rect(buttonX, buttonY, buttonWidth, buttonHeight);
            shapes.setColor(0.72f, 0.66f, 0.52f, 0.66f);
            shapes.rect(buttonX, buttonY + buttonHeight - border, buttonWidth, border);
        }

        private void drawActionButton(float width, float height, float left, float top,
                                      float widthRatio, float heightRatio) {
            float x = width * left;
            float y = height * (1.0f - top - heightRatio);
            float w = width * widthRatio;
            float h = height * heightRatio;
            shapes.setColor(0.54f, 0.52f, 0.46f, 0.48f);
            float border = 1.5f * Math.max(1.0f, height / 360.0f);
            shapes.rect(x - border, y - border, w + border * 2.0f, h + border * 2.0f);
            shapes.setColor(0.035f, 0.038f, 0.040f, 0.88f);
            shapes.rect(x, y, w, h);
        }

        

        

        private void appendDebuffLabel(StringBuilder labels, float remainingSeconds,
                                         String label) {
            if (!Float.isFinite(remainingSeconds) || remainingSeconds <= 0.0f) {
                return;
            }
            if (labels.length() > 0) {
                labels.append("  ");
            }
            labels.append(label).append(' ')
                    .append((int)Math.ceil(remainingSeconds)).append('s');
        }

        private void drawHud(float width, float height) {
            float[] state = bridge.state();
            updateTacticalFeedback(state, Gdx.graphics.getDeltaTime());
            int hp = Math.max(0, (int)state[RustFpsBridge.PLAYER_HP]);
            int maxHp = activeLevelSnapshot == null ? 100 : activeLevelSnapshot.playerMaxHp;
            float healthRatio = clamp(hp / (float)maxHp, 0.0f, 1.0f);
            float uiScale = Math.max(1.0f, height / 360.0f);
            float barWidth = Math.min(150.0f * uiScale, Math.max(104.0f * uiScale, width * 0.22f));
            float barX = 78.0f * uiScale;
            float barY = height - 52.0f * uiScale;

            hudCamera.setToOrtho(false, width, height);
            shapes.setProjectionMatrix(hudCamera.combined);
            shapes.begin(ShapeRenderer.ShapeType.Filled);
            // One compact operator-status plate unifies the recovered wolf portrait,
            // HP readout and bar without introducing bright/glossy HUD styling.
            shapes.setColor(0.018f, 0.020f, 0.022f, 0.82f);
            shapes.rect(7.0f * uiScale, height - 82.0f * uiScale,
                    barX + barWidth - 2.0f * uiScale, 72.0f * uiScale);
            shapes.setColor(0.025f, 0.028f, 0.032f, 0.96f);
            shapes.rect(barX, barY, barWidth, 9.0f * uiScale);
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
            shapes.rect(barX + uiScale, barY + uiScale,
                    Math.max(0.0f, (barWidth - 2.0f * uiScale) * healthRatio), 7.0f * uiScale);
            shapes.end();

            shapes.begin(ShapeRenderer.ShapeType.Line);
            shapes.setColor(0.48f, 0.49f, 0.47f, 0.92f);
            shapes.rect(barX, barY, barWidth, 9.0f * uiScale);
            shapes.setColor(0.30f, 0.31f, 0.29f, 0.82f);
            shapes.rect(12.0f * uiScale, height - 74.0f * uiScale,
                    60.0f * uiScale, 60.0f * uiScale);
            shapes.end();

            shapes.begin(ShapeRenderer.ShapeType.Filled);
            drawActionButton(width, height, LEAN_LEFT_X, LEAN_TOP, LEAN_WIDTH, LEAN_HEIGHT);
            drawActionButton(width, height, LEAN_RIGHT_X, LEAN_TOP, LEAN_WIDTH, LEAN_HEIGHT);
            shapes.end();

            batch.setProjectionMatrix(hudCamera.combined);
            batch.begin();
            if (wolfHealthIcon != null) {
                batch.draw(wolfHealthIcon, 14.0f * uiScale, height - 72.0f * uiScale,
                        56.0f * uiScale, 56.0f * uiScale);
            }
            font.setColor(new Color(0.78f, 0.80f, 0.69f, 0.96f));
            font.draw(batch, "WOLF OPERATIVE", barX, height - 12.0f * uiScale);
            font.setColor(new Color(0.90f, 0.89f, 0.84f, 1.0f));
            font.draw(batch, "HP  " + hp + " / " + maxHp, barX, height - 27.0f * uiScale);
            font.setColor(new Color(0.83f, 0.82f, 0.76f, 1.0f));
            font.draw(batch, "FIRE", width * (FIRE_X + 0.025f),
                    height * (1.0f - FIRE_TOP - FIRE_HEIGHT * 0.34f));
            font.draw(batch, "LEAN L", width * (LEAN_LEFT_X + 0.007f),
                    height * (1.0f - LEAN_TOP - LEAN_HEIGHT * 0.35f));
            font.draw(batch, "LEAN R", width * (LEAN_RIGHT_X + 0.007f),
                    height * (1.0f - LEAN_TOP - LEAN_HEIGHT * 0.35f));
            int reserveAmmo = (int)state[RustFpsBridge.RESERVE_AMMO];
            String reserveLabel = reserveAmmo >= 65_000 ? "INF" : Integer.toString(reserveAmmo);
            boolean saiga12 = state[RustFpsBridge.ACTIVE_WEAPON] > 0.5f;
            String weaponName = saiga12 ? "SAIGA-12" : "AK-102";
            font.draw(batch, weaponName + "  " + (int)state[RustFpsBridge.MAGAZINE]
                    + " / " + reserveLabel, barX, height - 76.0f * uiScale);
            StringBuilder activeDebuffs = new StringBuilder();
            appendDebuffLabel(activeDebuffs, state[RustFpsBridge.STATUS_WEAKNESS_SECONDS], "WEAK");
            appendDebuffLabel(activeDebuffs, state[RustFpsBridge.STATUS_VULNERABLE_SECONDS], "VULN");
            appendDebuffLabel(activeDebuffs, state[RustFpsBridge.STATUS_HEX_SECONDS], "HEX");
            appendDebuffLabel(activeDebuffs, state[RustFpsBridge.STATUS_DEGRADE_SECONDS], "DEGR");
            appendDebuffLabel(activeDebuffs, state[RustFpsBridge.STATUS_CRIPPLE_SECONDS], "CRIP");
            if (activeDebuffs.length() > 0) {
                font.setColor(new Color(0.96f, 0.48f, 0.24f, 1.0f));
                font.draw(batch, "DEBUFF  " + activeDebuffs,
                        barX, height - 94.0f * uiScale);
            }
            font.setColor(new Color(0.76f, 0.73f, 0.64f, 0.92f));
            font.draw(batch, state[RustFpsBridge.FLASHLIGHT_ON] > 0.5f
                    ? "LIGHT ON" : "LIGHT OFF",
                    width * (FLASHLIGHT_X + 0.012f),
                    height * (1.0f - FLASHLIGHT_TOP - FLASHLIGHT_HEIGHT * 0.34f));
            font.setColor(new Color(0.76f, 0.73f, 0.64f, 0.92f));
            font.draw(batch, "PACK",
                    width * (BACKPACK_X + 0.012f),
                    height * (1.0f - BACKPACK_TOP - BACKPACK_HEIGHT * 0.34f));
            font.setColor(new Color(0.76f, 0.73f, 0.64f, 0.92f));
            font.draw(batch, "RETURN 2D",
                    width * (RETURN_2D_X + 0.009f),
                    height * (1.0f - RETURN_2D_TOP - RETURN_2D_HEIGHT * 0.34f));
            int transitionCell = campaignTransitionTargetCell();
            if (transitionCell >= 0) {
                LevelTransition transition = Dungeon.level.getTransition(transitionCell);
                font.draw(batch, transitionActionLabel(transition),
                        width * (INTERACT_X + 0.010f),
                        height * (1.0f - INTERACT_TOP - INTERACT_HEIGHT * 0.34f));
            }
            font.setColor(new Color(0.50f, 0.50f, 0.46f, 1.0f));
            font.draw(batch, activeLevelSnapshot == null
                    ? "WOLF OPERATOR / 3D MODE"
                    : "WOLF OPERATOR / CAMPAIGN 3D MODE", barX, height - 112.0f * uiScale);
            font.setColor(new Color(0.40f, 0.40f, 0.38f, 0.94f));
            font.draw(batch, "CREATED BY DzekiWolf / WolfCody",
                    barX, height - 128.0f * uiScale);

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
            font.draw(batch, hostileLabel, width * 0.80f, height - 26.0f * uiScale);
            font.setColor(new Color(0.88f, 0.83f, 0.70f, 0.96f));
            font.draw(batch, state[RustFpsBridge.RELOADING] > 0.5f ? "RELOADING" : "RELOAD",
                    width * (RELOAD_X + 0.015f),
                    height * (1.0f - RELOAD_TOP - RELOAD_HEIGHT * 0.35f));
            font.setColor(new Color(0.82f, 0.79f, 0.69f, 0.96f));
            font.draw(batch, "WEAPON",
                    width * (WEAPON_X + 0.018f),
                    height * (1.0f - WEAPON_TOP - WEAPON_HEIGHT * 0.35f));
            if (((int)state[RustFpsBridge.EVENT_FLAGS]
                    & RustFpsBridge.EVENT_WEAPON_JAMMED) != 0) {
                font.setColor(new Color(0.95f, 0.46f, 0.28f, 1.0f));
                font.draw(batch, "WEAPON STOPPAGE  /  RELOAD TO CLEAR",
                        width * 0.5f - 100.0f * uiScale, height * 0.20f);
            }
            if (state[RustFpsBridge.RELOADING] > 0.5f) {
                font.draw(batch, "RELOADING  "
                        + (int)(state[RustFpsBridge.RELOAD_PROGRESS] * 100.0f) + "%",
                        width * (RELOAD_X - 0.015f),
                        height * (1.0f - RELOAD_TOP - RELOAD_HEIGHT) - 0.04f * uiScale);
            }
            if (state[RustFpsBridge.PLAYER_ALIVE] < 0.5f) {
                font.setColor(Color.WHITE);
                font.draw(batch, "YOU DIED  -  BACK TO MENU", width * 0.35f, height * 0.48f);
            }
            if (fpsHudFeedback != null && fpsHudFeedbackSeconds > 0.0f) {
                font.setColor(new Color(0.83f, 0.78f, 0.66f,
                        Math.min(1.0f, fpsHudFeedbackSeconds * 1.5f)));
                String message = fpsHudFeedback.length() > 34
                        ? fpsHudFeedback.substring(0, 31) + "..." : fpsHudFeedback;
                font.draw(batch, message, width * 0.5f - 78.0f * uiScale,
                        height * 0.235f);
            }

            drawThreatCompass(batch, font, state, width, height, uiScale);
            drawTargetReadout(batch, font, state, width, height, uiScale);
            if (hitMarkerSeconds > 0.0f) {
                font.setColor(new Color(0.92f, 0.89f, 0.78f,
                        Math.min(1.0f, hitMarkerSeconds * 8.0f)));
                font.draw(batch, confirmedKills > 0 ? "HIT  /  CONFIRMED" : "HIT",
                        width * 0.5f - 48.0f * uiScale, height * 0.58f);
            }
            if (confirmedKills > 0) {
                font.setColor(new Color(0.83f, 0.72f, 0.49f, 0.95f));
                font.draw(batch, "NEUTRALIZED  " + confirmedKills,
                        width * 0.5f - 64.0f * uiScale, height * 0.91f);
            }
            if (state[RustFpsBridge.MAGAZINE] <= 5.0f
                    && state[RustFpsBridge.RESERVE_AMMO] > 0.0f
                    && state[RustFpsBridge.RELOADING] < 0.5f) {
                font.setColor(new Color(0.91f, 0.49f, 0.28f, 1.0f));
                font.draw(batch, state[RustFpsBridge.MAGAZINE] <= 0.0f
                                ? "MAGAZINE EMPTY" : "LOW AMMUNITION",
                        width * 0.5f - 54.0f * uiScale, height * 0.16f);
            }
            batch.end();
            if (state[RustFpsBridge.RELOADING] > 0.5f) {
                float reloadWidth = Math.min(width * 0.22f, 230.0f * uiScale);
                float reloadX = (width - reloadWidth) * 0.5f;
                float reloadY = height * 0.135f;
                shapes.setProjectionMatrix(hudCamera.combined);
                shapes.begin(ShapeRenderer.ShapeType.Filled);
                shapes.setColor(0.025f, 0.028f, 0.030f, 0.90f);
                shapes.rect(reloadX, reloadY, reloadWidth, 4.0f * uiScale);
                shapes.setColor(0.67f, 0.59f, 0.40f, 0.98f);
                shapes.rect(reloadX, reloadY, reloadWidth
                        * clamp(state[RustFpsBridge.RELOAD_PROGRESS], 0.0f, 1.0f),
                        4.0f * uiScale);
                shapes.end();
            }
            if (damageFlashSeconds > 0.0f) {
                float alpha = Math.min(0.34f, damageFlashSeconds * 0.75f);
                shapes.setProjectionMatrix(hudCamera.combined);
                shapes.begin(ShapeRenderer.ShapeType.Filled);
                shapes.setColor(0.48f, 0.055f, 0.035f, alpha);
                shapes.rect(0.0f, 0.0f, 5.0f * uiScale, height);
                shapes.rect(width - 5.0f * uiScale, 0.0f, 5.0f * uiScale, height);
                shapes.end();
            }
        }

        private void updateTacticalFeedback(float[] state, float deltaSeconds) {
            float dt = Math.max(0.0f, Math.min(0.1f, deltaSeconds));
            damageFlashSeconds = Math.max(0.0f, damageFlashSeconds - dt);
            hitMarkerSeconds = Math.max(0.0f, hitMarkerSeconds - dt);
            fpsHudFeedbackSeconds = Math.max(0.0f, fpsHudFeedbackSeconds - dt);
            if (fpsHudFeedbackSeconds <= 0.0f) fpsHudFeedback = null;
            float hp = state[RustFpsBridge.PLAYER_HP];
            if (previousHudHp >= 0.0f && hp < previousHudHp) {
                damageFlashSeconds = 0.42f;
            }
            previousHudHp = hp;

            int count = Math.max(0, Math.min(RustFpsBridge.MAX_ENEMIES,
                    (int)state[RustFpsBridge.ENEMY_COUNT]));
            for (int i = 0; i < RustFpsBridge.MAX_ENEMIES; i++) {
                int base = RustFpsBridge.ENEMY_DATA_START
                        + i * RustFpsBridge.ENEMY_DATA_STRIDE;
                float currentHp = i < count ? state[base + 2] : 0.0f;
                if (previousEnemyHp[i] > 0.0f && currentHp < previousEnemyHp[i]) {
                    hitMarkerSeconds = 0.16f;
                    if (currentHp <= 0.0f) confirmedKills++;
                }
                previousEnemyHp[i] = currentHp;
            }
        }

        private void drawThreatCompass(SpriteBatch targetBatch, BitmapFont targetFont,
                float[] state, float width, float height, float uiScale) {
            int count = Math.max(0, Math.min(RustFpsBridge.MAX_ENEMIES,
                    (int)state[RustFpsBridge.ENEMY_COUNT]));
            float playerX = state[RustFpsBridge.PLAYER_X];
            float playerY = state[RustFpsBridge.PLAYER_Y];
            float yaw = state[RustFpsBridge.PLAYER_YAW];
            float nearestDistance = Float.MAX_VALUE;
            int alive = 0;
            for (int i = 0; i < count; i++) {
                int base = RustFpsBridge.ENEMY_DATA_START
                        + i * RustFpsBridge.ENEMY_DATA_STRIDE;
                if (state[base + 3] < 0.5f) continue;
                alive++;
                float dx = state[base] - playerX;
                float dy = state[base + 1] - playerY;
                float distance = (float)Math.sqrt(dx * dx + dy * dy);
                if (distance < nearestDistance) {
                    nearestDistance = distance;
                }
                float relative = (float)Math.atan2(dx, dy) - yaw;
                float markerX = width * 0.5f
                        + (float)Math.sin(relative) * Math.min(width * 0.22f, 190.0f * uiScale);
                targetFont.setColor(new Color(0.72f, 0.34f, 0.25f,
                        Math.max(0.35f, 1.0f - distance / 18.0f)));
                targetFont.draw(targetBatch, "!", markerX, height * 0.94f);
            }
            targetFont.setColor(new Color(0.69f, 0.67f, 0.60f, 0.90f));
            targetFont.draw(targetBatch, "CONTACTS " + alive,
                    width * 0.5f - 43.0f * uiScale, height * 0.975f);
        }

        private void drawTargetReadout(SpriteBatch targetBatch, BitmapFont targetFont,
                float[] state, float width, float height, float uiScale) {
            int count = Math.max(0, Math.min(RustFpsBridge.MAX_ENEMIES,
                    (int)state[RustFpsBridge.ENEMY_COUNT]));
            float nearest = Float.MAX_VALUE;
            float nearestHp = 0.0f;
            for (int i = 0; i < count; i++) {
                int base = RustFpsBridge.ENEMY_DATA_START
                        + i * RustFpsBridge.ENEMY_DATA_STRIDE;
                if (state[base + 3] < 0.5f) continue;
                float dx = state[base] - state[RustFpsBridge.PLAYER_X];
                float dy = state[base + 1] - state[RustFpsBridge.PLAYER_Y];
                float distance = (float)Math.sqrt(dx * dx + dy * dy);
                if (distance < nearest) {
                    nearest = distance;
                    nearestHp = state[base + 2];
                }
            }
            if (nearest < Float.MAX_VALUE) {
                targetFont.setColor(new Color(0.72f, 0.70f, 0.63f, 0.92f));
                targetFont.draw(targetBatch,
                        String.format(java.util.Locale.ROOT, "NEAREST  %.1fm  /  HP %.0f",
                                nearest, nearestHp),
                        width * 0.5f - 78.0f * uiScale, height * 0.105f);
            }
        }

        private Texture createRadioTexture() {
            Pixmap pixmap = new Pixmap(64, 96, Pixmap.Format.RGBA8888);
            pixmap.setColor(0.012f, 0.015f, 0.018f, 1.0f);
            pixmap.fill();
            pixmap.setColor(0.075f, 0.083f, 0.082f, 1.0f);
            pixmap.fillRectangle(8, 10, 48, 78);
            pixmap.setColor(0.28f, 0.27f, 0.23f, 1.0f);
            pixmap.drawRectangle(8, 10, 48, 78);
            pixmap.setColor(0.025f, 0.040f, 0.034f, 1.0f);
            pixmap.fillRectangle(14, 16, 36, 30);
            pixmap.setColor(0.38f, 0.42f, 0.33f, 1.0f);
            pixmap.drawRectangle(14, 16, 36, 30);
            // Tiny angular wolf mark: pointed ears, broad cheek silhouette and red eyes.
            pixmap.setColor(0.11f, 0.13f, 0.12f, 1.0f);
            pixmap.fillTriangle(21, 34, 24, 20, 31, 32);
            pixmap.fillTriangle(33, 32, 41, 20, 44, 34);
            pixmap.fillTriangle(21, 31, 43, 31, 32, 42);
            pixmap.fillTriangle(24, 32, 40, 32, 32, 44);
            pixmap.setColor(0.72f, 0.07f, 0.055f, 1.0f);
            pixmap.drawPixel(28, 34);
            pixmap.drawPixel(36, 34);
            pixmap.setColor(0.20f, 0.22f, 0.20f, 1.0f);
            pixmap.fillRectangle(17, 51, 30, 5);
            pixmap.fillRectangle(17, 59, 21, 3);
            pixmap.setColor(0.48f, 0.12f, 0.08f, 1.0f);
            pixmap.fillRectangle(17, 68, 8, 5);
            pixmap.setColor(0.19f, 0.20f, 0.19f, 1.0f);
            pixmap.fillRectangle(29, 68, 8, 5);
            pixmap.fillRectangle(41, 68, 6, 5);
            pixmap.setColor(0.08f, 0.09f, 0.09f, 1.0f);
            pixmap.fillRectangle(15, 78, 34, 5);
            pixmap.setColor(0.44f, 0.40f, 0.32f, 1.0f);
            pixmap.drawRectangle(15, 78, 34, 5);
            // Antenna and side control.
            pixmap.setColor(0.20f, 0.21f, 0.20f, 1.0f);
            pixmap.drawLine(46, 12, 55, 2);
            pixmap.fillCircle(55, 2, 2);
            pixmap.fillCircle(55, 52, 4);
            pixmap.setColor(0.62f, 0.08f, 0.06f, 1.0f);
            pixmap.fillCircle(55, 64, 2);
            Texture texture = new Texture(pixmap);
            texture.setFilter(Texture.TextureFilter.Nearest, Texture.TextureFilter.Nearest);
            pixmap.dispose();
            return texture;
        }

        private Sound createRadioStaticSound() {
            try {
                FileHandle file = Gdx.files.local("wolf_radio_static.wav");
                if (!file.exists()) {
                    file.writeBytes(buildRadioStaticWave(), false);
                }
                return Gdx.audio.newSound(file);
            } catch (Exception error) {
                
                return null;
            }
        }

        private byte[] buildRadioStaticWave() {
            final int sampleRate = 22050;
            final int sampleCount = sampleRate * 4 / 5;
            final int dataBytes = sampleCount * 2;
            ByteBuffer wave = ByteBuffer.allocate(44 + dataBytes).order(ByteOrder.LITTLE_ENDIAN);
            wave.put("RIFF".getBytes(java.nio.charset.StandardCharsets.US_ASCII));
            wave.putInt(36 + dataBytes);
            wave.put("WAVE".getBytes(java.nio.charset.StandardCharsets.US_ASCII));
            wave.put("fmt ".getBytes(java.nio.charset.StandardCharsets.US_ASCII));
            wave.putInt(16);
            wave.putShort((short)1);
            wave.putShort((short)1);
            wave.putInt(sampleRate);
            wave.putInt(sampleRate * 2);
            wave.putShort((short)2);
            wave.putShort((short)16);
            wave.put("data".getBytes(java.nio.charset.StandardCharsets.US_ASCII));
            wave.putInt(dataBytes);

            int seed = 0x62D3A41B;
            float low = 0.0f;
            for (int i = 0; i < sampleCount; i++) {
                seed ^= seed << 13;
                seed ^= seed >>> 17;
                seed ^= seed << 5;
                float white = ((seed & 0xffff) / 32767.5f) - 1.0f;
                low += 0.19f * (white - low);
                float hiss = (white - low) * 0.72f + white * 0.12f;
                float crackle = ((i % 6200) < 26)
                        ? (((seed >>> 8) & 0xffff) / 32767.5f - 1.0f) * 0.34f : 0.0f;
                float flutter = 0.78f + 0.12f * (float)Math.sin(i * 0.00148f)
                        + 0.08f * (float)Math.sin(i * 0.00331f + 0.7f);
                float edge = Math.min(1.0f, Math.min(i / 240.0f, (sampleCount - 1 - i) / 240.0f));
                float sample = Math.max(-0.95f, Math.min(0.95f, (hiss + crackle) * flutter * edge));
                wave.putShort((short)Math.round(sample * 24500.0f));
            }
            return wave.array();
        }

        private void playRadioStatic() {
            if (radioStaticSound != null) {
                radioStaticSound.loop(0.42f);
            }
        }

        private void stopRadioStatic() {
            if (radioStaticSound != null) {
                radioStaticSound.stop();
            }
        }

        private void drawRadioUi(int width, int height) {
            float sx = Math.max(1.0f, width / 1536.0f);
            float sy = Math.max(1.0f, height / 691.0f);
            radioUiBatch.getProjectionMatrix().setToOrtho2D(0, 0, width, height);
            radioUiShapes.setProjectionMatrix(radioUiBatch.getProjectionMatrix());

            float slotW = width * FPS_QUICKSLOT_WIDTH;
            float slotH = height * FPS_QUICKSLOT_HEIGHT;
            float slotGap = width * FPS_QUICKSLOT_GAP;
            float slotY = height * (1.0f - FPS_QUICKSLOT_TOP - FPS_QUICKSLOT_HEIGHT);
            float slotX = width * FPS_QUICKSLOT_LEFT;
            radioUiShapes.begin(ShapeRenderer.ShapeType.Filled);
            for (int slot = 0; slot < QuickSlot.SIZE; slot++) {
                float x = slotX + slot * (slotW + slotGap);
                radioUiShapes.setColor(0.008f, 0.009f, 0.012f, 0.92f);
                radioUiShapes.rect(x, slotY, slotW, slotH);
                radioUiShapes.setColor(0.31f, 0.30f, 0.27f, 0.82f);
                radioUiShapes.rect(x, slotY, slotW, 1.4f * sy);
            }
            radioUiShapes.end();
            radioUiShapes.begin(ShapeRenderer.ShapeType.Line);
            for (int slot = 0; slot < QuickSlot.SIZE; slot++) {
                float x = slotX + slot * (slotW + slotGap);
                if (assigningQuickSlotItem != null) {
                    radioUiShapes.setColor(0.76f, 0.59f, 0.30f, 1.0f);
                } else {
                    radioUiShapes.setColor(0.54f, 0.49f, 0.40f, 0.75f);
                }
                radioUiShapes.rect(x, slotY, slotW, slotH);
            }
            radioUiShapes.end();

            radioUiBatch.begin();
            for (int slot = 0; slot < QuickSlot.SIZE; slot++) {
                float x = slotX + slot * (slotW + slotGap);
                Item item = Dungeon.quickslot.getItem(slot);
                radioUiFont.setColor(0.73f, 0.72f, 0.68f, 1.0f);
                radioUiFont.draw(radioUiBatch, Integer.toString(slot + 1), x + 4.0f * sx,
                        slotY + slotH - 4.0f * sy);
                if (item instanceof OperatorRadio && radioTexture != null) {
                    radioUiBatch.draw(radioTexture, x + slotW * 0.31f, slotY + slotH * 0.16f,
                            slotW * 0.38f, slotH * 0.62f);
                } else if (item != null) {
                    String label = item instanceof RadioMedkit ? "MED" : item.name();
                    if (!label.matches("\\p{ASCII}*")) label = item.getClass().getSimpleName();
                    if (label.length() > 6) label = label.substring(0, 6);
                    radioUiFont.draw(radioUiBatch, label, x + 5.0f * sx, slotY + slotH * 0.42f);
                }
                if (item instanceof EquipableItem && isCampaignGearEquipped(item)) {
                    radioUiFont.setColor(0.88f, 0.73f, 0.45f, 1.0f);
                    radioUiFont.draw(radioUiBatch, "W", x + slotW - 12.0f * sx,
                            slotY + slotH - 4.0f * sy);
                }
            }
            radioUiBatch.end();

            if (!radioShopOpen) {
                return;
            }

            float panelW = width * 0.34f;
            float panelH = height * 0.57f;
            float panelX = (width - panelW) * 0.5f;
            float panelY = height * 0.22f;
            radioUiShapes.begin(ShapeRenderer.ShapeType.Filled);
            radioUiShapes.setColor(0.006f, 0.007f, 0.010f, 0.97f);
            radioUiShapes.rect(panelX, panelY, panelW, panelH);
            radioUiShapes.setColor(0.22f, 0.21f, 0.19f, 0.92f);
            radioUiShapes.rect(panelX, panelY + panelH - 2.0f * sy, panelW, 2.0f * sy);
            radioUiShapes.setColor(0.34f, 0.045f, 0.035f, 0.85f);
            for (int stripe = 0; stripe < 8; stripe++) {
                float stripeY = panelY + panelH * 0.56f + stripe * 2.2f * sy;
                radioUiShapes.rect(panelX + panelW * 0.34f, stripeY,
                        panelW * (0.44f + 0.04f * (stripe % 3)), 1.0f * sy);
            }
            float ammoX = width * RADIO_AMMO_LEFT;
            float ammoY = height * (1.0f - RADIO_AMMO_TOP - RADIO_OFFER_HEIGHT);
            float medX = width * RADIO_MEDKIT_LEFT;
            float medY = height * (1.0f - RADIO_MEDKIT_TOP - RADIO_OFFER_HEIGHT);
            radioUiShapes.setColor(0.035f, 0.038f, 0.043f, 0.98f);
            radioUiShapes.rect(ammoX, ammoY, width * RADIO_OFFER_WIDTH, height * RADIO_OFFER_HEIGHT);
            radioUiShapes.rect(medX, medY, width * RADIO_OFFER_WIDTH, height * RADIO_OFFER_HEIGHT);
            radioUiShapes.end();
            radioUiShapes.begin(ShapeRenderer.ShapeType.Line);
            radioUiShapes.setColor(0.56f, 0.51f, 0.43f, 0.88f);
            radioUiShapes.rect(panelX, panelY, panelW, panelH);
            radioUiShapes.rect(ammoX, ammoY, width * RADIO_OFFER_WIDTH, height * RADIO_OFFER_HEIGHT);
            radioUiShapes.rect(medX, medY, width * RADIO_OFFER_WIDTH, height * RADIO_OFFER_HEIGHT);
            radioUiShapes.end();

            radioUiBatch.begin();
            radioUiFont.setColor(0.78f, 0.77f, 0.72f, 1.0f);
            radioUiFont.draw(radioUiBatch, "WOLF COMMAND / FIELD RADIO", panelX + 18.0f * sx,
                    panelY + panelH - 22.0f * sy);
            radioUiFont.draw(radioUiBatch, "ENCRYPTED CHANNEL 03  /  STATIC LINK", panelX + 18.0f * sx,
                    panelY + panelH - 42.0f * sy);
            if (radioTexture != null) {
                radioUiBatch.draw(radioTexture, panelX + panelW * 0.08f,
                        panelY + panelH * 0.43f, panelW * 0.23f, panelH * 0.43f);
            }
            radioUiFont.draw(radioUiBatch, "AMMO RESUPPLY  /  30 ROUNDS  /  25 GOLD",
                    ammoX + 9.0f * sx, ammoY + height * RADIO_OFFER_HEIGHT * 0.60f);
            radioUiFont.draw(radioUiBatch, "FIELD MEDKIT  /  UP TO +40 HP  /  35 GOLD",
                    medX + 9.0f * sx, medY + height * RADIO_OFFER_HEIGHT * 0.60f);
            radioUiFont.draw(radioUiBatch, "GOLD RESERVE: " + Dungeon.gold,
                    panelX + 18.0f * sx, panelY + panelH * 0.31f);
            radioUiFont.draw(radioUiBatch, radioShopStatus,
                    panelX + 18.0f * sx, panelY + panelH * 0.22f);
            radioUiFont.draw(radioUiBatch, "TAP RADIO QUICK SLOT TO CLOSE",
                    panelX + 18.0f * sx, panelY + 18.0f * sy);
            radioUiBatch.end();
            Script.unuse();
        }

        private void disposeRadioUi() {
            stopRadioStatic();
            radioTexture.dispose();
            radioStaticSound.dispose();
            radioUiFont.dispose();
            radioUiShapes.dispose();
            radioUiBatch.dispose();
        }

        private void drawBackpackPanel(float width, float height) {
            if (!inventoryOpen || bridge == null) {
                return;
            }
            float[] state = bridge.state();
            // Campaign inventory remains authoritative in the original Hero/Bag model.
            // Read it live so pickups, drops and stack merges are reflected immediately.
            int packCount = backpackView != null
                    ? backpackView.items.size()
                    : Math.max(0, Math.min(RustFpsBridge.MAX_BACKPACK_ITEMS,
                            (int)state[RustFpsBridge.BACKPACK_COUNT]));
            int wornCount = equippedItemCount();
            int count = backpackView != null ? backpackDisplayCount() : packCount;
            int capacity = backpackView != null ? backpackView.capacity()
                    : Math.max(0, (int)state[RustFpsBridge.BACKPACK_CAPACITY]);
            float uiScale = Math.max(1.0f, height / 360.0f);
            float panelWidth = Math.min(width * 0.72f, 560.0f * uiScale);
            float panelHeight = Math.min(height * 0.76f, 580.0f * uiScale);
            float panelX = (width - panelWidth) * 0.5f;
            float panelY = (height - panelHeight) * 0.5f;
            float rowHeight = 27.0f * uiScale;
            float firstRowY = panelY + panelHeight - 126.0f * uiScale;
            int visibleRows = Math.max(1,
                    (int)((panelHeight - 216.0f * uiScale) / rowHeight) + 1);
            backpackScrollOffset = Math.max(0, Math.min(backpackScrollOffset,
                    Math.max(0, count - visibleRows)));

            hudCamera.setToOrtho(false, width, height);
            shapes.setProjectionMatrix(hudCamera.combined);
            shapes.begin(ShapeRenderer.ShapeType.Filled);
            shapes.setColor(0.010f, 0.012f, 0.014f, 0.97f);
            shapes.rect(panelX, panelY, panelWidth, panelHeight);
            shapes.setColor(0.075f, 0.078f, 0.075f, 0.96f);
            shapes.rect(panelX + 2.0f * uiScale, panelY + panelHeight - 65.0f * uiScale,
                    panelWidth - 4.0f * uiScale, 1.0f * uiScale);
            for (int row = 0; row < visibleRows; row++) {
                int itemIndex = backpackScrollOffset + row;
                if (itemIndex >= count) break;
                float rowY = firstRowY - row * rowHeight;
                shapes.setColor((row & 1) == 0 ? 0.030f : 0.022f,
                        (row & 1) == 0 ? 0.032f : 0.024f,
                        (row & 1) == 0 ? 0.033f : 0.026f, 0.88f);
                shapes.rect(panelX + 12.0f * uiScale, rowY - 5.0f * uiScale,
                        panelWidth - 24.0f * uiScale, 22.0f * uiScale);
                shapes.setColor(0.28f, 0.27f, 0.23f, 0.50f);
                shapes.rect(panelX + 12.0f * uiScale, rowY - 5.0f * uiScale,
                        2.0f * uiScale, 22.0f * uiScale);
            }
            shapes.end();
            shapes.begin(ShapeRenderer.ShapeType.Line);
            shapes.setColor(0.40f, 0.39f, 0.34f, 0.90f);
            shapes.rect(panelX, panelY, panelWidth, panelHeight);
            shapes.end();

            batch.setProjectionMatrix(hudCamera.combined);
            batch.begin();
            font.setColor(new Color(0.88f, 0.85f, 0.76f, 1.0f));
            font.draw(batch, "FIELD PACK", panelX + 22.0f * uiScale,
                    panelY + panelHeight - 29.0f * uiScale);
            font.setColor(new Color(0.68f, 0.66f, 0.59f, 1.0f));
            String capacityLabel = isRootBackpackView()
                    ? packCount + "/" + capacity + " PACK  /  " + wornCount + " WORN"
                    : packCount + "/" + capacity + " SLOTS";
            font.draw(batch, capacityLabel,
                    panelX + panelWidth - (isRootBackpackView() ? 188.0f : 112.0f) * uiScale,
                    panelY + panelHeight - 29.0f * uiScale);
            font.setColor(new Color(0.48f, 0.49f, 0.46f, 1.0f));
            font.draw(batch, backpackBagStack.isEmpty()
                            ? "CAMPAIGN PACK + EQUIPPED GEAR  /  SWIPE TO SCROLL"
                            : "CONTAINER CONTENTS  /  SWIPE TO SCROLL",
                    panelX + 22.0f * uiScale, panelY + panelHeight - 52.0f * uiScale);

            for (int row = 0; row < visibleRows; row++) {
                int i = backpackScrollOffset + row;
                if (i >= count) break;
                String name;
                int quantity;
                boolean bag;
                Item displayedItem = backpackView != null ? backpackDisplayItemAt(i) : null;
                if (backpackView != null) {
                    Item item = displayedItem;
                    name = item.name();
                    quantity = Math.max(1, item.quantity());
                    bag = item instanceof Bag;
                } else {
                    int base = RustFpsBridge.BACKPACK_DATA_START
                            + i * RustFpsBridge.BACKPACK_ITEM_STRIDE;
                    name = bridge.backpackNameForId((int)state[base]);
                    quantity = Math.max(1, (int)state[base + 1]);
                    bag = state[base + 2] > 0.5f;
                }
                if (name.length() > 34) name = name.substring(0, 31) + "...";
                float rowY = firstRowY - row * rowHeight;
                boolean selectedRow = backpackView != null && i == selectedBackpackIndex;
                boolean wornRow = displayedItem instanceof EquipableItem
                        && isCampaignGearEquipped(displayedItem);
                if (selectedRow) {
                    font.setColor(new Color(0.72f, 0.55f, 0.31f, 1.0f));
                } else if (wornRow) {
                    font.setColor(new Color(0.73f, 0.65f, 0.47f, 0.96f));
                } else {
                    font.setColor(new Color(0.58f, 0.58f, 0.53f, 0.96f));
                }
                font.draw(batch, String.format(java.util.Locale.ROOT, "%02d", i + 1),
                        panelX + 23.0f * uiScale, rowY);
                font.setColor(new Color(0.85f, 0.83f, 0.77f, 1.0f));
                font.draw(batch, name + (wornRow ? "  [WORN]" : bag ? "  [CONTAINER]" : ""),
                        panelX + 62.0f * uiScale, rowY);
                font.setColor(new Color(0.73f, 0.68f, 0.56f, 1.0f));
                if (quantity > 1) {
                    font.draw(batch, "x" + quantity,
                            panelX + panelWidth - 70.0f * uiScale, rowY);
                }
            }
            if (count == 0) {
                font.setColor(new Color(0.58f, 0.59f, 0.56f, 0.92f));
                font.draw(batch, "PACK EMPTY", panelX + 22.0f * uiScale,
                        panelY + panelHeight - 94.0f * uiScale);
            }
            if (selectedBackpackItem() != null) {
                Item selected = selectedBackpackItem();
                font.setColor(new Color(0.76f, 0.73f, 0.65f, 0.96f));
                String description = selected.desc();
                if (description.length() > 92) description = description.substring(0, 89) + "...";
                font.draw(batch, description, panelX + 22.0f * uiScale,
                        panelY + 57.0f * uiScale);
            }
            font.setColor(new Color(0.68f, 0.65f, 0.57f, 0.96f));
            font.draw(batch, backpackStatus, panelX + 22.0f * uiScale,
                    panelY + 43.0f * uiScale);
            if (count > visibleRows) {
                font.setColor(new Color(0.56f, 0.55f, 0.49f, 0.95f));
                font.draw(batch, (backpackScrollOffset + 1) + "-"
                                + Math.min(count, backpackScrollOffset + visibleRows)
                                + " / " + count,
                        panelX + panelWidth - 100.0f * uiScale,
                        panelY + 18.0f * uiScale);
            }
            batch.end();
            String lastAction = selectedBackpackItem() instanceof Bag
                    && backpackView != null && backpackView.items.contains(selectedBackpackItem())
                    ? "OPEN" : !backpackBagStack.isEmpty() ? "BACK" : "CLOSE";
            String[] actionLabels = {"USE", "GEAR", "DROP", "SLOT", lastAction};
            shapes.begin(ShapeRenderer.ShapeType.Filled);
            float actionY = panelY + panelHeight - 96.0f * uiScale;
            float actionGap = 4.0f * uiScale;
            float actionWidth = (panelWidth - 12.0f * uiScale
                    - actionGap * (actionLabels.length - 1)) / actionLabels.length;
            for (int action = 0; action < actionLabels.length; action++) {
                float actionX = panelX + 6.0f * uiScale
                        + action * (actionWidth + actionGap);
                shapes.setColor(0.045f, 0.048f, 0.050f, 0.98f);
                shapes.rect(actionX, actionY, actionWidth, 29.0f * uiScale);
                shapes.setColor(0.34f, 0.31f, 0.26f, 0.90f);
                shapes.rect(actionX, actionY, actionWidth, 1.0f * uiScale);
            }
            shapes.end();
            batch.begin();
            for (int action = 0; action < actionLabels.length; action++) {
                float actionX = panelX + 6.0f * uiScale
                        + action * (actionWidth + actionGap);
                font.setColor(new Color(0.82f, 0.78f, 0.69f, 1.0f));
                font.draw(batch, actionLabels[action], actionX + 4.0f * uiScale,
                        actionY + 19.0f * uiScale);
            }
            batch.end();
        }

        private void drawFailure(float width, float height) {
            Gdx.gl.glClearColor(0.075f, 0.018f, 0.018f, 1.0f);
            Gdx.gl.glClear(GL20.GL_COLOR_BUFFER_BIT);
            batch.begin();
            font.setColor(Color.WHITE);

            StringWriter trace = new StringWriter();
            runtimeFailure.printStackTrace(new PrintWriter(trace));
            String[] traceLines = trace.toString().split("\\R");
            StringBuilder visibleTrace = new StringBuilder("RUST FPS ERROR\n");
            // Keep the cause and the first call sites visible on a phone screen;
            // the complete trace is also written to Android logcat above.
            int visibleLineCount = Math.min(14, traceLines.length);
            for (int i = 0; i < visibleLineCount; i++) {
                visibleTrace.append(traceLines[i]).append('\n');
            }
            font.draw(batch, visibleTrace, width * 0.035f, height * 0.94f,
                    width * 0.93f, Align.left, true);
            batch.end();
        }

        

        @Override
        public void destroy() {
        if (frameLayer != null) {
            frameLayer.disposeRadioUi();
        }

            try {
                gpuRenderer.close();
            } finally {
                try {
                    font.dispose();
                    batch.dispose();
                    shapes.dispose();
                    if (wolfHealthIcon != null) {
                        wolfHealthIcon.dispose();
                    }
                } finally {
                    try {
                        // Scene changes can happen between draw callbacks; restore the shared
                        // LibGDX context again after releasing the FPS framebuffer/resources.
                        restore2DRendererState();
                    } finally {
                        // LibGDX rendering changes bindings independently of Noosa's caches.
                        // Invalidate all affected cached state before the next 2D scene draws.
                        Script.unuse();
                        com.watabou.glwrap.Texture.clear();
                        if (Gdx.gl != null) {
                            Gdx.gl.glActiveTexture(GL20.GL_TEXTURE0);
                            com.watabou.glwrap.Quad.bindIndices();
                        }
                    }
                }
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
        if (activeCampaignScene == this) {
            activeCampaignScene = null;
        }
        clearInputState();
        if (touchInput != null) {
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
