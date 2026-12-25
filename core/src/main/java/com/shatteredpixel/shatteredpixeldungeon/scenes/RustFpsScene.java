package com.shatteredpixel.shatteredpixeldungeon.scenes;
import com.shatteredpixel.shatteredpixeldungeon.items.quest.CeremonialCandle;
import com.watabou.noosa.Gizmo;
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
import com.badlogic.gdx.graphics.g2d.BitmapFontCache;
import com.badlogic.gdx.graphics.g2d.SpriteBatch;
import com.badlogic.gdx.graphics.glutils.ShapeRenderer;
import com.badlogic.gdx.utils.Align;
import com.watabou.glscripts.Script;
import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.Statistics;
import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.shatteredpixel.shatteredpixeldungeon.items.Gold;
import com.shatteredpixel.shatteredpixeldungeon.items.Waterskin;
import com.shatteredpixel.shatteredpixeldungeon.items.food.Food;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.elixirs.ElixirOfFeatherFall;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.elixirs.ElixirOfHoneyedHealing;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.exotic.PotionOfCleansing;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.Potion;
import com.shatteredpixel.shatteredpixeldungeon.items.scrolls.Scroll;
import com.shatteredpixel.shatteredpixeldungeon.items.scrolls.ScrollOfMagicMapping;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.AllyBuff;
import com.shatteredpixel.shatteredpixeldungeon.items.scrolls.exotic.ScrollOfSirensSong;
import com.shatteredpixel.shatteredpixeldungeon.items.scrolls.exotic.ExoticScroll;
import com.shatteredpixel.shatteredpixeldungeon.items.scrolls.exotic.ScrollOfChallenge;
import com.shatteredpixel.shatteredpixeldungeon.items.scrolls.exotic.ScrollOfDivination;
import com.shatteredpixel.shatteredpixeldungeon.items.scrolls.exotic.ScrollOfPassage;
import com.shatteredpixel.shatteredpixeldungeon.items.scrolls.exotic.ScrollOfForesight;
import com.shatteredpixel.shatteredpixeldungeon.items.scrolls.exotic.ScrollOfMetamorphosis;
import com.shatteredpixel.shatteredpixeldungeon.items.scrolls.exotic.ScrollOfPsionicBlast;
import com.shatteredpixel.shatteredpixeldungeon.items.scrolls.exotic.ScrollOfAntiMagic;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Foresight;
import com.shatteredpixel.shatteredpixeldungeon.items.scrolls.exotic.ScrollOfMysticalEnergy;
import com.shatteredpixel.shatteredpixeldungeon.items.Heap;
import com.shatteredpixel.shatteredpixeldungeon.items.Item;
import com.shatteredpixel.shatteredpixeldungeon.items.Generator;
import com.watabou.utils.Reflection;
import com.shatteredpixel.shatteredpixeldungeon.items.artifacts.DriedRose;
import com.shatteredpixel.shatteredpixeldungeon.items.artifacts.AlchemistsToolkit;
import com.shatteredpixel.shatteredpixeldungeon.items.keys.Key;
import com.shatteredpixel.shatteredpixeldungeon.journal.Notes;
import com.shatteredpixel.shatteredpixeldungeon.items.bags.Bag;
import com.shatteredpixel.shatteredpixeldungeon.items.OperatorRadio;
import com.shatteredpixel.shatteredpixeldungeon.items.RadioMedkit;
import com.shatteredpixel.shatteredpixeldungeon.items.F1;
import com.shatteredpixel.shatteredpixeldungeon.items.bombs.Bomb;
import com.shatteredpixel.shatteredpixeldungeon.items.bombs.Firebomb;
import com.shatteredpixel.shatteredpixeldungeon.items.bombs.FrostBomb;
import com.shatteredpixel.shatteredpixeldungeon.items.bombs.SmokeBomb;
import com.shatteredpixel.shatteredpixeldungeon.items.bombs.FlashBangBomb;
import com.shatteredpixel.shatteredpixeldungeon.items.TavernBottle;
import com.shatteredpixel.shatteredpixeldungeon.items.EquipableItem;
import com.shatteredpixel.shatteredpixeldungeon.items.KindOfWeapon;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.Belongings;
import com.shatteredpixel.shatteredpixeldungeon.items.weapon.Weapon;
import com.shatteredpixel.shatteredpixeldungeon.windows.WndBag;
import com.shatteredpixel.shatteredpixeldungeon.items.KindofMisc;
import com.shatteredpixel.shatteredpixeldungeon.items.armor.Armor;
import com.shatteredpixel.shatteredpixeldungeon.GamesInProgress;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.ArtifactRecharge;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Buff;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Barkskin;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Blindness;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.MagicalSight;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Cripple;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Degrade;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.FlavourBuff;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Hex;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Vulnerable;
import com.shatteredpixel.shatteredpixeldungeon.actors.Char;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Weakness;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.Hero;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.Talent;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.exotic.PotionOfDivineInspiration;
import com.shatteredpixel.shatteredpixeldungeon.ui.TalentsPane;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.HeroClass;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.HeroSubClass;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Ghoul;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Mob;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Tengu;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.DM300;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.DwarfKing;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Goo;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.YogDzewa;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.YogFist;
import com.shatteredpixel.shatteredpixeldungeon.levels.SewerBossLevel;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Pylon;
import com.shatteredpixel.shatteredpixeldungeon.levels.CavesBossLevel;
import com.shatteredpixel.shatteredpixeldungeon.levels.PrisonBossLevel;
import com.shatteredpixel.shatteredpixeldungeon.items.Amulet;
import com.shatteredpixel.shatteredpixeldungeon.levels.HallsBossLevel;
import com.shatteredpixel.shatteredpixeldungeon.levels.Level;
import com.shatteredpixel.shatteredpixeldungeon.levels.features.Chasm;
import com.shatteredpixel.shatteredpixeldungeon.levels.SurfaceTownLevel;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.npcs.Shopkeeper;
import com.shatteredpixel.shatteredpixeldungeon.ui.Window;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.npcs.TownResident;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.npcs.TownServices;
import com.shatteredpixel.shatteredpixeldungeon.utils.TownJukebox;
import com.shatteredpixel.shatteredpixeldungeon.utils.RoseQuest;
import com.shatteredpixel.shatteredpixeldungeon.windows.WndOptions;
import com.shatteredpixel.shatteredpixeldungeon.windows.WndRoseVignette;
import com.shatteredpixel.shatteredpixeldungeon.levels.SewerLevel;
import com.shatteredpixel.shatteredpixeldungeon.levels.VaultLevel;
import com.shatteredpixel.shatteredpixeldungeon.levels.Terrain;
import com.shatteredpixel.shatteredpixeldungeon.levels.features.LevelTransition;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;
import com.shatteredpixel.shatteredpixeldungeon.utils.FpsRenderStats;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsAudio;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustGameModeBridge;
import com.shatteredpixel.shatteredpixeldungeon.Chrome;
import com.shatteredpixel.shatteredpixeldungeon.ShatteredPixelDungeon;
import com.shatteredpixel.shatteredpixeldungeon.scenes.GameScene;
import com.shatteredpixel.shatteredpixeldungeon.sprites.ItemSpriteSheet;
import com.shatteredpixel.shatteredpixeldungeon.sprites.WatchIcons;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.MagicImmune;
import com.shatteredpixel.shatteredpixeldungeon.items.wands.Wand;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.TormentedSpirit;
import com.shatteredpixel.shatteredpixeldungeon.items.scrolls.ScrollOfRemoveCurse;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.PrismaticGuard;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.spells.Stasis;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.npcs.PrismaticImage;
import com.shatteredpixel.shatteredpixeldungeon.items.scrolls.exotic.ScrollOfPrismaticImage;
import com.shatteredpixel.shatteredpixeldungeon.items.scrolls.exotic.ScrollOfEnchantment;
import com.shatteredpixel.shatteredpixeldungeon.windows.WndTitledMessage;
import com.shatteredpixel.shatteredpixeldungeon.ui.Icons;
import com.shatteredpixel.shatteredpixeldungeon.Assets;
import com.shatteredpixel.shatteredpixeldungeon.actors.blobs.CorrosiveGas;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Corrosion;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.exotic.PotionOfCorrosiveGas;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Dread;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Terror;
import com.shatteredpixel.shatteredpixeldungeon.items.scrolls.exotic.ScrollOfDread;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.ArcaneArmor;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Barrier;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Chill;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.FrostImbue;
import com.shatteredpixel.shatteredpixeldungeon.items.weapon.AK102;
import com.shatteredpixel.shatteredpixeldungeon.ui.StyledButton;
import com.shatteredpixel.shatteredpixeldungeon.ui.RenderedTextBlock;
import com.shatteredpixel.shatteredpixeldungeon.messages.Messages;
import com.watabou.noosa.Camera;
import com.watabou.noosa.Game;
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
    private static final float[] NO_ENEMY_ROLLS = new float[0];
    private static final float MOVE_RADIUS = 58.0f;
    private static FpsLevelSnapshot pendingLevelSnapshot;
    private static boolean pendingRedMoon;
    private boolean redMoon;
    private boolean labPhotoRequested;

    private boolean labPhotoAvailable() {
        return redMoon && Game.platform != null && Game.platform.supportsLabPhoto();
    }
    private RedMoonHud moonHud;
    private final FpsScore score = new FpsScore();
    private boolean openingAlchemy;
    private AlchemyPause returningFromAlchemy;

    /** The stock alchemy view borrows no live 3D renderer, only parks the Rust run. */
    static final class AlchemyPause implements AutoCloseable {
        final FpsLevelSnapshot floor;
        final Hero hero;
        final RustFpsBridge bridge;
        final java.util.BitSet clearedShelves;
        final int lastCleared;
        final int kills;
        final float bossTickSeconds;
        final float kingActionTicks;
        final float yogActionTicks;

        AlchemyPause(RustFpsScene fps) {
            floor = fps.activeLevelSnapshot;
            hero = Dungeon.hero;
            bridge = fps.bridge;
            clearedShelves = (java.util.BitSet)fps.clearedShelves.clone();
            lastCleared = fps.lastCleared;
            kills = fps.confirmedKills;
            bossTickSeconds = fps.bossTickSeconds;
            kingActionTicks = fps.kingActionTicks;
            yogActionTicks = fps.yogActionTicks;
        }

        boolean isCurrentFloor() {
            return hero == Dungeon.hero && hero != null && hero.isAlive()
                    && floor != null && floor.isCurrentFloor();
        }

        @Override
        public void close() {
            bridge.close();
        }
    }

    void retainAlchemySession(AlchemyPause pause) {
        returningFromAlchemy = pause;
    }
    private static RustFpsScene activeCampaignScene;
    private boolean radioShopOpen;
    private boolean surfaceShopOpen;
    private boolean drivingSurfaceCar;
    private boolean hoodCamera;
    private final float[] vehicleFrame = new float[RustFpsBridge.VEHICLE_FRAME_LENGTH];
    private final float[] vehicleRenderState = new float[RustFpsBridge.STATE_FLOATS];
    private int carTouchPedal, carTouchSteer;
    private float carShownPedal, carShownSteer;
    private boolean carShownBrake;
    private TownResident talkingResident;
    private boolean dartsEquipped;
    private boolean dartTriggerHeld;

    private void leaveDarts() {
        if (dartsEquipped && bridge != null) bridge.worldDarts(-1, 0);
        dartsEquipped = false;
        dartTriggerHeld = false;
    }

    private void collectDartResult() {
        if (!bridge.dartRoomActive()) return;
        int result = bridge.worldDarts(0, 0);
        if ((result & (1 << 14)) != 0) {
            com.shatteredpixel.shatteredpixeldungeon.Badges.validateTavernDarts();
            showFpsHudFeedback(townText("darts_world_complete"));
        } else if ((result & (1 << 11)) != 0 && (result & (1 << 15)) == 0) {
            int streak = (result >>> 1) & 7;
            showFpsHudFeedback(Messages.get(RustFpsScene.class, "town_darts_world_result", streak));
        }
        if ((result & 1) == 0) {
            dartsEquipped = false;
            dartTriggerHeld = false;
        }
    }
    private boolean innStoryOpen;
    private boolean innConfirmFinish;
    private int townServiceCursor;
    private final WatchArchive archive = new WatchArchive();
    private String radioShopStatus = "CHANNEL 03 / ENCRYPTED FIELD SUPPLY";

    private static boolean launchNewRunOnFirstFloor;
    private static boolean launchFpsAfterGeneratedFloor;
    // One-shot handoff, valid only for the same hero and the selected destination.
    private static Hero liftPassenger;
    private static int liftDestination;
    private LevelTransition liftTransition;
    private int liftCell = -1;
    private boolean inCabin;
    private static volatile Level fpsLandingLevel;

    private FpsLevelSnapshot activeLevelSnapshot;
    private int[] currentItemSpriteIds = new int[0];
    private RustFpsBridge bridge;
    private FpsAudio audio;
    private FpsFrameLayer frameLayer;
    private WndRoseVignette reunionVignette;
    private WndOptions ascensionPrompt;

    private boolean ascensionPromptOpen() {
        return ascensionPrompt != null && ascensionPrompt.parent == this;
    }
    private int diagnosticFrames;
    private boolean hasValidFpsFrame;

    private void markEarlyFrame(String stage) {
        if (diagnosticFrames <= 8) {
            com.watabou.utils.RuntimeDiagnostics.mark("RustFpsScene frame " + diagnosticFrames + ": " + stage);
        }
    }
    private RenderedTextBlock interactionLabel;
    private FpsHudLayout.Rect interactionBounds;
    private int interactionWidth, interactionHeight;
    private int townTradeStartGold = -1;
    private RenderedTextBlock weaponReadout;
    // Noosa system font supports Cyrillic and other scripts; the GPU HUD font is ASCII only.
    private final RenderedTextBlock[] overlayLabels = new RenderedTextBlock[11];
    private final FpsHudLayout.Rect[] overlayBounds = new FpsHudLayout.Rect[overlayLabels.length];
    private int overlayWidth, overlayHeight;
    private final RenderedTextBlock[] bladeLabels = new RenderedTextBlock[3];
    private final RenderedTextBlock[] packLabels = new RenderedTextBlock[FpsHudLayout.PackLayout.MAX_ROWS + 2];
    private boolean alphaCreditVisible;
    private FpsTouchInput touchInput;

    private float moveForward;
    private float moveRight;
    private float touchSensitivity;
    private float lookDeltaX;
    private float lookDeltaY;
    private final FpsFireInput fireInput = new FpsFireInput();
    private boolean reloadPressed;
    private boolean jumpPressed;
    private Item pendingFieldThrow;
    private boolean resetShelvesPressed;
    private final int[] shelfCells = new int[8];
    private Item throwStack;
    private boolean parryPressed;
    private String[] parryLabels;
    private String[] bladeParryLabels;
    private String personalName, bladeName, bladeSweep, bladeHeavy, katanaName, katanaCut, katanaThrust, klykiChain, klykiCut, klykiTwin, klykiMoon;

    private boolean sightToggle;

    private boolean hasSight() {
        return !dartsEquipped && bridge != null && !bridge.moonCinematic()
                && (int)bridge.state()[RustFpsBridge.ACTIVE_WEAPON] == RustFpsBridge.WF516;
    }

    private boolean katanaEquipped() {
        return (int)bridge.state()[RustFpsBridge.ACTIVE_WEAPON] == RustFpsBridge.KATANA;
    }
    private boolean live;
    private final java.util.BitSet clearedShelves = new java.util.BitSet();
    private int lastCleared;

    private FpsHudLayout.Controls fieldHudStandard = FpsHudLayout.onFoot(false);
    private FpsHudLayout.Controls fieldHudBlade = FpsHudLayout.onFoot(true);
    private final int[] clawMetrics = new int[8];
    private FpsHudLayout.Wheel legacyWheel = new FpsHudLayout.Wheel(1, 1, null);
    private FpsHudLayout.Wheel fieldWheel = legacyWheel;

    private FpsHudLayout.Wheel itemWheel() {
        return controls().blade ? legacyWheel : fieldWheel;
    }

    private boolean clawMetricsReady;
    private static final FpsHudLayout.Rect CLAW_DEV = new FpsHudLayout.Rect(.025f, .435f, .100f, .105f);

    private void refreshClawHud() {
        int w = Gdx.graphics.getWidth(), h = Gdx.graphics.getHeight();
        int l = Gdx.graphics.getSafeInsetLeft(), t = Gdx.graphics.getSafeInsetTop();
        int r = Gdx.graphics.getSafeInsetRight(), b = Gdx.graphics.getSafeInsetBottom();
        int scale = SPDSettings.wolfHudScale(), alpha = SPDSettings.wolfHudAlpha();
        if (clawMetricsReady && clawMetrics[0] == w && clawMetrics[1] == h
                && clawMetrics[2] == l && clawMetrics[3] == t && clawMetrics[4] == r
                && clawMetrics[5] == b && clawMetrics[6] == scale && clawMetrics[7] == alpha) return;
        if (w <= 0 || h <= 0) return;
        float[] packet = RustFpsBridge.clawLayout(w, h, l, t, r, b, scale / 100f, alpha / 100f);
        if (packet != null) fieldHudStandard = FpsHudLayout.nativeOnFoot(false, packet);
        legacyWheel = new FpsHudLayout.Wheel(w, h, null);
        FpsHudLayout.Readouts readouts = fieldHudStandard.readouts;
        fieldWheel = readouts == null || readouts.wheel == null ? legacyWheel
                : new FpsHudLayout.Wheel(w, h, readouts.wheel);
        if (clawMetricsReady) clearInputState();
        clawMetrics[0] = w; clawMetrics[1] = h; clawMetrics[2] = l; clawMetrics[3] = t;
        clawMetrics[4] = r; clawMetrics[5] = b; clawMetrics[6] = scale; clawMetrics[7] = alpha;
        clawMetricsReady = true;
    }

    private FpsHudLayout.Rect devButton() {
        FpsHudLayout.Controls pads = controls();
        if (pads.readouts != null) return pads.grenade;
        return pads.clawPacket != null ? CLAW_DEV : FpsHudLayout.DEV;
    }

    private FpsHudLayout.Controls controls() {
        return bridge != null && RustFpsBridge.blade((int)bridge.state()[RustFpsBridge.ACTIVE_WEAPON])
                ? fieldHudBlade : fieldHudStandard;
    }

    private boolean showParry() {
        return controls().blade || (live && (activeLevelSnapshot == null || Dungeon.depth > 0));
    }

    // Only the snapshot and the acoustic copy inherit session-local clearance.
    // Original Level cells must remain safe for saves and the 2D renderer.
    private void applyShelfClearance() {
        for (int i = clearedShelves.nextSetBit(0); i >= 0; i = clearedShelves.nextSetBit(i + 1)) {
            if (activeLevelSnapshot.tileTypes[i] != Terrain.BOOKSHELF) continue;
            activeLevelSnapshot.solid[i] = false;
            activeLevelSnapshot.avoid[i] = false;
            activeLevelSnapshot.ballisticaSolid[i] = false;
            activeLevelSnapshot.passable[i] = true;
        }
        // Both terrain reconciliation and shelf damage finish here. The
        // constructor uploads the initial grid after saved overlays are applied.
        if (audio != null) {
            audio.updateAcousticGrid(activeLevelSnapshot.width,
                    activeLevelSnapshot.height, activeLevelSnapshot.solid);
        }
    }
    private boolean weaponSwitchPressed;
    private boolean flashlightTogglePressed;
    private boolean interactPressed;
    private boolean campaignDialogue;
    private boolean campaignDialogueReady;
    private boolean campaignDialogueQuietFrame;
    private boolean touchLeanEnabled;
    private boolean leanLeftHeld;
    private boolean leanRightHeld;
    private boolean inventoryOpen;
    private int backpackScrollOffset;
    private int backpackFloorKeys;
    private final FpsCampaignPickup campaignPickup = new FpsCampaignPickup();
    private Bag backpackView;
    private final java.util.ArrayList<Bag> backpackBagStack = new java.util.ArrayList<>();
    private Item selectedBackpackReference;
    private String backpackStatus = "";
    private Item assigningQuickSlotItem;
    private int tacticalQuickSelection = -1;
    private boolean tacticalWheelOpen;
    private Potion pendingThrownPotion;
    private final int[] purityImpactCells = new int[49];
    private boolean devConsoleOpen;
    private int devFamily = 1;
    private boolean devPreview;
    private String devFeedback = "TAP ITEM TO ADD 3 TO PACK";
    private boolean wandRechargeActive;
    private int pendingPassageDepth = -1;
    private static final int EXOTIC_PASSAGE = 3;
    private static final int RECEIPT_PASSAGE_DESTINATION = 8;
    private boolean artifactRechargeActive;
    private Item tacticalScrollSource;
    private Item tacticalScrollTarget;
    private Mob tacticalSirenTarget;
    private int tacticalSirenSlot = -1;
    private TormentedSpirit tacticalSpiritTarget;
    private boolean refreshTacticalCampaignWorld;
    private int lastForesightCell = -1;
    private int lastMagicalSightCell = -1;
    private final int[] magicalSightSpans = new int[(MagicalSight.DISTANCE * 2 + 1) * 2];
    private long tacticalScrollToken;
    private Waterskin reservedWaterskin;
    private int tacticalScrollQuantity;
    private int tacticalDivineTier;
    private FpsMetamorphosis.Choice tacticalMetamorphosis;
    private String fpsHudFeedback;
    private float fpsHudFeedbackSeconds;
    private float bossTickSeconds;
    private FpsBossIntro bossIntro;
    private float kingActionTicks;
    private int yogEye = -1;
    private float yogActionTicks;

    /** Fired by the real death callback only. Loading a cleared floor leaves both stairs usable. */
    public void onYogDefeated(int eye) {
        if (yogEye < 0 && live && bridge != null && activeLevelSnapshot != null
                && activeLevelSnapshot.isCurrentFloor() && Dungeon.level instanceof HallsBossLevel
                && Dungeon.depth == 25 && Dungeon.branch == 0 && !Dungeon.level.locked
                && Dungeon.hero != null && Dungeon.hero.isAlive()) {
            yogEye = eye;
            clearInputState();
        }
    }

    private boolean presentYogGate() {
        if (yogEye < 0) return false;
        if (Game.switchingScene() || !activeLevelSnapshot.isCurrentFloor() || Dungeon.hero == null
                || !Dungeon.hero.isAlive() || Dungeon.level.locked) {
            yogEye = -1;
            return false;
        }
        if (bridge.yogGateFrame() == null) {
            com.watabou.noosa.audio.Sample.INSTANCE.play(Assets.Sounds.TELEPORT);
            clearInputState();
        }
        int status = bridge.advanceYogGate(yogEye, Game.elapsed);
        if (status == 1) return true;
        yogEye = -1;
        clearInputState();
        if (status == 2) activateCampaignTransition(Dungeon.level.exit(), null, false, true);
        return true;
    }
    private boolean bossRayWarning;
    private boolean bossRayDanger;
    private boolean gooChargeWarning;
    // Short-lived tactical HUD feedback; gameplay state remains Rust-authoritative.
    private float previousHudHp = -1.0f;
    private final float[] previousEnemyHp = new float[RustFpsBridge.MAX_ENEMIES];
    private float damageFlashSeconds;
    private float hitMarkerSeconds;
    private int confirmedKills;
    private RuntimeException runtimeFailure;
    private boolean previousMusicEnabled;
    private boolean musicStateCaptured;
    private TownJukebox townJukebox;
    private int jukeboxPanelCell = -1;
    private boolean choosingJukeboxFile;
    private String jukeboxNotice = "";
    private boolean campaignStateSynced;
    private float mirroredCripple = Float.NaN;
    private Hero loadoutOwner;

    /** Called immediately before the ordinary campaign save serializes its hero. */
    public static void copyLoadoutForSave(Hero hero) {
        RustFpsScene scene = activeCampaignScene;
        if (scene != null && scene.loadoutOwner == hero) scene.copyCampaignLoadout();
    }

    private void copyCampaignLoadout() {
        if (bridge == null || loadoutOwner == null || loadoutOwner != Dungeon.hero
                || activeLevelSnapshot == null || !activeLevelSnapshot.isCurrentFloor()) return;
        int[] payload = bridge.campaignLoadout();
        if (payload != null) loadoutOwner.storeFpsCampaignLoadout(payload);
    }
    private float lastCampaignWorldX;
    private float lastCampaignWorldY;
    private boolean campaignPositionInitialized;
    private boolean campaignCellTeleported;

    /** Start a fresh run and switch to FPS after the real first floor is generated. */
    public static void startNewRunFromTitle() {
        launchFpsAfterGeneratedFloor = false;
        GamesInProgress.Catalog catalog = GamesInProgress.catalog();
        if (catalog.games.isEmpty() && catalog.unavailable == 0 && catalog.firstEmpty > 0) {
            GamesInProgress.selectedClass = null;
            GamesInProgress.curSlot = catalog.firstEmpty;
            launchNewRunOnFirstFloor = true;
            ShatteredPixelDungeon.switchScene(HeroSelectScene.class);
        } else {
            // Every selection in the save-slot screen opens the 3D campaign.
            launchNewRunOnFirstFloor = false;
            ShatteredPixelDungeon.switchNoFade(StartScene.class);
        }
    }

    /** Start in a free slot; never overwrite an existing save. */
    public static void startNewRunFromSlotPicker() {
        launchFpsAfterGeneratedFloor = false;
        int slot = GamesInProgress.firstEmpty();
        if (slot <= 0) {
            ShatteredPixelDungeon.switchNoFade(StartScene.class);
            return;
        }
        GamesInProgress.selectedClass = null;
        GamesInProgress.curSlot = slot;
        launchNewRunOnFirstFloor = true;
        ShatteredPixelDungeon.switchScene(HeroSelectScene.class);
    }

    public static void cancelPendingNewRun() {
        fpsLandingLevel = null;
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

    /** Reuse the normal campaign reload, but re-enter FPS after the amulet choice. */
    static void resumeAfterAmuletScene() {
        launchFpsAfterGeneratedFloor = true;
    }

    /** True only when the live original floor is hosted by FPS, not by GameScene. */
    public static boolean hostsCampaignPickup() {
        RustFpsScene scene = activeCampaignScene;
        return scene != null && Game.scene() == scene && scene.bridge != null
                && scene.activeLevelSnapshot != null && scene.activeLevelSnapshot.isCurrentFloor();
    }

    /** Called once the real dungeon floor has completed generation. */
    public static boolean consumePendingNewRun() {
        // All generated or restored campaign floors now enter FPS, including
        // ordinary save-slot continuations and resurrection.
        launchNewRunOnFirstFloor = false;
        launchFpsAfterGeneratedFloor = false;
        if (Dungeon.hero != null && (!Dungeon.hero.isAlive()
                || Dungeon.hero.buff(Chasm.Falling.class) != null)) {
            fpsLandingLevel = Dungeon.level;
            return false;
        }
        if (Dungeon.hero != null && Dungeon.level != null) {
            CampaignFloorArrival.prepareForFps();
        }
        return enterFromCurrentLevel();
    }

    static boolean isCampaignLandingFloor(Level level) {
        return level != null && fpsLandingLevel == level;
    }

    /** Called by the original one-shot Falling buff, never by a render timer. */
    public static void resumeAfterCampaignLanding(Hero hero) {
        final Level landing = fpsLandingLevel;
        if (landing == null || Dungeon.level != landing || hero != Dungeon.hero) return;
        Game.runOnRenderThread(() -> {
            if (fpsLandingLevel == landing) {
                fpsLandingLevel = null;
                if (Game.scene() instanceof FpsRecoveryScene) {
                    ((FpsRecoveryScene) Game.scene()).finishLanding(landing, hero);
                } else {
                    GameScene.finishFpsLanding(landing, hero);
                }
            }
        });
    }

    /** Open the campaign radio from its backpack item or quick slot. */
    public static void openRadioShop() {
        RustFpsScene scene = activeCampaignScene;
        if (scene == null || scene.bridge == null) {
            return;
        }
        scene.surfaceShopOpen = false;
        scene.talkingResident = null;
        scene.radioShopOpen = true;
        scene.setInventoryOpen(false);
        scene.archive.tune(Statistics.deepestFloor, Statistics.amuletObtained,
                Statistics.dzekFreed, Dungeon.hero.heroClass.operatorId);
        scene.radioShopStatus = scene.archive.notice;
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
        if (medkit.quantity() <= 0 || !isCampaignItemOwned(medkit)) {
            radioShopStatus = "FIELD MEDKIT EMPTY";
            return;
        }

        int healed = bridge.useMedkit(RadioMedkit.HEAL_AMOUNT);
        if (healed <= 0 && healed != -2) {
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
        radioShopStatus = healed == -2 ? Messages.get(RedMoonHud.class, "line27") : "FIELD MEDKIT USED / +" + healed + " HP";
    }

    private static String townText(String key, Object... args) {
        return Messages.get(RustFpsScene.class, "town_" + key, args);
    }

    private void hideOverlayLabels() {
        for (RenderedTextBlock label : overlayLabels) if (label != null) label.visible = false;
        for (RenderedTextBlock label : packLabels) if (label != null) label.visible = false;
        for (RenderedTextBlock label : bladeLabels) if (label != null) label.visible = false;
    }

    private void positionOverlayLabel(int index, String value, FpsHudLayout.Rect rect) {
        RenderedTextBlock label = overlayLabels[index];
        if (label == null || Camera.main == null) return;
        if (value == null || value.isEmpty()) {
            label.visible = false;
            return;
        }
        if (overlayWidth != Camera.main.width || overlayHeight != Camera.main.height) {
            overlayWidth = Camera.main.width;
            overlayHeight = Camera.main.height;
            java.util.Arrays.fill(overlayBounds, null);
        }
        // Long translated warnings must stay in their reserved band. Refit
        // only on a text or bounds change, since Noosa layout rebuilds lines.
        if (overlayBounds[index] != rect || !value.equals(label.text())) {
            overlayBounds[index] = rect;
            fitHudLabel(label, value, rect, overlayWidth, overlayHeight);
        }
        label.visible = true;
    }

    private static void fitHudLabel(RenderedTextBlock label, String value, FpsHudLayout.Rect rect,
                                    int width, int height) {
        float w = rect.w(width), h = rect.h(height);
        float zoom = 1f / Math.max(1, Math.round(PixelScene.defaultZoom
                * com.watabou.utils.DeviceCompat.getRealPixelScaleX()));
        label.zoom(zoom);
        label.text(value, Math.max(1, (int)(w - 4f)));
        float fit = Math.min(w / Math.max(1f, label.width()), h * .92f / Math.max(1f, label.height()));
        if (fit < 1f) label.zoom(zoom * fit);
        label.setPos(rect.x(width) + (w - label.width()) * .5f,
                rect.top * height + (h - label.height()) * .5f);
    }

    private static String packText(String key, Object... args) {
        return Messages.get(RustFpsScene.class, "pack_" + key, args);
    }

    private void positionPackLabel(int index, String value, FpsHudLayout.Rect rect) {
        RenderedTextBlock label = packLabels[index];
        if (label == null || Camera.main == null) return;
        float width = Camera.main.width, height = Camera.main.height;
        int maxWidth = Math.max(1, (int)(rect.w(width) - 2f));
        if (!value.equals(label.text())) label.text(value, maxWidth);
        else label.maxWidth(maxWidth);
        float x = rect.x(width), y = rect.top * height;
        if (label.left() != x || label.top() != y) label.setPos(x, y);
        label.visible = true;
    }

    private void openSurfaceShop() {
        talkingResident = null;
        surfaceShopOpen = true;
        radioShopOpen = true;
        setInventoryOpen(false);
        clearInputState();
        radioShopStatus = townText("welcome");
    }

    private boolean openTownTrade() {
        if (!surfaceShopOpen || !radioShopOpen || bridge == null || activeLevelSnapshot == null) return false;
        int cell = activeLevelSnapshot.surfaceMerchantCell();
        FpsDungeonInteraction trade = FpsDungeonInteraction.townTrade(cell);
        closeRadioShop();
        int balance = Dungeon.gold;
        if (trade == null || !openCampaignDialogue(new FpsInteractionTarget(
                cell, INTERACTION_DUNGEON_UI, trade.label(), null, trade, null))) {
            showFpsHudFeedback(townText("face_merchant"));
            return false;
        }
        townTradeStartGold = balance;
        return true;
    }

    private void openTownDialogue(TownResident resident) {
        talkingResident = resident;
        surfaceShopOpen = false;
        radioShopOpen = true;
        setInventoryOpen(false);
        clearInputState();
        townServiceCursor = 0;
        innStoryOpen = false;
        innConfirmFinish = false;
        radioShopStatus = resident.isInnHost()
                ? TownResident.innText("quiet", TownServices.INN_REST_PRICE)
                : townServiceMenuOpen() ? TownServices.status(resident.role, townServiceCursor)
                : tavernMenuOpen() ? tavernStock() : resident.nextDialogue();
    }

    private boolean townServiceMenuOpen() {
        return talkingResident != null && talkingResident.role.isService();
    }

    private void useTownService(int action) {
        if (!townServiceMenuOpen() || bridge == null || Dungeon.hero == null) return;
        if (talkingResident.isInnHost()) {
            useInnService(action);
            return;
        }
        TownResident.Role role = talkingResident.role;
        if (role == TownResident.Role.QUARTERMASTER && action == 0) {
            townServiceCursor++;
            radioShopStatus = TownServices.status(role, townServiceCursor);
            return;
        }
        String result = TownServices.perform(role, action, townServiceCursor, amount -> {
            int healed = bridge.healPlayer(amount);
            Dungeon.hero.HP = Math.max(0, Math.min(Dungeon.hero.HT,
                    (int)bridge.state()[RustFpsBridge.PLAYER_HP]));
            return healed;
        });
        if (role == TownResident.Role.QUARTERMASTER) townServiceCursor = 0;
        radioShopStatus = result + "\n" + TownServices.status(role, townServiceCursor);
    }

    private String innOption(int action) {
        if (innConfirmFinish) return TownResident.innText(action == 0 ? "stay" : "finish");
        if (innStoryOpen) {
            if (action == 1) return talkingResident.innCanFinish()
                    ? TownResident.innText("finish") : "";
            return TownResident.innText(talkingResident.innCanOfferRose() ? "offer"
                    : talkingResident.innCanReplayReunion() ? "replay" : "back");
        }
        if (action == 0) return TownResident.innText("rent", TownServices.INN_REST_PRICE);
        return talkingResident.innCanDiscussRose() ? TownResident.innText("story") : "";
    }

    private void refreshInnPosition() {
        Hero hero = Dungeon.hero;
        float x = hero.pos % activeLevelSnapshot.width + 0.5f;
        float y = hero.pos / activeLevelSnapshot.width + 0.5f;
        syncCampaignChangesToRust(x, y);
        lastCampaignWorldX = bridge.state()[RustFpsBridge.PLAYER_X];
        lastCampaignWorldY = bridge.state()[RustFpsBridge.PLAYER_Y];
        campaignPositionInitialized = true;
    }

    private void useInnService(int action) {
        if (activeLevelSnapshot == null || !activeLevelSnapshot.isCurrentFloor()) return;
        if (innConfirmFinish) {
            if (action == 0) {
                innConfirmFinish = false;
                radioShopStatus = talkingResident.innStoryStatus();
            } else if (talkingResident.finishInnStory()) {
                // Save/rank only the explicit finish. The original SurfaceScene
                // performs the existing win flow after it has been created.
                syncCampaignStateBack();
                closeRadioShop();
            }
            return;
        }
        if (innStoryOpen) {
            if (action == 1 && talkingResident.innCanFinish()) {
                innConfirmFinish = true;
                radioShopStatus = TownResident.innText("finish_confirm");
            } else if (action == 0) {
                if (talkingResident.innCanOfferRose()) {
                    if (talkingResident.offerInnRose()) {
                        refreshInnPosition();
                        radioShopStatus = TownResident.innText("reunion_short");
                        playReunionVignette();
                    } else {
                        radioShopStatus = talkingResident.innStoryStatus();
                    }
                } else if (talkingResident.innCanReplayReunion()) {
                    playReunionVignette();
                } else {
                    innStoryOpen = false;
                    radioShopStatus = TownResident.innText("quiet", TownServices.INN_REST_PRICE);
                }
            }
            return;
        }
        if (action == 1) {
            if (talkingResident.innCanDiscussRose()) {
                innStoryOpen = true;
                radioShopStatus = talkingResident.innStoryStatus();
            }
            return;
        }
        int before = Dungeon.hero.pos;
        radioShopStatus = talkingResident.rentInnRoom(amount -> {
            int healed = bridge.healPlayer(amount);
            Dungeon.hero.HP = Math.max(0, Math.min(Dungeon.hero.HT,
                    (int)bridge.state()[RustFpsBridge.PLAYER_HP]));
            return healed;
        });
        if (Dungeon.hero.pos != before) {
            refreshInnPosition();
            closeRadioShop();
            showFpsHudFeedback(TownResident.innText("morning"));
        }
    }

    private void playReunionVignette() {
        if (reunionVignette != null) return;
        clearInputState();
        hideOverlayLabels();
        positionInteractionLabel(null);
        reunionVignette = new WndRoseVignette(() -> {
            reunionVignette = null;
            clearInputState();
            if (bridge != null) bridge.resetClock();
        });
        addToFront(reunionVignette);
    }

    private boolean tavernMenuOpen() {
        return talkingResident != null && talkingResident.role == TownResident.Role.BARKEEP;
    }

    private String tavernStock() {
        return townText("drinks", TavernBottle.stored(1), TavernBottle.stored(2));
    }

    private void buyTavernDrink(int strength) {
        if (!tavernMenuOpen() || !(Dungeon.level instanceof SurfaceTownLevel)
                || ((SurfaceTownLevel)Dungeon.level).residentAt(talkingResident.pos) != talkingResident
                || Dungeon.hero == null || !Dungeon.hero.isAlive() || bridge == null) return;
        if (TownResident.purchaseTavernDrink(strength)) {
            refreshTacticalItems();
            radioShopStatus = tavernStock();
        } else {
            int price = TownResident.tavernPrice(strength);
            radioShopStatus = Dungeon.gold < price ? townText("gold_required", price) : townText("pack_full");
        }
    }

    private void useTavernBottle(TavernBottle bottle) {
        if (!live || redMoon || Dungeon.hero == null || bridge == null || rejectSleepingAction()) return;
        if (bottle.quantity() == 0 || !isCampaignItemOwned(bottle)) {
            showFpsHudFeedback(townText("no_bottles"));
        } else if (Dungeon.hero.startTavernDrink(bottle)) {
            bridge.setTavernImpairment(Dungeon.hero.tavernStrength());
            Item.updateQuickslot();
            refreshTacticalItems();
            if (inventoryOpen) setInventoryOpen(false);
            showFpsHudFeedback(townText(bottle.strength == 1 ? "ale_used" : "wolf_used"));
        } else {
            showFpsHudFeedback(townText("active", Dungeon.hero.tavernSeconds()));
        }
    }

    private int ammoPrice() { return surfaceShopOpen ? 15 : 25; }
    private int medkitPrice() { return surfaceShopOpen ? RadioMedkit.TOWN_PRICE : RadioMedkit.RADIO_PRICE; }

    private void buyRadioAmmo() {
        if (bridge == null || Dungeon.hero == null) {
            radioShopStatus = "NO RUST SESSION";
            return;
        }
        final int price = ammoPrice();
        if (Dungeon.gold < price) {
            radioShopStatus = townText("gold_required", price);
            return;
        }
        int added = bridge.addReserveAmmo(30);
        if (added <= 0) {
            radioShopStatus = townText("reserve_full");
            return;
        }
        Dungeon.gold -= price;
        radioShopStatus = townText("ammo_received", added);
    }

    private void buyRadioMedkit() {
        if (Dungeon.hero == null) {
            radioShopStatus = "NO OPERATOR INVENTORY";
            return;
        }
        final int price = medkitPrice();
        if (Dungeon.gold < price) {
            radioShopStatus = townText("gold_required", price);
            return;
        }
        RadioMedkit medkit = new RadioMedkit();
        if (!medkit.collect(Dungeon.hero.belongings.backpack)) {
            radioShopStatus = townText("pack_full");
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
        radioShopStatus = townText("medkit_received", price);
    }

    private void closeRadioShop() {
        hideOverlayLabels();
        jukeboxPanelCell = -1;
        jukeboxNotice = "";
        leaveDarts();
        radioShopOpen = false;
        surfaceShopOpen = false;
        talkingResident = null;
        setInventoryOpen(false);
        if (frameLayer != null) {
            frameLayer.stopRadioStatic();
        }
    }

    public static void enterRedMoonFromLab() {
        pendingLevelSnapshot = null;
        fpsLandingLevel = null;
        launchNewRunOnFirstFloor = false;
        launchFpsAfterGeneratedFloor = false;
        pendingRedMoon = true;
        ShatteredPixelDungeon.switchNoFade(RustFpsScene.class);
    }

    public static boolean enterFromCurrentLevel() {
        pendingRedMoon = false;
        fpsLandingLevel = null;
        launchNewRunOnFirstFloor = false;
        launchFpsAfterGeneratedFloor = false;
        pendingLevelSnapshot = null;
        try {
            pendingLevelSnapshot = FpsLevelSnapshot.captureCurrentFloor();
        } catch (IllegalStateException error) {
            // Keep the original save intact on a rejected snapshot.
            com.watabou.utils.RuntimeDiagnostics.mark("FPS entry rejected: " + error.getMessage());
            ShatteredPixelDungeon.reportException(error);
            return false;
        }
        ShatteredPixelDungeon.switchNoFade(RustFpsScene.class);
        return true;
    }

    private void restoreAlchemyPause(AlchemyPause paused) {
        activeLevelSnapshot = paused.floor;
        bridge = paused.bridge;
        clearedShelves.or(paused.clearedShelves);
        lastCleared = paused.lastCleared;
        confirmedKills = paused.kills;
        bossTickSeconds = paused.bossTickSeconds;
        kingActionTicks = paused.kingActionTicks;
        yogActionTicks = paused.yogActionTicks;
        bridge.resetClock();
        float[] state = bridge.state();
        // Recipes may leave output on the floor when inventory is full.
        syncCampaignChangesToRust(state[RustFpsBridge.PLAYER_X],
                state[RustFpsBridge.PLAYER_Y]);
    }

    @Override
    public void create() {
        com.watabou.utils.RuntimeDiagnostics.mark("RustFpsScene.create: begin");
        touchLeanEnabled = SPDSettings.wolfTouchLean();
        touchSensitivity = SPDSettings.wolfLook() / 100f;
        // Release cached classic GPU textures before building the FPS HUD/world.
        // Asset wrappers survive and any needed texture uploads on first bind.
        com.watabou.gltextures.TextureCache.evictFileTextures();
        super.create();
        // No need to keep decoded copies of classic assets during FPS rendering.
        com.watabou.gltextures.TextureCache.trimFilePixels();
        com.watabou.utils.RuntimeDiagnostics.mark("RustFpsScene.create: after super.create");

        // Combat FPS retains its world-only audio. In town, the speaker
        // provides the same local music source as its 2D scene.
        previousMusicEnabled = Music.INSTANCE.isEnabled();
        musicStateCaptured = true;
        Music.INSTANCE.end();
        Music.INSTANCE.enable(false);

        com.watabou.utils.RuntimeDiagnostics.mark("RustFpsScene.create: Rust game mode transition");
        if (RustGameModeBridge.currentMode() != RustGameModeBridge.MODE_FPS
                && !RustGameModeBridge.enterFpsMode()) {
            throw new IllegalStateException("Rust refused the FPS mode transition");
        }

        redMoon = pendingRedMoon;
        pendingRedMoon = false;
        live = !redMoon && SPDSettings.wolfLive();
        if (live) {
            String counter = townText("counter");
            parryLabels = new String[] { townText("parry"), townText("now"),
                    townText("perfect"), counter, counter, townText("cooldown") };
        }
        bladeName = townText("blade_name");
        katanaName = townText("katana_name");
        katanaCut = townText("katana_cut");
        katanaThrust = townText("katana_thrust");
        bladeSweep = townText("blade_sweep");
        bladeHeavy = townText("blade_heavy");
        klykiChain = townText("klyki_chain");
        klykiCut = townText("klyki_cut");
        klykiTwin = townText("klyki_twin");
        klykiMoon = townText("klyki_moon");
        bladeParryLabels = new String[] { townText("parry"), townText("blade_raise"),
                townText("blade_guard"), townText("riposte"), townText("riposte"), townText("cooldown") };
        AlchemyPause paused = returningFromAlchemy;
        returningFromAlchemy = null;
        activeLevelSnapshot = pendingLevelSnapshot;
        pendingLevelSnapshot = null;
        com.watabou.utils.RuntimeDiagnostics.mark("RustFpsScene.create: constructing RustFpsBridge");
        clearedShelves.clear();
        lastCleared = 0;
        boolean resumedAlchemy = paused != null && paused.isCurrentFloor();
        if (resumedAlchemy) {
            restoreAlchemyPause(paused);
            wandRechargeActive = live && activeLevelSnapshot != null;
            artifactRechargeActive = live && activeLevelSnapshot != null;
        } else {
            if (paused != null) {
                paused.close();
                // The floor changed outside alchemy; never reuse its old handle.
                activeLevelSnapshot = FpsLevelSnapshot.captureCurrentFloor();
            }
            bridge = new RustFpsBridge(activeLevelSnapshot, redMoon,
                    activeLevelSnapshot != null && !redMoon && Dungeon.hero != null
                            && Dungeon.hero.heroClass == HeroClass.WOLF_OPERATOR);
            fieldHudStandard = FpsHudLayout.nativeOnFoot(false, RustFpsBridge.fieldHudLayout(false));
            fieldHudBlade = FpsHudLayout.nativeOnFoot(true, RustFpsBridge.fieldHudLayout(true));
            refreshClawHud();
            if (live && activeLevelSnapshot != null && Dungeon.hero != null && Dungeon.hero.fpsRealtimeStatus() != null
                    && !bridge.restoreRealtimeStatus(Dungeon.hero.fpsRealtimeStatus())) {
                Gdx.app.error("WolfStatus", "Rejected invalid realtime status snapshot");
                Dungeon.hero.fpsRealtimeStatus(null);
            }
            take2DCleansing();
            take2DMagicalSight();
            take2DBarkskin();
            take2DArcaneArmor();
            take2DAntiMagic();
            take2DIcyTouch();
            restoreCampaignChallenge();
            importCampaignBarrier();
            wandRechargeActive = live && activeLevelSnapshot != null;
            artifactRechargeActive = live && activeLevelSnapshot != null;
            if (artifactRechargeActive && activeLevelSnapshot.isCurrentFloor()) take2DArtifactRecharge();
            take2DPrism();
            restoreCampaignFractures();
        }
        findArcadeCabinet();
        if (activeLevelSnapshot != null && activeLevelSnapshot.isCurrentFloor()) {
            loadoutOwner = Dungeon.hero;
            mirroredCripple = bridge.state()[RustFpsBridge.STATUS_CRIPPLE_SECONDS];
            if (!resumedAlchemy && loadoutOwner != null) {
                bridge.bindOperator(loadoutOwner.heroClass.operatorId, loadoutOwner.fpsCampaignLoadout());
            }
            if (loadoutOwner != null) personalName = townText("steel_" + loadoutOwner.heroClass.operatorId);
            bridge.fieldTree(loadoutOwner, -1);
        }
        if (live && activeLevelSnapshot != null && activeLevelSnapshot.isCurrentFloor() && Dungeon.hero != null) {
            Hero owner = Dungeon.hero;
            int amount = bridge.throwAllowance(owner.hasThrowPack());
            if (amount > 0 && new F1().quantity(amount).collect(owner.belongings.backpack)) {
                owner.receivedThrowPack();
            }
            throwStack = defaultFieldThrow(owner);
            refreshTacticalItems();
        }
        if (liftPassenger != null) {
            if (liftPassenger == Dungeon.hero && live && Dungeon.branch == 0
                    && Dungeon.depth == liftDestination && activeLevelSnapshot != null
                    && activeLevelSnapshot.isCurrentFloor()) {
                inCabin = bridge.campaignLift(-1, -1, 0f) == 1;
            }
            liftPassenger = null;
        }
        if (!resumedAlchemy && live && activeLevelSnapshot != null && activeLevelSnapshot.isCurrentFloor()
                && Dungeon.level instanceof SurfaceTownLevel) {
            int saved = ((SurfaceTownLevel) Dungeon.level).fpsShelfMask();
            if (saved != 0) {
                int[] cells = new int[8];
                bridge.restoreShelves(saved, cells);
                for (int cell : cells) {
                    if (cell > 0 && cell < activeLevelSnapshot.solid.length) {
                        clearedShelves.set(cell);
                        lastCleared = cell;
                    }
                }
                applyShelfClearance();
            }
        }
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
        if (activeLevelSnapshot != null && Dungeon.level != null && Dungeon.level.heaps != null) {
            // No callbacks mutate the collection here. Reuse each heap's own
            // detached handle across inventory, alchemy and scene recreation.
            synchronized (Dungeon.level.heaps) {
                for (Heap heap : Dungeon.level.heaps.values()) {
                    if (heap != null) heap.useFpsSprite();
                }
            }
        }
        if (activeLevelSnapshot != null) {
            activeCampaignScene = this;
            lastCampaignWorldX = resumedAlchemy ? bridge.state()[RustFpsBridge.PLAYER_X] : activeLevelSnapshot.playerX;
            lastCampaignWorldY = resumedAlchemy ? bridge.state()[RustFpsBridge.PLAYER_Y] : activeLevelSnapshot.playerY;
            campaignPositionInitialized = true;
            if (Dungeon.level instanceof PrisonBossLevel || Dungeon.level instanceof CavesBossLevel
                    || activeLevelSnapshot.reservedGhostBoss != null
                    || FpsLevelSnapshot.usesDynamicBossRoster(Dungeon.level)
                    || activeLevelSnapshot.hasReservedEnemySlots()) {
                // Hide reserved actors and inactive pylons until the original encounter spawns/activates them.
                syncCampaignChangesToRust(lastCampaignWorldX, lastCampaignWorldY);
            }
            if (!resumedAlchemy) importCampaignDread();
            if (!resumedAlchemy && Dungeon.branch == 0 && Dungeon.depth > 0
                    && Dungeon.depth == Statistics.deepestFloor && !Statistics.amuletObtained
                    && Dungeon.hero.belongings.getItem(OperatorRadio.class) != null
                    && WatchArchive.signalAt(Dungeon.depth)) {
                showFpsHudFeedback(WatchArchive.text("signal"));
            }
        }

        com.watabou.utils.RuntimeDiagnostics.mark("RustFpsScene.create: constructing GPU frame layer");
        frameLayer = new FpsFrameLayer();
        com.watabou.utils.RuntimeDiagnostics.mark("RustFpsScene.create: GPU frame layer ready");
        frameLayer.camera = Camera.main;
        addToBack(frameLayer);

        if (activeLevelSnapshot != null && Dungeon.level instanceof SurfaceTownLevel) {
            TownJukebox source = ((SurfaceTownLevel) Dungeon.level).jukebox();
            if (source.cell() >= 0) townJukebox = source;
        }

        // The default LibGDX BitmapFont is ASCII-only. Use the project's
        // system font for localized interaction prompts.
        interactionLabel = PixelScene.renderTextBlock("", 4);
        interactionLabel.hardlight(0xE1EAE4);
        interactionLabel.camera = Camera.main;
        interactionLabel.align(RenderedTextBlock.CENTER_ALIGN);
        interactionBounds = null;
        add(interactionLabel);
        weaponReadout = PixelScene.renderTextBlock("", 6);
        weaponReadout.camera = Camera.main;
        weaponReadout.hardlight(0x95F5D6);
        weaponReadout.visible = false;
        add(weaponReadout);
        for (int i = 0; i < overlayLabels.length; i++) {
            RenderedTextBlock label = PixelScene.renderTextBlock("", 5);
            label.camera = Camera.main;
            label.hardlight(i == 1 ? 0xAED9D5 : 0xE1EAE4);
            label.align(RenderedTextBlock.CENTER_ALIGN);
            label.visible = false;
            overlayLabels[i] = label;
            add(label);
        }

        for (int i = 0; i < bladeLabels.length; i++) {
            RenderedTextBlock label = PixelScene.renderTextBlock("", 8);
            label.camera = Camera.main;
            label.visible = false;
            label.hardlight(0xE1FFF9);
            bladeLabels[i] = label;
            add(label);
        }
        for (int i = 0; i < packLabels.length; i++) {
            RenderedTextBlock label = PixelScene.renderTextBlock("", 5);
            label.camera = Camera.main;
            label.hardlight(0xE1EAE4);
            label.visible = false;
            label.align(RenderedTextBlock.LEFT_ALIGN);
            packLabels[i] = label;
            add(label);
        }

        alphaCreditVisible = AlphaTestCredit.visibleInBuild();
        if (alphaCreditVisible) {
            FpsHudLayout.Rect credit = FpsHudLayout.ALPHA_CREDIT;
            add(AlphaTestCredit.create(uiCamera, credit.x(uiCamera.width),
                    credit.top * uiCamera.height, credit.w(uiCamera.width), credit.h(uiCamera.height)));
        }

        if (bridge.moonBossFrame() != null) {
            moonHud = new RedMoonHud();
            moonHud.visible = false;
            add(moonHud);
        } else if (activeLevelSnapshot != null && activeLevelSnapshot.isCurrentFloor()) {
            bossIntro = FpsBossIntro.create(bridge, Dungeon.level, redMoon);
            if (bossIntro != null) add(bossIntro);
        }

        touchInput = new FpsTouchInput();
        // InputHandler owns LibGDX's InputMultiplexer; insert FPS first so it
        // captures each complete touch sequence before inherited Noosa input.
        Game.inputHandler.addInputProcessor(touchInput);

        // The GLES3 world pass now draws the AK and attached wolf paws together
        // in camera space with their own foreground depth clear.
    }

    private void clearInputState() {
        moveForward = 0.0f;
        moveRight = 0.0f;
        lookDeltaX = 0.0f;
        lookDeltaY = 0.0f;
        carTouchPedal = carTouchSteer = 0;
        carShownPedal = carShownSteer = 0f;
        carShownBrake = false;
        fireInput.clear();
        sightToggle = false;
        reloadPressed = false;
        jumpPressed = false;
        pendingFieldThrow = null;
        resetShelvesPressed = false;
        parryPressed = false;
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
        copyCampaignLoadout();
        score.pause();
        if (townJukebox != null) townJukebox.pause();
        clearInputState();
        if (drivingSurfaceCar) stopSurfaceDrive(false);
        super.onPause();
    }

    @Override
    public void onResume() {
        clearInputState();
        if (bridge != null && runtimeFailure == null) refreshClawHud();
        // A tap can still be queued in Rust if pause followed a zero-tick frame.
        if (bridge != null && runtimeFailure == null) bridge.resetClock();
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
    private int quickSlotAt(int screenX, int screenY, float width, float height) {
        return redMoon ? -1 : FpsHudLayout.quickSlotAt(screenX, screenY, width, height, QuickSlot.SIZE, controls().quickStrip);
    }

    private void openTraining() {
        if (campaignDialogue || Game.switchingScene() || loadoutOwner != Dungeon.hero) return;
        int[] data = bridge.fieldTree(loadoutOwner, -1);
        if (data == null) return;
        setInventoryOpen(false);
        clearInputState();
        positionInteractionLabel(null);
        campaignDialogue = campaignDialogueReady = true;
        campaignDialogueQuietFrame = false;
        showCampaignWindow(new OperatorTreeWindow(bridge, loadoutOwner, data));
    }

    private void setInventoryOpen(boolean open) {
        if (open && (redMoon || bridge != null && bridge.moonCinematic())) return;
        tacticalWheelOpen = false;
        inventoryOpen = open;
        assigningQuickSlotItem = null;
        if (open) {
            backpackView = Dungeon.hero != null && Dungeon.hero.belongings != null
                    ? Dungeon.hero.belongings.backpack : null;
            backpackBagStack.clear();
            selectedBackpackReference = null;
            backpackScrollOffset = 0;
            backpackStatus = packText("select");
            backpackFloorKeys = 0;
            if (backpackView != null && activeLevelSnapshot != null && Dungeon.branch == 0) {
                for (Notes.Record record : Notes.getRecords(Dungeon.depth)) {
                    if (record instanceof Notes.KeyRecord) backpackFloorKeys += record.quantity();
                }
            }
        } else {
            backpackBagStack.clear();
            backpackView = null;
            selectedBackpackReference = null;
            if (tacticalScrollToken == 0 && tacticalScrollSource != null) {
                clearTacticalScroll();
            }
        }
        clearInputState();
    }

    // FPS-only reserved wheel position; never changes the six saved 2D slots.
    private static final int FIELD_THROW_SLOT = 7;
    private final Item[] tacticalItems = new Item[8];
    private final Item[] tacticalScratch = new Item[8];

    private static final int EXOTIC_PRISM = 5;
    private static final int EXOTIC_ENCHANTMENT = 9;
    private EnchantmentOffer pendingEnchantment;
    private static final int EXOTIC_ANTI_MAGIC = 7;
    private static final int EXOTIC_METAMORPHOSIS = 10;

    private static final int EXOTIC_DREAD = 8;
    private static final float DREAD_ESCAPED = -1024f;
    private final boolean[] mirroredDread = new boolean[RustFpsBridge.MAX_ENEMIES];
    private static final int EXOTIC_CHALLENGE = 11;

    private static int directExoticScrollCode(Item item) {
        if (item instanceof ScrollOfDread) return EXOTIC_DREAD;
        if (item instanceof ScrollOfPrismaticImage) {
            return EXOTIC_PRISM;
        }
        if (item instanceof ScrollOfDivination) return 1;
        if (item instanceof ScrollOfSirensSong) return 12;
        if (item instanceof ScrollOfForesight) return 2;
        if (item instanceof ScrollOfPsionicBlast) return 6;
        if (item instanceof ScrollOfAntiMagic) return EXOTIC_ANTI_MAGIC;
        if (item instanceof ScrollOfMetamorphosis) return EXOTIC_METAMORPHOSIS;
        if (item instanceof ScrollOfPassage) return EXOTIC_PASSAGE;
        if (item instanceof ScrollOfMysticalEnergy) return 4;
        if (item instanceof ScrollOfEnchantment) return EXOTIC_ENCHANTMENT;
        if (item instanceof ScrollOfChallenge) return EXOTIC_CHALLENGE;
        return 0;
    }

    private boolean isTacticalQuickItem(Item item) {
        return item != null && item.quantity() > 0
                && (!isFieldThrowable(item) || bridge == null || !bridge.moonSealed())
                && (!FpsExoticPotionCatalog.isExotic(item) || FpsExoticPotionCatalog.code(item) > 0)
                && (!(item instanceof ExoticScroll) || directExoticScrollCode(item) != 0)
                && (tacticalFamily(item) >= 0 || item instanceof TavernBottle || isFieldThrowable(item));
    }

    private Item tacticalItemAt(int slot) {
        return slot >= 0 && slot < tacticalItems.length ? tacticalItems[slot] : null;
    }

    // The campaign owns Item references. Cache only presentation membership;
    // Rust still owns gesture decisions and all consumption/effects.
    private void refreshTacticalItems() {
        if (!live || redMoon || Dungeon.hero == null || Dungeon.hero.belongings == null) return;
        Item selected = tacticalItemAt(tacticalQuickSelection);
        java.util.Arrays.fill(tacticalScratch, null);
        for (int i = 0; i < Math.min(QuickSlot.SIZE, FIELD_THROW_SLOT); i++) {
            Item item = Dungeon.quickslot.getItem(i);
            if (isTacticalQuickItem(item) && isCampaignItemOwned(item)) tacticalScratch[i] = item;
        }
        if (isTacticalQuickItem(throwStack)
                && FpsWheelInventory.indexOf(tacticalScratch, throwStack) < 0
                && isCampaignItemOwned(throwStack)) tacticalScratch[FIELD_THROW_SLOT] = throwStack;
        // Give the two original owned drinks idle sectors ahead of auto-filled items.
        // Never replace explicit quickslots or the reserved grenade sector.
        for (Item item : tacticalItems) {
            if (item instanceof TavernBottle && isTacticalQuickItem(item) && isCampaignItemOwned(item)) {
                FpsWheelInventory.retain(tacticalScratch, FpsWheelInventory.indexOf(tacticalItems, item), item);
            }
        }
        for (Item item : Dungeon.hero.belongings.backpack) {
            if (item instanceof TavernBottle && isTacticalQuickItem(item)
                    && !FpsWheelInventory.offer(tacticalScratch, item)) break;
        }
        // Keep unassigned items stable when a pickup changes the backpack order.
        for (int i = 0; i < tacticalItems.length; i++) {
            Item item = tacticalItems[i];
            if (isTacticalQuickItem(item) && !(item instanceof F1) && isCampaignItemOwned(item)) {
                FpsWheelInventory.retain(tacticalScratch, i, item);
            }
        }
        for (Item item : Dungeon.hero.belongings.backpack) {
            if ((tacticalFamily(item) >= 0 || item instanceof Bomb) && isTacticalQuickItem(item)) {
                if (!FpsWheelInventory.offer(tacticalScratch, item)) break;
            }
        }
        if (FpsWheelInventory.same(tacticalItems, tacticalScratch)) return;
        System.arraycopy(tacticalScratch, 0, tacticalItems, 0, tacticalItems.length);
        tacticalQuickSelection = FpsWheelInventory.indexOf(tacticalItems, selected);
        // A pickup must never move a wheel target underneath a held finger.
        if (touchInput != null) touchInput.closeTacticalWheel();
        else tacticalWheelOpen = false;
    }

    private int tacticalQuickMask() {
        if (redMoon || !live || Dungeon.hero == null) return 0;
        int mask = 0;
        for (int i = 0; i < 8; i++) {
            if (isTacticalQuickItem(tacticalItemAt(i))) mask |= 1 << i;
        }
        return mask;
    }

    private Item selectedTacticalQuickItem() {
        return selectedTacticalQuickItem(tacticalQuickMask());
    }

    private Item selectedTacticalQuickItem(int mask) {
        if (mask == 0) return null;
        int selected = tacticalQuickSelection;
        if (selected < 0 || selected >= 8 || (mask & (1 << selected)) == 0) {
            selected = Integer.numberOfTrailingZeros(mask);
        }
        return tacticalItemAt(selected);
    }

    private boolean playerAsleep() {
        return bridge != null && (bridge.state()[RustFpsBridge.LULLABY_SLEEP_SECONDS] > 0f
                || bridge.state()[RustFpsBridge.POTION_PARALYSIS_SECONDS] > 0f);
    }

    private boolean rejectSleepingAction() {
        if (!playerAsleep()) return false;
        showFpsHudFeedback(bridge.state()[RustFpsBridge.POTION_PARALYSIS_SECONDS] > 0f
                ? "PARALYZED" : "ASLEEP");
        return true;
    }

    private boolean tacticalInputAvailable() {
        return !dartsEquipped && !playerAsleep() && !campaignDialogue && !ascensionPromptOpen() && !inventoryOpen
                && !radioShopOpen && !devConsoleOpen && !inCabin && !drivingSurfaceCar
                && !chasmFalling() && bridge != null && !bridge.moonCinematic() && tacticalQuickMask() != 0
                && bridge.state()[RustFpsBridge.PLAYER_ALIVE] > 0.5f;
    }

    private int tacticalWheelChoiceAt(int screenX, int screenY) {
        float width = Math.max(1f, Gdx.graphics.getWidth());
        float height = Math.max(1f, Gdx.graphics.getHeight());
        FpsHudLayout.Wheel wheel = itemWheel();
        return RustFpsBridge.tacticalWheelChoice(tacticalQuickMask(),
                wheel.dx(screenX, width), wheel.dy(screenY, height));
    }

    private void resolveTacticalGesture(float seconds, float dx, float dy) {
        int decision = RustFpsBridge.tacticalGesture(seconds, dx, dy,
                tacticalQuickMask(), tacticalQuickSelection);
        if (decision == -2) {
            tacticalWheelOpen = true;
        } else if (decision == -3) {
            Item item = selectedTacticalQuickItem();
            if (isFieldThrowable(item)) requestFieldThrow(item);
            else requestPotionThrow(item);
        } else if (decision >= 8 && decision < 16) {
            tacticalQuickSelection = decision - 8;
            Item item = tacticalItemAt(tacticalQuickSelection);
            if (isFieldThrowable(item)) requestFieldThrow(item);
            else if (item != null) useTacticalItem(item);
        } else if (decision >= 0 && decision < 8) {
            tacticalQuickSelection = decision;
        }
    }

    // DEV is opt-in from LAB; the profiler is independent.
    private boolean devAvailable() {
        return SPDSettings.wolfDevConsole() && live && !redMoon && Dungeon.hero != null
                && Dungeon.hero.isAlive() && (bridge == null || !bridge.moonSealed())
                && tacticalScrollToken == 0 && tacticalScrollSource == null;
    }

    private boolean dzekInspectionOpen() {
        return bridge != null && bridge.dzekInspectorFrame() != null;
    }

    private boolean dzekFlying() {
        float[] frame = bridge == null ? null : bridge.dzekInspectorFrame();
        return frame != null && frame[RustFpsBridge.DZEK_INSPECTOR_FLIGHT] > .5f;
    }

    private boolean dzekInspectionAvailable() {
        return devAvailable() && bridge != null && bridge.canInspectOperator()
                && hasValidFpsFrame && !campaignDialogue && !inCabin && !drivingSurfaceCar
                && !chasmFalling() && bridge.state()[RustFpsBridge.PLAYER_GROUNDED] > .5f;
    }

    private void openDzekInspection() {
        if (dzekInspectionAvailable() && bridge.dzekInspect(0, 0f, 0f)) {
            bridge.dzekInspect(4, 0f, 0f);
            devConsoleOpen = false;
            clearInputState();
        } else {
            devFeedback = "INSPECTION REQUIRES SOLID GROUND";
        }
    }

    private void closeDzekInspection() {
        if (bridge != null) bridge.dzekInspect(-1, 0f, 0f);
        clearInputState();
    }

    private Class<?>[] devItems() {
        return (devFamily == 0 ? Generator.Category.POTION : Generator.Category.SCROLL).classes;
    }

    private String devItemLabel(int code) {
        return devItems()[code].getSimpleName().replace("PotionOf", "").replace("ScrollOf", "")
                .replaceAll("([a-z])([A-Z])", "$1 $2");
    }

    private void grantDevItem(int code) {
        if (devPreview) {
            int[] mapping = Scroll.fpsMapping();
            if (code >= 0 && code < 12 && mapping.length == 13
                    && bridge.devPreview(devAvailable(), mapping[code], code % 5)) {
                toggleDevConsole();
                showFpsHudFeedback("SCROLL FX PREVIEW / NO ITEM SPENT");
            } else {
                devFeedback = "PREVIEW NEEDS A READY UNSKINNED WEAPON";
            }
            return;
        }
        int count = RustFpsBridge.devGrant(devAvailable(), Dungeon.hero != null
                && Dungeon.hero.isAlive(), devFamily, code, 3);
        if (count <= 0 || code >= devItems().length) return;
        Item item = (Item) Reflection.newInstance(devItems()[code]);
        if (item == null) {
            devFeedback = "ITEM UNAVAILABLE";
            return;
        }
        item.quantity(count);
        if (item.collect(Dungeon.hero.belongings.backpack)) {
            devFeedback = "+3 " + devItemLabel(code) + " / ADDED TO PACK";
            syncCampaignWorldAfterInventoryMutation();
        } else {
            devFeedback = "PACK FULL / NO ITEM ADDED";
        }
    }

    private void toggleDevConsole() {
        if (devConsoleOpen) {
            devConsoleOpen = false;
        } else if (devAvailable() && !radioShopOpen && !inventoryOpen
                && !inCabin && !drivingSurfaceCar && !chasmFalling()) {
            devConsoleOpen = true;
            devFeedback = devPreview ? "SELECT SCROLL TO PREVIEW FX / NO ITEMS SPENT"
                    : "TAP ITEM TO ADD 3 TO PACK";
        }
        clearInputState();
    }

    private static int tacticalFamily(Item item) {
        return item instanceof Potion ? 0 : item instanceof Scroll ? 1 : -1;
    }

    private static int tacticalAppearance(Item item) {
        if (item instanceof Potion) return ((Potion)item).fpsAppearance();
        if (item instanceof Scroll) return ((Scroll)item).fpsAppearance();
        return -1;
    }

    private void revealTacticalItem(Item item) {
        if (item instanceof Potion) ((Potion)item).setKnown();
        else if (item instanceof Scroll) ((Scroll)item).setKnown();
    }

    private void debitTacticalItem(Item item) {
        if (item.quantity() > 1) item.quantity(item.quantity() - 1);
        else item.detach(Dungeon.hero.belongings.backpack);
        Item.updateQuickslot();
        refreshTacticalItems();
    }

    private boolean waterskinStillOwned(Waterskin source) {
        return source != null && canTransferCampaignDefense()
                && source.hasWater() && isCampaignItemOwned(source);
    }

    private boolean startWaterskin(Waterskin source) {
        if (!waterskinStillOwned(source)) {
            showFpsHudFeedback(source.hasWater() ? "WATERSKIN UNAVAILABLE"
                    : Messages.get(Waterskin.class, "empty"));
        } else if (reservedWaterskin != null || tacticalScrollToken != 0 || dartsEquipped
                || bridge.waterskin(1) != 1) {
            showFpsHudFeedback("WATERSKIN UNAVAILABLE");
        } else {
            reservedWaterskin = source;
            if (inventoryOpen) setInventoryOpen(false);
        }
        return true;
    }

    private void finishWaterskin(boolean leaving) {
        Waterskin source = reservedWaterskin;
        if (source == null || bridge == null) return;
        int status = bridge.waterskin(0);
        boolean owned = waterskinStillOwned(source);
        if (status == 0 && !leaving && owned) return;
        // Acknowledge before any campaign callback so a scene teardown cannot
        // apply the same contact twice. The drinking hand still lowers in Rust.
        reservedWaterskin = null;
        bridge.waterskin(2);
        float[] state = bridge.state();
        if (status != 1 || !owned || state[RustFpsBridge.PLAYER_ALIVE] < .5f) return;
        Hero hero = Dungeon.hero;
        hero.HP = Math.min(hero.HT, Math.round(state[RustFpsBridge.PLAYER_HP]));
        mirrorBarrierToCampaign();
        if (source.consumeForFps(hero)) {
            bridge.syncPotionVitals(hero.HP, hero.HT);
            importCampaignBarrier();
            com.watabou.noosa.audio.Sample.INSTANCE.play(Assets.Sounds.DRINK);
        }
    }

    /** UI only forwards the owned item and saved appearance; Rust resolves the contact. */
    private boolean useTacticalItem(Item item) {
        if (item instanceof TavernBottle && tacticalScrollSource == null) {
            useTavernBottle((TavernBottle)item);
            return true;
        }
        if (item instanceof Waterskin && tacticalScrollSource == null)
            return startWaterskin((Waterskin)item);
        if (tacticalFamily(item) < 0 && tacticalScrollSource == null) return false;
        if (!live || bridge == null || Dungeon.hero == null || !Dungeon.hero.isAlive()) return true;
        if (tacticalScrollToken != 0) {
            showFpsHudFeedback("SCROLL CAST IN PROGRESS");
            return true;
        }
        if (FpsExoticPotionCatalog.code(tacticalScrollSource) == FpsExoticPotionCatalog.MASTERY) {
            return selectMasteryTarget(item);
        }
        if (tacticalScrollSource != null) {
            Scroll source = (Scroll)tacticalScrollSource;
            if (item == source || item == null) {
                clearTacticalScroll();
                showFpsHudFeedback("SCROLL CANCELED");
                return true;
            }
            if (!isCampaignItemOwned(source) || !source.canReadForFps(Dungeon.hero)
                    || !isCampaignItemOwned(item) || source.quantity() <= 0 || item.quantity() <= 0) {
                clearTacticalScroll();
                showFpsHudFeedback("SCROLL TARGET UNAVAILABLE");
                return true;
            }
            if (!FpsScrollCampaignEffects.accepts(Dungeon.hero, source, item, hasCampaignDegrade())) {
                backpackStatus = "CHOOSE A DIFFERENT ITEM";
                showFpsHudFeedback(backpackStatus);
                return true;
            }
            long token = bridge.beginCampaignTargetScroll(Potion.fpsMapping(), Scroll.fpsMapping(),
                    source.fpsAppearance(), source.quantity());
            if (token <= 0) {
                clearTacticalScroll();
                showFpsHudFeedback("SCROLL ACTION UNAVAILABLE");
                return true;
            }
            tacticalScrollToken = token;
            tacticalScrollTarget = item;
            tacticalScrollQuantity = source.quantity();
            if (inventoryOpen) setInventoryOpen(false);
            showFpsHudFeedback("READING SCROLL");
            return true;
        }
        int exoticCode = FpsExoticPotionCatalog.code(item);
        if (FpsExoticPotionCatalog.isExotic(item) && exoticCode <= 0) {
            showFpsHudFeedback("CRAFTED OR EXOTIC DRINK NOT SUPPORTED IN 3D");
            return true;
        }
        int exoticScrollCode = directExoticScrollCode(item);
        if (item instanceof ExoticScroll && exoticScrollCode == 0) {
            showFpsHudFeedback("EXOTIC SCROLL NOT SUPPORTED IN 3D");
            return true;
        }
        int appearance = exoticScrollCode != 0
                ? ((ExoticScroll)item).fpsExoticScrollVisualLabel()
                : exoticCode > 0 ? FpsExoticPotionCatalog.visualLabel(item) : tacticalAppearance(item);
        if (!isCampaignItemOwned(item) || item.quantity() <= 0 || appearance < 0) {
            showFpsHudFeedback("ITEM UNAVAILABLE");
            return true;
        }
        if (exoticCode == FpsExoticPotionCatalog.MASTERY) {
            tacticalScrollSource = item;
            if (!inventoryOpen) setInventoryOpen(true);
            backpackStatus = packText("gear_target");
            showFpsHudFeedback(backpackStatus);
            return true;
        }
        if (exoticCode == FpsExoticPotionCatalog.DIVINE_INSPIRATION) {
            return openDivineInspiration((PotionOfDivineInspiration)item, appearance);
        }
        if (item instanceof Scroll) {
            Scroll source = (Scroll)item;
            if (!source.canReadForFps(Dungeon.hero)) {
                showFpsHudFeedback("CANNOT READ SCROLL");
                return true;
            }
            if (exoticScrollCode == EXOTIC_PRISM && !prismCampaignCompatible()) {
                showFpsHudFeedback("EXISTING PRISMATIC GUARD / SCROLL RETAINED");
                return true;
            }
            if (exoticScrollCode == EXOTIC_ENCHANTMENT) {
                return openEnchantmentPicker((ScrollOfEnchantment)source, appearance);
            }
            if (exoticScrollCode == EXOTIC_METAMORPHOSIS) {
                return openMetamorphosis((ScrollOfMetamorphosis)source, appearance);
            }
            if (exoticScrollCode != 0) {
                int sirenSlot = exoticScrollCode == 12 ? bridge.sirenTarget() : -1;
                Mob sirenTarget = sirenMobAt(sirenSlot);
                if (exoticScrollCode == 12 && sirenTarget == null) {
                    showFpsHudFeedback("AIM AT AN ENEMY / SCROLL RETAINED");
                    return true;
                }
                float[] psionicResistance = source instanceof ScrollOfPsionicBlast
                        && activeLevelSnapshot != null && activeLevelSnapshot.isCurrentFloor()
                        ? activeLevelSnapshot.capturePsionicResistance() : null;
                long token = bridge.reserveExoticScroll(
                        exoticScrollCode, appearance, source.quantity(), psionicResistance);
                if (token > 0) {
                    tacticalSirenSlot = sirenSlot;
                    tacticalSirenTarget = sirenTarget;
                    tacticalScrollSource = source;
                    tacticalScrollToken = token;
                    tacticalScrollQuantity = source.quantity();
                    if (inventoryOpen) setInventoryOpen(false);
                    showFpsHudFeedback("READING SCROLL");
                } else {
                    showFpsHudFeedback("SCROLL ACTION UNAVAILABLE");
                }
                return true;
            }
            if (source instanceof ScrollOfRemoveCurse) {
                var spirit = ScrollOfRemoveCurse
                        .adjacentSpirit(Dungeon.hero);
                if (spirit != null) {
                    long token = bridge.beginCampaignTargetScroll(Potion.fpsMapping(), Scroll.fpsMapping(),
                            source.fpsAppearance(), source.quantity());
                    if (token > 0) {
                        tacticalScrollSource = source;
                        tacticalSpiritTarget = spirit;
                        tacticalScrollToken = token;
                        tacticalScrollQuantity = source.quantity();
                        if (inventoryOpen) setInventoryOpen(false);
                        showFpsHudFeedback("READING SCROLL");
                        return true;
                    }
                }
            }
            long token = bridge.tacticalUse(Potion.fpsMapping(), Scroll.fpsMapping(), 1,
                    source.fpsAppearance(), source.quantity(), -1, -1, 0);
            if (token == -1) {
                tacticalScrollSource = source;
                if (!inventoryOpen) setInventoryOpen(true);
                backpackStatus = packText("target");
                showFpsHudFeedback(backpackStatus);
            } else if (token > 0) {
                tacticalScrollSource = source;
                tacticalScrollToken = token;
                tacticalScrollTarget = null;
                tacticalScrollQuantity = source.quantity();
                if (inventoryOpen) setInventoryOpen(false);
                showFpsHudFeedback("READING SCROLL");
            } else {
                showFpsHudFeedback("SCROLL ACTION UNAVAILABLE");
            }
            return true;
        }
        boolean noHealing = Dungeon.isChallenged(com.shatteredpixel.shatteredpixeldungeon.Challenges.NO_HEALING);
        long token;
        if (exoticCode == FpsExoticPotionCatalog.AQUATIC_REJUVENATION) {
            token = bridge.reserveAquaticElixir(item.quantity(), noHealing, Dungeon.hero.lvl);
        } else if (exoticCode == FpsExoticPotionCatalog.HONEYED_HEALING) {
            token = bridge.reserveHoneyedElixir(item.quantity(), noHealing, Dungeon.hero.lvl);
        } else if (exoticCode == FpsExoticPotionCatalog.EARTHEN_ARMOR) {
            token = bridge.reserveEarthenArmor(item.quantity(), appearance, Dungeon.hero.lvl);
        } else if (exoticCode > 0) {
            token = bridge.reserveExoticDrink(exoticCode, appearance, item.quantity());
        } else {
            token = bridge.beginTacticalDrink(Potion.fpsMapping(), Scroll.fpsMapping(),
                    appearance, item.quantity(), noHealing, Dungeon.hero.lvl);
        }
        if (token > 0) {
            tacticalScrollSource = item;
            tacticalScrollToken = token;
            tacticalScrollTarget = null;
            tacticalScrollQuantity = item.quantity();
            if (inventoryOpen) setInventoryOpen(false);
            showFpsHudFeedback("DRINKING POTION");
        } else {
            showFpsHudFeedback("POTION ACTION UNAVAILABLE");
        }
        return true;
    }

    private void clearTacticalScroll() {
        tacticalScrollToken = 0;
        tacticalScrollSource = null;
        tacticalScrollTarget = null;
        tacticalSirenTarget = null;
        tacticalSirenSlot = -1;
        tacticalSpiritTarget = null;
        tacticalScrollQuantity = 0;
        tacticalDivineTier = 0;
        pendingEnchantment = null;
        tacticalMetamorphosis = null;
    }

    private boolean canSelectMetamorphosis(Hero hero, ScrollOfMetamorphosis source, int quantity) {
        return hero != null && Dungeon.hero == hero && hero.isAlive() && bridge != null
                && activeCampaignScene == this && Game.scene() == this && !Game.switchingScene()
                && activeLevelSnapshot != null && activeLevelSnapshot.isCurrentFloor()
                && isCampaignItemOwned(source) && source.quantity() == quantity
                && source.canReadForFps(hero);
    }

    private boolean openMetamorphosis(ScrollOfMetamorphosis source, int appearance) {
        Hero hero = Dungeon.hero;
        int quantity = source.quantity();
        if (campaignDialogue || tacticalScrollToken != 0 || !canSelectMetamorphosis(hero, source, quantity)) {
            return true;
        }
        var tiers = new java.util.ArrayList<Integer>();
        var labels = new java.util.ArrayList<String>();
        for (int tier = 0; tier < Talent.MAX_TALENT_TIERS; tier++) {
            if (!FpsMetamorphosis.sources(hero, tier).isEmpty()) {
                tiers.add(tier);
                labels.add(Messages.titleCase(Messages.get(TalentsPane.class, "tier", tier + 1)));
            }
        }
        if (tiers.isEmpty()) return true;
        if (inventoryOpen) setInventoryOpen(false);
        clearInputState();
        positionInteractionLabel(null);
        campaignDialogue = campaignDialogueReady = true;
        campaignDialogueQuietFrame = false;
        String title = Messages.titleCase(source.name());
        showCampaignWindow(new WndOptions(title,
                Messages.get(ScrollOfMetamorphosis.class, "choose_desc"), labels.toArray(new String[0])) {
            @Override protected void onSelect(int index) {
                if (index < 0 || index >= tiers.size() || !canSelectMetamorphosis(hero, source, quantity)) return;
                int tier = tiers.get(index);
                var originals = FpsMetamorphosis.sources(hero, tier);
                showCampaignWindow(new WndOptions(title, Messages.get(ScrollOfMetamorphosis.class, "choose_desc"),
                        originals.stream().map(Talent::title).toArray(String[]::new)) {
                    @Override protected void onSelect(int original) {
                        if (original < 0 || original >= originals.size()
                                || !canSelectMetamorphosis(hero, source, quantity)) return;
                        Talent old = originals.get(original);
                        var choices = FpsMetamorphosis.choices(hero, tier, old);
                        if (choices.isEmpty()) return;
                        showCampaignWindow(new WndOptions(title,
                                Messages.get(ScrollOfMetamorphosis.class, "replace_desc"),
                                choices.stream().map(c -> c.to.title()).toArray(String[]::new)) {
                            @Override protected boolean hasInfo(int index) { return true; }
                            @Override protected void onInfo(int index) {
                                if (index >= 0 && index < choices.size()) {
                                    var choice = choices.get(index);
                                    showCampaignWindow(new WndOptions(choice.to.title(), choice.to.desc(true)));
                                }
                            }
                            @Override protected void onSelect(int replacement) {
                                if (replacement < 0 || replacement >= choices.size() || tacticalScrollToken != 0
                                        || !canSelectMetamorphosis(hero, source, quantity)) return;
                                var selected = choices.get(replacement);
                                if (!selected.current(hero)) return;
                                long token = bridge.reserveExoticScroll(EXOTIC_METAMORPHOSIS, appearance, quantity, null);
                                if (token <= 0) return;
                                tacticalScrollSource = source;
                                tacticalScrollQuantity = quantity;
                                tacticalMetamorphosis = selected;
                                tacticalScrollToken = token;
                            }
                        });
                    }
                });
            }
        });
        return true;
    }

    private static int divineBoostedTiers(Hero hero) {
        var tracker = hero.buff(PotionOfDivineInspiration.DivineInspirationTracker.class);
        int boosted = 0;
        if (tracker != null) {
            for (int i = 1; i <= 4; i++) {
                if (tracker.isBoosted(i)) boosted |= 1 << (i - 1);
            }
        }
        return boosted;
    }

    private boolean openDivineInspiration(PotionOfDivineInspiration item, int appearance) {
        if (campaignDialogue || Game.switchingScene() || activeLevelSnapshot == null
                || !activeLevelSnapshot.isCurrentFloor() || activeCampaignScene != this) return true;
        Hero hero = Dungeon.hero;
        int boosted = divineBoostedTiers(hero);
        if (boosted == 15) {
            showFpsHudFeedback(Messages.get(PotionOfDivineInspiration.class, "no_more_points"));
            return true;
        }
        int quantity = item.quantity();
        if (inventoryOpen) setInventoryOpen(false);
        clearInputState();
        positionInteractionLabel(null);
        campaignDialogue = true;
        campaignDialogueReady = true;
        campaignDialogueQuietFrame = false;
        String[] tiers = new String[4];
        for (int i = 0; i < tiers.length; i++) {
            tiers[i] = Messages.titleCase(Messages.get(TalentsPane.class, "tier", i + 1));
        }
        showCampaignWindow(new WndOptions(Messages.titleCase(item.name()),
                Messages.get(PotionOfDivineInspiration.class, "select_tier_fps"), tiers) {
            @Override protected boolean enabled(int index) {
                return (boosted & (1 << index)) == 0;
            }

            @Override protected void onSelect(int index) {
                if (index < 0 || index >= tiers.length || !enabled(index)
                        || Dungeon.hero != hero || !hero.isAlive() || Game.scene() != RustFpsScene.this
                        || Game.switchingScene() || !isCampaignItemOwned(item) || item.quantity() != quantity
                        || activeLevelSnapshot == null || !activeLevelSnapshot.isCurrentFloor()
                        || (divineBoostedTiers(hero) & (1 << index)) != 0 || tacticalScrollToken != 0) return;
                long token = bridge.reserveTargetedExoticDrink(
                        FpsExoticPotionCatalog.DIVINE_INSPIRATION, appearance, quantity);
                if (token <= 0) {
                    showFpsHudFeedback("POTION ACTION UNAVAILABLE");
                    return;
                }
                tacticalScrollSource = item;
                tacticalScrollToken = token;
                tacticalScrollQuantity = quantity;
                tacticalDivineTier = index + 1;
            }
        });
        return true;
    }

    private static final class EnchantmentOffer {
        final String name;
        final String description;
        final Runnable apply;
        final Object original;

        EnchantmentOffer(String name, String description, Runnable apply, Object original) {
            this.name = name;
            this.description = description;
            this.apply = apply;
            this.original = original;
        }
    }

    private static Object inscription(Item item) {
        if (item instanceof Weapon) return ((Weapon)item).enchantment;
        if (item instanceof Armor) return ((Armor)item).glyph;
        return null;
    }

    private boolean validEnchantmentSource(Hero owner, ScrollOfEnchantment source, int quantity) {
        return activeCampaignScene == this && Game.scene() == this && !Game.switchingScene()
                && Dungeon.hero == owner && owner.isAlive() && source.canReadForFps(owner)
                && activeLevelSnapshot != null && activeLevelSnapshot.isCurrentFloor()
                && isCampaignItemOwned(source) && source.quantity() == quantity;
    }

    private boolean openEnchantmentPicker(ScrollOfEnchantment source, int appearance) {
        Hero owner = Dungeon.hero;
        int quantity = source.quantity();
        if (campaignDialogue || !validEnchantmentSource(owner, source, quantity)) return true;
        if (inventoryOpen) setInventoryOpen(false);
        clearInputState();
        positionInteractionLabel(null);
        campaignDialogue = campaignDialogueReady = true;
        campaignDialogueQuietFrame = false;
        GameScene.selectItem(new WndBag.ItemSelector() {
            @Override public String textPrompt() {
                return Messages.get(ScrollOfEnchantment.class, "inv_title");
            }

            @Override public Class<? extends Bag> preferredBag() {
                return Belongings.Backpack.class;
            }

            @Override public boolean itemSelectable(Item item) {
                return ScrollOfEnchantment.enchantable(item);
            }

            @Override public void onSelect(Item target) {
                if (target == null || !validEnchantmentSource(owner, source, quantity)
                        || !isCampaignItemOwned(target) || !itemSelectable(target)) return;
                EnchantmentOffer[] offers = new EnchantmentOffer[3];
                boolean weaponTarget = target instanceof Weapon;
                Object original = inscription(target);
                if (weaponTarget) {
                    Weapon weapon = (Weapon)target;
                    Weapon.Enchantment[] choices = ScrollOfEnchantment.weaponOffers(weapon);
                    for (int i = 0; i < offers.length; i++) {
                        Weapon.Enchantment choice = choices[i];
                        offers[i] = new EnchantmentOffer(choice.name(), choice.desc(), () -> weapon.enchant(choice), original);
                    }
                } else {
                    Armor armor = (Armor)target;
                    Armor.Glyph[] choices = ScrollOfEnchantment.armorOffers(armor);
                    for (int i = 0; i < offers.length; i++) {
                        Armor.Glyph choice = choices[i];
                        offers[i] = new EnchantmentOffer(choice.name(), choice.desc(), () -> armor.inscribe(choice), original);
                    }
                }
                showCampaignWindow(new WndOptions(Messages.titleCase(source.name()),
                        Messages.get(ScrollOfEnchantment.class, weaponTarget ? "weapon" : "armor"),
                        offers[0].name, offers[1].name, offers[2].name,
                        Messages.get(ScrollOfEnchantment.class, "cancel")) {
                    @Override protected boolean hasInfo(int index) {
                        return index < offers.length;
                    }

                    @Override protected void onInfo(int index) {
                        EnchantmentOffer offer = offers[index];
                        showCampaignWindow(new WndTitledMessage(Icons.get(Icons.INFO),
                                Messages.titleCase(offer.name), offer.description));
                    }

                    @Override protected void onSelect(int index) {
                        if (index < 0 || index >= offers.length || tacticalScrollToken != 0
                                || !validEnchantmentSource(owner, source, quantity)
                                || !isCampaignItemOwned(target) || !ScrollOfEnchantment.enchantable(target)
                                || inscription(target) != original) return;
                        long token = bridge.reserveExoticScroll(EXOTIC_ENCHANTMENT, appearance, quantity, null);
                        if (token <= 0) {
                            showFpsHudFeedback("SCROLL ACTION UNAVAILABLE");
                            return;
                        }
                        tacticalScrollSource = source;
                        tacticalScrollToken = token;
                        tacticalScrollTarget = target;
                        tacticalScrollQuantity = quantity;
                        pendingEnchantment = offers[index];
                        showFpsHudFeedback("READING SCROLL");
                    }
                });
            }
        });
        return true;
    }

    private boolean selectMasteryTarget(Item target) {
        Item source = tacticalScrollSource;
        if (target == source || target == null || !isCampaignItemOwned(source) || source.quantity() <= 0) {
            clearTacticalScroll();
            showFpsHudFeedback("MASTERY CANCELED / POTION RETAINED");
            return true;
        }
        if (!isCampaignItemOwned(target) || !FpsExoticPotionCatalog.acceptsMastery(target)) {
            backpackStatus = "MASTERY REQUIRES AN UNMASTERED WEAPON OR ARMOR";
            showFpsHudFeedback(backpackStatus);
            return true;
        }
        long token = bridge.reserveTargetedExoticDrink(FpsExoticPotionCatalog.MASTERY,
                FpsExoticPotionCatalog.visualLabel(source), source.quantity());
        if (token <= 0) {
            clearTacticalScroll();
            showFpsHudFeedback("MASTERY ACTION UNAVAILABLE");
            return true;
        }
        tacticalScrollToken = token;
        tacticalScrollTarget = target;
        tacticalScrollQuantity = source.quantity();
        if (inventoryOpen) setInventoryOpen(false);
        showFpsHudFeedback("USING POTION OF MASTERY");
        return true;
    }

    private boolean validTacticalTarget(Item source, Item target) {
        if (!isCampaignItemOwned(target)) return false;
        if (source instanceof ScrollOfEnchantment) {
            return pendingEnchantment != null && ScrollOfEnchantment.enchantable(target)
                    && inscription(target) == pendingEnchantment.original;
        }
        if (FpsExoticPotionCatalog.code(source) == FpsExoticPotionCatalog.MASTERY) {
            return FpsExoticPotionCatalog.acceptsMastery(target);
        }
        return source instanceof Scroll
                && FpsScrollCampaignEffects.accepts(Dungeon.hero, (Scroll)source, target, hasCampaignDegrade());
    }

    private boolean hasCampaignDegrade() {
        return Dungeon.hero.buff(Degrade.class) != null
                || bridge.state()[RustFpsBridge.STATUS_DEGRADE_SECONDS] > 0f;
    }

    private boolean ownsReservedConsumable() {
        return isCampaignItemOwned(tacticalScrollSource)
                && tacticalScrollSource.quantity() == tacticalScrollQuantity;
    }

    private Mob sirenMobAt(int slot) {
        if (activeLevelSnapshot == null || !activeLevelSnapshot.isCurrentFloor()
                || slot < 0 || slot >= activeLevelSnapshot.enemyRefs.length) return null;
        Mob target = activeLevelSnapshot.enemyRefs[slot];
        return target != null && target.isAlive() && target.alignment == Char.Alignment.ENEMY
                && Dungeon.level.mobs.contains(target) ? target : null;
    }

    private boolean finishSiren() {
        Mob mob = sirenMobAt(tacticalSirenSlot);
        if (mob == null || mob != tacticalSirenTarget || Dungeon.hero == null
                || !Dungeon.hero.isAlive()) return false;
        int[] effects = activeLevelSnapshot.captureSirenEffects();
        if (!bridge.commitSiren(tacticalScrollToken, tacticalSirenSlot, effects)) return false;
        if ((effects[tacticalSirenSlot] & 1) != 0) {
            int preRewardMaxHp = Dungeon.hero.HT;
            Dungeon.hero.HP = Math.max(1, Math.round(bridge.state()[RustFpsBridge.PLAYER_HP]));
            AllyBuff.affectAndLoot(mob, Dungeon.hero, ScrollOfSirensSong.Enthralled.class);
            if (Dungeon.hero.HT != preRewardMaxHp) {
                bridge.syncPotionVitals(Dungeon.hero.HP, Dungeon.hero.HT);
            }
        }
        return true;
    }

    private void validateTacticalScroll() {
        if (tacticalScrollToken != 0 && (!ownsReservedConsumable()
                || (tacticalScrollSource instanceof Scroll
                        && !((Scroll)tacticalScrollSource).canReadForFps(Dungeon.hero))
                || (tacticalMetamorphosis != null && !tacticalMetamorphosis.current(Dungeon.hero))
                || (tacticalSpiritTarget != null
                        && ScrollOfRemoveCurse
                                .adjacentSpirit(Dungeon.hero) != tacticalSpiritTarget)
                || (tacticalSirenTarget != null && sirenMobAt(tacticalSirenSlot) != tacticalSirenTarget)
                || (tacticalScrollTarget != null
                        && !validTacticalTarget(tacticalScrollSource, tacticalScrollTarget)))) {
            bridge.tacticalScroll(tacticalScrollToken, 2);
            clearTacticalScroll();
        }
    }

    private void pumpWandRecharge() {
        if (!wandRechargeActive || bridge == null) return;
        int pulses = bridge.tacticalScroll(0, 5);
        if (pulses < 0) {
            wandRechargeActive = false;
        } else if (pulses > 0 && Dungeon.hero != null && Dungeon.hero.isAlive()
                && Dungeon.hero.buff(MagicImmune.class) == null) {
            for (Wand.Charger charger : Dungeon.hero.buffs(Wand.Charger.class)) {
                charger.gainCharge(pulses * 0.25f);
            }
        }
    }

    private void pumpArtifactRecharge() {
        if (!artifactRechargeActive || bridge == null) return;
        int pulses = bridge.tacticalScroll(0, 9);
        if (pulses < 0) {
            artifactRechargeActive = false;
        } else if (Dungeon.hero != null && Dungeon.hero.isAlive()) {
            // A full vanilla charge callback per pulse: artifacts can react
            // nonlinearly to threshold crossings rather than to one bulk gain.
            for (int i = 0; i < pulses; i++) ArtifactRecharge.chargeArtifacts(Dungeon.hero, 1f);
        }
    }

    private void take2DArtifactRecharge() {
        Hero hero = Dungeon.hero;
        ArtifactRecharge buff = hero == null ? null : hero.buff(ArtifactRecharge.class);
        if (buff == null || buff.ignoreHornOfPlenty) return;
        float turns = buff.left();
        // Effects unrelated to this standard 30-turn cadence stay parked with 2D.
        if (turns < 1f || turns > 30f || turns != (int) turns) return;
        long[] words = bridge.realtimeStatus();
        if (words == null) return;
        int start = RustFpsBridge.ARTIFACT_RECHARGE_START;
        long nativeTurns = words[start + 1] & 255L;
        if (nativeTurns == 0) words[start] = Double.doubleToLongBits(1d);
        words[start + 1] = (words[start + 1] & ~255L) | Math.max(nativeTurns, (int) turns);
        if (bridge.restoreRealtimeStatus(words)) {
            buff.detach();
            artifactRechargeActive = true;
        }
    }

    private void returnArtifactRechargeTo2D() {
        if (bridge == null || !live || activeLevelSnapshot == null
                || !activeLevelSnapshot.isCurrentFloor() || Dungeon.hero == null
                || !Dungeon.hero.isAlive()) return;
        pumpArtifactRecharge();
        long[] words = bridge.realtimeStatus();
        if (words == null) return;
        int start = RustFpsBridge.ARTIFACT_RECHARGE_START;
        int remainingTurns = (int) (words[start + 1] & 255L);
        if (remainingTurns == 0) return;
        words[start] = 0;
        words[start + 1] = 0;
        if (bridge.restoreRealtimeStatus(words)) {
            Buff.affect(Dungeon.hero, ArtifactRecharge.class).set(remainingTurns).ignoreHornOfPlenty = false;
            artifactRechargeActive = false;
        }
    }

    private boolean prismCampaignCompatible() {
        if (Dungeon.hero == null || Dungeon.level == null) return false;
        var dormant = Dungeon.hero.buff(PrismaticGuard.class);
        if (dormant != null && dormant.isEmpowered()) return false;
        if (Stasis.getStasisAlly()
                instanceof PrismaticImage) return false;
        return Dungeon.level.mobs.stream().noneMatch(
                mob -> mob instanceof PrismaticImage);
    }

    private boolean canMovePrismBetweenModes() {
        return live && bridge != null && activeLevelSnapshot != null
                && activeLevelSnapshot.isCurrentFloor() && Dungeon.hero != null && Dungeon.hero.isAlive();
    }

    private void take2DPrism() {
        if (!canMovePrismBetweenModes() || !prismCampaignCompatible()) return;
        var reserve = Dungeon.hero.buff(PrismaticGuard.class);
        if (reserve == null) return;
        long[] words = bridge.realtimeStatus();
        if (words == null) return;
        int at = RustFpsBridge.PRISM_RESERVE_WORD;
        float old = Float.intBitsToFloat((int) words[at]);
        float hp = Math.min(reserve.maxHP(), Math.max(old, reserve.healthForFps()));
        words[at] = ((long) Dungeon.hero.lvl << 32) | Integer.toUnsignedLong(Float.floatToRawIntBits(hp));
        if (bridge.restoreRealtimeStatus(words)) reserve.detach();
    }

    private void returnPrismTo2D() {
        if (!canMovePrismBetweenModes() || !prismCampaignCompatible()) return;
        long[] words = bridge.realtimeStatus();
        if (words == null) return;
        int at = RustFpsBridge.PRISM_RESERVE_WORD;
        int hp = (int) Float.intBitsToFloat((int) words[at]);
        if (hp <= 0) return;
        words[at] = 0;
        if (bridge.restoreRealtimeStatus(words)) {
            var guard = Buff.affect(Dungeon.hero,
                    PrismaticGuard.class);
            guard.set(Math.max(hp, (int) guard.healthForFps()));
        }
    }

    // The legacy Char still owns campaign debuffs (traps, boss callbacks). Read
    // the already-published frame so there is no JNI call per attempted buff.
    public static boolean campaignHeroCleansed(Char target) {
        if (target != Dungeon.hero || Game.instance == null || !(Game.scene() instanceof RustFpsScene)) return false;
        RustFpsScene fps = (RustFpsScene) Game.scene();
        return fps.live && fps.bridge != null && fps.activeLevelSnapshot != null
                && fps.activeLevelSnapshot.isCurrentFloor()
                && fps.bridge.state()[RustFpsBridge.CLEANSING_SECONDS] > 0f;
    }

    private void take2DCleansing() {
        if (!live || bridge == null || activeLevelSnapshot == null
                || !activeLevelSnapshot.isCurrentFloor() || Dungeon.hero == null) return;
        PotionOfCleansing.Cleanse cleanse = Dungeon.hero.buff(PotionOfCleansing.Cleanse.class);
        if (cleanse == null) return;
        long[] words = bridge.realtimeStatus();
        if (words == null) return;
        int index = RustFpsBridge.CLEANSING_SAVE_WORD;
        float remaining = Math.min(PotionOfCleansing.Cleanse.DURATION, cleanse.cooldown());
        if (remaining > 0f) {
            words[index] = Double.doubleToLongBits(Math.max(remaining, Double.longBitsToDouble(words[index])));
            if (bridge.restoreRealtimeStatus(words)) cleanse.detach();
        }
    }

    private void returnCleansingTo2D() {
        if (!live || bridge == null || activeLevelSnapshot == null || !activeLevelSnapshot.isCurrentFloor()
                || Dungeon.hero == null || !Dungeon.hero.isAlive()) return;
        long[] words = bridge.realtimeStatus();
        if (words == null) return;
        int index = RustFpsBridge.CLEANSING_SAVE_WORD;
        float remaining = (float)Double.longBitsToDouble(words[index]);
        if (remaining <= 0f) return;
        words[index] = 0;
        if (bridge.restoreRealtimeStatus(words)) Buff.prolong(Dungeon.hero, PotionOfCleansing.Cleanse.class, remaining);
    }

    private boolean canTransferCampaignDefense() {
        return live && bridge != null && activeLevelSnapshot != null
                && activeLevelSnapshot.isCurrentFloor() && Dungeon.hero != null && Dungeon.hero.isAlive();
    }

    private boolean setIcyTouchPolicy(long token) {
        if (!canTransferCampaignDefense()) return false;
        Mob[] roster = activeLevelSnapshot.enemyRefs;
        float[] multipliers = new float[roster.length];
        for (int i = 0; i < roster.length; i++) {
            Mob mob = roster[i];
            multipliers[i] = mob == null || mob.isImmune(Chill.class) ? 0f
                    : Math.max(0f, Math.min(1f, mob.resist(Chill.class)));
        }
        return bridge.icyTouchPolicy(token, multipliers);
    }

    private void take2DIcyTouch() {
        if (!canTransferCampaignDefense()) return;
        FrostImbue existing = Dungeon.hero.buff(FrostImbue.class);
        if (existing != null && bridge.state()[RustFpsBridge.ICY_TOUCH_SECONDS] <= 0f) {
            float remaining = Math.min(FrostImbue.DURATION, existing.cooldown());
            long[] words = remaining > 0f ? bridge.realtimeStatus() : null;
            if (words != null) {
                words[RustFpsBridge.ICY_TOUCH_SAVE_WORD] = Double.doubleToLongBits(remaining);
                bridge.restoreRealtimeStatus(words);
            }
        }
        if (bridge.state()[RustFpsBridge.ICY_TOUCH_SECONDS] > 0f) setIcyTouchPolicy(0L);
        mirrorIcyTouchToCampaign();
    }

    private void mirrorIcyTouchToCampaign() {
        if (!canTransferCampaignDefense()) return;
        Hero hero = Dungeon.hero;
        float remaining = bridge.state()[RustFpsBridge.ICY_TOUCH_SECONDS];
        FrostImbue existing = hero.buff(FrostImbue.class);
        if (remaining > 0f) {
            if (existing == null) existing = Buff.affect(hero, FrostImbue.class);
            existing.syncFromFps(remaining);
        } else if (existing != null) {
            existing.detach();
        }
    }

    static void adoptIcyTouchIn2D(Hero hero) {
        long[] words = hero.fpsRealtimeStatus();
        int i = RustFpsBridge.ICY_TOUCH_SAVE_WORD;
        if (words == null || words.length <= i || words[i] == 0L) return;
        double remaining = Double.longBitsToDouble(words[i]);
        if (hero.isAlive() && remaining > 0 && remaining <= FrostImbue.DURATION) {
            Buff.affect(hero, FrostImbue.class).syncFromFps((float)remaining);
        }
        words[i] = 0L;
    }

    private void returnIcyTouchTo2D() {
        if (!canTransferCampaignDefense()) return;
        mirrorIcyTouchToCampaign();
        long[] words = bridge.realtimeStatus();
        if (words != null && words[RustFpsBridge.ICY_TOUCH_SAVE_WORD] != 0L) {
            words[RustFpsBridge.ICY_TOUCH_SAVE_WORD] = 0L;
            bridge.restoreRealtimeStatus(words);
        }
    }

    private void take2DAntiMagic() {
        if (!canTransferCampaignDefense()) return;
        MagicImmune existing = Dungeon.hero.buff(MagicImmune.class);
        if (existing != null && bridge.state()[RustFpsBridge.ANTI_MAGIC_SECONDS] <= 0f) {
            float remaining = Math.min(MagicImmune.DURATION, existing.cooldown());
            long[] words = remaining > 0f ? bridge.realtimeStatus() : null;
            if (words != null) {
                words[RustFpsBridge.ANTI_MAGIC_SAVE_WORD] = Double.doubleToLongBits(remaining);
                bridge.restoreRealtimeStatus(words);
            }
        }
        mirrorAntiMagicToCampaign();
    }

    // Reuse the campaign's original immunity/resist list, artifact and spell
    // gates, and Ring of Might HP behavior. Rust advances the only live clock.
    private void mirrorAntiMagicToCampaign() {
        if (!canTransferCampaignDefense()) return;
        Hero hero = Dungeon.hero;
        MagicImmune existing = hero.buff(MagicImmune.class);
        float[] state = bridge.state();
        float remaining = state[RustFpsBridge.ANTI_MAGIC_SECONDS];
        if (state[RustFpsBridge.PLAYER_ALIVE] <= 0.5f) return;
        if ((remaining > 0f) != (existing != null)) {
            hero.HP = Math.min(hero.HT, Math.max(1, (int)state[RustFpsBridge.PLAYER_HP]));
            if (remaining > 0f) existing = Buff.affect(hero, MagicImmune.class);
            else { existing.detach(); existing = null; }
            bridge.syncPotionVitals(hero.HP, hero.HT);
        }
        if (existing != null) existing.syncFromFps(remaining);
    }

    /** Hand ownership to real 2D turns even after loading a 3D save in classic mode. */
    static void adoptAntiMagicIn2D(Hero hero) {
        long[] words = hero.fpsRealtimeStatus();
        int index = RustFpsBridge.ANTI_MAGIC_SAVE_WORD;
        if (words == null || words.length <= index || words[index] == 0) return;
        double remaining = Double.longBitsToDouble(words[index]);
        if (hero.isAlive() && remaining > 0 && remaining <= MagicImmune.DURATION) {
            Buff.affect(hero, MagicImmune.class).syncFromFps((float)remaining);
        }
        words[index] = 0;
    }

    private void returnAntiMagicTo2D() {
        if (!canTransferCampaignDefense()) return;
        mirrorAntiMagicToCampaign();
        long[] words = bridge.realtimeStatus();
        if (words != null && words[RustFpsBridge.ANTI_MAGIC_SAVE_WORD] != 0) {
            words[RustFpsBridge.ANTI_MAGIC_SAVE_WORD] = 0;
            bridge.restoreRealtimeStatus(words);
        }
    }

    private void take2DArcaneArmor() {
        if (!canTransferCampaignDefense()) return;
        ArcaneArmor existing = Dungeon.hero.buff(ArcaneArmor.class);
        if (existing == null) return;
        long[] words = bridge.realtimeStatus();
        int at = RustFpsBridge.ARCANE_ARMOR_SAVE_WORD;
        if (words == null || words[at] != 0) return;
        words[at] = ((long) existing.level() << 32) | Integer.toUnsignedLong(
                Float.floatToRawIntBits(Math.min(80f, Math.max(0.001f, existing.cooldown()))));
        bridge.restoreRealtimeStatus(words);
    }

    // Char.damage only reads the original buff for exact AntiMagic.RESISTS sources.
    // The ordinary actor scheduler is paused, and native damage never calls Char.damage
    // on the hero, so an incoming attack is not reduced twice.
    private void mirrorArcaneArmorToCampaign() {
        if (!canTransferCampaignDefense()) return;
        ArcaneArmor existing = Dungeon.hero.buff(ArcaneArmor.class);
        float[] state = bridge.state();
        int level = (int) state[RustFpsBridge.ARCANE_ARMOR_LEVEL];
        if (level > 0) {
            if (existing == null) existing = Buff.affect(Dungeon.hero, ArcaneArmor.class);
            existing.syncFromFps(level, state[RustFpsBridge.ARCANE_ARMOR_DECAY]);
        } else if (existing != null) {
            existing.detach();
        }
    }

    private void returnArcaneArmorTo2D() {
        if (!canTransferCampaignDefense()) return;
        mirrorArcaneArmorToCampaign();
        long[] words = bridge.realtimeStatus();
        if (words == null || words[RustFpsBridge.ARCANE_ARMOR_SAVE_WORD] == 0) return;
        words[RustFpsBridge.ARCANE_ARMOR_SAVE_WORD] = 0;
        bridge.restoreRealtimeStatus(words);
    }

    // A paused Java mirror lets original traps and landing damage use the same
    // pool. Only an actual Java change crosses JNI; ordinary decay stays native.
    private void importCampaignBarrier() {
        if (!canTransferCampaignDefense()) return;
        Barrier old = Dungeon.hero.buff(Barrier.class);
        int points = old == null ? 0 : old.shielding();
        float loss = old == null ? 0f : old.fpsPartialLoss();
        float[] state = bridge.state();
        if (points != (int)state[RustFpsBridge.BARRIER_POINTS]
                || loss != state[RustFpsBridge.BARRIER_PARTIAL_LOSS]) {
            bridge.reconcileBarrier(points, loss);
        }
    }

    private void mirrorBarrierToCampaign() {
        if (!canTransferCampaignDefense()) return;
        float[] state = bridge.state();
        int points = (int)state[RustFpsBridge.BARRIER_POINTS];
        Barrier old = Dungeon.hero.buff(Barrier.class);
        if (points > 0) {
            if (old == null) old = Buff.affect(Dungeon.hero, Barrier.class);
            old.syncFromFps(points, state[RustFpsBridge.BARRIER_PARTIAL_LOSS]);
        } else if (old != null) {
            old.detach();
        }
    }

    private void returnBarrierTo2D() {
        if (!canTransferCampaignDefense()) return;
        importCampaignBarrier();
        mirrorBarrierToCampaign();
        Barrier current = Dungeon.hero.buff(Barrier.class);
        if (current == null) return;
        long[] words = bridge.realtimeStatus();
        if (words == null) return;
        int at = RustFpsBridge.BARRIER_SAVE_WORD;
        current.resumeCampaignDecay(1f - Float.intBitsToFloat((int)(words[at + 1] >>> 32)));
        bridge.reconcileBarrier(0, 0f);
    }

    public static boolean campaignHeroHasMagicalSight(Char target) {
        if (target != Dungeon.hero || Game.instance == null || !(Game.scene() instanceof RustFpsScene)) return false;
        RustFpsScene fps = (RustFpsScene)Game.scene();
        return fps.live && fps.bridge != null && fps.activeLevelSnapshot != null
                && fps.activeLevelSnapshot.isCurrentFloor()
                && fps.bridge.state()[RustFpsBridge.MAGICAL_SIGHT_SECONDS] > 0f;
    }

    private void take2DMagicalSight() {
        if (!live || bridge == null || activeLevelSnapshot == null
                || !activeLevelSnapshot.isCurrentFloor() || Dungeon.hero == null) return;
        MagicalSight sight = Dungeon.hero.buff(MagicalSight.class);
        if (sight == null) return;
        long[] words = bridge.realtimeStatus();
        if (words == null) return;
        int index = RustFpsBridge.MAGICAL_SIGHT_SAVE_WORD;
        float remaining = Math.min(MagicalSight.DURATION, sight.cooldown());
        if (remaining > 0f) {
            words[index] = Double.doubleToLongBits(Math.max(remaining, Double.longBitsToDouble(words[index])));
            if (bridge.restoreRealtimeStatus(words)) sight.detach();
        }
    }

    private void returnMagicalSightTo2D() {
        if (!live || bridge == null || activeLevelSnapshot == null || !activeLevelSnapshot.isCurrentFloor()
                || Dungeon.hero == null || !Dungeon.hero.isAlive()) return;
        long[] words = bridge.realtimeStatus();
        if (words == null) return;
        int index = RustFpsBridge.MAGICAL_SIGHT_SAVE_WORD;
        float remaining = (float)Double.longBitsToDouble(words[index]);
        if (remaining <= 0f) return;
        words[index] = 0;
        if (bridge.restoreRealtimeStatus(words)) Buff.prolong(Dungeon.hero, MagicalSight.class, remaining);
    }

    // A new bounded reveal on cell entry only. Do not mutate doors, traps or heap
    // identities: visited is the same persistent fog field that 2D observe uses.
    private void revealMagicalSightTerrain() {
        if (!live || bridge == null || activeLevelSnapshot == null || !activeLevelSnapshot.isCurrentFloor()
                || bridge.state()[RustFpsBridge.MAGICAL_SIGHT_SECONDS] <= 0f) {
            lastMagicalSightCell = -1;
            return;
        }
        Level level = Dungeon.level;
        float[] state = bridge.state();
        int x = (int)Math.floor(state[RustFpsBridge.PLAYER_X]);
        int y = (int)Math.floor(state[RustFpsBridge.PLAYER_Y]);
        if (x < 0 || x >= level.width() || y < 0 || y >= level.height()) return;
        int cell = x + y * level.width();
        if (cell == lastMagicalSightCell) return;
        int count = bridge.magicalSightSpans(cell, magicalSightSpans);
        if (count <= 0) return;
        lastMagicalSightCell = cell;
        for (int i = 0; i < count * 2; i += 2) {
            int start = magicalSightSpans[i];
            int end = start + magicalSightSpans[i + 1];
            for (int at = start; at < end; at++) {
                if (level.discoverable[at]) level.visited[at] = true;
            }
        }
    }

    public static int campaignHeroBarkskinLevel(Char target) {
        if (target != Dungeon.hero || Game.instance == null || !(Game.scene() instanceof RustFpsScene)) return 0;
        RustFpsScene fps = (RustFpsScene)Game.scene();
        return fps.live && fps.bridge != null && fps.activeLevelSnapshot != null
                && fps.activeLevelSnapshot.isCurrentFloor()
                ? (int)fps.bridge.state()[RustFpsBridge.BARKSKIN_LEVEL] : 0;
    }

    private void take2DBarkskin() {
        if (!live || bridge == null || activeLevelSnapshot == null
                || !activeLevelSnapshot.isCurrentFloor() || Dungeon.hero == null) return;
        Barkskin buff = Barkskin.potionStack(Dungeon.hero);
        if (buff == null || buff.level() <= 0) return;
        long[] words = bridge.realtimeStatus();
        if (words == null) return;
        int index = RustFpsBridge.BARKSKIN_SAVE_WORD;
        int current = (int)(words[index] >>> 32);
        float phase = Math.max(0f, Math.min(50f, buff.cooldown()));
        if (buff.level() > current || (buff.level() == current && phase > Float.intBitsToFloat((int)words[index]))) {
            words[index] = ((long)buff.level() << 32) | Integer.toUnsignedLong(Float.floatToIntBits(phase));
        }
        if (bridge.restoreRealtimeStatus(words)) buff.detach();
    }

    private void returnBarkskinTo2D() {
        if (!live || bridge == null || activeLevelSnapshot == null || !activeLevelSnapshot.isCurrentFloor()
                || Dungeon.hero == null || !Dungeon.hero.isAlive()) return;
        long[] words = bridge.realtimeStatus();
        if (words == null) return;
        int index = RustFpsBridge.BARKSKIN_SAVE_WORD;
        long state = words[index];
        if (state == 0) return;
        words[index] = 0;
        if (bridge.restoreRealtimeStatus(words)) {
            Barkskin.restorePotionStack(Dungeon.hero, (int)(state >>> 32), Float.intBitsToFloat((int)state));
        }
    }

    private static int dreadPolicy(Mob mob) {
        if (mob == null || !mob.isAlive() || mob.alignment != Char.Alignment.ENEMY
                || Dungeon.level == null || !Dungeon.level.mobs.contains(mob)) return 0;
        if (!mob.isImmune(Dread.class) && !mob.properties().contains(Char.Property.BOSS)
                && !mob.properties().contains(Char.Property.MINIBOSS)) return 1;
        return mob.isImmune(Terror.class) ? 0 : 2;
    }

    private boolean confirmCampaignDread(long token) {
        if (!live || activeLevelSnapshot == null || !activeLevelSnapshot.isCurrentFloor()
                || Dungeon.hero == null || !Dungeon.hero.isAlive()) return false;
        Mob[] roster = activeLevelSnapshot.enemyRefs;
        float[] policy = new float[roster.length];
        for (int i = 0; i < roster.length; i++) {
            int rule = dreadPolicy(roster[i]);
            if (rule == 1) policy[i] = 1f;
            if (rule == 2) policy[i] = -Terror.DURATION * Math.min(1f, roster[i].resist(Terror.class));
        }
        if (!bridge.confirmDread(token, Math.max(1, Math.min(32, Dungeon.hero.viewDistance)), policy)) return false;
        for (int i = 0; i < roster.length; i++) {
            float remaining = bridge.state()[RustFpsBridge.DREAD_START + i];
            if (policy[i] != 0 && remaining != 0f) {
                mirrorCampaignDread(roster[i], remaining);
                mirroredDread[i] = true;
            }
        }
        return true;
    }

    private void importCampaignDread() {
        if (!live || activeLevelSnapshot == null || !activeLevelSnapshot.isCurrentFloor()
                || Dungeon.hero == null) return;
        Mob[] roster = activeLevelSnapshot.enemyRefs;
        float[] remaining = null;
        for (int i = 0; i < roster.length; i++) {
            Mob mob = roster[i];
            int policy = dreadPolicy(mob);
            if (policy == 0) continue;
            Dread dread = mob.buff(Dread.class);
            Terror terror = mob.buff(Terror.class);
            float value = policy == 1 && dread != null && dread.object == Dungeon.hero.id()
                    ? Math.min(20, dread.turnsForFps())
                    : terror != null && terror.object == Dungeon.hero.id()
                        ? -Math.max(0f, Math.min(120f, terror.cooldown())) : 0f;
            if (value == 0f) continue;
            if (remaining == null) remaining = new float[roster.length];
            remaining[i] = value;
        }
        if (remaining != null) {
            if (bridge.restoreDread(Math.max(1, Math.min(32, Dungeon.hero.viewDistance)), remaining)) {
                for (int i = 0; i < remaining.length; i++) mirroredDread[i] = remaining[i] != 0f;
            }
        }
    }

    private static void mirrorCampaignDread(Mob mob, float remaining) {
        int caster = Dungeon.hero.id();
        if (remaining > 0f) {
            Dread dread = mob.buff(Dread.class);
            if (dread == null) dread = Buff.affect(mob, Dread.class);
            dread.syncTurnsFromFps((int) Math.ceil(remaining), caster);
        } else if (remaining < 0f && remaining != DREAD_ESCAPED) {
            Terror terror = mob.buff(Terror.class);
            if (terror == null) terror = Buff.affect(mob, Terror.class);
            terror.syncDurationFromFps(-remaining, caster);
        } else if (remaining == 0f) {
            Dread dread = mob.buff(Dread.class);
            if (dread != null && dread.object == caster) dread.detach();
            Terror terror = mob.buff(Terror.class);
            if (terror != null && terror.object == caster) terror.detach();
        }
    }

    private void restoreCampaignChallenge() {
        if (!live || bridge == null || activeLevelSnapshot == null
                || !activeLevelSnapshot.isCurrentFloor() || Dungeon.hero == null) return;
        Hero hero = Dungeon.hero;
        int[] saved = hero.fpsChallengeArena();
        hero.fpsChallengeArena(null);
        if (saved != null && saved.length >= 4 && saved[0] == Dungeon.depth && saved[1] == Dungeon.branch) {
            bridge.restoreChallenge(java.util.Arrays.copyOfRange(saved, 2, saved.length));
        }
        ScrollOfChallenge.ChallengeArena classic = hero.buff(ScrollOfChallenge.ChallengeArena.class);
        if (classic != null && bridge.restoreChallenge(classic.fpsSnapshot())) classic.detach();
    }

    public static boolean campaignChallengeProtects(Char target) {
        if (target == null || target != Dungeon.hero || Game.instance == null
                || !(Game.scene() instanceof RustFpsScene)) return false;
        RustFpsScene fps = (RustFpsScene)Game.scene();
        return fps.live && fps.bridge != null && fps.activeLevelSnapshot != null
                && fps.activeLevelSnapshot.isCurrentFloor() && fps.bridge.challengeProtects(target.pos);
    }

    private void finishTacticalScroll() {
        if (tacticalScrollToken == 0 || bridge == null) return;
        int status = bridge.tacticalScroll(tacticalScrollToken, 0);
        if (status == 0) return;
        if (status == 1) {
            boolean drink = tacticalScrollSource instanceof Potion;
            int exoticCode = FpsExoticPotionCatalog.code(tacticalScrollSource);
            if (exoticCode > 0) {
                boolean valid = bridge.tacticalScroll(tacticalScrollToken, 6) == exoticCode;
                if (valid && exoticCode == FpsExoticPotionCatalog.MASTERY) {
                    valid = isCampaignItemOwned(tacticalScrollSource)
                            && tacticalScrollSource.quantity() == tacticalScrollQuantity
                            && validTacticalTarget(tacticalScrollSource, tacticalScrollTarget)
                            && FpsExoticPotionCatalog.applyMastery(tacticalScrollTarget);
                }
                if (exoticCode == FpsExoticPotionCatalog.DIVINE_INSPIRATION) {
                    Hero hero = Dungeon.hero;
                    valid = valid && hero != null && hero.isAlive() && ownsReservedConsumable()
                            && activeLevelSnapshot != null && activeLevelSnapshot.isCurrentFloor()
                            && bridge.claimDivineInspiration(tacticalScrollToken, tacticalDivineTier,
                                    divineBoostedTiers(hero));
                    if (valid) {
                        PotionOfDivineInspiration potion = (PotionOfDivineInspiration)tacticalScrollSource;
                        revealTacticalItem(potion);
                        debitTacticalItem(potion);
                        potion.applyConfirmedFpsTier(hero, tacticalDivineTier);
                    } else {
                        bridge.tacticalScroll(tacticalScrollToken, 1);
                    }
                    clearTacticalScroll();
                    showFpsHudFeedback(valid ? Messages.get(PotionOfDivineInspiration.class, "bonus")
                            : "ACTION CANCELED / ITEM RETAINED");
                    return;
                }
                if (valid && exoticCode == FpsExoticPotionCatalog.ARCANE_ARMOR) {
                    valid = ownsReservedConsumable() && canTransferCampaignDefense()
                            && bridge.confirmArcaneArmor(tacticalScrollToken, Dungeon.hero.lvl);
                    if (valid) mirrorArcaneArmorToCampaign();
                }
                if (valid && exoticCode == FpsExoticPotionCatalog.SHIELDING) {
                    valid = ownsReservedConsumable() && canTransferCampaignDefense()
                            && bridge.confirmShielding(tacticalScrollToken,
                            Dungeon.isChallenged(com.shatteredpixel.shatteredpixeldungeon.Challenges.NO_HEALING),
                            Dungeon.hero.lvl);
                    if (valid) mirrorBarrierToCampaign();
                }
                if (valid && exoticCode == FpsExoticPotionCatalog.ICY_TOUCH) {
                    valid = ownsReservedConsumable() && setIcyTouchPolicy(tacticalScrollToken);
                    if (valid) mirrorIcyTouchToCampaign();
                }
                if (valid && exoticCode == FpsExoticPotionCatalog.CORROSIVE_GAS) {
                    valid = ownsReservedConsumable() && activeLevelSnapshot != null
                            && activeLevelSnapshot.isCurrentFloor() && Dungeon.hero != null && Dungeon.hero.isAlive()
                            && bridge.confirmCorrosiveDrink(tacticalScrollToken, Dungeon.scalingDepth(), corrosiveImmunity());
                    if (valid) com.watabou.noosa.audio.Sample.INSTANCE.play(Assets.Sounds.GAS);
                }
                if (valid && exoticCode == FpsExoticPotionCatalog.FEATHER_FALL) {
                    valid = Dungeon.hero != null && Dungeon.hero.isAlive() && ownsReservedConsumable();
                    if (valid) ElixirOfFeatherFall.applyProtection(Dungeon.hero);
                }
                if (valid && exoticCode == FpsExoticPotionCatalog.MAGICAL_SIGHT) {
                    valid = Dungeon.hero != null && Dungeon.hero.isAlive() && ownsReservedConsumable();
                    if (valid) Buff.detach(Dungeon.hero, Blindness.class);
                }
                if (valid && exoticCode == FpsExoticPotionCatalog.CLEANSING) {
                    valid = Dungeon.hero != null && Dungeon.hero.isAlive() && ownsReservedConsumable();
                    if (valid) PotionOfCleansing.clearNegativeAndHunger(Dungeon.hero);
                }
                if (valid && exoticCode == FpsExoticPotionCatalog.MIGHT) {
                    valid = ownsReservedConsumable()
                            && FpsPotionCampaignReceipt.applyMight(Dungeon.hero, bridge);
                }
                if (valid && exoticCode == FpsExoticPotionCatalog.HONEYED_HEALING
                        && Dungeon.hero != null && Dungeon.hero.isAlive()
                        && bridge.state()[RustFpsBridge.PLAYER_ALIVE] > 0.5f) {
                    Hero hero = Dungeon.hero;
                    hero.HP = Math.min(hero.HT, Math.max(1, (int)bridge.state()[RustFpsBridge.PLAYER_HP]));
                    com.shatteredpixel.shatteredpixeldungeon.items.potions.PotionOfHealing.cure(hero);
                    ((ElixirOfHoneyedHealing)tacticalScrollSource).nourish(hero);
                    bridge.syncPotionVitals(hero.HP, hero.HT);
                }
                if (valid) {
                    revealTacticalItem(tacticalScrollSource);
                    debitTacticalItem(tacticalScrollSource);
                }
                bridge.tacticalScroll(tacticalScrollToken, 1);
                clearTacticalScroll();
                showFpsHudFeedback(valid ? "EXOTIC POTION USED" : "ACTION CANCELED / ITEM RETAINED");
                return;
            }
            if (tacticalScrollSource instanceof ScrollOfPassage) {
                int destination = bridge.tacticalScroll(tacticalScrollToken, RECEIPT_PASSAGE_DESTINATION);
                boolean valid = destination > 0 && !Game.switchingScene()
                        && activeLevelSnapshot != null && activeLevelSnapshot.isCurrentFloor()
                        && Dungeon.hero != null && Dungeon.hero.isAlive()
                        && isCampaignItemOwned(tacticalScrollSource)
                        && tacticalScrollSource.quantity() == tacticalScrollQuantity;
                if (valid) {
                    revealTacticalItem(tacticalScrollSource);
                    debitTacticalItem(tacticalScrollSource);
                    com.watabou.noosa.audio.Sample.INSTANCE.play(Assets.Sounds.READ);
                    if (Dungeon.interfloorTeleportAllowed()) {
                        pendingPassageDepth = destination;
                    } else {
                        showFpsHudFeedback("PASSAGE BLOCKED");
                    }
                } else {
                    showFpsHudFeedback("ACTION CANCELED / ITEM RETAINED");
                }
                bridge.tacticalScroll(tacticalScrollToken, 1);
                clearTacticalScroll();
                return;
            }
            int exoticScrollCode = directExoticScrollCode(tacticalScrollSource);
            if (exoticScrollCode > 0) {
                boolean valid = bridge.tacticalScroll(tacticalScrollToken, 7) == exoticScrollCode
                        && isCampaignItemOwned(tacticalScrollSource)
                        && tacticalScrollSource.quantity() == tacticalScrollQuantity;
                if (exoticScrollCode == EXOTIC_ENCHANTMENT) {
                    valid = valid && Dungeon.hero != null && Dungeon.hero.isAlive()
                            && ((Scroll)tacticalScrollSource).canReadForFps(Dungeon.hero)
                            && activeLevelSnapshot != null && activeLevelSnapshot.isCurrentFloor()
                            && validTacticalTarget(tacticalScrollSource, tacticalScrollTarget);
                }
                if (exoticScrollCode == 2) {
                    valid = valid && activeLevelSnapshot != null && activeLevelSnapshot.isCurrentFloor()
                            && Dungeon.hero.isAlive() && bridge.state()[RustFpsBridge.PLAYER_ALIVE] > 0.5f;
                }
                if (valid && exoticScrollCode == EXOTIC_DREAD) {
                    valid = confirmCampaignDread(tacticalScrollToken);
                }
                if (valid && exoticScrollCode == 12) valid = finishSiren();
                if (valid && exoticScrollCode == EXOTIC_PRISM) {
                    valid = prismCampaignCompatible()
                            && Dungeon.hero != null && Dungeon.hero.isAlive()
                            && bridge.renewPrism(tacticalScrollToken, Dungeon.hero.lvl);
                }
                if (valid && exoticScrollCode == EXOTIC_METAMORPHOSIS) {
                    valid = tacticalMetamorphosis != null
                            && activeLevelSnapshot != null && activeLevelSnapshot.isCurrentFloor()
                            && bridge.state()[RustFpsBridge.PLAYER_ALIVE] > 0.5f
                            && runCampaignGearMutationWithoutTurn(Dungeon.hero,
                                    () -> tacticalMetamorphosis.apply(Dungeon.hero));
                    if (valid) refreshTacticalCampaignWorld = true;
                }
                if (valid && exoticScrollCode == EXOTIC_CHALLENGE) {
                    valid = activeLevelSnapshot != null && activeLevelSnapshot.isCurrentFloor()
                            && Dungeon.hero != null && Dungeon.hero.isAlive()
                            && bridge.confirmChallenge(tacticalScrollToken, Dungeon.level.losBlocking);
                }
                if (valid) {
                    Item source = tacticalScrollSource;
                    debitTacticalItem(source);
                    if (source instanceof ScrollOfDivination) {
                        int count = ((ScrollOfDivination)source).revealTypesOnFpsCommit().size();
                        showFpsHudFeedback(count > 0
                                ? "DIVINATION / " + count + " ITEM TYPES REVEALED"
                                : "DIVINATION / NO UNKNOWN TYPES");
                    } else if (source instanceof ScrollOfMysticalEnergy) {
                        revealTacticalItem(source);
                        artifactRechargeActive = true;
                        com.watabou.noosa.audio.Sample.INSTANCE.play(Assets.Sounds.CHARGEUP);
                        showFpsHudFeedback("ARTIFACTS / RECHARGING");
                    } else if (exoticScrollCode == EXOTIC_METAMORPHOSIS) {
                        revealTacticalItem(source);
                        showFpsHudFeedback(tacticalMetamorphosis.to.title());
                    } else if (exoticScrollCode == EXOTIC_PRISM) {
                        revealTacticalItem(source);
                        showFpsHudFeedback("PRISMATIC GUARD / READY");
                    } else if (exoticScrollCode == EXOTIC_ANTI_MAGIC) {
                        revealTacticalItem(source);
                        mirrorAntiMagicToCampaign();
                        showFpsHudFeedback("ANTI-MAGIC / ACTIVE");
                    } else if (exoticScrollCode == EXOTIC_DREAD) {
                        revealTacticalItem(source);
                        showFpsHudFeedback("DREAD / HOSTILES FLEEING");
                    } else if (source instanceof ScrollOfPsionicBlast) {
                        revealTacticalItem(source);
                        com.watabou.noosa.audio.Sample.INSTANCE.play(Assets.Sounds.BLAST);
                        showFpsHudFeedback("PSIONIC BLAST");
                    } else if (exoticScrollCode == EXOTIC_ENCHANTMENT) {
                        revealTacticalItem(source);
                        pendingEnchantment.apply.run();
                        Item.updateQuickslot();
                        showFpsHudFeedback(pendingEnchantment.name);
                    } else if (source instanceof ScrollOfSirensSong) {
                        revealTacticalItem(source);
                        refreshTacticalCampaignWorld = true;
                        com.watabou.noosa.audio.Sample.INSTANCE.play(Assets.Sounds.CHARMS);
                        com.watabou.noosa.audio.Sample.INSTANCE.playDelayed(Assets.Sounds.LULLABY, 0.1f);
                        showFpsHudFeedback("SIREN'S SONG");
                    } else if (exoticScrollCode == EXOTIC_CHALLENGE) {
                        revealTacticalItem(source);
                        com.watabou.noosa.audio.Sample.INSTANCE.play(Assets.Sounds.CHALLENGE);
                        showFpsHudFeedback("CHALLENGE / STAY IN THE ARENA");
                    } else if (source instanceof ScrollOfForesight) {
                        ((ScrollOfForesight)source).applyForFps(Dungeon.hero);
                        lastForesightCell = Dungeon.hero.pos;
                        refreshTacticalCampaignWorld = true;
                        showFpsHudFeedback("FORESIGHT / SEARCHING AHEAD");
                    }
                    refreshTacticalItems();
                    com.watabou.noosa.audio.Sample.INSTANCE.play(Assets.Sounds.READ);
                } else {
                    showFpsHudFeedback("ACTION CANCELED / ITEM RETAINED");
                }
                bridge.tacticalScroll(tacticalScrollToken, 1);
                clearTacticalScroll();
                return;
            }
            // A committed Rust marker can be polled during scene destruction,
            // without another validation step. Do not mutate campaign targets
            // if the original stack changed or disappeared after reservation.
            if ((tacticalScrollTarget != null || tacticalSpiritTarget != null)
                    && !ownsReservedConsumable()) {
                bridge.tacticalScroll(tacticalScrollToken, 1);
                clearTacticalScroll();
                showFpsHudFeedback("ACTION CANCELED / SCROLL UNAVAILABLE");
                return;
            }
            int identity = bridge.tacticalScroll(tacticalScrollToken, drink ? 3 : 4);
            if (!drink && identity == 8) {
                if (!(tacticalScrollSource instanceof ScrollOfMagicMapping)
                        || !ownsReservedConsumable()
                        || activeLevelSnapshot == null || !activeLevelSnapshot.isCurrentFloor()) {
                    bridge.tacticalScroll(tacticalScrollToken, 1);
                    clearTacticalScroll();
                    return;
                }
                ScrollOfMagicMapping.mapLevelForFps(Dungeon.level);
                refreshTacticalCampaignWorld = true;
            }
            if (!drink && tacticalScrollTarget != null
                    && !runCampaignGearMutationWithoutTurn(Dungeon.hero,
                            () -> FpsScrollCampaignEffects.apply(identity, Dungeon.hero,
                                    (Scroll) tacticalScrollSource, tacticalScrollTarget, hasCampaignDegrade()))) {
                bridge.tacticalScroll(tacticalScrollToken, 1);
                showFpsHudFeedback("NO EFFECT / SCROLL RETAINED");
                clearTacticalScroll();
                return;
            }
            if (tacticalScrollTarget != null) refreshTacticalCampaignWorld = true;
            if (tacticalSpiritTarget != null) {
                if (identity != 3 || !((ScrollOfRemoveCurse)
                        tacticalScrollSource).cleanseSpiritForFps(Dungeon.hero, tacticalSpiritTarget)) {
                    bridge.tacticalScroll(tacticalScrollToken, 1);
                    showFpsHudFeedback("NO EFFECT / SCROLL RETAINED");
                    clearTacticalScroll();
                    return;
                }
                refreshTacticalCampaignWorld = true;
            }
            revealTacticalItem(tacticalScrollSource);
            if (drink && identity == 2) {
                com.watabou.noosa.audio.Sample.INSTANCE.play(Assets.Sounds.SHATTER);
                if (Dungeon.hero != null && Dungeon.hero.isAlive()) {
                    com.shatteredpixel.shatteredpixeldungeon.items.potions.PotionOfHealing.cure(Dungeon.hero);
                }
            }
            if (!drink && identity == 5) {
                wandRechargeActive = true;
                com.watabou.noosa.audio.Sample.INSTANCE.play(Assets.Sounds.CHARGEUP);
            }
            if (!drink && identity == 6) {
                com.watabou.noosa.audio.Sample.INSTANCE.play(Assets.Sounds.TELEPORT);
            }
            if (!drink && identity == 7) {
                com.watabou.noosa.audio.Sample.INSTANCE.play(Assets.Sounds.LULLABY);
            } else if (!drink && identity == 8) {
                com.watabou.noosa.audio.Sample.INSTANCE.play(Assets.Sounds.READ);
            }
            debitTacticalItem(tacticalScrollSource);
            if (!drink && (identity == 3 || (identity == 1 && tacticalScrollTarget != null))) {
                bridge.confirmCampaignCleanse(tacticalScrollToken);
            } else {
                bridge.tacticalScroll(tacticalScrollToken, 1);
            }
            if (drink && identity == 127) {
                showFpsHudFeedback(Messages.get(RedMoonHud.class, "line26"));
                clearTacticalScroll();
                return;
            }
            if (drink) FpsPotionCampaignReceipt.apply(identity, Dungeon.hero, bridge);
            showFpsHudFeedback(drink ? "POTION USED"
                    : identity == 5 ? "WANDS / RECHARGING"
                    : identity == 7 ? "LULLABY / DROWSY"
                    : identity == 8 ? "FLOOR MAPPED / CONTACTS MARKED"
                    : identity == 1 ? "GEAR UPGRADED"
                    : identity == 2 ? "ITEM IDENTIFIED"
                    : identity == 3 ? "CURSE REMOVED"
                    : identity == 12 ? "ITEM TRANSMUTED" : "SCROLL USED");
        } else {
            showFpsHudFeedback("ACTION CANCELED / ITEM RETAINED");
        }
        clearTacticalScroll();
    }

    private void useFpsQuickSlot(int slot) {
        if (rejectSleepingAction()) return;
        if (slot < 0 || slot >= QuickSlot.SIZE || Dungeon.hero == null) {
            return;
        }
        Item item = Dungeon.quickslot.getItem(slot);
        if (isTacticalQuickItem(item)) tacticalQuickSelection = slot;
        if (useTacticalItem(item)) return;
        if (isFieldThrowable(item)) {
            requestFieldThrow(item);
        } else if (item instanceof OperatorRadio) {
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

    private int[] lastFractureSaveData;
    private int[] lastClearedWood;
    private boolean fractureRestoreFailed;

    // Mirrors the scope of the native door-fracture session. Depth zero is
    // the original surface town; the mode does not change its doors or shelves.
    private boolean campaignFracturesAvailable() {
        return live && bridge != null && activeLevelSnapshot != null
                && activeLevelSnapshot.depth > 0 && activeLevelSnapshot.isCurrentFloor();
    }

    private void restoreCampaignFractures() {
        if (campaignFracturesAvailable() && !bridge.restoreFractureData(Dungeon.level.fpsFractureData())) {
            fractureRestoreFailed = true;
            if (Gdx.app != null) Gdx.app.error("WolfFracture", "Saved door damage rejected; preserving the floor record");
        }
    }

    // Called after simulation and before legacy floor transitions. Full
    // destruction opens the original tile; partial holes remain an FPS overlay.
    private boolean syncFractureToCampaign() {
        if (!campaignFracturesAvailable()) return false;
        Level level = Dungeon.level;
        boolean changed = false;
        int[] wood = bridge.clearedWood();
        if (wood != lastClearedWood) {
            lastClearedWood = wood;
            for (int i = 0; i + 2 < wood.length; i += 3) {
                int cell = wood[i], original = wood[i + 1], replacement = wood[i + 2];
                // Validate the native terrain transition before touching a
                // legacy campaign cell. Regional barrel IDs are sewer-only.
                boolean valid = (original == Terrain.BARRICADE && replacement == Terrain.EMPTY)
                        || (Dungeon.branch == 0 && Dungeon.depth >= 1 && Dungeon.depth <= 5
                        && ((original == Terrain.REGION_DECO && replacement == Terrain.WATER)
                        || (original == Terrain.REGION_DECO_ALT && replacement == Terrain.EMPTY_SP)));
                if (valid && cell >= 0 && cell < level.length() && level.map[cell] == original) {
                    Level.set(cell, replacement, level);
                    changed = true;
                }
            }
        }
        if (fractureRestoreFailed) return changed;
        int[] data = bridge.fractureSaveData();
        if (data == lastFractureSaveData) return changed;
        lastFractureSaveData = data;
        level.fpsFractureData(data);
        for (int i = 0; i < data.length; i += 7) {
            int cell = data[i];
            if (cell >= 0 && cell < level.length() && level.map[cell] == Terrain.DOOR
                    && level.fpsDoorDestroyed(cell)) {
                Level.set(cell, Terrain.OPEN_DOOR, level);
                changed = true;
            }
        }
        return changed;
    }

    /** Save only the active campaign owner's Rust snapshot, never a preview. */
    public static void captureRealtimeStatus(Hero owner) {
        RustFpsScene scene = activeCampaignScene;
        if (scene != null && scene.bridge != null && scene.live && owner == Dungeon.hero
                && scene.activeLevelSnapshot != null && scene.activeLevelSnapshot.isCurrentFloor()) {
            long[] words = scene.bridge.realtimeStatus();
            if (words != null) owner.fpsRealtimeStatus(words);
            int[] challenge = scene.bridge.challengeSnapshot();
            if (challenge == null) {
                owner.fpsChallengeArena(null);
            } else {
                int[] saved = new int[challenge.length + 2];
                saved[0] = Dungeon.depth;
                saved[1] = Dungeon.branch;
                System.arraycopy(challenge, 0, saved, 2, challenge.length);
                owner.fpsChallengeArena(saved);
            }
        }
    }

    private void syncCampaignStateBack() {
        finishWaterskin(true);
        copyCampaignLoadout();
        if (campaignStateSynced || bridge == null || activeLevelSnapshot == null
                || !activeLevelSnapshot.isCurrentFloor() || Dungeon.hero == null) {
            return;
        }
        campaignStateSynced = true;
        importCampaignBarrier();
        captureRealtimeStatus(Dungeon.hero);
        syncFractureToCampaign();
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
        int preRewardMaxHp = hero.HT;
        int stepHp = Math.max(0, Math.min(preRewardMaxHp,
                Math.round(state[RustFpsBridge.PLAYER_HP])));
        boolean rustPlayerAlive = state[RustFpsBridge.PLAYER_ALIVE] >= 0.5f && stepHp > 0;
        // Mob.die can level up the saved hero. Start such progression with the
        // current native HP instead of applying its reward to last frame's HP.
        if (rustPlayerAlive) hero.HP = stepHp;
        boolean campaignContentChanged = false;
        Tengu phaseBoss = null;
        DM300 pendingPylonCharge = null;
        PrisonBossLevel prison = Dungeon.level instanceof PrisonBossLevel
                ? (PrisonBossLevel)Dungeon.level : null;
        Mob[] originalMobs = activeLevelSnapshot.enemyRefs;
        if (originalMobs != null) {
            int enemyCount = Math.max(0, Math.min(RustFpsBridge.MAX_ENEMIES,
                    (int)state[RustFpsBridge.ENEMY_COUNT]));
            int restoreCount = Math.min(enemyCount, originalMobs.length);
            for (int index = 0; index < restoreCount; index++) {
                Mob mob = originalMobs[index];
                if (mob == null || !Dungeon.level.mobs.contains(mob) || !mob.isAlive()
                        || (mob instanceof Pylon && mob.alignment != Char.Alignment.ENEMY)) {
                    continue;
                }

                int base = RustFpsBridge.ENEMY_DATA_START
                        + index * RustFpsBridge.ENEMY_DATA_STRIDE;
                float dread = state[RustFpsBridge.DREAD_START + index];
                if (dread == DREAD_ESCAPED) {
                    mirroredDread[index] = false;
                    if (dreadPolicy(mob) == 1) {
                        int destination = nearestCampaignWalkableCell(state[base], state[base + 1]);
                        if (destination >= 0) mob.pos = destination;
                        // Same path as Dread.act: half EXP, original destroy hooks, no die loot or FPS salvage.
                        mob.EXP /= 2;
                        mob.destroy();
                        Dungeon.level.mobs.remove(mob);
                    } else {
                        mirrorCampaignDread(mob, 0f);
                    }
                    // If policy changed during the flight, reconcile back to the still-live campaign actor.
                    campaignContentChanged = true;
                    continue;
                }
                if (dread != 0f || mirroredDread[index]) {
                    mirrorCampaignDread(mob, dread);
                    mirroredDread[index] = dread != 0f;
                }
                int restoredMobHp = Math.max(0, Math.min(mob.HT,
                        Math.round(state[base + 2])));
                int rivalSourceSlot = (int) state[RustFpsBridge.RAGE_DAMAGE_SOURCE_START + index] - 1;
                boolean rivalDamage = rivalSourceSlot >= 0;
                Object damageSource = !rivalDamage ? hero
                        : rivalSourceSlot < originalMobs.length && originalMobs[rivalSourceSlot] != null
                        ? originalMobs[rivalSourceSlot]
                        : com.shatteredpixel.shatteredpixeldungeon.items.scrolls.ScrollOfRage.class;
                if (mob instanceof Tengu && prison != null && mob == prison.fpsTengu()) {
                    int mobCell = nearestCampaignWalkableCell(state[base], state[base + 1]);
                    if (mobCell >= 0) mob.pos = mobCell;
                    if (prison.state() == PrisonBossLevel.State.FIGHT_START
                            && (state[base + 3] < 0.5f || restoredMobHp <= mob.HT / 2)) {
                        mob.HP = mob.HT / 2;
                        phaseBoss = (Tengu)mob;
                    } else if (prison.state() == PrisonBossLevel.State.FIGHT_ARENA
                            && (state[base + 3] < 0.5f || restoredMobHp <= 0)) {
                        mob.HP = 0;
                        phaseBoss = (Tengu)mob;
                    } else {
                        mob.HP = restoredMobHp;
                    }
                    continue;
                }
                if (mob instanceof DM300 && Dungeon.level instanceof CavesBossLevel) {
                    DM300 boss = (DM300) mob;
                    int mobCell = nearestCampaignWalkableCell(state[base], state[base + 1]);
                    if (mobCell >= 0) boss.pos = mobCell;
                    if (boss.isSupercharged()) {
                        // Rust reports damage before legacy invulnerability is reconciled.
                        if (restoredMobHp != boss.HP || state[base + 3] < 0.5f) {
                            campaignContentChanged = true;
                        }
                        continue;
                    }
                    int threshold = boss.nextPylonThreshold();
                    if (threshold > 0 && restoredMobHp <= threshold) {
                        boss.HP = threshold;
                        pendingPylonCharge = boss;
                        campaignContentChanged = true;
                        continue;
                    }
                }
                if (mob instanceof Goo || mob instanceof DwarfKing
                        || mob instanceof YogDzewa || mob instanceof YogFist) {
                    int oldCell = nearestCampaignWalkableCell(state[base], state[base + 1]);
                    if (oldCell >= 0) mob.pos = oldCell;
                    int damage = mob.HP - restoredMobHp;
                    if (damage > 0) {
                        if (mob instanceof Goo && !Dungeon.level.locked) mob.notice();
                        mob.damage(damage, damageSource);
                        if (!rivalDamage && !mob.isAlive() && !Dungeon.level.mobs.contains(mob)) {
                            dropFpsSalvageGold(mob, oldCell >= 0 ? oldCell : mob.pos);
                        }
                        campaignContentChanged = true;
                    }
                    continue;
                }
                if (state[base + 3] < 0.5f || restoredMobHp <= 0) {
                    int deathCell = mob.pos;
                    mob.HP = 0;
                    mob.die(damageSource);
                    // A life-linked Ghoul is only downed; it can still revive.
                    if (!rivalDamage && (!(mob instanceof Ghoul) || !mob.isAlive())) {
                        dropFpsSalvageGold(mob, deathCell);
                    }
                    campaignContentChanged = true;
                    continue;
                }

                int mobCell = mob instanceof Pylon ? mob.pos
                        : nearestCampaignWalkableCell(state[base], state[base + 1]);
                if (mobCell >= 0) {
                    mob.pos = mobCell;
                    if (GameScene.isGameSceneActive() && mob.sprite != null) {
                        mob.sprite.place(mobCell);
                    }
                }
                mob.HP = restoredMobHp;
            }
        }

        if (!rustPlayerAlive) {
            boolean wasAlive = hero.isAlive();
            hero.HP = 0;
            if (wasAlive) {
                hero.die(hero);
            }
            return campaignContentChanged;
        }

        int heroCell = state[RustFpsBridge.PLAYER_GROUNDED] > 0.5f
                && state[RustFpsBridge.PLAYER_LANDING_X] < 0f
                ? nearestCampaignWalkableCell(state[RustFpsBridge.PLAYER_X],
                        state[RustFpsBridge.PLAYER_Y]) : -1;
        int savedAisle = (int) state[RustFpsBridge.GROCERY_SAFE_CELL];
        if (savedAisle > 0 && heroCell >= 0) heroCell = savedAisle;
        if (heroCell >= 0) {
            hero.pos = heroCell;
            if (GameScene.isGameSceneActive() && hero.sprite != null) {
                hero.sprite.place(heroCell);
            }
        }
        if (hero.HT != preRewardMaxHp && hero.isAlive() && bridge != null) {
            bridge.syncPotionVitals(hero.HP, hero.HT);
        }
        applyFpsStatusEffects(hero, state);
        reconcileCampaignCripple(hero, state);
        // Defer activation until every old native slot has been reconciled;
        // otherwise a newly activated pylon could be mistaken for a dead one.
        if (pendingPylonCharge != null) pendingPylonCharge.supercharge();
        if (phaseBoss != null) {
            // Progress after mirroring the hero: victory relocates the hero and boss,
            // restores the prison map, drops rewards, and opens the exit.
            prison.progress();
            if (prison.state() == PrisonBossLevel.State.WON) {
                dropFpsSalvageGold(phaseBoss, phaseBoss.pos);
            }
            campaignContentChanged = true;
        }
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
    }

    /**
     * The campaign actor clock is paused in 3D. Mirror the exact Rust time so the
     * next floor cannot restore an expired buff, but respect an intervening
     * Java trap, scripted attack or cure that changed the projected timer.
     */
    private void reconcileCampaignCripple(Hero hero, float[] state) {
        Cripple buff = hero.buff(Cripple.class);
        float campaign = buff == null ? 0f : Math.max(0f, buff.cooldown());
        float previous = Float.isNaN(mirroredCripple)
                ? activeLevelSnapshot.initialCrippleSeconds() : mirroredCripple;
        float rust = state[RustFpsBridge.STATUS_CRIPPLE_SECONDS];
        if (Math.abs(campaign - previous) > 0.0001f && bridge != null) {
            // Legacy mutations are infrequent. Reuse the Rust snapshot for all
            // ordinary ticks; no extra JNI call for timer countdown.
            bridge.reconcileCampaignCripple(campaign);
            mirroredCripple = campaign;
        } else {
            mirroredCripple = Cripple.mirrorFpsCooldown(hero, buff, rust);
        }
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
            applyCampaignCellEntry(level, hero, cell);
            enteredCell = true;
            if (launchFpsAfterGeneratedFloor || !hero.isAlive() || campaignCellTeleported) break;
        }
        return enteredCell;
    }

    /** Shared by ordinary traversal and the single floor contact on touchdown. */
    private void applyCampaignCellEntry(Level level, Hero hero, int cell) {
        // A swept ground segment can graze a pit corner. Level.occupyCell
        // would start an immediate fall, bypassing the Rust jump and descent.
        if (level.pit[cell] || clearedShelves.get(cell)) return;
        int previousCell = hero.pos;
        if (activeLevelSnapshot != null && previousCell >= 0 && previousCell < level.map.length
                && level.map[previousCell] == Terrain.OPEN_DOOR && previousCell != cell) {
            activeLevelSnapshot.closeDoorForFps(previousCell);
        }
        hero.pos = cell;
        if (GameScene.isGameSceneActive() && hero.sprite != null) hero.sprite.place(cell);
        PrisonBossLevel.State phaseBeforeEntry = level instanceof PrisonBossLevel
                ? ((PrisonBossLevel)level).state() : null;
        if (activeLevelSnapshot != null && level.map[cell] == Terrain.DOOR) {
            // Avoid legacy 2D rendering callbacks while the Rust scene is active.
            activeLevelSnapshot.openDoorForFps(cell);
        } else {
            level.occupyCell(hero);
        }
        campaignCellTeleported = hero.pos != cell || (level instanceof PrisonBossLevel
                && phaseBeforeEntry != ((PrisonBossLevel)level).state());
        if (!launchFpsAfterGeneratedFloor && !campaignCellTeleported) {
            searchForForesight(hero);
        }
    }

    private boolean revealNearbySecretDoor(int cell) {
        if (cell < 0 || activeLevelSnapshot == null || !activeLevelSnapshot.isCurrentFloor()
                || !activeLevelSnapshot.revealDoorForFps(cell)) {
            return false;
        }
        com.watabou.noosa.audio.Sample.INSTANCE.play(Assets.Sounds.SECRET);
        return true;
    }

    private boolean searchForForesight(Hero hero) {
        if (!live || activeLevelSnapshot == null || !activeLevelSnapshot.isCurrentFloor()
                || !hero.isAlive() || hero.buff(Foresight.class) == null
                || hero.pos < 0 || hero.pos >= Dungeon.level.length()
                || lastForesightCell == hero.pos) return false;
        lastForesightCell = hero.pos;
        Foresight.searchForFps(hero);
        // Discovery can change terrain even when the trap was outside hero FOV.
        return true;
    }

    private void advanceForesight(int fixedSteps) {
        if (!live || redMoon || Dungeon.hero == null) return;
        Foresight buff = Dungeon.hero.buff(Foresight.class);
        if (buff != null) buff.advanceForFps(fixedSteps);
        if (Dungeon.hero.buff(Foresight.class) == null) lastForesightCell = -1;
    }

    private void advanceFeatherFall(int fixedSteps) {
        if (fixedSteps <= 0 || !live || redMoon || Dungeon.hero == null
                || Dungeon.hero.buff(ElixirOfFeatherFall.FeatherBuff.class) == null) return;
        for (var protection : Dungeon.hero.buffs(ElixirOfFeatherFall.FeatherBuff.class)) {
            protection.advanceForFps(fixedSteps);
        }
    }

    private boolean canFallThroughCampaignChasm() {
        // Some boss arenas are unlocked until the encounter begins.
        return activeLevelSnapshot != null && activeLevelSnapshot.isCurrentFloor()
                && Dungeon.level != null && !Dungeon.level.locked && !Dungeon.bossLevel()
                && Dungeon.hero != null && !Dungeon.hero.flying && Dungeon.hero.isAlive()
                && Dungeon.branch == 0 && Dungeon.depth > 0 && Dungeon.depth < 26;
    }

    /** Revalidate the actual old-floor cell before invoking the original fall. */
    private boolean handoffChasmCell(int cell) {
        Level level = Dungeon.level;
        if (!canFallThroughCampaignChasm() || cell < 0 || cell >= level.length()
                || level.map[cell] != Terrain.CHASM || !level.pit[cell]
                || level.solid[cell]) return false;
        // Match Hero's normal jump. Pass the pit for WeakFloorRoom lookup,
        // keeping the last safe hero position for the old-floor save.
        Chasm.heroFall(cell);
        if (launchFpsAfterGeneratedFloor) handoffToGeneratedCampaignFloor();
        return true;
    }

    private boolean handoffPendingPassage() {
        int destination = pendingPassageDepth;
        pendingPassageDepth = -1;
        if (destination < 1 || Game.switchingScene() || bridge == null
                || activeLevelSnapshot == null || !activeLevelSnapshot.isCurrentFloor()
                || Dungeon.hero == null || !Dungeon.hero.isAlive() || !Dungeon.interfloorTeleportAllowed()) {
            return false;
        }
        syncCampaignStateBack();
        if (!Dungeon.hero.isAlive() || !Dungeon.interfloorTeleportAllowed()) return false;
        launchFpsAfterGeneratedFloor = true;
        ScrollOfPassage.openCampaignReturn(destination);
        handoffToGeneratedCampaignFloor();
        return true;
    }

    private boolean chasmFalling() {
        return hasValidFpsFrame && bridge != null
                && bridge.state()[RustFpsBridge.CHASM_DARKNESS] >= 0f;
    }

    /**
     * Release the current Rust session after the original campaign requested a
     * floor transition. InterlevelScene will create/load the next original floor
     * and consume the one-shot FPS hand-off flag.
     */
    private void handoffToGeneratedCampaignFloor() {
        copyCampaignLoadout();
        campaignStateSynced = true;
        RustGameModeBridge.leaveFpsMode();
        if (bridge != null) {
            bridge.close();
            bridge = null;
        }
    }

    // One legacy encounter tick per active second, independent of frame
    // rate. Do not run the normal actor queue or advance it behind a modal.
    private boolean tickCampaignBoss(float seconds) {
        Level level = Dungeon.level;
        if (!(level instanceof SewerBossLevel) && !FpsLevelSnapshot.usesDynamicBossRoster(level)) return false;
        if (!level.locked || !Dungeon.hero.isAlive()) {
            kingActionTicks = yogActionTicks = 0f;
            if (!(level instanceof SewerBossLevel)) bossTickSeconds = 0f;
            bossRayWarning = bossRayDanger = gooChargeWarning = false;
            if (!(level instanceof SewerBossLevel) || !Dungeon.hero.isAlive()) return false;
        }
        bossTickSeconds += Math.max(0f, Math.min(0.1f, seconds));
        if (bossTickSeconds < 1f) return false;
        bossTickSeconds -= 1f;
        boolean changed = false;
        // Scripts can add or remove actors while iterating the stable snapshot.
        for (Mob mob : new java.util.ArrayList<>(level.mobs)) {
            if (!mob.isAlive() || !level.mobs.contains(mob) || !Dungeon.hero.isAlive()) continue;
            if (mob instanceof DwarfKing) {
                DwarfKing king = (DwarfKing) mob;
                king.tickEffectsForFps();
                kingActionTicks -= 1f;
                if (king.isAlive() && kingActionTicks <= 0f) kingActionTicks = king.actForFps();
                changed = true;
            } else if (mob instanceof DwarfKing.DKGhoul) {
                for (Ghoul.GhoulLifeLink link : mob.buffs(Ghoul.GhoulLifeLink.class)) {
                    com.shatteredpixel.shatteredpixeldungeon.actors.Actor.FpsTurnState scheduler
                            = link.captureFpsTurnState();
                    try {
                        link.act();
                    } finally {
                        link.restoreFpsTurnState(scheduler);
                    }
                    changed = true;
                }
            } else if (mob instanceof YogDzewa) {
                YogDzewa yog = (YogDzewa) mob;
                yogActionTicks -= 1f;
                if (yogActionTicks <= 0f) yogActionTicks = yog.actForFps();
                changed = true;
            } else if (mob instanceof YogFist) {
                ((YogFist) mob).actEffectsForFps();
                changed = true;
            } else if (mob instanceof Goo) {
                Goo goo = (Goo) mob;
                level.updateFieldOfView(Dungeon.hero, level.heroFOV);
                if (level.heroFOV[goo.pos] && !level.locked) goo.notice();
                if (level.locked) {
                    goo.actForFps();
                    gooChargeWarning = goo.fpsCharging();
                    changed = true;
                }
            }
        }
        return changed;
    }

        /** Transfer all changes made by the original Level callbacks back to Rust. */
    private void syncCampaignChangesToRust(float playerX, float playerY) {
        if (bridge == null || activeLevelSnapshot == null
                || !activeLevelSnapshot.isCurrentFloor() || Dungeon.hero == null) {
            return;
        }
        throwStack = defaultFieldThrow(Dungeon.hero);
        refreshTacticalItems();
        activeLevelSnapshot.refreshCurrentTerrainForSync();
        activeLevelSnapshot.refreshEnemyRoster();
        activeLevelSnapshot.staticOccupiedCells = activeLevelSnapshot.captureCurrentStaticOccupiedCells();
        int[] enemyData = activeLevelSnapshot.captureCurrentEnemyDataForSync();
        FpsLevelSnapshot.ItemUpload items = activeLevelSnapshot.captureCurrentItemsForSync();
        activeLevelSnapshot.refreshCurrentTileVisuals();
        currentItemSpriteIds = items.sprites();

        Hero hero = Dungeon.hero;
        reconcileCampaignCripple(hero, bridge.state());
        try {
            // JNI copies these existing per-floor arrays synchronously.
            bridge.syncCampaignSnapshot(playerX, playerY, Math.max(0, hero.HP),
                    hero.isAlive(), activeLevelSnapshot.tileTypes, activeLevelSnapshot.solid,
                    activeLevelSnapshot.ballisticaSolid, activeLevelSnapshot.passable,
                    activeLevelSnapshot.avoid, activeLevelSnapshot.staticOccupiedCells,
                    enemyData, items.records());
        } finally {
            // Rust owns shelf destruction; only the Java walkability cache
            // receives the session-local overlay after the original flags are sent.
            applyShelfClearance();
        }

        // Rust may relocate the player to the nearest free cell if a campaign
        // callback has just made the traversed cell blocked (for example, a
        // trap or terrain effect). Mirror that safe position into the original
        // Hero before the next legacy callback or interaction runs.
        float[] reconciled = bridge.state();
        if (hero.isAlive() && reconciled[RustFpsBridge.PLAYER_GROUNDED] > 0.5f) {
            int safeCell = nearestCampaignWalkableCell(
                    reconciled[RustFpsBridge.PLAYER_X],
                    reconciled[RustFpsBridge.PLAYER_Y]);
            int aisle = (int) reconciled[RustFpsBridge.GROCERY_SAFE_CELL];
            if (aisle > 0) safeCell = aisle;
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
    private static final int INTERACTION_MERCHANT = 6;
    private static final int INTERACTION_BUY = 7;
    private static final int INTERACTION_TALK = 8;
    private static final int INTERACTION_CAR = 9;
    private static final int INTERACTION_DUNGEON_UI = 10;
    private static final int INTERACTION_DARTS = 11;
    private static final int INTERACTION_ARCADE = 31;
    private int arcadeCabinetCell;
    private boolean arcadeSpinning;
    private int lastArcadeFrame;

    private void findArcadeCabinet() {
        arcadeCabinetCell = live && bridge != null && Dungeon.level instanceof SurfaceTownLevel
                ? bridge.townArcade(3, 0) : 0;
    }

    private void updateArcadeReels() {
        if (!arcadeSpinning) return;
        int frame = bridge.townArcade(0, 0);
        if (frame == 0) {
            arcadeSpinning = false;
            return;
        }
        if (lastArcadeFrame == frame) return;
        lastArcadeFrame = frame;
        String left = townText("arcade_symbol_" + (frame & 3));
        String middle = townText("arcade_symbol_" + (frame >>> 2 & 3));
        String right = townText("arcade_symbol_" + (frame >>> 4 & 3));
        int settled = frame >>> 6 & 3;
        if (settled == 3) {
            arcadeSpinning = false;
            showFpsHudFeedback(townText("arcade_result", left, middle, right,
                    frame >>> 24 & 15, frame >>> 8 & 65535));
        } else {
            showFpsHudFeedback(townText("arcade_reels", left, middle, right));
        }
    }

    private static final int INTERACTION_SHELF = 14;
    private static final int INTERACTION_CANDLE = 16;
    private static final int INTERACTION_ALCHEMY = 15;
    private static final int INTERACTION_LIFT = 13;
    private static final int INTERACTION_JUKEBOX = 12;

    private static final class FpsInteractionTarget {
        final int cell;
        final int kind;
        final String label;
        final LevelTransition transition;
        final FpsDungeonInteraction dungeonInteraction;
        final Item pickup;

        FpsInteractionTarget(int cell, int kind, String label, LevelTransition transition) {
            this(cell, kind, label, transition, null, null);
        }

        FpsInteractionTarget(int cell, int kind, String label, LevelTransition transition,
                             FpsDungeonInteraction dungeonInteraction, Item pickup) {
            this.cell = cell;
            this.kind = kind;
            this.label = label;
            this.transition = transition;
            this.dungeonInteraction = dungeonInteraction;
            this.pickup = pickup;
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

        int socket = Dungeon.hero.pos;
        if (CeremonialCandle.atSocket(socket) && !CeremonialCandle.occupied(socket)) {
            Item candle = Dungeon.hero.belongings.getItem(CeremonialCandle.class);
            if (candle != null) return new FpsInteractionTarget(socket, INTERACTION_CANDLE,
                    packText("ritual_light"), null, null, candle);
        }

        int lift = (int)state[RustFpsBridge.LIFT_ACTION];
        if (live && lift > 0) {
            return new FpsInteractionTarget(Dungeon.hero.pos, INTERACTION_LIFT,
                    townText("lift_" + lift), null);
        }

        if (activeLevelSnapshot.hasSurfaceCar() && !drivingSurfaceCar
                && Math.hypot(state[RustFpsBridge.PLAYER_X] - 12f,
                        state[RustFpsBridge.PLAYER_Y] - activeLevelSnapshot.surfaceCarCenterY()) <= 3.0) {
            return new FpsInteractionTarget(((int)activeLevelSnapshot.surfaceCarCenterY() - 1) * activeLevelSnapshot.width + 10,
                    INTERACTION_CAR, vehicleText("enter"), null);
        }

        int facing = bridge == null ? -1 : bridge.facingCell();
        FpsInteractionTarget key = reachableKeyTarget(facing);
        if (key != null) return key;
        Item underfoot = campaignPickup.select(Dungeon.level.heaps.get(Dungeon.hero.pos));
        if (underfoot instanceof DriedRose.Petal) return pickupTarget(Dungeon.hero.pos, underfoot);
        int shelf = (int)state[RustFpsBridge.GROCERY_ACTION];
        if (live && shelf > 0) {
            return new FpsInteractionTarget(shelf, INTERACTION_SHELF, townText("shelf"), null);
        }

        // Rust's grid-DDA is authoritative for the first cell crossed by
        // the camera ray. Do not approximate this again with a Java look-ahead
        // distance: that can select the player's own cell near tile boundaries.
        if (bridge != null) {
            int frontCell = facing;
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

    private FpsInteractionTarget reachableKeyTarget(int frontCell) {
        int ownCell = Dungeon.hero.pos;
        Item item = campaignPickup.select(Dungeon.level.heaps.get(frontCell));
        if (item instanceof Key) return pickupTarget(frontCell, item);
        if (ownCell == frontCell) return null;
        item = campaignPickup.select(Dungeon.level.heaps.get(ownCell));
        return item instanceof Key ? pickupTarget(ownCell, item) : null;
    }

    private FpsInteractionTarget pickupTarget(int cell, Item item) {
        return new FpsInteractionTarget(cell, INTERACTION_PICKUP,
                Messages.get(RustFpsScene.class, item instanceof Key ? "take_key"
                        : item instanceof DriedRose.Petal ? "take_petal" : "take_item"),
                null, null, item);
    }

    private FpsInteractionTarget interactionTargetAt(int cell) {
        Level level = Dungeon.level;
        if (level == null || cell < 0 || cell >= level.map.length) {
            return null;
        }

        if (townJukebox != null && townJukebox.reachable(cell, Dungeon.hero.pos)) {
            return new FpsInteractionTarget(cell, INTERACTION_JUKEBOX, townJukebox.text("panel"), null);
        }
        if (arcadeCabinetCell > 0 && cell == arcadeCabinetCell
                && level instanceof SurfaceTownLevel && bridge != null && bridge.townArcade(1, cell) == 1) {
            return new FpsInteractionTarget(cell, INTERACTION_ARCADE, townText("arcade_play"), null);
        }
        if (level instanceof SurfaceTownLevel && level.map[cell] == Terrain.WALL
                && TavernDarts.nativeAtBoard(level.width(), level.height(), Dungeon.hero.pos, cell)) {
            return new FpsInteractionTarget(cell, INTERACTION_DARTS, townText("darts"), null);
        }
        if (level instanceof SurfaceTownLevel && ((SurfaceTownLevel)level).isInnStair(cell)) {
            SurfaceTownLevel town = (SurfaceTownLevel)level;
            return new FpsInteractionTarget(cell, INTERACTION_TRANSITION,
                    townText(town.downstairsInnStair(cell) ? "inn_down" : "inn_up"),
                    town.getTransition(cell));
        }
        if (level instanceof SurfaceTownLevel && ((SurfaceTownLevel)level).residentAt(cell) != null) {
            return new FpsInteractionTarget(cell, INTERACTION_TALK, Messages.get(RustFpsScene.class, "dungeon_talk"), null);
        }
        if (level instanceof SurfaceTownLevel
                && ((SurfaceTownLevel) level).merchantCell() == cell) {
            return new FpsInteractionTarget(cell, INTERACTION_MERCHANT, townText("merchant"), null);
        }
        FpsDungeonInteraction dungeonInteraction = FpsDungeonInteraction.at(cell);
        if (dungeonInteraction != null) {
            return new FpsInteractionTarget(cell, INTERACTION_DUNGEON_UI,
                    dungeonInteraction.label(), null, dungeonInteraction, null);
        }
        Heap heap = level.heaps.get(cell);
        if (heap != null && !heap.hidden) {
            if (level instanceof SurfaceTownLevel && heap.type == Heap.Type.FOR_SALE
                    && heap.size() > 0 && campaignPickup.supports(heap.peek())
                    && ((SurfaceTownLevel)level).merchantCell() >= 0) {
                return new FpsInteractionTarget(cell, INTERACTION_BUY,
                        Messages.get(RustFpsScene.class, "dungeon_buy", Shopkeeper.sellPrice(heap.peek())), null, null, heap.peek());
            }
            Item pickup = campaignPickup.select(heap);
            if (pickup != null) return pickupTarget(cell, pickup);
            // Empty chests are still real world objects. Use Hero's original key,
            // cursed-key, loot and Wraith rules.
            if (Dungeon.hero.canOpenChestForFps(cell)) {
                return new FpsInteractionTarget(cell, INTERACTION_OPEN, townText("open"), null);
            }
        }

        int terrain = level.map[cell];
        if (terrain == Terrain.ALCHEMY && alchemyVesselReachable(cell)) {
            return new FpsInteractionTarget(cell, INTERACTION_ALCHEMY,
                    Messages.get(RustFpsScene.class, "brew"), null);
        }
        if ((terrain == Terrain.LOCKED_DOOR || terrain == Terrain.HERO_LKD_DR
                || terrain == Terrain.CRYSTAL_DOOR || terrain == Terrain.LOCKED_EXIT)
                && Dungeon.hero.canUnlockDoorForFps(cell)) {
            return new FpsInteractionTarget(cell, INTERACTION_UNLOCK, townText("open"), null);
        }

        LevelTransition transition = level.getTransition(cell);
        // Locked floors deliberately hide exits until their normal campaign
        // conditions are met; never send the player into a failed scene handoff.
        if (transition != null && !level.locked
                && supportsDirectFpsTransition(level, transition) && transition.inside(cell)) {
            String label = transition.type == LevelTransition.Type.REGULAR_EXIT
                    || transition.type == LevelTransition.Type.BRANCH_EXIT ? townText("down")
                    : transition.type == LevelTransition.Type.SURFACE ? townText("outside") : townText("up");
            return new FpsInteractionTarget(cell, INTERACTION_TRANSITION, label, transition);
        }
        if (level.map[cell] == Terrain.DOOR) {
            return new FpsInteractionTarget(cell, INTERACTION_DOOR, townText("open"), null);
        }
        return null;
    }

    private void updateInteractionLabel(float[] state) {
        if (interactionLabel == null) {
            return;
        }
        if (dartsEquipped && !inventoryOpen && !radioShopOpen) {
            positionInteractionLabel(new FpsInteractionTarget(-1, INTERACTION_DARTS,
                    townText("darts_world_stow"), null));
            return;
        }
        FpsInteractionTarget target = runtimeFailure == null && !inventoryOpen && !radioShopOpen
                && state[RustFpsBridge.PLAYER_ALIVE] >= 0.5f
                && campaignTransitionTargetCell() < 0 ? currentInteractionTarget(state) : null;
        positionInteractionLabel(target);
    }

    private void positionInteractionLabel(FpsInteractionTarget target) {
        if (interactionLabel == null) return;
        interactionLabel.visible = target != null;
        if (target == null) return;
        FpsHudLayout.Rect button = controls().interact;
        if (button == interactionBounds && interactionWidth == Camera.main.width
                && interactionHeight == Camera.main.height && target.label.equals(interactionLabel.text())) return;
        interactionBounds = button;
        interactionWidth = Camera.main.width;
        interactionHeight = Camera.main.height;
        fitHudLabel(interactionLabel, target.label, button, interactionWidth, interactionHeight);
    }

    private void openJukeboxPanel(int cell) {
        setInventoryOpen(false);
        surfaceShopOpen = false;
        talkingResident = null;
        leaveDarts();
        jukeboxPanelCell = cell;
        jukeboxNotice = "";
        radioShopOpen = true;
    }

    private boolean canUseJukeboxPanel() {
        return jukeboxPanelCell >= 0 && townJukebox != null && Dungeon.hero != null
                && Dungeon.hero.isAlive() && activeLevelSnapshot != null
                && activeLevelSnapshot.isCurrentFloor()
                && townJukebox.reachable(jukeboxPanelCell, Dungeon.hero.pos);
    }

    private void useJukeboxButton(FpsHudLayout.JukeboxButton button) {
        if (button == FpsHudLayout.JukeboxButton.CLOSE || !canUseJukeboxPanel()) {
            closeRadioShop();
            return;
        }
        if (choosingJukeboxFile || button == FpsHudLayout.JukeboxButton.NONE) return;
        jukeboxNotice = "";
        switch (button) {
            case ON: townJukebox.setPowered(true); break;
            case OFF: townJukebox.setPowered(false); break;
            case TOWN: townJukebox.useTownTracks(); break;
            case LOCAL:
                if (Game.platform == null || !Game.platform.supportsLocalAudio()) {
                    jukeboxNotice = townJukebox.text("file_unavailable");
                    break;
                }
                choosingJukeboxFile = true;
                Game.platform.chooseLocalAudio((uri, name) -> {
                    choosingJukeboxFile = false;
                    if (activeCampaignScene != this || !canUseJukeboxPanel()) return;
                    if ((uri != null && !townJukebox.useLocalTrack(uri, name))
                            || (uri == null && name != null)) {
                        jukeboxNotice = townJukebox.text("file_unavailable");
                    }
                });
                break;
            default: break;
        }
    }

    private boolean performFpsInteraction(FpsInteractionTarget target) {
        if (target == null || Dungeon.level == null || Dungeon.hero == null
                || activeLevelSnapshot == null || !Dungeon.hero.isAlive()
                || !activeLevelSnapshot.isCurrentFloor()) {
            return false;
        }

        if (target.kind == INTERACTION_CANDLE) {
            if (!(target.pickup instanceof CeremonialCandle) || target.cell != Dungeon.hero.pos
                    || !Dungeon.hero.belongings.contains(target.pickup)
                    || !placeRitualCandle(target.pickup, Dungeon.hero.belongings.backpack)) return false;
            Item.updateQuickslot();
            showFpsHudFeedback(backpackStatus);
            return true;
        }
        if (target.kind == INTERACTION_DUNGEON_UI) {
            return openCampaignDialogue(target);
        }
        if (target.kind == INTERACTION_JUKEBOX) {
            if (townJukebox == null || !townJukebox.reachable(target.cell, Dungeon.hero.pos)) return false;
            openJukeboxPanel(target.cell);
            return true;
        }
        if (target.kind == INTERACTION_ARCADE) {
            if (!(Dungeon.level instanceof SurfaceTownLevel) || bridge == null
                    || bridge.townArcade(2, target.cell) != 1) return false;
            lastArcadeFrame = 0;
            arcadeSpinning = true;
            updateArcadeReels();
            return true;
        }
        if (target.kind == INTERACTION_DARTS) {
            clearInputState();
            setInventoryOpen(false);
            surfaceShopOpen = false;
            talkingResident = null;
            boolean practice = com.shatteredpixel.shatteredpixeldungeon.Badges.tavernDartsUnlocked();
            dartsEquipped = (bridge.worldDarts(practice ? 3 : 2, target.cell) & 1) != 0;
            if (dartsEquipped) {
                showFpsHudFeedback(townText(practice ? "darts_world_practice" : "darts_world_ready"));
            }
            return dartsEquipped;
        }
        if (target.kind == INTERACTION_CAR) {
            startSurfaceDrive();
            return true;
        }
        if (target.kind == INTERACTION_TALK) {
            if (!(Dungeon.level instanceof SurfaceTownLevel)) return false;
            TownResident resident = ((SurfaceTownLevel)Dungeon.level).residentAt(target.cell);
            if (resident == null) return false;
            openTownDialogue(resident);
            return true;
        }
        if (target.kind == INTERACTION_MERCHANT) {
            if (!(Dungeon.level instanceof SurfaceTownLevel)
                    || ((SurfaceTownLevel)Dungeon.level).merchantCell() != target.cell) return false;
            openSurfaceShop();
            return true;
        }
        if (target.kind == INTERACTION_BUY) {
            Heap heap = Dungeon.level.heaps.get(target.cell);
            if (!(Dungeon.level instanceof SurfaceTownLevel)
                    || ((SurfaceTownLevel)Dungeon.level).merchantCell() < 0
                    || heap == null || heap.hidden || heap.type != Heap.Type.FOR_SALE
                    || heap.size() == 0 || heap.peek() != target.pickup || !campaignPickup.supports(heap.peek())
                    || (target.cell != Dungeon.hero.pos && (bridge == null || target.cell != bridge.facingCell()))) return false;
            Item item = heap.peek();
            int price = Shopkeeper.sellPrice(item);
            if (Dungeon.gold < price) {
                showFpsHudFeedback(townText("gold_required", price));
                return false;
            }
            if (!item.doPickUp(Dungeon.hero, target.cell)) {
                showFpsHudFeedback(townText("pack_full"));
                return false;
            }
            heap.pickUp();
            Dungeon.gold -= price;
            showFpsHudFeedback(townText("purchase", price, Dungeon.gold));
            return true;
        }

        if (target.kind == INTERACTION_PICKUP) {
            if (bridge == null || (target.cell != Dungeon.hero.pos
                    && target.cell != bridge.facingCell())) return false;
            Level floor = Dungeon.level;
            Heap heap = floor.heaps.get(target.cell);
            Item item = campaignPickup.select(heap);
            if (item == null || target.pickup != item) return false;
            String name = item.name();
            if (!item.doPickUp(Dungeon.hero, target.cell)) {
                showFpsHudFeedback(Messages.get(RustFpsScene.class, "pickup_failed", name));
                return false;
            }
            // Remove the accepted instance only, not the top of a pile that
            // might also contain salvage or have changed during its callback.
            if (floor == Dungeon.level && floor.heaps.get(target.cell) == heap
                    && heap.items.contains(item)) heap.remove(item);
            showFpsHudFeedback(Messages.get(RustFpsScene.class,
                    item instanceof Key ? "key_in_journal" : "item_collected", name));
            return true;
        }

        if (target.kind == INTERACTION_OPEN) {
            if (!Dungeon.hero.canOpenChestForFps(target.cell)) return false;
            Heap heap = Dungeon.level.heaps.get(target.cell);
            if (!activeLevelSnapshot.canHostOpeningWraiths(heap)) {
                showFpsHudFeedback(Messages.get(RustFpsScene.class, "container_hostiles_full"));
                return false;
            }
            return Dungeon.hero.openChestForFps(target.cell);
        }

        if (target.kind == INTERACTION_DOOR) {
            return activeLevelSnapshot.openDoorForFps(target.cell);
        }

        if (target.kind == INTERACTION_UNLOCK) {
            boolean bossExit = Dungeon.level.map[target.cell] == Terrain.LOCKED_EXIT;
            boolean unlocked = Dungeon.hero.unlockDoorForFps(target.cell);
            if (bossExit) showFpsHudFeedback(Messages.get(RustFpsScene.class,
                    unlocked ? "boss_exit_unlocked" : "boss_exit_needs_key"));
            return unlocked;
        }

        if (target.kind == INTERACTION_ALCHEMY) {
            return openCampaignAlchemy(target.cell);
        }
        if (target.kind == INTERACTION_TRANSITION) {
            return activateCampaignTransition(target.cell);
        }
        return false;
    }

    private boolean alchemyVesselReachable(int cell) {
        Level floor = Dungeon.level;
        Hero hero = Dungeon.hero;
        return activeLevelSnapshot != null && activeLevelSnapshot.isCurrentFloor()
                && floor != null && hero != null && hero.isAlive()
                && cell >= 0 && cell < floor.length() && floor.map[cell] == Terrain.ALCHEMY
                && floor.distance(hero.pos, cell) <= 1;
    }

    private boolean openCampaignAlchemy(int cell) {
        if (bridge == null || campaignDialogue || Game.switchingScene() || !alchemyVesselReachable(cell)
                || bridge.facingCell() != cell || bridge.state()[RustFpsBridge.PLAYER_GROUNDED] < 0.5f
                || bridge.state()[RustFpsBridge.PLAYER_ALIVE] < 0.5f) {
            return false;
        }
        AlchemistsToolkit.kitEnergy kit = Dungeon.hero.buff(AlchemistsToolkit.kitEnergy.class);
        if (kit != null && kit.isCursed()) {
            showFpsHudFeedback(Messages.get(AlchemistsToolkit.class, "cursed"));
            return false;
        }
        clearInputState();
        positionInteractionLabel(null);
        syncCampaignStateBack();
        openingAlchemy = true;
        AlchemyScene.clearToolkit();
        ShatteredPixelDungeon.switchNoFade(AlchemyScene.class);
        return true;
    }

    void parkAlchemySession(com.watabou.noosa.Scene next) {
        if (openingAlchemy && next instanceof AlchemyScene && bridge != null
                && activeLevelSnapshot != null && activeLevelSnapshot.isCurrentFloor()) {
            ((AlchemyScene) next).retainFpsSession(new AlchemyPause(this));
            bridge = null;
        }
    }

    private boolean openCampaignDialogue(FpsInteractionTarget target) {
        FpsDungeonInteraction interaction = target.dungeonInteraction;
        if (bridge == null || interaction == null || campaignDialogue || Game.switchingScene()
                || (target.cell != Dungeon.hero.pos && target.cell != bridge.facingCell())
                || !interaction.stillValid()) {
            return false;
        }
        clearInputState();
        positionInteractionLabel(null);
        Dungeon.hero.interrupt();
        campaignDialogue = true;
        campaignDialogueReady = false;
        campaignDialogueQuietFrame = false;
        if (!interaction.open(activeLevelSnapshot.reservedGhostBoss)) {
            campaignDialogue = false;
            return false;
        }
        // NPCs schedule their original callbacks on the render queue. Keep input
        // locked until those callbacks have had a chance to attach a window.
        Game.runOnRenderThread(() -> campaignDialogueReady = true);
        return true;
    }

    public static boolean isCampaignDialogueOpen() {
        return activeCampaignScene != null && activeCampaignScene.campaignDialogue
                && Game.scene() == activeCampaignScene;
    }

    static boolean showCampaignWindow(Window window) {
        if (!isCampaignDialogueOpen()) return false;
        RustFpsScene fps = (RustFpsScene)Game.scene();
        if (Game.switchingScene()) {
            window.destroy();
        } else {
            fps.addToFront(window);
            fps.campaignDialogueQuietFrame = false;
        }
        return true;
    }

    /** Keep the camera, movement and Rust combat paused through nested quest/trade windows. */
    private void updateCampaignDialogue() {
        if (!campaignDialogue || !campaignDialogueReady) return;
        for (Gizmo member : members) {
            if (member instanceof Window) {
                campaignDialogueQuietFrame = false;
                return;
            }
        }
        // E.g. closing the first Imp page schedules a second page for the next frame.
        if (!campaignDialogueQuietFrame) {
            campaignDialogueQuietFrame = true;
            return;
        }
        campaignDialogue = false;
        if (townTradeStartGold >= 0) {
            int change = Dungeon.gold - townTradeStartGold;
            townTradeStartGold = -1;
            if (change != 0) showFpsHudFeedback(townText(change > 0 ? "sold" : "bought_back",
                    Math.abs(change), Dungeon.gold));
        }
        clearInputState();
        bridge.resetClock();
        float[] state = bridge.state();
        syncCampaignChangesToRust(state[RustFpsBridge.PLAYER_X], state[RustFpsBridge.PLAYER_Y]);
    }

    private void openSelectedQuickSlotBag(Bag bag) {
        if (bag == null || Dungeon.hero == null || Dungeon.hero.belongings == null
                || !isCampaignItemOwned(bag) || backpackView == null) {
            backpackStatus = packText("missing_bag");
            return;
        }
        backpackBagStack.add(backpackView);
        backpackView = bag;
        selectedBackpackReference = null;
        backpackScrollOffset = 0;
        assigningQuickSlotItem = null;
        clearInputState();
        backpackStatus = packText("opened", bag.name());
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
        Item item = assigningQuickSlotItem;
        if (slot < 0 || slot >= QuickSlot.SIZE || item == null
                || Dungeon.hero == null || Dungeon.hero.belongings == null
                || !isCampaignItemOwned(item)) {
            backpackStatus = packText("missing_item");
            assigningQuickSlotItem = null;
            return false;
        }
        Dungeon.quickslot.setSlot(slot, item);
        Item.updateQuickslot();
        refreshTacticalItems();
        assigningQuickSlotItem = null;
        backpackStatus = packText("assigned", slot + 1);
        showFpsHudFeedback(backpackStatus);
        return true;
    }

    private void equipSelectedBackpackItem() {
        if (rejectSleepingAction()) return;
        Item item = selectedBackpackItem();
        if (!(item instanceof EquipableItem) || Dungeon.hero == null) {
            backpackStatus = packText("select_gear");
            return;
        }
        equipCampaignItem((EquipableItem)item);
    }

    /**
     * Reuse the campaign equipment APIs without ticking the legacy turn queue.
     * The in-scene modal also hosts the original Warrior seal choice.
     */
    private boolean equipCampaignItem(EquipableItem item) {
        Hero hero = Dungeon.hero;
        if (item == null || hero == null || hero.belongings == null
                || Dungeon.level == null || !hero.isAlive()
                || !isCampaignItemOwned(item)) {
            backpackStatus = packText("operator");
            return false;
        }

        int ownQuickSlot = Dungeon.quickslot.getSlot(item);
        int replacedQuickSlot = -1;
        boolean success;
        if (isCampaignGearEquipped(item)) {
            success = runCampaignGearMutationWithoutTurn(hero,
                    () -> item.doUnequip(hero, true, false));
            if (!success) {
                backpackStatus = packText("blocked");
                return false;
            }
            if (ownQuickSlot >= 0 && isCampaignItemOwned(item)) {
                Dungeon.quickslot.setSlot(ownQuickSlot, item);
            }
            Item.updateQuickslot();
            backpackStatus = hero.belongings.backpack.contains(item)
                    ? packText("stored") : packText("dropped_full");
            showFpsHudFeedback(backpackStatus);
            selectedBackpackReference = null;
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
                    backpackStatus = packText("weapons_full");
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
            boolean sealPrompt = armor.offersSealTransferFrom(hero, oldArmor);
            if (sealPrompt) {
                if (campaignDialogue || activeCampaignScene != this || Game.scene() != this
                        || Game.switchingScene()) return false;
                clearInputState();
                positionInteractionLabel(null);
                campaignDialogue = campaignDialogueReady = true;
                campaignDialogueQuietFrame = false;
            }
            replacedQuickSlot = oldArmor == null ? -1 : Dungeon.quickslot.getSlot(oldArmor);
            success = runCampaignGearMutationWithoutTurn(hero, () -> armor.doEquip(hero));
            if (sealPrompt) {
                if (success && inventoryOpen) setInventoryOpen(false);
                if (!success) campaignDialogue = campaignDialogueReady = false;
            }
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
                backpackStatus = packText("misc_full");
                return false;
            }
            success = runCampaignGearMutationWithoutTurn(hero,
                    () -> misc.doEquip(hero));
        } else {
            backpackStatus = packText("unsupported_gear");
            return false;
        }

        if (!success) {
            backpackStatus = packText("equip_failed");
            return false;
        }
        if (ownQuickSlot >= 0 && isCampaignItemOwned(item)) {
            Dungeon.quickslot.setSlot(ownQuickSlot, item);
        } else if (replacedQuickSlot >= 0 && isCampaignItemOwned(item)
                && item.defaultAction() != null) {
            Dungeon.quickslot.setSlot(replacedQuickSlot, item);
        }
        Item.updateQuickslot();
        selectedBackpackReference = null;
        assigningQuickSlotItem = null;
        backpackStatus = packText("equipped", item.name());
        showFpsHudFeedback(backpackStatus);
        syncCampaignWorldAfterInventoryMutation();
        return true;
    }

    // Input and drawing must use the same safe-area transform, including after rotation.
    private FpsHudLayout.PackLayout cachedPack;
    private FpsHudLayout.Controls cachedPackControls;
    private float cachedPackWidth, cachedPackHeight;

    private FpsHudLayout.PackLayout packLayout(float width, float height) {
        FpsHudLayout.Controls pads = controls();
        if (cachedPack == null || cachedPackControls != pads || width != cachedPackWidth || height != cachedPackHeight) {
            cachedPackControls = pads;
            cachedPackWidth = width;
            cachedPackHeight = height;
            cachedPack = new FpsHudLayout.PackLayout(width, height, pads);
        }
        return cachedPack;
    }

    private boolean handleBackpackTap(int screenX, int screenY, float width, float height) {
        if (Dungeon.hero == null || Dungeon.hero.belongings == null
                || Dungeon.level == null || backpackView == null) {
            return false;
        }
        FpsHudLayout.PackLayout pack = packLayout(width, height);
        float panelWidth = pack.width, panelHeight = pack.height;
        float panelX = pack.x, panelY = pack.y;
        float bottomY = height - screenY;
        if (screenX < panelX || screenX > panelX + panelWidth
                || bottomY < panelY || bottomY > panelY + panelHeight) {
            return false;
        }

        int action = pack.actionAt(screenX, bottomY);
        if (action >= 0) {
            if (action == 0) {
                useSelectedBackpackItem();
            } else if (action == 1) {
                equipSelectedBackpackItem();
            } else if (action == 2) {
                dropSelectedBackpackItem();
            } else if (action == 3) {
                Item selected = selectedBackpackItem();
                if (selected == null || !isCampaignItemOwned(selected)) {
                    backpackStatus = packText("select");
                } else {
                    assigningQuickSlotItem = selected;
                    backpackStatus = packText("choose_slot", QuickSlot.SIZE);
                }
            } else if (selectedBackpackItem() instanceof Bag
                    && backpackView.items.contains(selectedBackpackItem())) {
                openSelectedBackpackBag();
            } else if (!backpackBagStack.isEmpty()) {
                backpackView = backpackBagStack.remove(backpackBagStack.size() - 1);
                selectedBackpackReference = null;
                backpackScrollOffset = 0;
                assigningQuickSlotItem = null;
                backpackStatus = packText("returned", backpackView.name());
            } else {
                setInventoryOpen(false);
                backpackStatus = packText("closed");
            }
            return true;
        }

        int index = pack.rowAt(screenX, bottomY, backpackScrollOffset, backpackDisplayCount());
        if (index >= 0) {
            Item selected = backpackDisplayItemAt(index);
            selectedBackpackReference = selected;
            assigningQuickSlotItem = null;
            backpackStatus = selected == null ? packText("select")
                    : selected instanceof TavernBottle ? ((TavernBottle)selected).label()
                    : selected.name().toUpperCase(java.util.Locale.ROOT);
            return true;
        }
        return true;
    }

    private Item selectedBackpackItem() {
        Item selected = selectedBackpackReference;
        if (selected == null || backpackView == null || !isCampaignItemOwned(selected)) return null;
        if (backpackView.items.contains(selected)
                || (isRootBackpackView() && isCampaignGearEquipped(selected))) return selected;
        return null;
    }

    private void useSelectedBackpackItem() {
        if (rejectSleepingAction()) return;
        Item item = selectedBackpackItem();
        if (useTacticalItem(item)) return;
        if (item == null || Dungeon.hero == null) {
            backpackStatus = packText("select");
        } else if (isFieldThrowable(item)) {
            if (redMoon || bridge == null || bridge.moonSealed()) return;
            setInventoryOpen(false);
            requestFieldThrow(item);
        } else if (item instanceof OperatorRadio) {
            openRadioShop();
            backpackStatus = packText("radio");
        } else if (item instanceof RadioMedkit) {
            useRadioMedkitInternal((RadioMedkit)item);
            selectedBackpackReference = null;
            backpackStatus = radioShopStatus;
        } else if (item instanceof Food) {
            if (((Food)item).useForFps(Dungeon.hero)) {
                selectedBackpackReference = null;
                Item.updateQuickslot();
                backpackStatus = packText("eaten");
                showFpsHudFeedback(backpackStatus);
                syncCampaignWorldAfterInventoryMutation();
            } else {
                backpackStatus = packText("food_unsupported");
            }
        } else {
            // Legacy potions, wands and thrown items can open targeting windows,
            // play 2D-only effects, or spend an actor turn. They stay gated until an
            // item-specific real-time adapter is implemented.
            backpackStatus = packText("unsupported");
        }
    }

    private boolean placeRitualCandle(Item item, Bag bag) {
        int cell = Dungeon.hero.pos;
        if (!CeremonialCandle.atSocket(cell) || CeremonialCandle.occupied(cell)
                || activeLevelSnapshot == null || !activeLevelSnapshot.hasReservedEnemySlots()) {
            backpackStatus = packText("ritual_busy");
            return false;
        }
        CeremonialCandle candle = (CeremonialCandle)item.detach(bag);
        if (candle == null) {
            backpackStatus = packText("detach");
            return false;
        }
        Dungeon.level.drop(candle, cell);
        candle.placedInFps();
        backpackStatus = packText("ritual_lit");
        return true;
    }

    private void dropSelectedBackpackItem() {
        if (rejectSleepingAction()) return;
        Item item = selectedBackpackItem();
        if (item == null || Dungeon.hero == null || backpackView == null) {
            backpackStatus = packText("select");
            return;
        }
        Hero hero = Dungeon.hero;
        if (!item.actions(hero).contains(Item.AC_DROP)) {
            backpackStatus = packText("no_drop");
            return;
        }
        if (item instanceof EquipableItem && isCampaignGearEquipped(item)) {
            boolean unequipped = runCampaignGearMutationWithoutTurn(hero,
                    () -> ((EquipableItem)item).doUnequip(hero, true, false));
            if (!unequipped) {
                backpackStatus = packText("cursed");
                return;
            }
        }

        // A full backpack causes EquipableItem.doUnequip() to place the item
        // directly on the floor. Do not detach or drop it a second time.
        if (item instanceof CeremonialCandle && CeremonialCandle.atSocket(hero.pos)) {
            if (!placeRitualCandle(item, backpackView)) return;
        } else if (backpackView.items.contains(item)) {
            Item dropped = item instanceof CeremonialCandle ? item.detach(backpackView) : item.detachAll(backpackView);
            if (dropped == null) {
                backpackStatus = packText("detach");
                return;
            }
            Heap heap = Dungeon.level.drop(dropped, hero.pos);
            if (heap != null && heap.sprite != null) {
                heap.sprite.drop(hero.pos);
            }
            backpackStatus = packText(dropped instanceof CeremonialCandle ? "ritual_hint" : "dropped");
        } else {
            backpackStatus = packText("full_drop");
        }
        selectedBackpackReference = null;
        assigningQuickSlotItem = null;
        Item.updateQuickslot();
        syncCampaignWorldAfterInventoryMutation();
    }

    private void openSelectedBackpackBag() {
        Item item = selectedBackpackItem();
        if (!(item instanceof Bag) || backpackView == null || !backpackView.items.contains(item)) {
            backpackStatus = packText("select_bag");
            return;
        }
        Bag bag = (Bag)item;
        backpackBagStack.add(backpackView);
        backpackView = bag;
        selectedBackpackReference = null;
        backpackScrollOffset = 0;
        assigningQuickSlotItem = null;
        backpackStatus = packText("opened", bag.name());
    }

    private static String vehicleText(String key, Object... args) {
        return Messages.get(RustFpsScene.class, "vehicle_" + key, args);
    }

    private void startSurfaceDrive() {
        if (bridge == null || activeLevelSnapshot == null || !activeLevelSnapshot.isCurrentFloor()
                || !activeLevelSnapshot.hasSurfaceCar() || Dungeon.hero == null
                || !Dungeon.hero.isAlive()) return;
        // Always resume the existing player position and campaign when leaving the test drive.
        if (Dungeon.hero.tavernStrength() != 0) {
            showFpsHudFeedback(vehicleText("impaired"));
            return;
        }
        if (!bridge.beginSurfaceVehicle(activeLevelSnapshot.vehicleBlockedCells())
                || !bridge.stepSurfaceVehicle(0f, 0f, 0f, false, false, vehicleFrame)) {
            bridge.endSurfaceVehicle();
            showFpsHudFeedback(vehicleText("unavailable"));
            return;
        }
        // The campaign is paused. Freeze the unchanged payload once per drive.
        System.arraycopy(bridge.state(), 0, vehicleRenderState, 0, RustFpsBridge.DEBRIS_COUNT);
        drivingSurfaceCar = true;
        hoodCamera = false;
        clearInputState();
        positionInteractionLabel(null);
        if (audio != null) audio.updateVehicle(true, 0f,
                vehicleFrame[RustFpsBridge.VEHICLE_TOP_SPEED], 0f, false);
    }

    private void stopSurfaceDrive(boolean audible) {
        drivingSurfaceCar = false;
        clearInputState();
        if (audio != null) {
            if (audible) audio.updateVehicle(false, 0f, 0f, 0f, false);
            else audio.suspendVehicle();
        }
        if (bridge != null) {
            bridge.endSurfaceVehicle();
            bridge.resetClock();
            updateInteractionLabel(bridge.state());
        }
    }

    private void updateSurfaceDrive(float keyboardPedal, float keyboardSteer) {
        if (interactPressed || Gdx.input.isKeyJustPressed(Input.Keys.G)
                || Gdx.input.isKeyJustPressed(Input.Keys.ENTER)
                || Gdx.input.isKeyJustPressed(Input.Keys.ESCAPE)) {
            stopSurfaceDrive(true);
            return;
        }
        if (flashlightTogglePressed || Gdx.input.isKeyJustPressed(Input.Keys.F)
                || Gdx.input.isKeyJustPressed(Input.Keys.V)) {
            hoodCamera = !hoodCamera;
        }
        flashlightTogglePressed = false;
        carShownPedal = keyboardPedal != 0f ? keyboardPedal : carTouchPedal;
        carShownSteer = keyboardSteer != 0f ? keyboardSteer : carTouchSteer;
        carShownBrake = Gdx.input.isKeyPressed(Input.Keys.SPACE);
        if (!bridge.stepSurfaceVehicle(Game.elapsed, carShownPedal, carShownSteer,
                carShownBrake, hoodCamera, vehicleFrame)) {
            stopSurfaceDrive(false);
            showFpsHudFeedback(vehicleText("unavailable"));
            return;
        }
        if (townJukebox != null) {
            townJukebox.listen(vehicleFrame[0], vehicleFrame[1],
                    vehicleFrame[RustFpsBridge.VEHICLE_CAMERA_YAW], true);
        }
        if (audio != null) audio.updateVehicle(true, vehicleFrame[RustFpsBridge.VEHICLE_SPEED],
                vehicleFrame[RustFpsBridge.VEHICLE_TOP_SPEED], carShownBrake ? 0f : carShownPedal,
                vehicleFrame[RustFpsBridge.VEHICLE_IMPACT] != 0f);
    }

    private float[] surfaceDriveRenderState() {
        float[] state = vehicleRenderState;
        int chips = (int) vehicleFrame[RustFpsBridge.VEHICLE_DEBRIS_COUNT];
        state[RustFpsBridge.DEBRIS_COUNT] = chips;
        if (chips > 0) {
            System.arraycopy(vehicleFrame, RustFpsBridge.VEHICLE_DEBRIS_COUNT + 1,
                    state, RustFpsBridge.DEBRIS_START, chips * RustFpsBridge.DEBRIS_STRIDE);
        }
        state[RustFpsBridge.PLAYER_X] = vehicleFrame[0];
        state[RustFpsBridge.PLAYER_Y] = vehicleFrame[1];
        state[RustFpsBridge.PLAYER_YAW] = vehicleFrame[RustFpsBridge.VEHICLE_CAMERA_YAW];
        state[RustFpsBridge.RENDER_CAMERA_YAW] = vehicleFrame[RustFpsBridge.VEHICLE_CAMERA_YAW];
        state[RustFpsBridge.RENDER_CAMERA_PITCH] = vehicleFrame[RustFpsBridge.VEHICLE_CAMERA_PITCH];
        state[RustFpsBridge.RENDER_CAMERA_ROLL] = 0f;
        state[RustFpsBridge.RENDER_CAMERA_OFFSET_X] = 0f;
        state[RustFpsBridge.RENDER_CAMERA_POSITION_X] = vehicleFrame[RustFpsBridge.VEHICLE_CAMERA_X];
        state[RustFpsBridge.RENDER_CAMERA_POSITION_Y] = vehicleFrame[RustFpsBridge.VEHICLE_CAMERA_Y];
        state[RustFpsBridge.RENDER_CAMERA_POSITION_Z] = vehicleFrame[RustFpsBridge.VEHICLE_CAMERA_Z];
        state[RustFpsBridge.MUZZLE_FLASH] = 0f;
        state[RustFpsBridge.FLASHLIGHT_ON] = 0f;
        return state;
    }

    private boolean canResetShop() {
        return live && Dungeon.level instanceof SurfaceTownLevel
                && bridge.state()[RustFpsBridge.GROCERY_MASK] > 0f;
    }

    private void resetShop() {
        if (!canResetShop() || activeLevelSnapshot == null || !activeLevelSnapshot.isCurrentFloor()) return;
        if (!bridge.shelfOverlay(true, shelfCells)) {
            showFpsHudFeedback(townText("clear_shelves"));
            return;
        }
        clearedShelves.clear();
        lastCleared = 0;
        ((SurfaceTownLevel)Dungeon.level).fpsShelfMask(0);
        syncCampaignWorldAfterInventoryMutation();
        showFpsHudFeedback(townText("restored_shelves"));
    }

    private long corrosiveImmunity() {
        long immune = excludesCorrosion(Dungeon.hero) ? 1L : 0L;
        Mob[] roster = activeLevelSnapshot.enemyRefs;
        for (int i = 0; i < roster.length; i++) {
            if (excludesCorrosion(roster[i])) immune |= 1L << (i + 1);
        }
        return immune;
    }

    private static boolean excludesCorrosion(Char actor) {
        return actor == null || actor.isImmune(CorrosiveGas.class) || actor.isImmune(Corrosion.class);
    }

    private void requestPotionThrow(Item item) {
        boolean corrosive = item instanceof PotionOfCorrosiveGas;
        int appearance = corrosive ? FpsExoticPotionCatalog.visualLabel(item) : tacticalAppearance(item);
        if (bridge != null && bridge.moonSealed()) return;
        if (!(item instanceof Potion) || !tacticalInputAvailable() || !isCampaignItemOwned(item)
                || tacticalScrollSource != null || tacticalScrollToken != 0
                || bridge.throwVisible() || appearance < 0
                || corrosive && (activeLevelSnapshot == null || !activeLevelSnapshot.isCurrentFloor())) {
            showFpsHudFeedback("POTION THROW UNAVAILABLE");
            return;
        }
        int token = corrosive
                ? bridge.reserveCorrosiveThrow(appearance, item.quantity(), Dungeon.scalingDepth(), corrosiveImmunity())
                : bridge.reservePotionThrow(Potion.fpsMapping(), Scroll.fpsMapping(), appearance, item.quantity());
        if (token <= 0) {
            showFpsHudFeedback("THIS POTION CANNOT BE THROWN IN FPS YET");
            return;
        }
        Bag pack = Dungeon.hero.belongings.backpack;
        Item spent = null;
        try {
            spent = item.detach(pack);
        } finally {
            if (bridge.confirmThrow(token, spent != null)) {
                pendingThrownPotion = (Potion)spent;
                showFpsHudFeedback("POTION THROWN");
                Item.updateQuickslot();
            } else if (spent != null) {
                spent.collect(pack);
            }
        }
        refreshTacticalItems();
    }

    private static boolean isFieldThrowable(Item item) {
        return item instanceof F1 || (item instanceof Bomb && ((Bomb)item).fuse == null);
    }

    private static Item defaultFieldThrow(Hero owner) {
        Item grenade = owner.belongings.getItem(F1.class);
        if (grenade != null && grenade.quantity() > 0) return grenade;
        for (Item item : owner.belongings.backpack) {
            if (isFieldThrowable(item) && item.quantity() > 0) return item;
        }
        return null;
    }

    private void requestFieldThrow(Item item) {
        if (redMoon || pendingFieldThrow != null || !isFieldThrowable(item)) return;
        if (bridge != null && bridge.moonSealed()) return;
        if (tacticalScrollSource != null || tacticalScrollToken != 0) {
            showFpsHudFeedback("FINISH OR CANCEL SCROLL FIRST");
            return;
        }
        if (bridge == null || bridge.throwVisible()) {
            showFpsHudFeedback("THROW IN PROGRESS");
            return;
        }
        pendingFieldThrow = item;
    }

    private void requestThrow(Item stack) {
        if (redMoon || bridge == null || bridge.moonSealed()
                || tacticalScrollSource != null || tacticalScrollToken != 0) return;
        if (activeLevelSnapshot == null || !activeLevelSnapshot.isCurrentFloor() || Dungeon.hero == null) return;
        Hero owner = Dungeon.hero;
        Bag pack = owner.belongings.backpack;
        if (!isFieldThrowable(stack) || stack.quantity() <= 0 || !pack.contains(stack)) {
            showFpsHudFeedback(packText("empty"));
            return;
        }
        int effect = stack instanceof Firebomb ? 1 : stack instanceof FrostBomb ? 2
                : stack instanceof SmokeBomb ? 3 : stack instanceof FlashBangBomb ? 4 : 0;
        int token = effect == 0 ? bridge.reserveThrow(stack.quantity())
                : bridge.reserveBomb(stack.quantity(), effect);
        if (token <= 0) return;
        Item spent = null;
        try {
            spent = stack.detach(pack);
        } finally {
            if (!bridge.confirmThrow(token, spent != null) && spent != null) spent.collect(pack);
        }
        throwStack = defaultFieldThrow(owner);
        refreshTacticalItems();
    }

    private void leaveMode() {
        if (runtimeFailure == null && (chasmFalling() || inCabin
                || (bridge != null && bridge.throwVisible()))) return;
        if (drivingSurfaceCar) stopSurfaceDrive(false);
        clearInputState();
        finishTacticalScroll();
        syncCampaignStateBack();
        if (activeLevelSnapshot != null && Dungeon.hero != null
                && com.shatteredpixel.shatteredpixeldungeon.windows.WndResurrect.instance != null) {
            // Preserve the original Ankh selection without starting a classic world.
            returnArtifactRechargeTo2D();
            returnPrismTo2D();
            returnCleansingTo2D();
            returnMagicalSightTo2D();
            returnBarkskinTo2D();
            returnArcaneArmorTo2D();
            returnAntiMagicTo2D();
            returnIcyTouchTo2D();
            returnBarrierTo2D();
            captureRealtimeStatus(Dungeon.hero);
            RustGameModeBridge.leaveFpsMode();
            ShatteredPixelDungeon.switchNoFade(FpsRecoveryScene.class);
            return;
        }
        if (activeLevelSnapshot != null && activeLevelSnapshot.isCurrentFloor()
                && Dungeon.hero != null && Dungeon.hero.isAlive()) {
            try {
                Dungeon.saveAll();
                com.shatteredpixel.shatteredpixeldungeon.Badges.saveGlobal();
                com.shatteredpixel.shatteredpixeldungeon.journal.Journal.saveGlobal();
            } catch (java.io.IOException error) {
                campaignStateSynced = false;
                ShatteredPixelDungeon.reportException(error);
                backpackStatus = packText("save_fail");
                setInventoryOpen(true);
                return;
            }
        }
        RustGameModeBridge.leaveFpsMode();
        ShatteredPixelDungeon.switchNoFade(TitleScene.class);
    }

    @Override
    public void update() {
        super.update();
        if (ascensionPromptOpen() || reunionVignette != null || bridge == null || runtimeFailure != null) {
            return;
        }
        if (presentYogGate()) return;
        if (clawMetrics[0] != Gdx.graphics.getWidth() || clawMetrics[1] != Gdx.graphics.getHeight()
                || clawMetrics[2] != Gdx.graphics.getSafeInsetLeft()
                || clawMetrics[3] != Gdx.graphics.getSafeInsetTop()
                || clawMetrics[4] != Gdx.graphics.getSafeInsetRight()
                || clawMetrics[5] != Gdx.graphics.getSafeInsetBottom()) refreshClawHud();

        // Preview is paused, like the original DEV console; only the detached
        // Rust camera responds to touch, never gameplay movement or attacks.
        if (dzekInspectionOpen()) {
            if (!dzekInspectionAvailable() || Gdx.input.isKeyJustPressed(Input.Keys.ESCAPE)
                    || Gdx.input.isKeyJustPressed(Input.Keys.F8)) {
                closeDzekInspection();
            } else if (dzekFlying() && touchInput != null) {
                touchInput.flyInspector(Game.elapsed);
            }
            return;
        }

        if (devConsoleOpen && (!devAvailable() || Gdx.input.isKeyJustPressed(Input.Keys.ESCAPE))) {
            toggleDevConsole();
        }
        if (!campaignDialogue && !inCabin && !drivingSurfaceCar && !chasmFalling()
                && Gdx.input.isKeyJustPressed(Input.Keys.F8)) toggleDevConsole();
        if (devConsoleOpen) return;

        if (touchInput != null) touchInput.tacticalHoldTick();
        if (tacticalWheelOpen
                && (!tacticalInputAvailable() || Gdx.input.isKeyJustPressed(Input.Keys.ESCAPE))) {
            if (touchInput != null) touchInput.closeTacticalWheel();
            else tacticalWheelOpen = false;
        }
        // The wheel owns only its selection pointer. Other fingers and the
        // fixed-step clock continue normally, including movement and firing.

        if (campaignDialogue) {
            try {
                updateCampaignDialogue();
            } catch (RuntimeException error) {
                runtimeFailure = error;
                Gdx.app.error("RustFpsScene", "Campaign dialogue reconciliation failed", error);
            }
            return;
        }

        if (inCabin && hasValidFpsFrame) {
            int phase = bridge.campaignLift(0, liftCell, Game.elapsed);
            if (phase == 2) {
                boolean valid = activeLevelSnapshot != null && activeLevelSnapshot.isCurrentFloor()
                        && Dungeon.level.getTransition(liftCell) == liftTransition
                        && isCampaignLift(liftTransition);
                if (!valid || !activateCampaignTransition(liftCell, null, true)) {
                    bridge.campaignLift(-2, -1, 0f);
                    inCabin = false;
                    showFpsHudFeedback(townText("lift_unavailable"));
                }
                liftTransition = null;
            } else if (phase == 0) {
                inCabin = false;
                clearInputState();
                if (audio != null) {
                    float[] landed = bridge.state();
                    audio.updateFrame(RustFpsBridge.EVENT_LIFT_ARRIVE, 0,
                            landed[RustFpsBridge.PLAYER_X], landed[RustFpsBridge.PLAYER_Y],
                            landed[RustFpsBridge.PLAYER_YAW]);
                }
            }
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

        if (drivingSurfaceCar) {
            updateSurfaceDrive(forward, right);
            return;
        }

        final boolean controlsAvailable = !inCabin && !chasmFalling() && !bridge.moonCinematic();
        boolean sprint = Gdx.input.isKeyPressed(Input.Keys.SHIFT_LEFT)
                || Gdx.input.isKeyPressed(Input.Keys.SHIFT_RIGHT)
                || (touchInput != null && touchInput.movementSprinting);
        if (jukeboxPanelCell >= 0 && Gdx.input.isKeyJustPressed(Input.Keys.ESCAPE)) {
            closeRadioShop();
        }
        if (dartsEquipped && (Gdx.input.isKeyJustPressed(Input.Keys.ESCAPE)
                || Dungeon.hero == null || !Dungeon.hero.isAlive() || activeLevelSnapshot == null
                || !activeLevelSnapshot.isCurrentFloor() || !controlsAvailable || playerAsleep()
                || inventoryOpen || radioShopOpen)) {
            leaveDarts();
        }
        if (controlsAvailable && !radioShopOpen && Gdx.input.isKeyJustPressed(Input.Keys.I)) {
            setInventoryOpen(!inventoryOpen);
        }
        boolean flashlightToggle = controlsAvailable && !inventoryOpen && !radioShopOpen
                && (flashlightTogglePressed || Gdx.input.isKeyJustPressed(Input.Keys.F));
        boolean interactionRequested = controlsAvailable && !inventoryOpen && !radioShopOpen
                && !playerAsleep()
                && (interactPressed || Gdx.input.isKeyJustPressed(Input.Keys.G)
                || Gdx.input.isKeyJustPressed(Input.Keys.ENTER));
        interactPressed = false;
        if (dartsEquipped && interactionRequested) {
            leaveDarts();
            interactionRequested = false;
        }
        if (!tacticalWheelOpen && tacticalInputAvailable()
                && Gdx.input.isKeyJustPressed(Input.Keys.Q)) {
            resolveTacticalGesture(0f, 0f, 0f);
        }
        boolean fireAllowed = controlsAvailable && !inventoryOpen && !radioShopOpen
                && !playerAsleep() && bridge.state()[RustFpsBridge.PLAYER_ALIVE] > 0.5f;
        if (fireAllowed && Gdx.input.isKeyJustPressed(Input.Keys.SPACE)) {
            fireInput.queuePress();
        }
        boolean fire = fireAllowed && bridge.state()[RustFpsBridge.LIFT_ACTION] < 2f
                && fireInput.active(Gdx.input.isKeyPressed(Input.Keys.SPACE));
        if (dartsEquipped) {
            if (fire && !dartTriggerHeld) bridge.worldDarts(1, 0);
            dartTriggerHeld = fire;
            fire = false;
        }
        boolean reload = !dartsEquipped && tacticalScrollToken == 0 && fireAllowed
                && (reloadPressed || Gdx.input.isKeyJustPressed(Input.Keys.R));
        boolean weaponSwitch = !dartsEquipped && tacticalScrollToken == 0 && fireAllowed
                && (weaponSwitchPressed || Gdx.input.isKeyJustPressed(Input.Keys.T));
        boolean leanLeft = !inventoryOpen && !radioShopOpen
                && (leanLeftHeld || Gdx.input.isKeyPressed(Input.Keys.Z));
        boolean leanRight = !inventoryOpen && !radioShopOpen
                && (leanRightHeld || Gdx.input.isKeyPressed(Input.Keys.E));
        float leanAxis = (leanRight ? 1.0f : 0.0f) - (leanLeft ? 1.0f : 0.0f);
        if (inventoryOpen || radioShopOpen) {
            forward = 0.0f;
            right = 0.0f;
            lookDeltaX = 0.0f;
            lookDeltaY = 0.0f;
        }

        FpsInteractionTarget tool = live && interactionRequested && fireAllowed
                ? currentInteractionTarget(bridge.state()) : null;
        boolean lift = tool != null && tool.kind == INTERACTION_LIFT;
        boolean shelf = tool != null && tool.kind == INTERACTION_SHELF;
        if (lift || shelf) interactionRequested = false;
        boolean parry = !dartsEquipped && fireAllowed && showParry()
                && (parryPressed || Gdx.input.isKeyJustPressed(Input.Keys.V));
        parryPressed = false;
        if (fireAllowed && resetShelvesPressed) resetShop();
        resetShelvesPressed = false;
        if (!dartsEquipped && fireAllowed && (pendingFieldThrow != null || Gdx.input.isKeyJustPressed(Input.Keys.H))) {
            requestThrow(pendingFieldThrow != null ? pendingFieldThrow : throwStack);
        }
        pendingFieldThrow = null;
        int previousMask = (int)bridge.state()[RustFpsBridge.GROCERY_MASK];
        boolean jump = fireAllowed && (jumpPressed || Gdx.input.isKeyJustPressed(Input.Keys.J));
        jumpPressed = false;
        try {
            int playerDefenseSkill = !redMoon && Dungeon.hero != null ? Dungeon.hero.fpsDefenseSkill() : 5;
            float playerDefenseRollMultiplier = !redMoon && Dungeon.hero != null
                    ? Dungeon.hero.fpsDefenseRollMultiplier() : 1.0f;
            float[] enemyAttackRollMultipliers = activeLevelSnapshot != null
                    && activeLevelSnapshot.isCurrentFloor()
                    ? activeLevelSnapshot.captureCurrentEnemyAttackRollMultipliers()
                    : NO_ENEMY_ROLLS;
            diagnosticFrames++;
            markEarlyFrame("simulation begin");
            bridge.setTavernImpairment(redMoon || Dungeon.hero == null ? 0 : Dungeon.hero.tavernStrength());
            bridge.setTavernRollScale(SPDSettings.screenShake() / 4f);
            FpsHudLayout.Controls previousLayout = controls();
            validateTacticalScroll();
            importCampaignBarrier();
            boolean canAim = fireAllowed && hasSight() && !weaponSwitch && !tacticalWheelOpen;
            if (!canAim) sightToggle = false;
            bridge.requestSight(canAim && (sightToggle || Gdx.input.isKeyPressed(Input.Keys.C)
                    || Gdx.input.isButtonPressed(Input.Buttons.RIGHT)));
            bridge.step(inCabin ? 0f : Game.elapsed, forward, right,
                    lookDeltaX, lookDeltaY, leanAxis, sprint, fire, reload,
                    flashlightToggle, weaponSwitch, jump, canFallThroughCampaignChasm(), parry, lift, shelf,
                    playerDefenseSkill, playerDefenseRollMultiplier, enemyAttackRollMultipliers);
            if (bridge.moonCinematic()) {
                if (inventoryOpen) setInventoryOpen(false);
                clearInputState();
            }
            if (bridge.takeMoonInventoryChange() && live && !redMoon && Dungeon.hero != null) {
                throwStack = defaultFieldThrow(Dungeon.hero);
                refreshTacticalItems();
            }
            score.present(bridge.score(), bridge.state()[RustFpsBridge.SCORE_GAIN]);
            if (katanaEquipped() && ((int)bridge.state()[RustFpsBridge.EVENT_FLAGS]
                    & RustFpsBridge.EVENT_WEAPON_SWITCH) != 0) {
                showFpsHudFeedback(townText("katana_alloy"));
            }
            int fixedSteps = (int)bridge.state()[RustFpsBridge.FIXED_STEPS];
            collectDartResult();
            updateArcadeReels();
            advanceForesight(fixedSteps);
            advanceFeatherFall(fixedSteps);
            finishTacticalScroll();
            finishWaterskin(false);
            revealMagicalSightTerrain();
            mirrorArcaneArmorToCampaign();
            mirrorAntiMagicToCampaign();
            mirrorIcyTouchToCampaign();
            mirrorBarrierToCampaign();
            pumpWandRecharge();
            pumpArtifactRecharge();
            if (pendingPassageDepth != -1 && handoffPendingPassage()) return;
            float[] state = bridge.state();
            if (bridge.pollThrowSound()) {
                if (pendingThrownPotion != null) {
                    if (bridge.potionImpactReveals()) {
                        pendingThrownPotion.setKnown();
                        if (pendingThrownPotion instanceof PotionOfCorrosiveGas) {
                            com.watabou.noosa.audio.Sample.INSTANCE.play(Assets.Sounds.GAS);
                        }
                    }
                    pendingThrownPotion = null;
                    int cells = bridge.pollPotionPurity(purityImpactCells);
                    FpsPotionCampaignReceipt.clearBlobs(Dungeon.level, purityImpactCells, cells);
                    Item.updateQuickslot();
                    showFpsHudFeedback("POTION SHATTERED");
                    com.watabou.noosa.audio.Sample.INSTANCE.play(Assets.Sounds.SHATTER);
                } else {
                    com.watabou.noosa.audio.Sample.INSTANCE.play(Assets.Sounds.BLAST);
                }
            }
            int events = (int)state[RustFpsBridge.EVENT_FLAGS];
            if ((events & RustFpsBridge.EVENT_COUNTER) != 0) {
                String message = townText((events & RustFpsBridge.EVENT_PERFECT_COUNTER) != 0
                        ? "riposte_perfect" : "riposte");
                int chain = (int)state[RustFpsBridge.COUNTER_STREAK];
                showFpsHudFeedback(chain > 1 ? message + " · " + townText("chain", chain) : message);
            }
            if (activeLevelSnapshot != null && previousMask != (int)state[RustFpsBridge.GROCERY_MASK]) {
                if (live && activeLevelSnapshot.isCurrentFloor() && Dungeon.level instanceof SurfaceTownLevel) {
                    ((SurfaceTownLevel) Dungeon.level).fpsShelfMask((int)state[RustFpsBridge.GROCERY_MASK]);
                }
                int before = clearedShelves.cardinality();
                if (bridge.shelfOverlay(false, shelfCells)) {
                    for (int cleared : shelfCells) {
                        if (cleared > 0 && cleared < activeLevelSnapshot.solid.length) {
                            lastCleared = cleared;
                            clearedShelves.set(cleared);
                        }
                    }
                    applyShelfClearance();
                }
                showFpsHudFeedback(townText(clearedShelves.cardinality() > before ? "cleared" : "dented"));
            }
            if (!redMoon && Dungeon.hero != null) {
                boolean wasImpaired = Dungeon.hero.tavernStrength() != 0;
                Dungeon.hero.advanceTavernTicks((int)state[RustFpsBridge.FIXED_STEPS]);
                if (wasImpaired && Dungeon.hero.tavernStrength() == 0) {
                    bridge.setTavernImpairment(0);
                    showFpsHudFeedback(townText("steady"));
                }
            }
            hasValidFpsFrame = true;
            markEarlyFrame("simulation and mesh snapshots complete");
            if (previousLayout != controls()) {
                int oldPointer = fireInput.changeLayout();
                if (touchInput != null) touchInput.consumePointer(oldPointer);
            }
            fireInput.afterFrame((int)state[RustFpsBridge.FIXED_STEPS]);
            if (!fireAllowed || state[RustFpsBridge.PLAYER_ALIVE] < 0.5f) {
                fireInput.clear();
            }

            // This snapshot belongs to the just-completed Rust step. Dispatch
            // one-shots before legacy campaign callbacks can overwrite the
            // shared snapshot or transition to a different floor.
            markEarlyFrame("audio begin");
            if (audio != null) {
                audio.updateFrame((int)state[RustFpsBridge.EVENT_FLAGS],
                        (int)state[RustFpsBridge.EXTRA_AUDIO_FLAGS],
                        state[RustFpsBridge.PLAYER_X],
                        state[RustFpsBridge.PLAYER_Y],
                        state[RustFpsBridge.PLAYER_YAW]);
            }

            markEarlyFrame("audio complete; campaign sync begin");
            if (activeLevelSnapshot != null && Dungeon.level != null && Dungeon.hero != null) {
                // Mirror Rust-owned combat results into the original actor objects
                // before invoking a legacy cell callback. This allows traps/plants
                // to see the current HP and position of nearby campaign mobs.
                PrisonBossLevel prison = Dungeon.level instanceof PrisonBossLevel
                        ? (PrisonBossLevel)Dungeon.level : null;
                PrisonBossLevel.State phaseBeforeSync = prison == null ? null : prison.state();
                boolean campaignContentChanged = syncFractureToCampaign();
                campaignContentChanged |= syncRustActorsToCampaign(state);
                campaignContentChanged |= refreshTacticalCampaignWorld;
                refreshTacticalCampaignWorld = false;
                boolean phaseChanged = prison != null && phaseBeforeSync != prison.state();
                float endX = state[RustFpsBridge.PLAYER_X];
                float endY = state[RustFpsBridge.PLAYER_Y];

                if (phaseChanged && Dungeon.hero.isAlive()) {
                    // Do not replay movement through the obsolete pre-transition map.
                    endX = Dungeon.hero.pos % activeLevelSnapshot.width + 0.5f;
                    endY = Dungeon.hero.pos / activeLevelSnapshot.width + 0.5f;
                }
                int chasmCell = (int)state[RustFpsBridge.CHASM_DESTINATION];
                if (!phaseChanged && chasmCell >= 0 && Dungeon.hero.isAlive()) {
                    if (handoffChasmCell(chasmCell)) return;
                    // A callback made the old fall invalid. Restore the last
                    // legal campaign position, never hand off a stale pit.
                    endX = Dungeon.hero.pos % activeLevelSnapshot.width + 0.5f;
                    endY = Dungeon.hero.pos / activeLevelSnapshot.width + 0.5f;
                    campaignContentChanged = true;
                }
                if (!phaseChanged && campaignPositionInitialized && Dungeon.hero.isAlive()
                        && state[RustFpsBridge.PLAYER_GROUNDED] > 0.5f) {
                    boolean enteredCell = false;
                    float groundStartX = lastCampaignWorldX, groundStartY = lastCampaignWorldY;
                    float landingX = state[RustFpsBridge.PLAYER_LANDING_X];
                    float landingY = state[RustFpsBridge.PLAYER_LANDING_Y];
                    campaignCellTeleported = false;
                    if (landingX >= 0f && landingY >= 0f) {
                        // Do not replay floor traps in tiles crossed in the air.
                        groundStartX = landingX;
                        groundStartY = landingY;
                        int cell = (int)landingY * activeLevelSnapshot.width + (int)landingX;
                        if (cell != Dungeon.hero.pos) {
                            applyCampaignCellEntry(Dungeon.level, Dungeon.hero, cell);
                            enteredCell = true;
                        }
                    }
                    if (!campaignCellTeleported && !launchFpsAfterGeneratedFloor
                            && Dungeon.hero.isAlive()) {
                        enteredCell |= processCampaignCellEntries(
                                groundStartX, groundStartY, endX, endY);
                    }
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

                if (controlsAvailable && !inventoryOpen && !radioShopOpen
                        && Dungeon.hero.isAlive() && !Game.switchingScene()) {
                    campaignContentChanged |= tickCampaignBoss(Game.elapsed);
                    if (Dungeon.level instanceof HallsBossLevel) {
                        bossRayWarning = bossRayDanger = false;
                        for (Mob mob : activeLevelSnapshot.enemyRefs) {
                            if (mob instanceof YogDzewa && Dungeon.level.mobs.contains(mob)) {
                                for (int tile : ((YogDzewa) mob).fpsTargetedCells()) {
                                    bossRayWarning = true;
                                    if (tile == Dungeon.hero.pos) bossRayDanger = true;
                                }
                                break;
                            }
                        }
                    }
                }

                if (!phaseChanged && !campaignCellTeleported && controlsAvailable
                        && !inventoryOpen && !radioShopOpen && Dungeon.hero.isAlive()
                        && !Game.switchingScene() && activeLevelSnapshot.isCurrentFloor()) {
                    campaignContentChanged |= revealNearbySecretDoor(
                            (int) state[RustFpsBridge.NEARBY_SECRET_DOOR]);
                    Item collected = campaignPickup.collectUnderfoot(
                            Dungeon.hero, (int) state[RustFpsBridge.PASSIVE_PICKUP_CELL]);
                    if (collected != null) {
                        campaignContentChanged = true;
                        if (collected instanceof Key) {
                            showFpsHudFeedback(Messages.get(RustFpsScene.class,
                                    "key_in_journal", collected.name()));
                        }
                    }
                }

                if (state[RustFpsBridge.PLAYER_GROUNDED] > 0.5f
                        && !Game.switchingScene()) {
                    campaignContentChanged |= searchForForesight(Dungeon.hero);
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

                if (yogEye < 0 && interactionRequested && Dungeon.hero.isAlive()
                        && !playerAsleep()
                        && state[RustFpsBridge.PLAYER_GROUNDED] > 0.5f) {
                    FpsInteractionTarget target = currentInteractionTarget(state);
                    if (target != null && performFpsInteraction(target)) {
                        if (target.kind == INTERACTION_DUNGEON_UI || target.kind == INTERACTION_ALCHEMY) return;
                        if (target.kind == INTERACTION_TRANSITION) {
                            if (bridge == null || launchFpsAfterGeneratedFloor) {
                                return;
                            }
                        } else if (target.kind != INTERACTION_JUKEBOX) {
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
            if (townJukebox != null && !Game.switchingScene()) {
                townJukebox.listen(state[RustFpsBridge.PLAYER_X], state[RustFpsBridge.PLAYER_Y],
                        state[RustFpsBridge.PLAYER_YAW]);
            }
            updateInteractionLabel(state);
            markEarlyFrame("campaign sync and interaction complete");

            // The GPU renderer uses full perspective geometry. DDA remains in
            // Rust for gameplay collision, hitscan and enemy line-of-sight only.
        } catch (RuntimeException error) {
            runtimeFailure = error;
            if (townJukebox != null) townJukebox.pause();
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
                || (hasValidFpsFrame && bridge.state()[RustFpsBridge.PLAYER_GROUNDED] < 0.5f)
                || Dungeon.hero == null || !Dungeon.hero.isAlive() || level.locked
                || !activeLevelSnapshot.isCurrentFloor()) {
            return -1;
        }

        int width = level.width();
        int height = level.height();
        long cellCount = (long)width * height;

        // The Rust controller owns yaw, recoil and the exact forward-vector convention.
        int facingCell = bridge.facingCell();
        if (reachableKeyTarget(facingCell) != null) return -1;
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
                // Boss exits can already have a LevelTransition while the
                // staircase is still locked. Selection and execution must
                // defer to the original Unlock/Notes key action first.
                int gate = transition.cell();
                return gate >= 0 && gate < level.length() && level.map[gate] != Terrain.LOCKED_EXIT;
            case REGULAR_ENTRANCE:
                return true;
            case SURFACE:
                // Surface is floor 0 unless the Amulet triggers the original victory ending.
                return level instanceof SewerLevel;
            case BRANCH_EXIT:
            case BRANCH_ENTRANCE:
            default:
                return false;
        }
    }

    private boolean isCampaignLift(LevelTransition t) {
        return live && t != null && Dungeon.branch == 0 && t.destBranch == 0
                && ((Dungeon.depth == 1 && t.destDepth == 2 && t.type == LevelTransition.Type.REGULAR_EXIT)
                || (Dungeon.depth == 2 && t.destDepth == 1 && t.type == LevelTransition.Type.REGULAR_ENTRANCE));
    }

    private String transitionActionLabel(LevelTransition transition) {
        if (transition != null && transition.type == LevelTransition.Type.REGULAR_EXIT
                && bridge != null && bridge.waygate() >= 0) return Messages.get(RustFpsScene.class, "gate");
        if (isCampaignLift(transition)) return transition.destDepth == 2 ? "LIFT 2" : "LIFT 1";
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
        return activateCampaignTransition(cell, null);
    }

    private boolean activateCampaignTransition(int cell, LevelTransition confirmedAscension) {
        return !inCabin && activateCampaignTransition(cell, confirmedAscension, false);
    }

    private boolean activateCampaignTransition(int cell, LevelTransition confirmedAscension, boolean fromLift) {
        return activateCampaignTransition(cell, confirmedAscension, fromLift, false);
    }

    private boolean activateCampaignTransition(int cell, LevelTransition confirmedAscension, boolean fromLift, boolean fromEye) {
        return activateCampaignTransition(cell, confirmedAscension, fromLift, fromEye, -1);
    }

    private boolean activateCampaignTransition(int cell, LevelTransition confirmedAscension, boolean fromLift, boolean fromEye, int gateChoice) {
        Level level = Dungeon.level;
        Hero hero = Dungeon.hero;
        int width = level == null ? 0 : level.width();
        int height = level == null ? 0 : level.height();
        long cellCount = (long)width * height;
        if (bridge == null || activeLevelSnapshot == null || level == null || hero == null
                || !hero.isAlive() || level.locked || !activeLevelSnapshot.isCurrentFloor()
                || (!fromEye && hasValidFpsFrame && bridge.state()[RustFpsBridge.PLAYER_GROUNDED] < 0.5f)
                || width <= 0 || height <= 0 || cell < 0 || (long)cell >= cellCount) {
            return false;
        }

        boolean innStair = level instanceof SurfaceTownLevel
                && ((SurfaceTownLevel)level).isInnStair(cell);
        LevelTransition transition = level.getTransition(cell);
        if (transition == null || (!innStair && !supportsDirectFpsTransition(level, transition))
                || !transition.inside(cell)) {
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
        if (fromEye) {
            if (!(level instanceof HallsBossLevel) || Dungeon.depth != 25 || Dungeon.branch != 0
                    || cell != level.exit() || transition.type != LevelTransition.Type.REGULAR_EXIT
                    || transition.destDepth != Dungeon.RED_MOON_DEPTH || level.map[cell] != Terrain.EXIT) return false;
        } else if ((cell != facingCell && cell != currentCell) || bridge.throwVisible()) {
            return false;
        }
        int destination = transition.type == LevelTransition.Type.REGULAR_EXIT && !innStair
                ? bridge.waygate() : -1;
        if (gateChoice >= 0) {
            if (destination != gateChoice || Game.switchingScene()
                    || (destination > 0 && !Dungeon.levelHasBeenGenerated(destination, 0))) return false;
            syncCampaignStateBack();
            if (!hero.isAlive() || destination != bridge.waygate()) return false;
            if (destination == 0) hero.fpsReturnGate = Dungeon.depth;
            launchFpsAfterGeneratedFloor = true;
            ScrollOfPassage.openCampaignReturn(destination, -2);
            handoffToGeneratedCampaignFloor();
            return true;
        }
        if (destination >= 0 && gateChoice != -2) {
            if (campaignDialogue || Game.switchingScene() || activeCampaignScene != this) return false;
            clearInputState();
            positionInteractionLabel(null);
            campaignDialogue = campaignDialogueReady = true;
            campaignDialogueQuietFrame = false;
            String route = destination == 0 ? Messages.get(RustFpsScene.class, "gate_town")
                    : Messages.get(RustFpsScene.class, "gate_floor", destination);
            return showCampaignWindow(new WndOptions(Messages.get(RustFpsScene.class,"gate_title"),
                    Messages.get(RustFpsScene.class,"gate_hint"), route,
                    Messages.get(RustFpsScene.class,"gate_stairs"), Messages.get(RustFpsScene.class,"gate_back")) {
                @Override protected void onSelect(int index) {
                    if (index < 0 || index > 1 || level != Dungeon.level || hero != Dungeon.hero
                            || Game.scene() != RustFpsScene.this || Game.switchingScene()) return;
                    activateCampaignTransition(cell, null, false, false, index == 0 ? destination : -2);
                }
            });
        }
        if (!fromLift && isCampaignLift(transition)
                && bridge.campaignLift(transition.destDepth, cell, 0f) == 1) {
            liftTransition = transition;
            liftCell = cell;
            inCabin = true;
            clearInputState();
            hideOverlayLabels();
            return true;
        }
        HallsBossLevel halls = level instanceof HallsBossLevel ? (HallsBossLevel)level : null;
        boolean needsAscensionPrompt = halls != null
                && halls.requiresAscensionConfirmation(hero, transition);
        if (confirmedAscension != null && (confirmedAscension != transition || !needsAscensionPrompt)) {
            return false;
        }
        if (needsAscensionPrompt && confirmedAscension == null) {
            if (!ascensionPromptOpen()) {
                clearInputState();
                bridge.resetClock();
                ascensionPrompt = HallsBossLevel.ascensionPrompt(() -> {
                    if (Dungeon.hero == hero && Dungeon.level == level
                            && Game.scene() == this && !Game.switchingScene()) {
                        activateCampaignTransition(cell, transition);
                    }
                });
                addToFront(ascensionPrompt);
            }
            return true;
        }

        syncCampaignStateBack();
        if (!hero.isAlive() || !activeLevelSnapshot.isCurrentFloor()) {
            return false;
        }

        int previousCell = hero.pos;
        if (innStair) {
            SurfaceTownLevel town = (SurfaceTownLevel)level;
            if (!town.useInnStair(hero, cell)) {
                campaignStateSynced = false;
                return false;
            }
            // Recreate the bridge at the new floor elevation rather than
            // lerping the camera through the ceiling from the previous storey.
            if (!enterFromCurrentLevel()) {
                hero.pos = previousCell;
                campaignStateSynced = false;
                return false;
            }
            bridge.close();
            bridge = null;
            return true;
        }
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
                || hero.belongings.getItem(Amulet.class) == null
                || RoseQuest.shouldVisitWidow(hero, transition);
        liftPassenger = fromLift ? hero : null;
        liftDestination = transition.destDepth;
        boolean activated = confirmedAscension != null
                ? halls.activateConfirmedAscension(hero, transition)
                : level.activateTransition(hero, transition);
        if (!activated) {
            liftPassenger = null;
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

    private final class FpsTouchInput extends InputAdapter {
        private static final int MAX_POINTERS = 20;
        private final boolean[] consumedPointers = new boolean[MAX_POINTERS];
        private int movementPointer = -1;
        private boolean movementSprinting;
        private int carPedalPointer = -1;
        private int carSteerPointer = -1;
        private float movementOriginX, movementOriginY;
        private float lookLastX, lookLastY;
        private int inspectorPointer = -1;
        private int inspectorLastX, inspectorLastY;
        private int inspectorMovePointer = -1, inspectorUpPointer = -1, inspectorDownPointer = -1;
        private int inspectorMoveStartX, inspectorMoveStartY;
        private float inspectorForward, inspectorRight, inspectorLookX, inspectorLookY;

        private void clearInspectorPointers() {
            inspectorPointer = inspectorMovePointer = inspectorUpPointer = inspectorDownPointer = -1;
            inspectorForward = inspectorRight = inspectorLookX = inspectorLookY = 0f;
        }

        private float flightKey(int key) {
            return Gdx.input.isKeyPressed(key) ? 1f : 0f;
        }

        private void flyInspector(float elapsed) {
            float forward = inspectorForward + flightKey(Input.Keys.W) - flightKey(Input.Keys.S);
            float right = inspectorRight + flightKey(Input.Keys.D) - flightKey(Input.Keys.A);
            float up = (inspectorUpPointer >= 0 ? 1f : 0f) - (inspectorDownPointer >= 0 ? 1f : 0f)
                    + flightKey(Input.Keys.E) - flightKey(Input.Keys.Q);
            if (forward != 0f || right != 0f || up != 0f || inspectorLookX != 0f || inspectorLookY != 0f) {
                bridge.dzekFly(elapsed, forward, right, up, inspectorLookX, inspectorLookY);
                inspectorLookX = inspectorLookY = 0f;
            }
        }
        private float fireLastX, fireLastY;
        private int leanLeftPointer = -1;
        private int leanRightPointer = -1;
        private int backpackScrollPointer = -1;
        private int tacticalPointer = -1;
        private int tacticalStartX, tacticalStartY, tacticalLastX, tacticalLastY;
        private long tacticalStartNanos;
        private boolean tacticalHoldChecked, tacticalWheelTap;

        private void closeTacticalWheel() {
            tacticalPointer = -1;
            tacticalHoldChecked = tacticalWheelTap = false;
            tacticalWheelOpen = false;
        }

        private void tacticalHoldTick() {
            if (tacticalPointer < 0 || tacticalHoldChecked || tacticalWheelOpen) return;
            if (!tacticalInputAvailable()) {
                closeTacticalWheel();
                return;
            }
            float seconds = (System.nanoTime() - tacticalStartNanos) / 1_000_000_000f;
            if (seconds < .30f) return;
            tacticalHoldChecked = true;
            float scale = Math.max(1f, controls().blade ? controls().tactical.w(Gdx.graphics.getWidth())
                            : Math.min(controls().tactical.w(Gdx.graphics.getWidth()),
                                    controls().tactical.h(Gdx.graphics.getHeight())));
            int decision = RustFpsBridge.tacticalGesture(seconds,
                    (tacticalLastX - tacticalStartX) / scale,
                    (tacticalLastY - tacticalStartY) / scale,
                    tacticalQuickMask(), tacticalQuickSelection);
            if (decision == -2) tacticalWheelOpen = true;
        }
        private FpsHudLayout.PackLayout touchPack;
        private FpsHudLayout.Controls touchControls;
        private int touchWidth, touchHeight, startAction, startRow;
        private Item startItem;
        private float backpackScrollLastY, backpackTouchStartX, backpackTouchStartY;
        private boolean backpackDragged, backpackTouchInList;

        private void clearPackTouch() {
            backpackScrollPointer = -1;
            touchPack = null;
            touchControls = null;
            startItem = null;
        }

        // Android may deliver the last part of a swipe only on release.
        private void movePackTouch(int x, int y) {
            if (touchWidth != Gdx.graphics.getWidth() || touchHeight != Gdx.graphics.getHeight()
                    || touchControls != controls()) {
                clearPackTouch();
                return;
            }
            float slop = 6f * touchPack.scale;
            if (Math.abs(y - backpackTouchStartY) > slop || Math.abs(x - backpackTouchStartX) > slop) {
                backpackDragged = true;
            }
            if (!backpackDragged || !backpackTouchInList) return;
            int rows = (int)((backpackScrollLastY - y) / touchPack.rowHeight);
            if (rows != 0) {
                int requested = backpackScrollOffset + rows;
                backpackScrollOffset = touchPack.clampOffset(requested, backpackDisplayCount());
                backpackScrollLastY = requested == backpackScrollOffset
                        ? backpackScrollLastY - rows * touchPack.rowHeight : y;
            }
        }

        private boolean samePackTarget(int x, int y) {
            if (touchPack == null || backpackDragged) return false;
            if (startAction >= 0) {
                return touchPack.actionAt(x, touchHeight - y) == startAction
                        && selectedBackpackItem() == startItem;
            }
            return startRow >= 0 && startItem != null
                    && touchPack.rowAt(x, touchHeight - y, backpackScrollOffset, backpackDisplayCount()) == startRow
                    && backpackDisplayItemAt(startRow) == startItem;
        }

        private void consumePointer(int pointer) {
            if (pointer >= 0 && pointer < consumedPointers.length) consumedPointers[pointer] = true;
        }

        private boolean isConsumedPointer(int pointer) {
            return pointer >= 0 && pointer < consumedPointers.length && consumedPointers[pointer];
        }

        @Override
        public boolean keyDown(int keycode) {
            if (yogEye >= 0) return true;
            if (bossIntro != null) bossIntro.dismissOnPress();
            return false;
        }

        @Override
        public boolean touchDown(int screenX, int screenY, int pointer, int button) {
            if (yogEye >= 0) return true;
            if (bossIntro != null) bossIntro.dismissOnPress();
            if (inCabin && runtimeFailure == null) return true;
            if (campaignDialogue || ascensionPromptOpen()) return false;
            if (pointer < 0 || pointer >= MAX_POINTERS) return true;
            consumedPointers[pointer] = false;
            if (dzekInspectionOpen()) {
                consumePointer(pointer);
                float w = Gdx.graphics.getWidth(), h = Gdx.graphics.getHeight();
                if (FpsHudLayout.DZEK_BACK.contains(screenX, screenY, w, h)) {
                    closeDzekInspection();
                } else if (FpsHudLayout.DZEK_STUDIO.contains(screenX, screenY, w, h)) {
                    bridge.dzekInspect(3, 0f, 0f);
                } else if (FpsHudLayout.DZEK_MODE.contains(screenX, screenY, w, h)) {
                    if (bridge.dzekInspect(4, 0f, 0f)) clearInspectorPointers();
                } else if (FpsHudLayout.DZEK_FOCUS.contains(screenX, screenY, w, h)) {
                    if (bridge.dzekInspect(5, 0f, 0f)) clearInspectorPointers();
                } else if (dzekFlying() && FpsHudLayout.DZEK_STICK.contains(screenX, screenY, w, h)) {
                    if (inspectorMovePointer == -1) {
                        inspectorMovePointer = pointer;
                        inspectorMoveStartX = screenX;
                        inspectorMoveStartY = screenY;
                    }
                } else if (dzekFlying() && FpsHudLayout.DZEK_UP.contains(screenX, screenY, w, h)) {
                    if (inspectorUpPointer == -1) inspectorUpPointer = pointer;
                } else if (dzekFlying() && FpsHudLayout.DZEK_DOWN.contains(screenX, screenY, w, h)) {
                    if (inspectorDownPointer == -1) inspectorDownPointer = pointer;
                } else if (!dzekFlying() && FpsHudLayout.DZEK_ZOOM_OUT.contains(screenX, screenY, w, h)) {
                    bridge.dzekInspect(2, 1f, 0f);
                } else if (!dzekFlying() && FpsHudLayout.DZEK_ZOOM_IN.contains(screenX, screenY, w, h)) {
                    bridge.dzekInspect(2, -1f, 0f);
                } else if (inspectorPointer == -1) {
                    inspectorPointer = pointer;
                    inspectorLastX = screenX;
                    inspectorLastY = screenY;
                }
                return true;
            }
            if (reunionVignette != null) {
                consumePointer(pointer);
                reunionVignette.skip();
                return true;
            }
            float width = Gdx.graphics.getWidth();
            float height = Gdx.graphics.getHeight();

            if (runtimeFailure != null || bridge == null) {
                consumePointer(pointer);
                if (FpsHudLayout.EXIT.contains(screenX, screenY, width, height)) leaveMode();
                return true;
            }
            if (labPhotoAvailable() && !chasmFalling()
                    && FpsHudLayout.LAB_PHOTO.contains(screenX, screenY, width, height)) {
                consumePointer(pointer);
                labPhotoRequested = true;
                return true;
            }
            if (moonHud != null && moonHud.visible && bridge.state()[RustFpsBridge.PLAYER_ALIVE] > 0) {
                int choice = moonHud.choiceAt(screenX, screenY, width, height);
                if (choice != 0) {
                    consumePointer(pointer);
                    bridge.chooseMoonReply(choice);
                    return true;
                }
            }
            if (bridge.moonCinematic()) {
                consumePointer(pointer);
                return true;
            }
            if (drivingSurfaceCar) {
                int steer = FpsHudLayout.carSteerAt(screenX, screenY, width, height);
                int pedal = FpsHudLayout.carPedalAt(screenX, screenY, width, height);
                if (FpsHudLayout.CAR_EXIT.contains(screenX, screenY, width, height)) {
                    consumePointer(pointer);
                    interactPressed = true;
                } else if (FpsHudLayout.CAR_CAMERA.contains(screenX, screenY, width, height)) {
                    consumePointer(pointer);
                    flashlightTogglePressed = true;
                } else if (steer != 0 && carSteerPointer == -1) {
                    carSteerPointer = pointer;
                    carTouchSteer = steer;
                } else if (pedal != 0 && carPedalPointer == -1) {
                    carPedalPointer = pointer;
                    carTouchPedal = pedal;
                } else {
                    consumePointer(pointer);
                }
                return true;
            }
            if (bridge.state()[RustFpsBridge.PLAYER_ALIVE] < 0.5f) {
                consumePointer(pointer);
                if (FpsHudLayout.DEATH_EXIT.contains(screenX, screenY, width, height)) leaveMode();
                return true;
            }

            if (chasmFalling()) {
                consumePointer(pointer);
                return true;
            }
            if (devConsoleOpen) {
                consumePointer(pointer);
                if (FpsHudLayout.DEV_DZEK.contains(screenX, screenY, width, height)
                        && bridge.canInspectOperator()) {
                    openDzekInspection();
                } else if (FpsHudLayout.DEV_CLOSE.contains(screenX, screenY, width, height)) {
                    toggleDevConsole();
                } else if (FpsHudLayout.DEV_POTIONS.contains(screenX, screenY, width, height)) {
                    devFamily = 0;
                    devPreview = false;
                } else if (FpsHudLayout.DEV_SCROLLS.contains(screenX, screenY, width, height)) {
                    devFamily = 1;
                    devPreview = false;
                } else if (FpsHudLayout.DEV_PREVIEW.contains(screenX, screenY, width, height)) {
                    devFamily = 1;
                    devPreview = true;
                    devFeedback = "SELECT SCROLL TO PREVIEW FX / NO ITEMS SPENT";
                } else {
                    for (int i = 0; i < Math.min(12, devItems().length); i++) {
                        if (FpsHudLayout.devItem(i).contains(screenX, screenY, width, height)) {
                            grantDevItem(i);
                            break;
                        }
                    }
                }
                return true;
            }
            if (devAvailable() && !tacticalWheelOpen && !radioShopOpen && !inventoryOpen
                    && devButton().contains(screenX, screenY, width, height)) {
                consumePointer(pointer);
                toggleDevConsole();
                return true;
            }
            FpsHudLayout.Controls pads = controls();
            boolean claw = pads.clawPacket != null;
            int route = -1;
            if (claw) {
                int enabled = (1 << 2) | (!redMoon ? 1 << 1 : 0);
                if (!redMoon) {
                    for (int i = 0; i < Math.min(6, QuickSlot.SIZE); i++) {
                        Item item = Dungeon.quickslot.getItem(i);
                        if (inventoryOpen || radioShopOpen || (item != null && item.quantity() > 0))
                            enabled |= 1 << (16 + i);
                    }
                }
                if (!inventoryOpen && !radioShopOpen) {
                    enabled |= (1 << 5) | (1 << 6) | (1 << 7) | (1 << 12) | (1 << 13);
                    if (touchLeanEnabled) enabled |= (1 << 3) | (1 << 4);
                    if (showParry()) enabled |= 1 << 11;
                    if (canResetShop()) enabled |= 1 << 9;
                    if (tacticalQuickMask() != 0) enabled |= 1 << 15;
                    if (campaignTransitionTargetCell() >= 0 || (interactionLabel != null && interactionLabel.visible))
                        enabled |= 1 << 10;
                }
                int occupied = 0;
                if (movementPointer != -1) occupied |= 1 << 22;
                if (fireInput.lookPointer() != -1) occupied |= 1 << 23;
                if (fireInput.attackPointer() != -1) occupied |= 1 << 12;
                if (leanLeftPointer != -1) occupied |= 1 << 3;
                if (leanRightPointer != -1) occupied |= 1 << 4;
                if (tacticalPointer != -1) occupied |= 1 << 15;
                route = RustFpsBridge.clawTouch(pads.clawPacket, screenX / width, screenY / height,
                        enabled, occupied);
            }
            int slot = claw ? (route >= 16 && route < 22 ? route - 16 : -1)
                    : quickSlotAt(screenX, screenY, width, height);
            if (radioShopOpen) {
                consumePointer(pointer);
                if (jukeboxPanelCell >= 0) {
                    useJukeboxButton(FpsHudLayout.jukeboxButtonAt(screenX, screenY, width, height));
                } else if (surfaceShopOpen && FpsHudLayout.SHOP_TRADE.contains(screenX, screenY, width, height)) {
                    openTownTrade();
                } else if ((surfaceShopOpen ? FpsHudLayout.SHOP_LEAVE : FpsHudLayout.RADIO_CLOSE)
                        .contains(screenX, screenY, width, height)
                        || (slot >= 0 && Dungeon.quickslot.getItem(slot) instanceof OperatorRadio)) {
                    closeRadioShop();
                } else if (tavernMenuOpen()) {
                    if (FpsHudLayout.RADIO_AMMO.contains(screenX, screenY, width, height)) buyTavernDrink(1);
                    else if (FpsHudLayout.RADIO_MEDKIT.contains(screenX, screenY, width, height)) buyTavernDrink(2);
                } else if (townServiceMenuOpen()) {
                    if (FpsHudLayout.RADIO_AMMO.contains(screenX, screenY, width, height)) useTownService(0);
                    else if (FpsHudLayout.RADIO_MEDKIT.contains(screenX, screenY, width, height)) useTownService(1);
                } else if (talkingResident != null) {
                    if (FpsHudLayout.RADIO_AMMO.contains(screenX, screenY, width, height)) {
                        radioShopStatus = talkingResident.nextDialogue();
                    }
                } else if (!surfaceShopOpen && archive.touch(screenX, screenY, width, height)) {
                    // Reading a transmission must never purchase supplies.
                    return true;
                } else if (FpsHudLayout.RADIO_AMMO.contains(screenX, screenY, width, height)) {
                    buyRadioAmmo();
                } else if (FpsHudLayout.RADIO_MEDKIT.contains(screenX, screenY, width, height)) {
                    buyRadioMedkit();
                }
                return true;
            }
            if (tacticalWheelOpen && (itemWheel().contains(screenX, screenY, width, height)
                    || (claw ? route == 15 : pads.tactical.contains(screenX, screenY, width, height)))) {
                consumePointer(pointer);
                if (tacticalPointer == -1) {
                    tacticalPointer = pointer;
                    tacticalLastX = screenX;
                    tacticalLastY = screenY;
                    tacticalWheelTap = true;
                }
                return true;
            }
            if (!inventoryOpen && tacticalQuickMask() != 0
                    && (claw ? route == 15 : pads.tactical.contains(screenX, screenY, width, height))) {
                consumePointer(pointer);
                if (tacticalPointer == -1) {
                    tacticalPointer = pointer;
                    tacticalStartX = tacticalLastX = screenX;
                    tacticalStartY = tacticalLastY = screenY;
                    tacticalStartNanos = System.nanoTime();
                    tacticalHoldChecked = false;
                    tacticalWheelTap = false;
                }
                return true;
            }
            if (slot >= 0) {
                consumePointer(pointer);
                if (tacticalWheelOpen) {
                    closeTacticalWheel();
                    return true;
                }
                if (!inventoryOpen) {
                    useFpsQuickSlot(slot);
                } else if (assigningQuickSlotItem != null) {
                    assignSelectedItemToQuickSlot(slot);
                } else {
                    backpackStatus = packText("close_first");
                }
                return true;
            }
            if (claw ? route == 2 : pads.exit.contains(screenX, screenY, width, height)) {
                consumePointer(pointer);
                if (inventoryOpen && loadoutOwner != null) openTraining();
                else leaveMode();
                return true;
            }
            if (!redMoon && (claw ? route == 1 : pads.pack.contains(screenX, screenY, width, height))) {
                consumePointer(pointer);
                setInventoryOpen(!inventoryOpen);
                return true;
            }
            if (inventoryOpen) {
                if (backpackScrollPointer == -1) {
                    FpsHudLayout.PackLayout pack = packLayout(width, height);
                    touchPack = pack;
                    touchWidth = (int)width;
                    touchHeight = (int)height;
                    touchControls = controls();
                    startAction = pack.actionAt(screenX, height - screenY);
                    startRow = pack.rowAt(screenX, height - screenY, backpackScrollOffset, backpackDisplayCount());
                    startItem = startAction >= 0 ? selectedBackpackItem() : backpackDisplayItemAt(startRow);
                    backpackScrollPointer = pointer;
                    backpackScrollLastY = backpackTouchStartY = screenY;
                    backpackTouchStartX = screenX;
                    backpackDragged = false;
                    backpackTouchInList = pack.inList(screenX, height - screenY);
                }
                consumePointer(pointer);
                return true;
            }

            if (hasSight() && !tacticalWheelOpen && (button == Input.Buttons.RIGHT
                    || pads.sight.contains(screenX, screenY, width, height))) {
                if (button != Input.Buttons.RIGHT) sightToggle = !sightToggle;
                consumePointer(pointer);
                return true;
            }
            if (canResetShop() && (claw ? route == 9 : pads.reset.contains(screenX, screenY, width, height))) {
                resetShelvesPressed = true;
                consumePointer(pointer);
                return true;
            }
            if (pads.blade && (!bridge.moonSealed() && (throwStack != null || bridge.throwVisible()))
                    && pads.grenade.contains(screenX, screenY, width, height)) {
                requestFieldThrow(throwStack);
                consumePointer(pointer);
                return true;
            }
            if (showParry() && (claw ? route == 11 : pads.parry.contains(screenX, screenY, width, height))) {
                parryPressed = true;
                consumePointer(pointer);
                return true;
            }
            if ((claw ? route == 7 : pads.jump.contains(screenX, screenY, width, height))) {
                jumpPressed = true;
                consumePointer(pointer);
                return true;
            }
            if ((claw ? route == 12 : pads.primary.contains(screenX, screenY, width, height))) {
                if (fireInput.touchDown(pointer, !claw && !pads.blade)) {
                    fireLastX = screenX;
                    fireLastY = screenY;
                    if (fireInput.lookPointer() == pointer) {
                        lookLastX = screenX;
                        lookLastY = screenY;
                    }
                } else {
                    consumePointer(pointer);
                }
                return true;
            }

            if ((claw ? route == 10 : pads.interact.contains(screenX, screenY, width, height))) {
                int transitionCell = campaignTransitionTargetCell();
                if (transitionCell >= 0) {
                    consumePointer(pointer);
                    activateCampaignTransition(transitionCell);
                    return true;
                }
                if (currentInteractionTarget(bridge.state()) != null) {
                    consumePointer(pointer);
                    interactPressed = true;
                    return true;
                }
                // With no context action, this area remains usable for looking.
            }
            if (touchLeanEnabled && (claw ? route == 3
                    : pads.leanLeft.contains(screenX, screenY, width, height))) {
                if (leanLeftPointer == -1) {
                    leanLeftHeld = true;
                    leanLeftPointer = pointer;
                }
                consumePointer(pointer);
                return true;
            }
            if (touchLeanEnabled && (claw ? route == 4
                    : pads.leanRight.contains(screenX, screenY, width, height))) {
                if (leanRightPointer == -1) {
                    leanRightHeld = true;
                    leanRightPointer = pointer;
                }
                consumePointer(pointer);
                return true;
            }
            if ((claw ? route == 6 : pads.light.contains(screenX, screenY, width, height))) {
                flashlightTogglePressed = true;
                consumePointer(pointer);
                return true;
            }
            if (!bridge.moonCinematic() && (claw ? route == 5 : pads.swap.contains(screenX, screenY, width, height))) {
                weaponSwitchPressed = true;
                consumePointer(pointer);
                return true;
            }
            if ((claw ? route == 13 : pads.secondary.contains(screenX, screenY, width, height))) {
                reloadPressed = true;
                consumePointer(pointer);
                return true;
            }

            // Broad side drag zones leave the centre readable and the bottom
            // corners free to hold the phone. A drag may continue past its zone.
            boolean leftMovementZone = claw ? route == 22 : screenX < width * 0.46f
                    && screenY > height * 0.19f && screenY < height * 0.875f;
            boolean rightLookZone = claw ? route == 23 || route == 10 : screenX >= width * 0.48f
                    && screenY > height * 0.19f && screenY < height * 0.875f;
            if (leftMovementZone && movementPointer == -1) {
                movementPointer = pointer;
                movementSprinting = false;
                movementOriginX = screenX;
                movementOriginY = screenY;
                moveForward = 0.0f;
                moveRight = 0.0f;
                return true;
            }
            if (rightLookZone && fireInput.startLook(pointer)) {
                lookLastX = screenX;
                lookLastY = screenY;
                return true;
            }
            consumePointer(pointer);
            return true;
        }

        @Override
        public boolean touchDragged(int screenX, int screenY, int pointer) {
            if (dzekInspectionOpen()) {
                float w = Math.max(1, Gdx.graphics.getWidth());
                float h = Math.max(1, Gdx.graphics.getHeight());
                if (pointer == inspectorMovePointer && dzekFlying()) {
                    float radius = Math.max(1f, h * .12f);
                    inspectorRight = (screenX - inspectorMoveStartX) / radius;
                    inspectorForward = (inspectorMoveStartY - screenY) / radius;
                } else if (pointer == inspectorPointer) {
                    float dx = (screenX - inspectorLastX) / w;
                    float dy = (screenY - inspectorLastY) / h;
                    if (dzekFlying()) {
                        inspectorLookX += dx;
                        inspectorLookY += dy;
                    } else {
                        bridge.dzekInspect(1, dx, dy);
                    }
                    inspectorLastX = screenX;
                    inspectorLastY = screenY;
                }
                return true;
            }
            if (pointer == tacticalPointer) {
                tacticalLastX = screenX;
                tacticalLastY = screenY;
                return true;
            }
            if (campaignDialogue || ascensionPromptOpen()) return false;
            if (drivingSurfaceCar) {
                float width = Gdx.graphics.getWidth(), height = Gdx.graphics.getHeight();
                if (pointer == carSteerPointer) {
                    carTouchSteer = FpsHudLayout.carSteerAt(screenX, screenY, width, height);
                }
                if (pointer == carPedalPointer) {
                    carTouchPedal = FpsHudLayout.carPedalAt(screenX, screenY, width, height);
                }
                return true;
            }
            if (inventoryOpen && pointer == backpackScrollPointer && touchPack != null) {
                movePackTouch(screenX, screenY);
                return true;
            }
            if (pointer < 0 || pointer >= MAX_POINTERS || isConsumedPointer(pointer)) return true;
            boolean handled = false;
            float screenHeight = Math.max(1.0f, Gdx.graphics.getHeight());
            float uiScale = Math.max(1.0f, screenHeight / 360.0f);
            float radius = MOVE_RADIUS * Math.max(uiScale, Gdx.graphics.getDensity());

            if (pointer == movementPointer) {
                float rightTravel = (screenX - movementOriginX) / radius;
                float forwardTravel = (movementOriginY - screenY) / radius;
                if (controls().clawPacket != null) {
                    FpsHudLayout.Readouts readouts = controls().readouts;
                    float clawRadius = readouts == null ? screenHeight * .14f
                            : Math.max(1f, readouts.stick.h(screenHeight) * .5f);
                    long stick = RustFpsBridge.clawStick((screenX - movementOriginX) / clawRadius,
                            (movementOriginY - screenY) / clawRadius, movementSprinting);
                    moveRight = (short)stick / 32767f;
                    moveForward = (short)(stick >>> 16) / 32767f;
                    movementSprinting = (stick & (1L << 32)) != 0;
                } else {
                    movementSprinting = FpsHudLayout.touchSprint(forwardTravel, rightTravel, movementSprinting);
                    moveRight = clamp(rightTravel, -1.0f, 1.0f);
                    moveForward = clamp(forwardTravel, -1.0f, 1.0f);
                }
                handled = true;
            }
            if (pointer == fireInput.attackPointer()) {
                fireLastX = screenX;
                fireLastY = screenY;
                handled = true;
            }
            if (pointer == fireInput.lookPointer()) {
                lookDeltaX += (screenX - lookLastX) * touchSensitivity;
                lookDeltaY += (screenY - lookLastY) * touchSensitivity;
                lookLastX = screenX;
                lookLastY = screenY;
                handled = true;
            }
            return handled;
        }

        @Override
        public boolean touchUp(int screenX, int screenY, int pointer, int button) {
            if (pointer == tacticalPointer) {
                tacticalPointer = -1;
                if (!tacticalInputAvailable()) {
                    closeTacticalWheel();
                } else if (tacticalWheelOpen) {
                    int choice = tacticalWheelChoiceAt(screenX, screenY);
                    if (choice >= 0) tacticalQuickSelection = choice;
                    if (choice >= 0 || tacticalWheelTap || !controls().tactical.contains(
                            screenX, screenY, Gdx.graphics.getWidth(), Gdx.graphics.getHeight())) {
                        closeTacticalWheel();
                    }
                } else {
                    float scale = Math.max(1f, controls().blade ? controls().tactical.w(Gdx.graphics.getWidth())
                            : Math.min(controls().tactical.w(Gdx.graphics.getWidth()),
                                    controls().tactical.h(Gdx.graphics.getHeight())));
                    resolveTacticalGesture((System.nanoTime() - tacticalStartNanos) / 1_000_000_000f,
                            (screenX - tacticalStartX) / scale, (screenY - tacticalStartY) / scale);
                }
                tacticalWheelTap = false;
                return releasePointer(pointer, false);
            }
            if (campaignDialogue || ascensionPromptOpen()) return false;
            if (pointer == backpackScrollPointer && inventoryOpen && touchPack != null) {
                movePackTouch(screenX, screenY);
                if (samePackTarget(screenX, screenY)) {
                    handleBackpackTap(screenX, screenY, touchWidth, touchHeight);
                }
            }
            return releasePointer(pointer, false);
        }

        @Override
        public boolean touchCancelled(int screenX, int screenY, int pointer, int button) {
            if (pointer == tacticalPointer) closeTacticalWheel();
            if (campaignDialogue || ascensionPromptOpen()) return false;
            return releasePointer(pointer, true);
        }

        private boolean releasePointer(int pointer, boolean cancelled) {
            if (pointer < 0 || pointer >= MAX_POINTERS) return true;
            if (pointer == inspectorPointer) inspectorPointer = -1;
            if (pointer == inspectorMovePointer) {
                inspectorMovePointer = -1;
                inspectorForward = inspectorRight = 0f;
            }
            if (pointer == inspectorUpPointer) inspectorUpPointer = -1;
            if (pointer == inspectorDownPointer) inspectorDownPointer = -1;
            if (dzekInspectionOpen()) {
                consumedPointers[pointer] = false;
                return true;
            }
            if (pointer == carSteerPointer) {
                carSteerPointer = -1;
                carTouchSteer = 0;
                return true;
            }
            if (pointer == carPedalPointer) {
                carPedalPointer = -1;
                carTouchPedal = 0;
                return true;
            }
            if (pointer == backpackScrollPointer) {
                clearPackTouch();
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
                movementSprinting = false;
                moveForward = 0.0f;
                moveRight = 0.0f;
                handled = true;
            }
            boolean liftedLook = pointer == fireInput.lookPointer();
            if (fireInput.touchUp(pointer, cancelled)) {
                if (liftedLook && fireInput.lookPointer() != -1) {
                    lookLastX = fireLastX;
                    lookLastY = fireLastY;
                }
                handled = true;
            }
            return handled;
        }

        private void clearPointers() {
            clearInspectorPointers();
            closeTacticalWheel();
            carPedalPointer = carSteerPointer = -1;
            movementPointer = -1;
            movementSprinting = false;
            movementOriginX = movementOriginY = 0.0f;
            lookLastX = lookLastY = 0.0f;
            fireLastX = fireLastY = 0.0f;
            leanLeftPointer = leanRightPointer = -1;
            clearPackTouch();
            for (int i = 0; i < consumedPointers.length; i++) consumedPointers[i] = true;
        }
    }

    private final class FpsFrameLayer extends Visual {
        private final SpriteBatch radioUiBatch = new SpriteBatch();
        private final ShapeRenderer radioUiShapes = new ShapeRenderer();
        private final BitmapFont radioUiFont = new BitmapFont();
        private final Texture inventoryIcons = loadTavernIcon("sprites/rust_item_icons.png");
        private final Texture watchIcons = loadTavernIcon(WatchIcons.PATH);
        private final Texture wf516Icon = loadTavernIcon(Assets.Sprites.WF516_PACK);
        private final Texture radioTexture = createRadioTexture();
        private final Texture tavernAleIcon = loadTavernIcon("sprites/tavern_ale.png");
        private final Texture tavernWolfIcon = loadTavernIcon("sprites/tavern_green_wolf.png");
        private final Sound radioStaticSound = createRadioStaticSound();



        private final ShapeRenderer shapes = new ShapeRenderer();
        private final SpriteBatch batch = new SpriteBatch();
        private final BitmapFont font = new BitmapFont();
        private final OrthographicCamera hudCamera = new OrthographicCamera();
        private final Texture wolfHealthIcon;
        private final float[] wolfHealthMesh = new float[4096];
        private final int wolfHealthVertices;
        private float wolfHealthLastRatio = -1f, wolfHealthLastFlash = -1f;
        private long wolfHealthStyle;
        private final FpsHudText hudText = new FpsHudText();
        private final FpsHudLayout.Rect bossLane = new FpsHudLayout.Rect(0.24f, 0.175f, 0.52f, 0.085f);
        private final FpsHudLayout.Rect[] slotBoxes = new FpsHudLayout.Rect[QuickSlot.SIZE];
        private FpsHudLayout.Rect cachedQuickStrip;
        private final String[] slotNumbers = new String[QuickSlot.SIZE];
        private final boolean[] slotEquipped = new boolean[QuickSlot.SIZE];
        private final int[] slotSprite = new int[QuickSlot.SIZE];
        private final int[] slotLabelCounts = new int[QuickSlot.SIZE];
        private final BitmapFontCache slotNumberCache = radioUiFont.newFontCache();
        private final BitmapFontCache slotBadgeCache = radioUiFont.newFontCache();
        private int hotbarInput = -1, hotbarPlan = -1, slotLabelFlags = -1;
        private float slotLabelWidth = -1, slotLabelHeight = -1;
        private boolean nativeHotbarAvailable = true;
        private final FpsGpuRenderer gpuRenderer;

        FpsFrameLayer() {
            super(0.0f, 0.0f, Camera.main.width, Camera.main.height);
            com.watabou.utils.RuntimeDiagnostics.mark("RustFpsScene.FpsFrameLayer: begin");

            // Slot bounds are normalized. Pixel sizes and item state stay live.
            for (int slot = 0; slot < QuickSlot.SIZE; slot++) {
                slotNumbers[slot] = Integer.toString(slot + 1);
            }

            Texture healthIcon = null;
            try {
                healthIcon = new Texture(Gdx.files.internal(FpsHudLayout.HEALTH_ICON_ASSET));
                healthIcon.setFilter(Texture.TextureFilter.Linear, Texture.TextureFilter.Linear);
            } catch (RuntimeException ignored) {
                // The procedural Rust mesh is independent of the historical fallback icon.
            }
            wolfHealthIcon = healthIcon;
            wolfHealthVertices = bridge == null ? RustFpsBridge.wolfHealthMesh(wolfHealthMesh)
                    : bridge.operatorHealthMesh(wolfHealthMesh);
            com.watabou.utils.RuntimeDiagnostics.mark("RustFpsScene.FpsFrameLayer: constructing FpsGpuRenderer");
            gpuRenderer = new FpsGpuRenderer(activeLevelSnapshot, bridge != null && bridge.moonBossFrame() != null, bridge != null && bridge.usesBlackWolfDzek());
            com.watabou.utils.RuntimeDiagnostics.mark("RustFpsScene.FpsFrameLayer: FpsGpuRenderer ready");
            // FpsGpuRenderer owns the only world target and shared fisheye pass.
        }

        private void presentMoonHud() {
            if (moonHud == null || bridge.moonBossFrame() == null) return;
            float[] moon = bridge.moonBossFrame();
            moonHud.present(moon[RustFpsBridge.MOON_HP], (int)moon[RustFpsBridge.MOON_PHASE],
                    (int)moon[RustFpsBridge.MOON_ACTION], moon[RustFpsBridge.MOON_PROGRESS],
                    (int)moon[RustFpsBridge.MOON_LINE], redMoon, controls(), bridge.hasMoonCleanse(), bridge.hasMoonCrown());
        }

        @Override
        public void draw() {
            if (bossIntro != null) bossIntro.visible = false;
            if (moonHud != null) moonHud.visible = false;
            hideOverlayLabels();
            weaponReadout.visible = false;
            if (bridge == null) {
                return;
            }

            if (reunionVignette != null) {
                Gdx.gl.glClear(GL20.GL_COLOR_BUFFER_BIT | GL20.GL_DEPTH_BUFFER_BIT);
                return;
            }
            float width = Math.max(1.0f, Gdx.graphics.getWidth());
            float height = Math.max(1.0f, Gdx.graphics.getHeight());
            if (width <= height) {
                return;
            }

            try {
                // Noosa draws before update. Do not submit the zero-filled
                // initial JNI state (including camera and viewmodel matrices).
                if (!hasValidFpsFrame && runtimeFailure == null) {
                    Gdx.gl.glClear(GL20.GL_COLOR_BUFFER_BIT | GL20.GL_DEPTH_BUFFER_BIT);
                    return;
                }
                float uiScale = Math.max(1.0f, height / 360.0f);
                // The virtual 360 px baseline keeps the original restrained HUD design
                // readable on high-density landscape displays without changing its style.
                font.getData().setScale(uiScale);
                if (runtimeFailure != null) {
                    Gdx.gl.glClear(GL20.GL_COLOR_BUFFER_BIT | GL20.GL_DEPTH_BUFFER_BIT);
                    drawFailure(width, height);
                    return;
                }

                // The separate driving clock has no corresponding on-foot sample.
                FpsRenderStats stats = drivingSurfaceCar ? null : bridge.renderStats();
                float[] state;
                try {
                    if (stats != null) stats.begin(System.nanoTime());
                    state = drivingSurfaceCar ? surfaceDriveRenderState() : bridge.state();
                    gpuRenderer.setSurfaceVehiclePose(drivingSurfaceCar ? vehicleFrame : null);
                    // nativeStep already produced the camera snapshot and animated
                    // model-space AK + attached wolf-paw vertex stream together.
                    markEarlyFrame("GPU render begin");
                    boolean photograph = labPhotoRequested;
                    labPhotoRequested = false;
                    if (photograph) gpuRenderer.requestLabPhoto();
                    gpuRenderer.render(bridge, inCabin, state,
                            bridge.ak47GpuVertices(),
                            bridge.doorPanelData(), bridge.fractureMeshData(), bridge.fractureDebris(),
                            bridge.fractureDebrisFloats(), currentItemSpriteIds,
                            activeLevelSnapshot == null ? 0 : activeLevelSnapshot.width,
                            activeLevelSnapshot == null ? null : activeLevelSnapshot.wallTexturePath,
                            activeLevelSnapshot == null ? null : activeLevelSnapshot.waterTexturePath, stats);
                    if (photograph) Game.platform.presentLabPhoto(gpuRenderer.takeLabPhoto());
                    markEarlyFrame("GPU render complete; HUD begin");
                } catch (RuntimeException error) {
                    runtimeFailure = error;
                    if (drivingSurfaceCar && audio != null) audio.suspendVehicle();
                    if (townJukebox != null) townJukebox.pause();
                    Gdx.app.error("RustFpsScene", "FPS GPU render failed", error);
                    drawFailure(width, height);
                    return;
                }

                // Compose the HUD after the world lens pass, at native resolution.
                boolean showDevProfile = false;
                setupHudProjection(width, height);
                Gdx.gl.glEnable(GL20.GL_BLEND);
                Gdx.gl.glBlendFunc(GL20.GL_SRC_ALPHA, GL20.GL_ONE_MINUS_SRC_ALPHA);
                updateTacticalFeedback(state, Gdx.graphics.getDeltaTime());
                if (bossIntro != null) {
                    bossIntro.present(Dungeon.level, System.nanoTime());
                    // Menus and death/chasm covers retain their normal draw priority.
                    bossIntro.visible &= !inCabin && !campaignDialogue && !drivingSurfaceCar
                            && state[RustFpsBridge.PLAYER_ALIVE] >= 0.5f
                            && state[RustFpsBridge.CHASM_DARKNESS] < 0f
                            && !dzekInspectionOpen() && !devConsoleOpen && !radioShopOpen && !inventoryOpen;
                }

                if (bridge.yogGateFrame() != null) {
                    positionInteractionLabel(null);
                    if (bossIntro != null) bossIntro.visible = false;
                } else if (inCabin) {
                    positionInteractionLabel(null);
                    hideOverlayLabels();
                    weaponReadout.visible = false;
                    batch.begin();
                    font.setColor(1f, 0.76f, 0.34f, 1f);
                    drawLabel(batch, font, liftTransition == null
                            ? (Dungeon.depth == 1 ? "01   /   ARRIVED" : "02   /   ARRIVED")
                            : (liftTransition.destDepth == 2 ? "01   >   02" : "02   >   01"),
                            0f, height * 0.88f, width, Align.center);
                    batch.end();
                } else if (campaignDialogue) {
                    shapes.begin(ShapeRenderer.ShapeType.Filled);
                    shapes.setColor(0f, 0f, 0f, 0.36f);
                    shapes.rect(0f, 0f, width, height);
                    shapes.end();
                } else if (drivingSurfaceCar) {
                    positionInteractionLabel(null);
                    drawVehicleHud(width, height);
                } else if (state[RustFpsBridge.PLAYER_ALIVE] < 0.5f) {
                    positionInteractionLabel(null);
                    drawDeath(width, height);
                } else if (state[RustFpsBridge.CHASM_DARKNESS] >= 0f) {
                    positionInteractionLabel(null);
                    // Rust sends the fixed-tick cover opacity for the scene cut.
                    shapes.begin(ShapeRenderer.ShapeType.Filled);
                    shapes.setColor(0f, 0f, 0f, state[RustFpsBridge.CHASM_DARKNESS]);
                    shapes.rect(0f, 0f, width, height);
                    shapes.end();
                } else if (bridge.moonCinematic()) {
                    positionInteractionLabel(null);
                    float band = height * .12f * bridge.moonLetterbox();
                    shapes.begin(ShapeRenderer.ShapeType.Filled);
                    shapes.setColor(0f, 0f, 0f, 1f);
                    shapes.rect(0f, 0f, width, band);
                    shapes.rect(0f, height-band, width, band);
                    shapes.end();
                    presentMoonHud();
                } else if (dzekInspectionOpen()) {
                    positionInteractionLabel(null);
                    drawDzekInspectionHud(width, height);
                } else if (devConsoleOpen) {
                    positionInteractionLabel(null);
                    drawDevConsole(width, height);
                } else if (radioShopOpen) {
                    positionInteractionLabel(null);
                    drawRadioUi(width, height);
                } else if (inventoryOpen) {
                    positionInteractionLabel(null);
                    drawBackpackPanel(width, height);
                    drawMenuButtons(width, height);
                    drawQuickSlots(width, height);
                } else {
                    int transitionCell = campaignTransitionTargetCell();
                    boolean interaction = transitionCell >= 0
                            || (interactionLabel != null && interactionLabel.visible);
                    drawHud(width, height, state, transitionCell, interaction,
                            tacticalWheelOpen ? null : stats);
                    if (!tacticalWheelOpen) presentMoonHud();
                    int tacticalMask = tacticalQuickMask();
                    Item tacticalSelected = selectedTacticalQuickItem(tacticalMask);
                    drawQuickSlots(width, height, tacticalSelected);
                    drawTacticalQuick(width, height, tacticalMask, tacticalSelected);
                    if (devAvailable() && !tacticalWheelOpen) drawDevButton(width, height);
                    showDevProfile = !tacticalWheelOpen && bridge.profileLine() != null;
                }
                if (labPhotoAvailable() && !chasmFalling()) drawLabPhotoButton(width, height);
                if (stats != null) {
                    long hudEnd = System.nanoTime();
                    if (showDevProfile) drawDevProfile(width, height, uiScale);
                    stats.finish(hudEnd, showDevProfile ? System.nanoTime() : hudEnd);
                }
            } finally {
                // FpsGpuRenderer and the LibGDX HUD share Noosa's EGL context.
                // Restore the complete 2D baseline after the final overlay draw.
                markEarlyFrame("restore GLES state begin");
                restore2DRendererState();
                markEarlyFrame("restore GLES state complete");
            }
}

        private void setupHudProjection(float width, float height) {
            // Only these private HUD batches use the matrices. GL state is
            // still set by begin() on every pass, including after a resume.
            if (hudCamera.viewportWidth == width && hudCamera.viewportHeight == height) return;
            hudCamera.setToOrtho(false, width, height);
            shapes.setProjectionMatrix(hudCamera.combined);
            batch.setProjectionMatrix(hudCamera.combined);
            radioUiBatch.getProjectionMatrix().setToOrtho2D(0, 0, width, height);
            radioUiShapes.setProjectionMatrix(radioUiBatch.getProjectionMatrix());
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
            if (hasSight() && bridge.state()[RustFpsBridge.WF516_SIGHT] >= .89f) {
                if (hitMarkerSeconds > 0f) FpsClawHud.hitMarker(shapes, width, height);
            } else {
                FpsClawHud.reticle(shapes, width, height, hitMarkerSeconds > 0f);
            }
        }

        private void drawMovementHint(float width, float height) {
            boolean dragging = touchInput != null && touchInput.movementPointer >= 0;
            float x = dragging ? touchInput.movementOriginX : width * 0.15f;
            float y = dragging ? height - touchInput.movementOriginY : height * 0.211f;
            FpsHudLayout.Controls pads = controls();
            float radius = height * (pads.clawPacket != null ? .14f : .052f);
            if (pads.readouts != null || pads.bladeStick != null) {
                // Display-only anchor. The pointer's origin and gesture logic stay unchanged.
                FpsHudLayout.Rect stick = pads.bladeStick != null ? pads.bladeStick : pads.readouts.stick;
                radius = stick.h(height) * .5f;
                x = stick.x(width) + stick.w(width) * .5f;
                y = stick.bottom(height) + radius;
                drawStepCharge(shapes, x, y, radius);
                FpsClawHud.stick(shapes, x, y, radius, moveRight, moveForward,
                        dragging, dragging && touchInput.movementSprinting);
                return;
            }
            drawStepCharge(shapes, x, y, radius);
            shapes.setColor(0.65f, 0.65f, 0.60f, dragging ? 0.24f : 0.13f);
            shapes.circle(x, y, radius, 24);
            if (dragging && touchInput.movementSprinting) {
                shapes.setColor(1.0f, 0.77f, 0.36f, 0.8f);
            } else {
                shapes.setColor(0.80f, 0.79f, 0.72f, dragging ? 0.49f : 0.26f);
            }
            shapes.circle(x + moveRight * radius * 0.68f,
                    y + moveForward * radius * 0.68f, radius * 0.34f, 16);
        }

        private void drawStepCharge(ShapeRenderer renderer, float x, float y, float radius) {
            if (!redMoon || bridge == null || bridge.moonBossFrame() == null) return;
            float charge = bridge.moonBossFrame()[RustFpsBridge.MOON_STEP];
            if (charge >= 1f) renderer.setColor(.48f,.96f,.84f,.84f);
            else renderer.setColor(1f,.69f,.30f,.8f);
            renderer.rect(x - radius * .70f, y - radius * 1.1f, radius * 1.4f * charge, radius * .044f);
        }

        private void drawActionButton(ShapeRenderer renderer, FpsHudLayout.Rect rect,
                float width, float height, boolean emphasis, boolean pressed) {
            float x = rect.x(width);
            float y = rect.bottom(height);
            float w = rect.w(width);
            float h = rect.h(height);
            float border = Math.max(1.0f, height / 360.0f);
            float[] theme = controls().theme;
            renderer.setColor(theme[12], theme[13], theme[14], emphasis ? .90f : .50f);
            renderer.rect(x, y, w, h);
            int fill = pressed ? 8 : emphasis ? 4 : 0;
            renderer.setColor(theme[fill], theme[fill+1], theme[fill+2], pressed ? .96f : .89f);
            renderer.rect(x + border, y + border, w - border * 2.0f, h - border * 2.0f);
        }

        /** Field pads share the cached Rust palette; no extra batches or assets. */
        private void drawFieldButton(ShapeRenderer renderer, FpsHudLayout.Rect rect,
                float width, float height, boolean emphasis, boolean pressed) {
            float x = rect.x(width), y = rect.bottom(height);
            float w = rect.w(width), h = rect.h(height);
            float border = Math.max(1f, height / 360f);
            float[] theme = controls().theme;
            int fill = pressed ? 8 : emphasis ? 4 : 0;
            FpsHudLayout.Controls pads = controls();
            boolean round = pads.clawPacket != null && (rect == pads.primary || rect == pads.parry
                    || rect == pads.tactical || rect == pads.secondary || rect == pads.swap
                    || rect == pads.jump || rect == pads.leanLeft || rect == pads.leanRight);
            boolean bladeSupport = pads.bladeStick != null && (rect == pads.leanLeft
                    || rect == pads.leanRight || rect == pads.swap || rect == pads.jump);
            if (bladeSupport || (round && pads.readouts != null)) {
                FpsClawHud.roundPad(renderer, pads, rect, width, height, emphasis, pressed);
                return;
            }
            float edgeAlpha = theme[15] * (pressed ? 1f : emphasis ? .85f : .55f);
            if (round) {
                renderer.setColor(theme[fill], theme[fill + 1], theme[fill + 2], theme[fill + 3]);
                renderer.ellipse(x, y, w, h, 40);
                renderer.setColor(theme[12], theme[13], theme[14], edgeAlpha);
                for (int i = 0; i < 32; i++) {
                    float a = i * com.badlogic.gdx.math.MathUtils.PI2 / 32f;
                    float b = (i+1) * com.badlogic.gdx.math.MathUtils.PI2 / 32f;
                    renderer.rectLine(x + w * (.5f + .5f * com.badlogic.gdx.math.MathUtils.cos(a)),
                            y + h * (.5f + .5f * com.badlogic.gdx.math.MathUtils.sin(a)),
                            x + w * (.5f + .5f * com.badlogic.gdx.math.MathUtils.cos(b)),
                            y + h * (.5f + .5f * com.badlogic.gdx.math.MathUtils.sin(b)), border);
                }
                return;
            }
            renderer.setColor(theme[fill], theme[fill + 1], theme[fill + 2], theme[fill + 3]);
            renderer.rect(x, y, w, h);
            renderer.setColor(theme[12], theme[13], theme[14], edgeAlpha);
            renderer.rect(x, y + h - border, w, border);
            renderer.rect(x, y + h * .35f, border, h * .65f);
            renderer.rect(x + w * .74f, y, w * .26f, border);
            renderer.rect(x + w - border, y, border, h * .28f);
            if (pads.readouts != null && rect == pads.status) {
                FpsHudLayout.Rect ammo = pads.readouts.ammo;
                renderer.rect(ammo.x(width) + ammo.w(width), y + h * .16f, border, h * .68f);
            }
        }

        private void drawLabel(SpriteBatch target, BitmapFont type, CharSequence label,
                float x, float y, float width, int align) {
            type.draw(target, label, x, y, 0, label.length(), Math.max(1.0f, width),
                    align, false, "...");
        }

        private void drawLabel(SpriteBatch target, BitmapFont type, CharSequence label,
                FpsHudLayout.Rect rect, float width, float height) {
            float pad = Math.max(2.0f, height / 100.0f);
            float labelY = rect.bottom(height) + (rect.h(height) + type.getCapHeight()) * 0.5f;
            drawLabel(target, type, label, rect.x(width) + pad, labelY,
                    rect.w(width) - pad * 2.0f, Align.center);
        }

        private void drawIndexCaption(String text, FpsHudLayout.Rect pad, float width, float height) {
            drawLabel(batch, font, text, pad.x(width),
                    pad.bottom(height) + pad.h(height) * .225f + font.getCapHeight() * .5f,
                    pad.w(width), Align.center);
        }

        private void drawVehicleHud(float width, float height) {
            shapes.begin(ShapeRenderer.ShapeType.Filled);
            drawActionButton(shapes, FpsHudLayout.CAR_SPEED, width, height, false, false);
            drawActionButton(shapes, FpsHudLayout.CAR_CAMERA, width, height, false, hoodCamera);
            drawActionButton(shapes, FpsHudLayout.CAR_EXIT, width, height, false, false);
            drawActionButton(shapes, FpsHudLayout.CAR_LEFT, width, height, true, carShownSteer < 0f);
            drawActionButton(shapes, FpsHudLayout.CAR_RIGHT, width, height, true, carShownSteer > 0f);
            drawActionButton(shapes, FpsHudLayout.CAR_GAS, width, height, true,
                    carShownPedal > 0f && !carShownBrake);
            drawActionButton(shapes, FpsHudLayout.CAR_BRAKE, width, height, true,
                    carShownPedal < 0f || carShownBrake);
            shapes.end();

            float speed = vehicleFrame[RustFpsBridge.VEHICLE_SPEED];
            positionOverlayLabel(0, vehicleText(speed < -0.1f ? "speed_reverse" : "speed",
                    Math.round(Math.abs(speed) * 3.6f)), FpsHudLayout.CAR_SPEED);
            positionOverlayLabel(1, vehicleText(hoodCamera ? "chase" : "hood"), FpsHudLayout.CAR_CAMERA);
            positionOverlayLabel(2, vehicleText("exit"), FpsHudLayout.CAR_EXIT);
            positionOverlayLabel(3, "◀", FpsHudLayout.CAR_LEFT);
            positionOverlayLabel(4, "▶", FpsHudLayout.CAR_RIGHT);
            positionOverlayLabel(5, vehicleText("gas"), FpsHudLayout.CAR_GAS);
            positionOverlayLabel(6, vehicleText("brake"), FpsHudLayout.CAR_BRAKE);
        }

        // SpriteBatch.end disables blending. Re-enable it for each subsequent
        // HUD pass so the pack, slots and wheel respect the same alpha setting.
        private void beginHudShapes(ShapeRenderer renderer) {
            Gdx.gl.glEnable(GL20.GL_BLEND);
            Gdx.gl.glBlendFunc(GL20.GL_SRC_ALPHA, GL20.GL_ONE_MINUS_SRC_ALPHA);
            renderer.begin(ShapeRenderer.ShapeType.Filled);
        }

        private void drawLabPhotoButton(float width, float height) {
            FpsHudLayout.Rect button = FpsHudLayout.LAB_PHOTO;
            beginHudShapes(shapes);
            drawFieldButton(shapes, button, width, height, false, false);
            float x = button.x(width) + button.w(width) * .5f;
            float y = button.bottom(height) + button.h(height) * .48f;
            float r = button.h(height) * .23f;
            shapes.setColor(.73f, .94f, .89f, 1f);
            shapes.rect(x - 1.5f * r, y - r, 3f * r, 2f * r);
            shapes.rect(x - .6f * r, y + r, 1.2f * r, .36f * r);
            shapes.setColor(.07f, .12f, .13f, 1f);
            shapes.circle(x, y, .70f * r, 20);
            shapes.setColor(.73f, .94f, .89f, 1f);
            shapes.circle(x, y, .37f * r, 20);
            shapes.end();
        }

        private void drawMenuButtons(float width, float height) {
            FpsHudLayout.Controls pads = controls();
            beginHudShapes(shapes);
            if (!redMoon) drawFieldButton(shapes, pads.pack, width, height, inventoryOpen, false);
            drawFieldButton(shapes, pads.exit, width, height, false, false);
            shapes.end();
            // The bitmap font lacks Cyrillic glyphs, including the operator tree label.
            if (!redMoon) positionOverlayLabel(7, inventoryOpen ? packActions[4] : packTitle, pads.pack);
            positionOverlayLabel(8, inventoryOpen && loadoutOwner != null ? treeTitle : menuTitle, pads.exit);
        }

        private void drawDeath(float width, float height) {
            shapes.begin(ShapeRenderer.ShapeType.Filled);
            shapes.setColor(0.014f, 0.013f, 0.015f, 0.61f);
            shapes.rect(0.0f, 0.0f, width, height);
            FpsHudLayout.Rect plate = FpsHudLayout.DEATH;
            shapes.setColor(0.019f, 0.017f, 0.019f, 0.96f);
            shapes.rect(plate.x(width), plate.bottom(height), plate.w(width), plate.h(height));
            drawActionButton(shapes, FpsHudLayout.DEATH_EXIT, width, height, true, false);
            shapes.end();

            batch.begin();
            font.setColor(0.95f, 0.52f, 0.40f, 1.0f);
            drawLabel(batch, font, "YOU DIED", plate.x(width), height * 0.582f,
                    plate.w(width), Align.center);
            font.setColor(0.91f, 0.86f, 0.74f, 1.0f);
            drawLabel(batch, font, com.shatteredpixel.shatteredpixeldungeon.windows.WndResurrect.instance != null
                    ? "RESURRECT" : "BACK TO MENU",
                    FpsHudLayout.DEATH_EXIT, width, height);
            batch.end();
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

        private boolean lastBlade, lastKatana;
        private int lastProfile = -1, lastMagazine = -1, lastReserve = -1;
        private float lastReadoutWidth;

        // A separate Noosa line keeps the Cyrillic name and ammo together.
        // Measure only after an ammo or viewport change, including on 4:3.
        private void showWeaponReadout(boolean blade, int magazine, int reserve, float left, float centreY,
                                  float availableWidth, float lineHeight) {
            float w = Camera.main.width;
            float h = Camera.main.height;
            if (lastProfile != bridge.bladeProfile() || blade != lastBlade || lastKatana != katanaEquipped() || magazine != lastMagazine || reserve != lastReserve
                    || lastReadoutWidth != w * availableWidth) {
                lastProfile = bridge.bladeProfile();
                lastBlade = blade;
                lastKatana = katanaEquipped();
                lastMagazine = magazine;
                lastReserve = reserve;
                lastReadoutWidth = w * availableWidth;
                weaponReadout.text(blade ? (lastKatana ? katanaName : lastProfile == 0 || personalName == null ? bladeName : personalName) : "Джек Потрошитель  " + magazine + "/" + reserve);
                weaponReadout.zoom(1f);
                float scale = Math.min(lastReadoutWidth / Math.max(1f, weaponReadout.width()),
                        lineHeight * h / Math.max(1f, weaponReadout.height()));
                weaponReadout.zoom(scale);
                weaponReadout.setPos(left * w, centreY * h - weaponReadout.height() * 0.5f);
            }
            weaponReadout.visible = true;
        }

        private float captionWidth, captionHeight;
        private void bladeCaption(int index, FpsHudLayout.Rect pad, String text, boolean resized) {
            RenderedTextBlock label = bladeLabels[index];
            if (resized || !text.equals(label.text())) {
                // Fit each localized caption once, keeping even a long heavy
                // strike label on one line below its icon.
                label.text(text);
                label.zoom(1f);
                float w = pad.w(captionWidth), h = pad.h(captionHeight);
                label.zoom(Math.min(.91f * w / Math.max(1f, label.width()),
                        .205f * h / Math.max(1f, label.height())));
                label.setPos(pad.x(captionWidth) + (w - label.width()) * .5f,
                        pad.top * captionHeight + h * .785f - label.height() * .5f);
            }
            label.visible = true;
        }

        private int lastFps = -1;
        private String fpsText = "";

        /** Mesh and animation are generated by Rust; LibGDX only submits triangles. */
        private void drawWolfHealth(FpsHudLayout.Controls pads, float width, float height, float ratio) {
            if (wolfHealthVertices <= 0 || wolfHealthVertices > wolfHealthMesh.length
                    || wolfHealthVertices % 7 != 0) return;
            FpsHudLayout.Rect box = pads.clawWolf != null ? pads.clawWolf : pads.status;
            float h = box.h(height) * (pads.clawWolf != null ? .94f : .78f);
            float w = Math.min(box.w(width) * (pads.clawWolf != null ? .96f : .45f), h * .72f);
            h = Math.min(h, w / .72f);
            float x = box.x(width) + (pads.clawWolf != null ? (box.w(width) - w) * .5f : box.w(width) * .04f);
            float y = box.bottom(height) + (box.h(height) - h) * .5f;
            if (wolfHealthLastRatio != ratio || wolfHealthLastFlash != damageFlashSeconds) {
                wolfHealthStyle = RustFpsBridge.wolfHealthStyle(ratio, damageFlashSeconds);
                wolfHealthLastRatio = ratio;
                wolfHealthLastFlash = damageFlashSeconds;
            }
            x += (byte)(wolfHealthStyle >>> 24) * h / 1000f;
            y += (byte)(wolfHealthStyle >>> 32) * h / 1000f;
            float r = (wolfHealthStyle & 255L) / 255f;
            float g = ((wolfHealthStyle >>> 8) & 255L) / 255f;
            float b = ((wolfHealthStyle >>> 16) & 255L) / 255f;
            for (int p = 0; p < wolfHealthVertices; p += 7) {
                if (wolfHealthMesh[p] == 1f) shapes.setColor(.94f, .96f, .95f, 1f);
                else shapes.setColor(r, g, b, 1f);
                shapes.triangle(x + wolfHealthMesh[p+1] * w, y + (1f - wolfHealthMesh[p+2]) * h,
                        x + wolfHealthMesh[p+3] * w, y + (1f - wolfHealthMesh[p+4]) * h,
                        x + wolfHealthMesh[p+5] * w, y + (1f - wolfHealthMesh[p+6]) * h);
            }
        }

        private int lastProfileWidth = -1, lastProfileHeight = -1;

        private void drawDevProfile(float width, float height, float uiScale) {
            int fps = Gdx.graphics.getFramesPerSecond();
            int renderWidth = gpuRenderer.internalWidth(), renderHeight = gpuRenderer.internalHeight();
            if (lastFps != fps || lastProfileWidth != renderWidth || lastProfileHeight != renderHeight) {
                lastFps = fps;
                lastProfileWidth = renderWidth;
                lastProfileHeight = renderHeight;
                fpsText = fps + " FPS   3D " + renderWidth + "x" + renderHeight;
            }
            batch.begin();
            font.setColor(0.55f, 1f, 0.84f, 1f);
            font.getData().setScale(uiScale * .64f);
            float x = width * .024f, lane = width * .49f;
            float y = height * (controls().blade ? .72f : .75f), step = height * .031f;
            drawLabel(batch, font, fpsText, x, y, lane, Align.left);
            drawLabel(batch, font, bridge.profileLine(), x, y - step, lane, Align.left);
            if (bridge.nativeLine() != null)
                drawLabel(batch, font, bridge.nativeLine(), x, y - 2f * step, lane, Align.left);
            if (bridge.renderLine() != null) {
                drawLabel(batch, font, bridge.renderLine(), x, y - 3f * step, lane, Align.left);
                drawLabel(batch, font, bridge.meshLine(), x, y - 4f * step, lane, Align.left);
            }
            if (bridge.memoryLine() != null)
                drawLabel(batch, font, bridge.memoryLine(), x, y - 5f * step, lane, Align.left);
            if (bridge.hudLine() != null)
                drawLabel(batch, font, bridge.hudLine(), x, y - 6f * step, lane, Align.left);
            batch.end();
            font.getData().setScale(uiScale);
            font.setColor(0.96f, 0.86f, 0.65f, 1f);
        }

        private void drawHud(float width, float height, float[] state,
                int transitionCell, boolean interaction, FpsRenderStats stats) {
            long hudStart = stats == null ? 0L : System.nanoTime();
            FpsHudLayout.Controls pads = controls();
            boolean blade = pads.blade;
            FpsHudLayout.Readouts readouts = pads.readouts;
            FpsHudLayout.Rect plate = pads.status;
            float uiScale = Math.max(1.0f, height / 360.0f);
            float plateX = plate.x(width);
            float plateY = plate.bottom(height);
            float plateH = plate.h(height);
            float gap = 5.0f * uiScale;
            float textX = plateX + (blade ? plate.w(width) * .51f : gap);
            float readoutWidth = Math.max(1f, plateX + plate.w(width) - gap - textX);
            float barX = textX;
            float barWidth = readoutWidth;
            int hp = Math.max(0, (int)state[RustFpsBridge.PLAYER_HP]);
            int maxHp = Math.max(1, activeLevelSnapshot == null ? 100 : activeLevelSnapshot.playerMaxHp);
            float healthRatio = clamp(hp / (float)maxHp, 0.0f, 1.0f);
            boolean reloading = state[RustFpsBridge.RELOADING] > 0.5f;
            boolean jammed = (((int)state[RustFpsBridge.EVENT_FLAGS]
                    & RustFpsBridge.EVENT_WEAPON_JAMMED) != 0);
            boolean light = state[RustFpsBridge.FLASHLIGHT_ON] > 0.5f;
            int magazine = (int)state[RustFpsBridge.MAGAZINE];
            int parryState = (int)state[RustFpsBridge.PARRY_STATUS];

            shapes.begin(ShapeRenderer.ShapeType.Filled);
            drawCrosshair(width, height);
            if (hasSight()) drawFieldButton(shapes, pads.sight, width, height, true,
                    sightToggle || state[RustFpsBridge.WF516_SIGHT] > .5f);
            drawMovementHint(width, height);
            if (touchLeanEnabled) {
                drawFieldButton(shapes, pads.leanLeft, width, height, false, leanLeftHeld);
                drawFieldButton(shapes, pads.leanRight, width, height, false, leanRightHeld);
            }
            if (!bridge.moonCinematic()) drawFieldButton(shapes, pads.swap, width, height, false, weaponSwitchPressed);
            drawFieldButton(shapes, pads.light, width, height, false, light);
            if (blade) {
                boolean klyki = !katanaEquipped() && bridge.bladeProfile() == 7;
                boolean held = fireInput.touchHeld();
                FpsBladeHud.draw(shapes, pads, width, height, parryState,
                        state[RustFpsBridge.BLADE_PROGRESS], held, klyki);
                boolean resized = captionWidth != Camera.main.width || captionHeight != Camera.main.height;
                captionWidth = Camera.main.width;
                captionHeight = Camera.main.height;
                int cue = parryState >= 0 && parryState < bladeParryLabels.length ? parryState : 0;
                // Keep actual guard/counter feedback during the guard itself.
                // Holding QUICK reveals both chords without adding any buttons.
                boolean combo = klyki && held && (parryState == 0 || parryState >= 6);
                bladeCaption(0, pads.parry, combo ? klykiTwin : bladeParryLabels[cue], resized);
                bladeCaption(1, pads.secondary, klyki ? (held ? klykiMoon : klykiChain)
                        : katanaEquipped() ? katanaThrust : bladeHeavy, resized);
                bladeCaption(2, pads.primary, klyki ? klykiCut : katanaEquipped() ? katanaCut : bladeSweep, resized);
            } else {
                drawFieldButton(shapes, pads.secondary, width, height, jammed || magazine <= 5, reloading);
                drawFieldButton(shapes, pads.primary, width, height, true, fireInput.touchHeld());
                if (showParry()) {
                    drawFieldButton(shapes, pads.parry, width, height,
                            parryState >= 1 && parryState <= 4, parryState == 2 || parryState == 4);
                    int cue = parryState >= 0 && parryState < parryLabels.length ? parryState : 0;
                    if (!tacticalWheelOpen || !itemWheel().anchored) {
                        positionOverlayLabel(5, parryLabels[cue], pads.parry);
                    }
                }
            }
            if (canResetShop()) drawFieldButton(shapes, pads.reset,
                    width, height, false, resetShelvesPressed);
            if (blade && (!bridge.moonSealed() && (throwStack != null || bridge.throwVisible()))) drawFieldButton(shapes,
                    pads.grenade, width, height, false, bridge.throwVisible());
            drawFieldButton(shapes, pads.jump, width, height, false,
                    state[RustFpsBridge.PLAYER_GROUNDED] < 0.5f);
            if (interaction) {
                drawFieldButton(shapes, pads.interact, width, height, true, false);
            }
            drawFieldButton(shapes, plate, width, height, true, false);
            drawWolfHealth(pads, width, height, healthRatio);
            if (damageFlashSeconds > 0.0f) {
                shapes.setColor(0.48f, 0.055f, 0.035f, Math.min(0.34f, damageFlashSeconds * 0.75f));
                shapes.rect(0.0f, 0.0f, 5.0f * uiScale, height);
                shapes.rect(width - 5.0f * uiScale, 0.0f, 5.0f * uiScale, height);
            }
            shapes.end();

            long controlsEnd = stats == null ? 0L : System.nanoTime();
            batch.begin();
            if (wolfHealthVertices == 0 && wolfHealthIcon != null) {
                FpsHudLayout.Rect box = pads.clawWolf != null ? pads.clawWolf : plate;
                float icon = Math.min(box.w(width) * .45f, box.h(height) * .78f);
                batch.draw(wolfHealthIcon, box.x(width) + gap, box.bottom(height) + gap, icon, icon);
            }
            font.setColor(0.91f, 0.89f, 0.81f, 1.0f);
            int reserve = (int)state[RustFpsBridge.RESERVE_AMMO];
            font.getData().setScale(uiScale * 0.80f);
            if (readouts != null) {
                FpsHudLayout.Rect ammo = readouts.ammo;
                boolean low = magazine <= 5 && reserve > 0;
                font.getData().setScale(Math.min(uiScale * .63f, ammo.w(width) / 52f));
                font.setColor(.72f, .80f, .77f, 1f);
                String heading = reloading ? "LOAD" : jammed ? "JAM" : !low ? "AMMO"
                        : magazine == 0 ? "EMPTY" : "LOW";
                drawLabel(batch, font, heading, ammo.x(width),
                        ammo.bottom(height) + ammo.h(height) * .82f, ammo.w(width), Align.center);
                CharSequence count = hudText.counter("", magazine, reserve, reserve >= 65_000);
                font.getData().setScale(Math.min(uiScale, ammo.w(width) / (9f * count.length())));
                if (low || jammed) font.setColor(1f, .57f, .32f, 1f);
                else font.setColor(1f, .88f, .63f, 1f);
                drawLabel(batch, font, count, ammo.x(width),
                        ammo.bottom(height) + ammo.h(height) * .53f, ammo.w(width), Align.center);
                font.getData().setScale(uiScale * .80f);
            } else if (blade || (int)state[RustFpsBridge.ACTIVE_WEAPON] == RustFpsBridge.JACK_THE_RIPPER) {
                showWeaponReadout(blade, magazine, reserve, barX / width,
                        1f - (plateY + plateH * 0.36f) / height,
                        barWidth / width, plateH * 0.23f / height);
            } else {
                String weaponName;
                switch ((int)state[RustFpsBridge.ACTIVE_WEAPON]) {
                    case 1: weaponName = "SAIGA-12"; break;
                    case 2: weaponName = "PM"; break;
                    case 3: weaponName = "DESERT EAGLE"; break;
                    case 4: weaponName = "MK14 EBR"; break;
                    default: weaponName = "WF516"; break;
                }
                CharSequence ammo = hudText.counter(pads.clawPacket != null ? "AMMO" : weaponName,
                        magazine, reserve, reserve >= 65_000);
                font.setColor(0.84f, 0.75f, 0.54f, 1.0f);
                drawLabel(batch, font, ammo, textX, plateY + plateH * .63f, readoutWidth,
                        pads.clawPacket != null ? Align.center : Align.left);
            }

            long statusStart = stats == null ? 0L : System.nanoTime();
            StringBuilder activeDebuffs = hudText.begin();
            appendDebuffLabel(activeDebuffs, state[RustFpsBridge.STATUS_WEAKNESS_SECONDS], "WEAK");
            appendDebuffLabel(activeDebuffs, state[RustFpsBridge.STATUS_VULNERABLE_SECONDS], "VULN");
            appendDebuffLabel(activeDebuffs, state[RustFpsBridge.STATUS_HEX_SECONDS], "HEX");
            appendDebuffLabel(activeDebuffs, state[RustFpsBridge.STATUS_DEGRADE_SECONDS], "DEGR");
            appendDebuffLabel(activeDebuffs, state[RustFpsBridge.STATUS_CRIPPLE_SECONDS], "CRIP");
            if (state[RustFpsBridge.BARRIER_POINTS] > 0f) {
                if (activeDebuffs.length() > 0) activeDebuffs.append(" / ");
                activeDebuffs.append("SHIELD ").append((int)state[RustFpsBridge.BARRIER_POINTS]);
            }
            if (!redMoon && Dungeon.hero != null && Dungeon.hero.tavernStrength() > 0) {
                if (activeDebuffs.length() > 0) activeDebuffs.append(" / ");
                activeDebuffs.append("BUZZ x").append(Dungeon.hero.tavernStrength()).append(" ")
                        .append(Dungeon.hero.tavernSeconds()).append("s");
            }
            if (activeDebuffs.length() > 0) {
                font.setColor(0.96f, 0.54f, 0.27f, 1.0f);
                if (readouts != null) drawLabel(batch, font, activeDebuffs, readouts.debuffs, width, height);
                else drawLabel(batch, font, activeDebuffs, blade ? width * .024f : width * .45f,
                        height * (blade ? .742f : .350f), width * .32f, Align.left);
            }

            StringBuilder realtimeEffects = hudText.begin();
            appendDebuffLabel(realtimeEffects, state[RustFpsBridge.REALTIME_BURN_SECONDS], "BURN");
            appendDebuffLabel(realtimeEffects, state[RustFpsBridge.REALTIME_POISON_SECONDS], "POIS");
            appendDebuffLabel(realtimeEffects, state[RustFpsBridge.REALTIME_SLOW_SECONDS], "SLOW");
            appendDebuffLabel(realtimeEffects, state[RustFpsBridge.LULLABY_DROWSY_SECONDS], "DROWSY");
            appendDebuffLabel(realtimeEffects, state[RustFpsBridge.LULLABY_SLEEP_SECONDS], "SLEEP");
            float mindVision = state[RustFpsBridge.POTION_VISION_SECONDS];
            appendDebuffLabel(realtimeEffects, mindVision > 0f ? mindVision
                    : state[RustFpsBridge.SCANNER_SECONDS], mindVision > 0f ? "VISION" : "SCAN");
            appendDebuffLabel(realtimeEffects, state[RustFpsBridge.POTION_LEVITATION_SECONDS], "FLOAT");
            appendDebuffLabel(realtimeEffects, state[RustFpsBridge.POTION_PARALYSIS_SECONDS], "PARALYZED");
            appendDebuffLabel(realtimeEffects, state[RustFpsBridge.POTION_PURITY_SECONDS], "PURITY");
            appendDebuffLabel(realtimeEffects, state[RustFpsBridge.POTION_CONFUSION_SECONDS], "CONFUSED");
            boolean harmful = realtimeEffects.length() != 0;
            appendDebuffLabel(realtimeEffects, state[RustFpsBridge.MAGICAL_SIGHT_SECONDS], "MAGICAL SIGHT");
            appendDebuffLabel(realtimeEffects, state[RustFpsBridge.ANTI_MAGIC_SECONDS], "ANTI-MAGIC");
            appendDebuffLabel(realtimeEffects, state[RustFpsBridge.ICY_TOUCH_SECONDS], "ICY TOUCH");
            if (bridge.challengeSeconds() > 0f) {
                if (realtimeEffects.length() > 0) realtimeEffects.append("  ");
                realtimeEffects.append("CHALLENGE ").append((int)Math.ceil(bridge.challengeSeconds()));
            }
            int barkskin = (int)state[RustFpsBridge.BARKSKIN_LEVEL];
            if (barkskin > 0) {
                if (realtimeEffects.length() > 0) realtimeEffects.append("  ");
                realtimeEffects.append("BARKSKIN ").append(barkskin);
            }
            appendDebuffLabel(realtimeEffects, state[RustFpsBridge.REALTIME_HASTE_SECONDS], "FAST");
            appendDebuffLabel(realtimeEffects, state[RustFpsBridge.EXOTIC_STAMINA_SECONDS], "STAMINA");
            int aquaticBudget = (int)state[RustFpsBridge.AQUATIC_HEALING_BUDGET];
            if (aquaticBudget > 0) {
                if (realtimeEffects.length() > 0) realtimeEffects.append("  ");
                realtimeEffects.append("AQUA ").append(aquaticBudget).append(" HP");
            }
            appendDebuffLabel(realtimeEffects, state[RustFpsBridge.REALTIME_INVIS_SECONDS], "HIDE");
            if (realtimeEffects.length() > 0) {
                if (harmful) font.setColor(.96f, .60f, .32f, 1f);
                else font.setColor(.58f, .87f, .68f, 1f);
                float oldScale = font.getData().scaleX;
                font.getData().setScale(Math.min(oldScale, uiScale * .65f));
                if (readouts != null) drawLabel(batch, font, realtimeEffects, readouts.effects, width, height);
                else drawLabel(batch, font, realtimeEffects, blade ? width * .024f : width * .45f,
                        height * (blade ? .708f : .310f), width * .36f, Align.left);
                font.getData().setScale(oldScale);
            }

            long statusEnd = stats == null ? 0L : System.nanoTime();
            font.setColor(0.83f, 0.81f, 0.75f, 1.0f);
            if (blade) font.getData().setScale(Math.min(uiScale * .80f, width / 855f));
            if (readouts != null) font.getData().setScale(Math.min(uiScale * .74f, pads.leanLeft.w(width) / 55f));
            if (touchLeanEnabled && readouts == null && pads.bladeStick == null) {
                drawLabel(batch, font, "LEAN L", pads.leanLeft, width, height);
                drawLabel(batch, font, "LEAN R", pads.leanRight, width, height);
            }
            if (hasSight()) drawLabel(batch, font, "ADS", pads.sight, width, height);
            if (canResetShop()) drawLabel(batch, font, "RESET", pads.reset, width, height);
            if (blade && (!bridge.moonSealed() && (throwStack != null || bridge.throwVisible()))) {
                drawLabel(batch, font, hudText.begin().append(throwStack instanceof Bomb ? bombLabel : "F-1 ").append(throwStack == null ? 0 : throwStack.quantity()),
                        pads.grenade, width, height);
            }
            if (readouts == null && pads.bladeStick == null && !bridge.moonCinematic())
                drawLabel(batch, font, "SWAP", pads.swap, width, height);
            drawLabel(batch, font, light ? "LIGHT ON" : "LIGHT",
                    pads.light, width, height);
            CharSequence reloadText = reloading
                    ? hudText.begin().append((int)(state[RustFpsBridge.RELOAD_PROGRESS] * 100.0f)).append('%')
                    : "RELOAD";
            if (!blade && (readouts == null || reloading)) {
                drawLabel(batch, font, reloadText, pads.secondary, width, height);
            }
            if (transitionCell >= 0) {
                drawLabel(batch, font, transitionActionLabel(Dungeon.level.getTransition(transitionCell)),
                        pads.interact, width, height);
            }
            font.getData().setScale(uiScale);
            font.setColor(0.96f, 0.86f, 0.65f, 1.0f);
            if (readouts != null || pads.bladeStick != null) {
                float scale = Math.min(uiScale * .69f, pads.jump.w(width) / 55f);
                font.getData().setScale(scale);
                if (!blade) drawIndexCaption("FIRE", pads.primary, width, height);
                font.setColor(.69f, .97f, .87f, 1f);
                drawIndexCaption("JUMP", pads.jump, width, height);
                font.getData().setScale(uiScale);
            } else {
                if (!blade) drawLabel(batch, font, "FIRE", pads.primary, width, height);
                drawLabel(batch, font, "JUMP", pads.jump, width, height);
            }

            if (moonHud == null) drawThreatCompass(batch, font, state, width, height, uiScale);

            // Boss warnings, item feedback and reload messages share one lane.
            String message = null;
            if (bossRayWarning || gooChargeWarning) {
                String key = bossRayWarning ? (bossRayDanger ? "boss_ray_danger" : "boss_ray_charge")
                        : "boss_goo_charge";
                positionOverlayLabel(6, Messages.get(RustFpsScene.class, key),
                        blade || pads.clawPacket != null ? pads.feedback : bossLane);
            } else if (jammed && !reloading) {
                message = "STOPPAGE / RELOAD";
            } else if (reloading && readouts == null) {
                message = "RELOADING";
            } else if (fpsHudFeedback != null && fpsHudFeedbackSeconds > 0.0f) {
                positionOverlayLabel(6, fpsHudFeedback, pads.feedback);
            } else if (readouts == null && magazine <= 5 && reserve > 0) {
                message = magazine <= 0 ? "MAGAZINE EMPTY" : "LOW AMMO";
            }
            if (message != null) {
                font.setColor(1f, .79f, .49f, 1f);
                if (pads.clawPacket != null) drawLabel(batch, font, message, pads.feedback, width, height);
                else drawLabel(batch, font, message, width * 0.26f, height * 0.230f, width * 0.45f, Align.center);
            }
            batch.end();
            if (stats != null) stats.gameHud(hudStart, controlsEnd, statusStart, statusEnd, System.nanoTime());
            drawMenuButtons(width, height);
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
            FpsHudLayout.Controls pads = controls();
            FpsHudLayout.Readouts readouts = pads.readouts;
            FpsHudLayout.Rect contactsLane = readouts != null ? readouts.contacts
                    : alphaCreditVisible ? FpsHudLayout.ALPHA_CONTACTS : FpsHudLayout.CONTACTS;
            float oldScale = targetFont.getData().scaleX;
            float compassY = contactsLane.bottom(height) - height * .007f;
            if (readouts != null) {
                targetFont.getData().setScale(Math.min(uiScale * .68f, contactsLane.w(width) / 164f));
                compassY = pads.status.bottom(height) - height * .002f;
            }
            int count = Math.max(0, Math.min(RustFpsBridge.MAX_ENEMIES,
                    (int)state[RustFpsBridge.ENEMY_COUNT]));
            float playerX = state[RustFpsBridge.PLAYER_X];
            float playerY = state[RustFpsBridge.PLAYER_Y];
            float yaw = state[RustFpsBridge.PLAYER_YAW];
            float nearest = Float.MAX_VALUE;
            float nearestHp = 0.0f;
            int alive = 0;
            for (int i = 0; i < count; i++) {
                int base = RustFpsBridge.ENEMY_DATA_START + i * RustFpsBridge.ENEMY_DATA_STRIDE;
                if (state[base + 3] < 0.5f) continue;
                if (activeLevelSnapshot != null && i < activeLevelSnapshot.enemyRefs.length
                        && activeLevelSnapshot.enemyRefs[i] != null
                        && activeLevelSnapshot.enemyRefs[i].alignment == Char.Alignment.ALLY) continue;
                alive++;
                float dx = state[base] - playerX;
                float dy = state[base + 1] - playerY;
                float distance = (float)Math.sqrt(dx * dx + dy * dy);
                if (distance < nearest) {
                    nearest = distance;
                    nearestHp = state[base + 2];
                }
                float contact = state[RustFpsBridge.SCANNER_CONTACTS + i];
                if (contact < 0.5f) continue;
                float relative = (float)Math.atan2(dx, dy) - yaw;
                float markerX = width * 0.5f
                        + (float)Math.sin(relative) * Math.min(width * 0.16f, 130.0f * uiScale);
                float alpha = Math.max(0.35f, 1.0f - distance / 18.0f);
                if (contact >= 1.5f) targetFont.setColor(0.18f, 0.78f, 0.94f, alpha);
                else targetFont.setColor(0.72f, 0.34f, 0.25f, alpha);
                targetFont.draw(targetBatch, "!", markerX, compassY);
            }
            targetFont.setColor(0.80f, 0.77f, 0.68f, 0.95f);
            CharSequence contacts = hudText.contacts(alive, activeLevelSnapshot != null
                            && !FpsLevelSnapshot.usesDynamicBossRoster(Dungeon.level),
                    activeLevelSnapshot == null ? 0 : activeLevelSnapshot.totalEnemies, confirmedKills);
            drawLabel(targetBatch, targetFont, contacts, contactsLane, width, height);
            if (nearest < Float.MAX_VALUE) {
                targetFont.setColor(0.72f, 0.70f, 0.63f, 0.92f);
                CharSequence detail = hudText.nearest(nearest, nearestHp);
                if (readouts != null) drawLabel(targetBatch, targetFont, detail, readouts.nearest, width, height);
                else drawLabel(targetBatch, targetFont, detail,
                        width * 0.28f, height * 0.294f, width * 0.42f, Align.center);
            }
            targetFont.getData().setScale(oldScale);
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

        // Preserve the first seven FPS slots. Campaign art is packed separately
        // so the existing radio shop and field kit keep their exact UVs.
        private static final int WATCH_BASE = 7;
        private int customIconIndex(Item item) {
            return customIconIndex(item, item.image());
        }

        private int customIconIndex(Item item, int image) {
            if (item instanceof AK102) return -1;
            if (item instanceof OperatorRadio) return 0;
            if (item instanceof RadioMedkit) return 1;
            if (item instanceof TavernBottle) return ((TavernBottle)item).strength == 1 ? 3 : 4;
            if (image == ItemSpriteSheet.WATERSKIN) return 5;
            if (item instanceof Bag) return 6;
            int id = watchIcons == null ? -1 : WatchIcons.index(item, image);
            return id < 0 ? -1 : WATCH_BASE + id;
        }

        private void drawCustomIcon(SpriteBatch target, int index, float x, float y, float size) {
            if (index >= WATCH_BASE) {
                int id = index - WATCH_BASE;
                target.draw(watchIcons, x, y, size, size, WatchIcons.x(id), WatchIcons.y(id),
                        WatchIcons.CELL, WatchIcons.CELL, false, false);
            } else {
                target.draw(inventoryIcons, x, y, size, size, index * 64, 0, 64, 64, false, false);
            }
        }

        private void drawPackItemIcon(SpriteBatch target, Item item, float x, float y, float size) {
            int index = customIconIndex(item);
            if (index >= 0 && inventoryIcons != null) {
                drawCustomIcon(target, index, x, y, size);
            } else if (item instanceof AK102 && wf516Icon != null) {
                target.draw(wf516Icon, x, y, size, size);
            } else {
                gpuRenderer.drawInventoryIcon(target, item.image(), x, y, size);
            }
        }

        private void drawTacticalQuick(float width, float height, int mask, Item selected) {
            if (selected == null) return;
            int count = Integer.bitCount(mask);
            FpsHudLayout.Rect box = controls().tactical;
            FpsHudLayout.Wheel wheel = itemWheel();
            boolean anchored = tacticalWheelOpen && wheel.anchored;
            beginHudShapes(radioUiShapes);
            if (!anchored) drawFieldButton(radioUiShapes, box, width, height, true, tacticalWheelOpen);
            if (tacticalWheelOpen) {
                float cx = width * wheel.cx, cy = height * (1f - wheel.cy);
                float radius = height * wheel.unitY * (anchored ? .33f : .322f);
                radioUiShapes.setColor(.35f, .82f, .73f, .82f);
                radioUiShapes.circle(cx, cy, radius, 40);
                radioUiShapes.setColor(.025f, .030f, .032f, .96f);
                radioUiShapes.circle(cx, cy, radius * .978f, 40);
                int rank = 0;
                for (int i = 0; i < 8; i++) {
                    if ((mask & (1 << i)) == 0) continue;
                    FpsHudLayout.Rect choice = wheel.choice(rank++, count);
                    boolean hovering = anchored && touchInput != null && touchInput.tacticalPointer >= 0
                            && choice.contains(touchInput.tacticalLastX, touchInput.tacticalLastY, width, height);
                    drawFieldButton(radioUiShapes, choice, width, height,
                            tacticalItemAt(i) == selected, hovering);
                }
            }
            radioUiShapes.end();
            radioUiBatch.begin();
            float size = Math.min(box.w(width), box.h(height)) * (wheel.anchored ? .55f : .72f);
            radioUiFont.setColor(.68f, .99f, .89f, 1f);
            if (anchored) {
                drawPackItemIcon(radioUiBatch, selected, wheel.cx * width - size * .5f,
                        (1f - wheel.cy) * height - size * .5f, size);
            } else {
                drawPackItemIcon(radioUiBatch, selected, box.x(width) + box.w(width) * .06f,
                        box.bottom(height) + (box.h(height) - size) * .5f, size);
                drawLabel(radioUiBatch, radioUiFont, hudText.begin().append('x').append(selected.quantity()),
                        box.x(width) + box.w(width) * .44f, box.bottom(height) + box.h(height) * .55f,
                        box.w(width) * .50f, Align.right);
            }
            if (tacticalWheelOpen) {
                if (!anchored) {
                    drawLabel(radioUiBatch, radioUiFont, "TACTICAL", width * .4f,
                            height * .57f, width * .2f, Align.center);
                    radioUiFont.setColor(.73f, .73f, .65f, 1f);
                    drawLabel(radioUiBatch, radioUiFont, "RELEASE TO SELECT", width * .35f,
                            height * .50f, width * .30f, Align.center);
                }
                int rank = 0;
                for (int i = 0; i < 8; i++) {
                    if ((mask & (1 << i)) == 0) continue;
                    FpsHudLayout.Rect choice = wheel.choice(rank++, count);
                    Item item = tacticalItemAt(i);
                    float icon = Math.min(choice.w(width), choice.h(height)) * .72f;
                    drawPackItemIcon(radioUiBatch, item,
                            choice.x(width) + (choice.w(width) - icon) * .5f,
                            choice.bottom(height) + (choice.h(height) - icon) * .5f, icon);
                    radioUiFont.setColor(.68f, .99f, .89f, 1f);
                    drawLabel(radioUiBatch, radioUiFont, hudText.begin().append(item.quantity()),
                            choice.x(width), choice.bottom(height) + choice.h(height) * .27f,
                            choice.w(width) * .90f, Align.right);
                }
            }
            radioUiBatch.end();
        }

        private void drawDevButton(float width, float height) {
            shapes.begin(ShapeRenderer.ShapeType.Filled);
            drawActionButton(shapes, devButton(), width, height, true, false);
            shapes.end();
            batch.begin();
            font.setColor(.89f, .78f, .54f, 1f);
            drawLabel(batch, font, "DEV", devButton(), width, height);
            batch.end();
        }

        private void drawDzekInspectionHud(float width, float height) {
            hideOverlayLabels();
            weaponReadout.visible = false;
            float[] frame = bridge.dzekInspectorFrame();
            if (frame == null) return;
            boolean flying = dzekFlying();
            shapes.begin(ShapeRenderer.ShapeType.Filled);
            drawActionButton(shapes, FpsHudLayout.DZEK_BACK, width, height, false, false);
            drawActionButton(shapes, FpsHudLayout.DZEK_STUDIO, width, height, frame[21] > .5f, false);
            drawActionButton(shapes, FpsHudLayout.DZEK_MODE, width, height, flying, false);
            drawActionButton(shapes, FpsHudLayout.DZEK_FOCUS, width, height, false, false);
            if (flying) {
                drawActionButton(shapes, FpsHudLayout.DZEK_STICK, width, height,
                        touchInput != null && touchInput.inspectorMovePointer >= 0, false);
                if (touchInput != null && touchInput.inspectorMovePointer >= 0) {
                    FpsHudLayout.Rect stick = FpsHudLayout.DZEK_STICK;
                    float x = width * (stick.left + .5f * stick.width);
                    float y = height * (1f - stick.top - .5f * stick.height);
                    shapes.setColor(.66f, .85f, .84f, .92f);
                    shapes.circle(x + Math.max(-1f, Math.min(1f, touchInput.inspectorRight)) * height * .055f,
                            y + Math.max(-1f, Math.min(1f, touchInput.inspectorForward)) * height * .055f,
                            .009f * height, 16);
                }
                drawActionButton(shapes, FpsHudLayout.DZEK_UP, width, height,
                        touchInput != null && touchInput.inspectorUpPointer >= 0, false);
                drawActionButton(shapes, FpsHudLayout.DZEK_DOWN, width, height,
                        touchInput != null && touchInput.inspectorDownPointer >= 0, false);
            } else {
                drawActionButton(shapes, FpsHudLayout.DZEK_ZOOM_OUT, width, height, false, false);
                drawActionButton(shapes, FpsHudLayout.DZEK_ZOOM_IN, width, height, false, false);
            }
            shapes.end();
            batch.begin();
            font.setColor(.80f, .97f, .93f, 1f);
            drawLabel(batch, font, "BACK", FpsHudLayout.DZEK_BACK, width, height);
            drawLabel(batch, font, "STUDIO", FpsHudLayout.DZEK_STUDIO, width, height);
            drawLabel(batch, font, flying ? "ORBIT" : "FREE FLY", FpsHudLayout.DZEK_MODE, width, height);
            drawLabel(batch, font, "RECENTER", FpsHudLayout.DZEK_FOCUS, width, height);
            if (flying) {
                drawLabel(batch, font, "MOVE", FpsHudLayout.DZEK_STICK, width, height);
                drawLabel(batch, font, "UP", FpsHudLayout.DZEK_UP, width, height);
                drawLabel(batch, font, "DOWN", FpsHudLayout.DZEK_DOWN, width, height);
            } else {
                drawLabel(batch, font, "-", FpsHudLayout.DZEK_ZOOM_OUT, width, height);
                drawLabel(batch, font, "+", FpsHudLayout.DZEK_ZOOM_IN, width, height);
            }
            drawLabel(batch, font, flying ? "DRAG TO LOOK / GAME PAUSED" : "DRAG TO ORBIT / GAME PAUSED",
                    .25f * width, .105f * height, .55f * width, Align.center);
            batch.end();
        }

        private void drawDevConsole(float width, float height) {
            hideOverlayLabels();
            weaponReadout.visible = false;
            shapes.begin(ShapeRenderer.ShapeType.Filled);
            shapes.setColor(.025f, .028f, .032f, .96f);
            shapes.rect(width * .07f, height * .08f, width * .86f, height * .84f);
            drawActionButton(shapes, FpsHudLayout.DEV_POTIONS, width, height, devFamily == 0, false);
            drawActionButton(shapes, FpsHudLayout.DEV_SCROLLS, width, height, devFamily == 1 && !devPreview, false);
            drawActionButton(shapes, FpsHudLayout.DEV_PREVIEW, width, height, devPreview, false);
            drawActionButton(shapes, FpsHudLayout.DEV_CLOSE, width, height, false, false);
            boolean dzek = bridge != null && bridge.canInspectOperator();
            if (dzek) drawActionButton(shapes, FpsHudLayout.DEV_DZEK, width, height, false, false);
            int count = Math.min(12, devItems().length);
            for (int i = 0; i < count; i++) {
                drawActionButton(shapes, FpsHudLayout.devItem(i), width, height, false, false);
            }
            shapes.end();
            batch.begin();
            font.setColor(.80f, .97f, .93f, 1f);
            drawLabel(batch, font, "WOLF DEV / TEST ITEMS", width * .10f, height * .97f,
                    width * .80f, Align.center);
            drawLabel(batch, font, "POTIONS", FpsHudLayout.DEV_POTIONS, width, height);
            drawLabel(batch, font, "SCROLLS", FpsHudLayout.DEV_SCROLLS, width, height);
            drawLabel(batch, font, "FX TEST", FpsHudLayout.DEV_PREVIEW, width, height);
            drawLabel(batch, font, "CLOSE", FpsHudLayout.DEV_CLOSE, width, height);
            for (int i = 0; i < count; i++) {
                drawLabel(batch, font, devItemLabel(i) + (devPreview ? "" : " +3"), FpsHudLayout.devItem(i), width, height);
            }
            if (dzek) drawLabel(batch, font, "SPECTATOR", FpsHudLayout.DEV_DZEK, width, height);
            drawLabel(batch, font, devFeedback, width * (dzek ? .42f : .10f), height * .15f,
                    width * (dzek ? .48f : .80f), Align.center);
            batch.end();
        }

        private static final int NATIVE_HOTBAR_SLOTS = 6;

        private void drawQuickSlots(float width, float height) {
            if (redMoon) return;
            drawQuickSlots(width, height, inventoryOpen ? null : selectedTacticalQuickItem());
        }

        private void drawQuickSlots(float width, float height, Item tacticalSelected) {
            if (redMoon) return;
            FpsHudLayout.Controls pads = controls();
            FpsHudLayout.Rect strip = pads.quickStrip;
            if (cachedQuickStrip != strip) {
                for (int slot = 0; slot < QuickSlot.SIZE; slot++) {
                    slotBoxes[slot] = pads.clawSlots != null && slot < pads.clawSlots.length
                            ? pads.clawSlots[slot] : FpsHudLayout.quickSlot(slot, QuickSlot.SIZE, strip);
                }
                cachedQuickStrip = strip;
                slotLabelFlags = -1;
            }
            radioUiFont.getData().setScale(Math.max(0.85f, height / 360.0f * 0.76f));
            boolean compact = pads.readouts != null && !inventoryOpen && !radioShopOpen;
            if (!nativeHotbarAvailable || QuickSlot.SIZE != NATIVE_HOTBAR_SLOTS) {
                drawQuickSlotsLegacy(width, height, tacticalSelected, compact);
                return;
            }

            int visible = 0, sources = 0, equipped = 0, emphasis = 0, pressed = 0;
            boolean labelsDirty = slotLabelWidth != width || slotLabelHeight != height;
            for (int slot = 0; slot < NATIVE_HOTBAR_SLOTS; slot++) {
                int bit = 1 << slot;
                Item item = Dungeon.quickslot.getItem(slot);
                int quantity = item == null ? 0 : item.quantity();
                if (compact && quantity <= 0) continue;
                visible |= bit;
                if (item != null) {
                    int image = item.image();
                    int custom = inventoryIcons == null ? -1 : customIconIndex(item, image);
                    int source = custom >= 0 ? 2 : item instanceof AK102 && wf516Icon != null ? 3 : 1;
                    slotSprite[slot] = custom >= 0 ? custom : image;
                    sources |= source << (slot * 2);
                }
                boolean isEquipped = item instanceof EquipableItem && isCampaignGearEquipped(item);
                if (isEquipped) equipped |= bit;
                boolean radioSelected = radioShopOpen && item instanceof OperatorRadio;
                if (radioSelected) pressed |= bit;
                if (assigningQuickSlotItem != null || isEquipped || radioSelected
                        || (tacticalSelected != null && item == tacticalSelected)) emphasis |= bit;
                int badge = quantity > 1 ? quantity : 0;
                if (slotLabelCounts[slot] != badge) {
                    slotLabelCounts[slot] = badge;
                    labelsDirty = true;
                }
            }
            int key = visible | (sources << NATIVE_HOTBAR_SLOTS);
            if (hotbarInput != key) {
                hotbarInput = key;
                hotbarPlan = RustFpsBridge.hotbarPlan(visible, sources);
                if (hotbarPlan < 0) {
                    nativeHotbarAvailable = false;
                    drawQuickSlotsLegacy(width, height, tacticalSelected, compact);
                    return;
                }
            }
            if (visible == 0) return;

            int labelFlags = visible | (equipped << NATIVE_HOTBAR_SLOTS);
            if (labelsDirty || slotLabelFlags != labelFlags) {
                rebuildSlotLabels(width, height, visible, equipped);
                slotLabelWidth = width;
                slotLabelHeight = height;
                slotLabelFlags = labelFlags;
            }

            beginHudShapes(radioUiShapes);
            for (int slot = 0; slot < NATIVE_HOTBAR_SLOTS; slot++) {
                int bit = 1 << slot;
                if ((visible & bit) != 0) drawFieldButton(radioUiShapes, slotBoxes[slot], width, height,
                        (emphasis & bit) != 0, (pressed & bit) != 0);
            }
            radioUiShapes.end();

            // Slot rectangles do not overlap. Keep numbers under icons and badges
            // above them, while drawing icons from the same texture together.
            radioUiBatch.begin();
            slotNumberCache.draw(radioUiBatch);
            for (int order = hotbarPlan >>> NATIVE_HOTBAR_SLOTS; order != 0; order >>>= 3) {
                int slot = (order & 7) - 1;
                FpsHudLayout.Rect box = slotBoxes[slot];
                float w = box.w(width), h = box.h(height);
                float size = Math.min(w, h) * .75f;
                float x = box.x(width) + (w - size) * .5f, y = box.bottom(height) + (h - size) * .5f;
                int source = (sources >>> (slot * 2)) & 3;
                if (source == 2) drawCustomIcon(radioUiBatch, slotSprite[slot], x, y, size);
                else if (source == 3) radioUiBatch.draw(wf516Icon, x, y, size, size);
                else gpuRenderer.drawInventoryIcon(radioUiBatch, slotSprite[slot], x, y, size);
            }
            slotBadgeCache.draw(radioUiBatch);
            radioUiBatch.end();
        }

        private void rebuildSlotLabels(float width, float height, int visible, int equipped) {
            slotNumberCache.clear();
            slotBadgeCache.clear();
            slotNumberCache.setColor(.72f, .70f, .64f, .94f);
            float pad = Math.max(2f, height / 180f);
            for (int slot = 0; slot < NATIVE_HOTBAR_SLOTS; slot++) {
                int bit = 1 << slot;
                if ((visible & bit) == 0) continue;
                FpsHudLayout.Rect box = slotBoxes[slot];
                float x = box.x(width), y = box.bottom(height), w = box.w(width), h = box.h(height);
                slotNumberCache.addText(slotNumbers[slot], x + pad, y + h - pad);
                if (slotLabelCounts[slot] > 1) {
                    slotBadgeCache.setColor(.90f, .86f, .74f, 1f);
                    String count = Integer.toString(slotLabelCounts[slot]);
                    slotBadgeCache.addText(count, x + pad, y + h * .32f, 0, count.length(),
                            Math.max(1f, w - 2f * pad), Align.right, false, "...");
                }
                if ((equipped & bit) != 0) {
                    slotBadgeCache.setColor(.89f, .72f, .46f, 1f);
                    slotBadgeCache.addText("W", x + pad, y + h - pad, 0, 1,
                            Math.max(1f, w - 2f * pad), Align.right, false, "...");
                }
            }
        }

        // Compatibility path for older native libraries and nonstandard slot counts.
        private void drawQuickSlotsLegacy(float width, float height, Item tacticalSelected,
                boolean compact) {
            beginHudShapes(radioUiShapes);
            for (int slot = 0; slot < QuickSlot.SIZE; slot++) {
                Item item = Dungeon.quickslot.getItem(slot);
                if (compact && (item == null || item.quantity() <= 0)) continue;
                slotEquipped[slot] = item instanceof EquipableItem && isCampaignGearEquipped(item);
                boolean radioSelected = radioShopOpen && item instanceof OperatorRadio;
                drawFieldButton(radioUiShapes, slotBoxes[slot], width, height,
                        assigningQuickSlotItem != null || slotEquipped[slot] || radioSelected
                                || (tacticalSelected != null && item == tacticalSelected),
                        radioSelected);
            }
            radioUiShapes.end();

            radioUiBatch.begin();
            for (int slot = 0; slot < QuickSlot.SIZE; slot++) {
                FpsHudLayout.Rect box = slotBoxes[slot];
                float x = box.x(width);
                float y = box.bottom(height);
                float w = box.w(width);
                float h = box.h(height);
                Item item = Dungeon.quickslot.getItem(slot);
                if (compact && (item == null || item.quantity() <= 0)) continue;
                float pad = Math.max(2.0f, height / 180.0f);
                radioUiFont.setColor(0.72f, 0.70f, 0.64f, 0.94f);
                radioUiFont.draw(radioUiBatch, slotNumbers[slot], x + pad, y + h - pad);
                if (item != null) {
                    float size = Math.min(w, h) * .75f;
                    drawPackItemIcon(radioUiBatch, item, x + (w - size) * .5f,
                            y + (h - size) * .5f, size);
                    if (item.quantity() > 1) {
                        radioUiFont.setColor(0.90f, 0.86f, 0.74f, 1.0f);
                        drawLabel(radioUiBatch, radioUiFont, hudText.begin().append(item.quantity()),
                                x + pad, y + h * .32f, w - 2f * pad, Align.right);
                    }
                }
                if (slotEquipped[slot]) {
                    radioUiFont.setColor(0.89f, 0.72f, 0.46f, 1.0f);
                    drawLabel(radioUiBatch, radioUiFont, "W", x + pad, y + h - pad,
                            w - 2.0f * pad, Align.right);
                }
            }
            radioUiBatch.end();
        }

        private Texture loadTavernIcon(String path) {
            try {
                Texture texture = new Texture(Gdx.files.internal(path));
                texture.setFilter(Texture.TextureFilter.Nearest, Texture.TextureFilter.Nearest);
                return texture;
            } catch (RuntimeException error) {
                Gdx.app.error("RustFpsScene", "Missing tavern icon: " + path, error);
                return null;
            }
        }

        private void drawTavernIcon(Texture icon, FpsHudLayout.Rect rect, float width, float height) {
            if (icon == null) return;
            float size = Math.min(rect.h(height) * 0.78f, rect.w(width) * 0.14f);
            radioUiBatch.draw(icon, rect.x(width) + rect.w(width) * 0.02f,
                    rect.bottom(height) + (rect.h(height) - size) * 0.5f, size, size);
        }

        private void drawSupplyIcon(int index, FpsHudLayout.Rect rect, float width, float height) {
            if (inventoryIcons == null) return;
            float size = Math.min(rect.h(height) * .78f, rect.w(width) * .14f);
            drawCustomIcon(radioUiBatch, index, rect.x(width) + rect.w(width) * .02f,
                    rect.bottom(height) + (rect.h(height) - size) * .5f, size);
        }

        private FpsHudLayout.Rect tavernTextRect(FpsHudLayout.Rect rect, Texture icon) {
            if (icon == null) return rect;
            float inset = rect.width * 0.18f;
            return new FpsHudLayout.Rect(rect.left + inset, rect.top, rect.width - inset, rect.height);
        }

        private void drawJukeboxPanel(float width, float height) {
            FpsHudLayout.Rect panel = FpsHudLayout.JUKEBOX;
            radioUiShapes.begin(ShapeRenderer.ShapeType.Filled);
            radioUiShapes.setColor(0.012f, 0.013f, 0.016f, 0.55f);
            radioUiShapes.rect(0f, 0f, width, height);
            radioUiShapes.setColor(0.063f, 0.13f, 0.14f, 0.98f);
            radioUiShapes.rect(panel.x(width), panel.bottom(height), panel.w(width), panel.h(height));
            boolean on = townJukebox.powered();
            drawActionButton(radioUiShapes, FpsHudLayout.JUKEBOX_ON, width, height, on, false);
            drawActionButton(radioUiShapes, FpsHudLayout.JUKEBOX_OFF, width, height, !on, false);
            drawActionButton(radioUiShapes, FpsHudLayout.JUKEBOX_LOCAL, width, height, townJukebox.hasLocalTrack(), false);
            drawActionButton(radioUiShapes, FpsHudLayout.JUKEBOX_TOWN, width, height, !townJukebox.hasLocalTrack(), false);
            drawActionButton(radioUiShapes, FpsHudLayout.JUKEBOX_CLOSE, width, height, false, false);
            radioUiShapes.end();

            positionOverlayLabel(0, townJukebox.text("title"), FpsHudLayout.JUKEBOX_TITLE);
            positionOverlayLabel(1, jukeboxNotice.isEmpty() ? townJukebox.statusText() : jukeboxNotice,
                    FpsHudLayout.JUKEBOX_STATUS);
            positionOverlayLabel(2, townJukebox.sourceText(), FpsHudLayout.JUKEBOX_SOURCE);
            positionOverlayLabel(3, townJukebox.text("switch_on"), FpsHudLayout.JUKEBOX_ON);
            positionOverlayLabel(4, townJukebox.text("switch_off"), FpsHudLayout.JUKEBOX_OFF);
            positionOverlayLabel(5, townJukebox.text("choose_file"), FpsHudLayout.JUKEBOX_LOCAL);
            positionOverlayLabel(6, townJukebox.text("town_tracks"), FpsHudLayout.JUKEBOX_TOWN);
            positionOverlayLabel(7, townJukebox.text("close"), FpsHudLayout.JUKEBOX_CLOSE);
        }

        private void drawRadioUi(float width, float height) {
            if (jukeboxPanelCell >= 0 && townJukebox != null) {
                drawJukeboxPanel(width, height);
                return;
            }

            FpsHudLayout.Rect panel = FpsHudLayout.RADIO;
            float panelX = panel.x(width);
            float panelY = panel.bottom(height);
            float panelW = panel.w(width);
            float panelH = panel.h(height);
            radioUiShapes.begin(ShapeRenderer.ShapeType.Filled);
            radioUiShapes.setColor(0.012f, 0.013f, 0.016f, 0.52f);
            radioUiShapes.rect(0.0f, 0.0f, width, height);
            radioUiShapes.setColor(0.05f, 0.11f, 0.12f, 0.97f);
            radioUiShapes.rect(panelX, panelY, panelW, panelH);
            boolean widow = talkingResident != null && talkingResident.isInnHost();
            boolean second = widow ? !innOption(1).isEmpty()
                    : talkingResident == null || tavernMenuOpen() || townServiceMenuOpen();
            boolean field = !surfaceShopOpen && talkingResident == null;
            boolean reading = field && archive.reading;
            if (field) drawActionButton(radioUiShapes, FpsHudLayout.RADIO_ARCHIVE, width, height, true, false);
            if (reading) {
                if (archive.hasPrevious()) drawActionButton(radioUiShapes, FpsHudLayout.RADIO_PREV, width, height, false, false);
                if (archive.hasNext()) drawActionButton(radioUiShapes, FpsHudLayout.RADIO_NEXT, width, height, false, false);
            } else {
                drawActionButton(radioUiShapes, FpsHudLayout.RADIO_AMMO, width, height, false, false);
                if (second) drawActionButton(radioUiShapes, FpsHudLayout.RADIO_MEDKIT, width, height, false, false);
            }
            if (surfaceShopOpen) {
                drawActionButton(radioUiShapes, FpsHudLayout.SHOP_TRADE, width, height, false, false);
            }
            drawActionButton(radioUiShapes, surfaceShopOpen ? FpsHudLayout.SHOP_LEAVE : FpsHudLayout.RADIO_CLOSE,
                    width, height, true, false);
            radioUiShapes.end();

            boolean bar = tavernMenuOpen();
            if (field) {
                positionOverlayLabel(0, archive.heading(Dungeon.gold), FpsHudLayout.RADIO_TITLE);
                positionOverlayLabel(5, archive.toggle, FpsHudLayout.RADIO_ARCHIVE);
                positionOverlayLabel(4, archive.close, FpsHudLayout.RADIO_CLOSE);
                if (reading) {
                    positionOverlayLabel(1, archive.entry, FpsHudLayout.RADIO_ENTRY);
                    if (archive.hasPrevious()) positionOverlayLabel(2, archive.previous, FpsHudLayout.RADIO_PREV);
                    if (archive.hasNext()) positionOverlayLabel(3, archive.next, FpsHudLayout.RADIO_NEXT);
                    drawQuickSlots(width, height);
                    return;
                }
                positionOverlayLabel(1, radioShopStatus, FpsHudLayout.RADIO_NOTICE);
            } else {
                String heading = bar ? townText("bar_title", Dungeon.gold)
                        : talkingResident != null ? talkingResident.name()
                        : townText("merchant_title", Dungeon.gold);
                positionOverlayLabel(0, heading, FpsHudLayout.SHOP_TITLE);
                positionOverlayLabel(1, radioShopStatus, FpsHudLayout.SHOP_NOTICE);
            }
            boolean supplies = talkingResident == null && !bar;
            if (bar || supplies) {
                radioUiBatch.begin();
                radioUiBatch.setColor(Color.WHITE);
                if (inventoryIcons != null) {
                    drawSupplyIcon(bar ? 3 : 2, FpsHudLayout.RADIO_AMMO, width, height);
                    drawSupplyIcon(bar ? 4 : 1, FpsHudLayout.RADIO_MEDKIT, width, height);
                } else if (bar) {
                    drawTavernIcon(tavernAleIcon, FpsHudLayout.RADIO_AMMO, width, height);
                    drawTavernIcon(tavernWolfIcon, FpsHudLayout.RADIO_MEDKIT, width, height);
                }
                radioUiBatch.end();
            }
            positionOverlayLabel(2, widow ? innOption(0)
                    : townServiceMenuOpen() ? TownServices.option(talkingResident.role, 0)
                    : bar ? townText("ale", TownResident.tavernPrice(1)) : talkingResident != null ? townText("next")
                    : townText("ammo", ammoPrice()), bar || supplies
                    ? tavernTextRect(FpsHudLayout.RADIO_AMMO, inventoryIcons != null ? inventoryIcons : bar ? tavernAleIcon : null) : FpsHudLayout.RADIO_AMMO);
            if (second) positionOverlayLabel(3,
                    widow ? innOption(1) : townServiceMenuOpen() ? TownServices.option(talkingResident.role, 1)
                    : bar ? townText("jager", TownResident.tavernPrice(2)) : townText("medkit", medkitPrice(), RadioMedkit.HEAL_AMOUNT), bar || supplies
                    ? tavernTextRect(FpsHudLayout.RADIO_MEDKIT, inventoryIcons != null ? inventoryIcons : bar ? tavernWolfIcon : null) : FpsHudLayout.RADIO_MEDKIT);
            if (!second && widow) positionOverlayLabel(3, "", FpsHudLayout.RADIO_MEDKIT);
            if (surfaceShopOpen) {
                positionOverlayLabel(5, townText("trade"), FpsHudLayout.SHOP_TRADE);
                positionOverlayLabel(4, townText("leave"), FpsHudLayout.SHOP_LEAVE);
            } else if (!field) {
                positionOverlayLabel(4, bar || townServiceMenuOpen() ? townText("leave") : townText("end"), FpsHudLayout.RADIO_CLOSE);
            }
            drawQuickSlots(width, height);
        }

        private void disposeRadioUi() {
            stopRadioStatic();
            radioTexture.dispose();
            if (inventoryIcons != null) inventoryIcons.dispose();
            if (watchIcons != null) watchIcons.dispose();
            if (wf516Icon != null) wf516Icon.dispose();
            if (tavernAleIcon != null) tavernAleIcon.dispose();
            if (tavernWolfIcon != null) tavernWolfIcon.dispose();
            radioStaticSound.dispose();
            radioUiFont.dispose();
            radioUiShapes.dispose();
            radioUiBatch.dispose();
        }

        private final String[] packActions = {
                packText("use"), packText("gear"), packText("drop"), packText("slot"), packText("close")
        };
        private final String packThrow = packText("throw"), bombLabel = packText("bomb") + " ";
        private final String packOpen = packText("open"), packBack = packText("back");
        private final String packRemove = packText("remove"), packTitle = packText("title");
        private final String packSwipe = packText("swipe"), packBagSwipe = packText("bag_swipe");
        private final String wornTag = packText("worn"), bagTag = packText("bag");
        private final String treeTitle = Messages.get(OperatorTreeWindow.class, "open");
        private final String menuTitle = packText("menu"), packEmpty = packText("empty");
        private FpsHudLayout.Rect packHeading, packHint, packCapacity, emptyList;
        private int shownCount = -1, shownCapacity = -1, shownWorn = -1;
        private String capacityLabel;
        private final FpsHudLayout.Rect[] packButtons = new FpsHudLayout.Rect[5];
        private FpsHudLayout.PackLayout packPanel;
        private final FpsHudLayout.Rect[] packRows = new FpsHudLayout.Rect[FpsHudLayout.PackLayout.MAX_ROWS];
        private FpsHudLayout.Rect packDescription, packFeedback;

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
            FpsHudLayout.PackLayout pack = packLayout(width, height);
            if (packPanel != pack) {
                packPanel = pack;
                float unit = pack.scale;
                for (int row = 0; row < pack.rows; row++) {
                    float center = pack.firstRowY - row * pack.rowHeight;
                    packRows[row] = new FpsHudLayout.Rect((pack.x + 76f * unit) / width,
                            (height - center - 8f * unit) / height, (pack.width - 156f * unit) / width,
                            22f * unit / height);
                }
                packDescription = new FpsHudLayout.Rect((pack.x + 16f * unit) / width,
                        (height - pack.y - 51f * unit) / height, (pack.width - 32f * unit) / width, 27f * unit / height);
                packFeedback = new FpsHudLayout.Rect((pack.x + 16f * unit) / width,
                        (height - pack.y - 21f * unit) / height, (pack.width - 122f * unit) / width, 20f * unit / height);
                float top = height - packPanel.y - packPanel.height;
                packHeading = new FpsHudLayout.Rect(packPanel.x / width, (top + 4f * packPanel.scale) / height,
                        packPanel.width * .41f / width, 18f * packPanel.scale / height);
                packCapacity = new FpsHudLayout.Rect((packPanel.x + packPanel.width * .41f) / width,
                        packHeading.top, packPanel.width * .59f / width, packHeading.height);
                emptyList = new FpsHudLayout.Rect(packPanel.x / width, (top + 90f * packPanel.scale) / height,
                        packPanel.width / width, 22f * packPanel.scale / height);
                packHint = new FpsHudLayout.Rect(packPanel.x / width, (top + 23f * packPanel.scale) / height,
                        packPanel.width / width, 16f * packPanel.scale / height);
                for (int i = 0; i < packButtons.length; i++) {
                    packButtons[i] = packPanel.actionBounds(i, width, height);
                }
            }
            Item selection = selectedBackpackItem();
            float[] theme = controls().theme;
            float uiScale = pack.scale;
            float panelWidth = pack.width, panelHeight = pack.height;
            float panelX = pack.x, panelY = pack.y;
            float rowHeight = pack.rowHeight, firstRowY = pack.firstRowY;
            int visibleRows = pack.rows;
            backpackScrollOffset = pack.clampOffset(backpackScrollOffset, count);

            shapes.begin(ShapeRenderer.ShapeType.Filled);
            shapes.setColor(0.035f, 0.080f, 0.087f, 0.97f);
            shapes.rect(panelX, panelY, panelWidth, panelHeight);
            shapes.setColor(0.20f, 0.37f, 0.37f, 0.96f);
            shapes.rect(panelX + 2.0f * uiScale, panelY + panelHeight - 39.0f * uiScale,
                    panelWidth - 4.0f * uiScale, 1.0f * uiScale);
            for (int row = 0; row < visibleRows; row++) {
                int itemIndex = backpackScrollOffset + row;
                if (itemIndex >= count) break;
                float rowY = firstRowY - row * rowHeight;
                boolean highlighted = backpackView != null
                        && backpackDisplayItemAt(itemIndex) == selection;
                int fill = highlighted ? 8 : (row & 1) == 0 ? 4 : 0;
                shapes.setColor(theme[fill], theme[fill+1], theme[fill+2], .96f);
                shapes.rect(panelX + 12.0f * uiScale, rowY - 12.0f * uiScale,
                        panelWidth - 24.0f * uiScale, 22.0f * uiScale);
                shapes.setColor(theme[12], theme[13], theme[14], highlighted ? 1f : .34f);
                shapes.rect(panelX + 12.0f * uiScale, rowY - 12.0f * uiScale,
                        2.0f * uiScale, 22.0f * uiScale);
            }
            shapes.end();
            shapes.begin(ShapeRenderer.ShapeType.Line);
            shapes.setColor(theme[12], theme[13], theme[14], .90f);
            shapes.rect(panelX, panelY, panelWidth, panelHeight);
            shapes.end();

            boolean showJournalKeys = isRootBackpackView() && backpackFloorKeys > 0;
            positionOverlayLabel(5, showJournalKeys ? packText("journal_keys", backpackFloorKeys)
                    : backpackBagStack.isEmpty() ? packSwipe : packBagSwipe, packHint);
            positionOverlayLabel(6, packTitle, packHeading);
            int equipped = isRootBackpackView() ? wornCount : -1;
            if (capacityLabel == null || shownCount != packCount || shownCapacity != capacity || shownWorn != equipped) {
                shownCount = packCount;
                shownCapacity = capacity;
                shownWorn = equipped;
                capacityLabel = equipped < 0 ? packText("slots", packCount, capacity)
                        : packText("capacity", packCount, capacity, equipped);
            }
            positionOverlayLabel(9, capacityLabel, packCapacity);
            if (count == 0) positionOverlayLabel(10, packEmpty, emptyList);
            batch.begin();
            for (int row = 0; row < visibleRows; row++) {
                int i = backpackScrollOffset + row;
                if (i >= count) break;
                String name;
                int quantity;
                boolean bag;
                Item displayedItem = backpackView != null ? backpackDisplayItemAt(i) : null;
                if (backpackView != null) {
                    Item item = displayedItem;
                    name = item instanceof TavernBottle ? ((TavernBottle)item).label() : item.name();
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
                boolean selectedRow = displayedItem != null && displayedItem == selection;
                boolean wornRow = displayedItem instanceof EquipableItem
                        && isCampaignGearEquipped(displayedItem);
                if (selectedRow) {
                    font.setColor(0.72f, 1f, 0.91f, 1.0f);
                } else if (wornRow) {
                    font.setColor(0.98f, 0.81f, 0.52f, 0.96f);
                } else {
                    font.setColor(0.65f, 0.78f, 0.77f, 0.96f);
                }
                font.draw(batch, hudText.packIndex(i + 1),
                        panelX + 23.0f * uiScale, rowY);
                font.setColor(0.85f, 0.83f, 0.77f, 1.0f);
                if (displayedItem != null) {
                    drawPackItemIcon(batch, displayedItem, panelX + 49f * uiScale,
                            rowY - 11f * uiScale, 21f * uiScale);
                }
                String rowName = wornRow ? name + "  " + wornTag : bag ? name + "  " + bagTag : name;
                positionPackLabel(row, rowName, packRows[row]);
                font.setColor(.65f, .86f, .81f, 1f);
                if (quantity > 1) {
                    font.draw(batch, hudText.begin().append('x').append(quantity),
                            panelX + panelWidth - 70.0f * uiScale, rowY);
                }
            }
            if (selection instanceof TavernBottle) {
                TavernBottle drink = (TavernBottle)selection;
                positionPackLabel(FpsHudLayout.PackLayout.MAX_ROWS,
                        townText("drink_hint", drink.name(), drink.seconds()),
                        packDescription);
            } else if (selection != null) {
                String description = selection.desc();
                if (description.length() > 92) description = description.substring(0, 89) + "...";
                positionPackLabel(FpsHudLayout.PackLayout.MAX_ROWS, description, packDescription);
            }
            positionPackLabel(FpsHudLayout.PackLayout.MAX_ROWS + 1, backpackStatus, packFeedback);
            if (count > visibleRows) {
                font.setColor(0.65f, 0.78f, 0.77f, 0.95f);
                font.draw(batch, (backpackScrollOffset + 1) + "-"
                                + Math.min(count, backpackScrollOffset + visibleRows)
                                + " / " + count,
                        panelX + panelWidth - 100.0f * uiScale,
                        panelY + 18.0f * uiScale);
            }
            batch.end();
            String lastAction = selection instanceof Bag
                    && backpackView != null && backpackView.items.contains(selection)
                    ? packOpen : !backpackBagStack.isEmpty() ? packBack : packActions[4];
            shapes.begin(ShapeRenderer.ShapeType.Filled);
            float actionY = pack.actionY;
            float actionWidth = pack.actionWidth();
            for (int action = 0; action < packButtons.length; action++) {
                float actionX = pack.actionX(action);
                shapes.setColor(theme[4], theme[5], theme[6], .98f);
                shapes.rect(actionX, actionY, actionWidth, pack.actionHeight);
                if (action == 2) shapes.setColor(1f, .51f, .47f, .90f); // drop
                else shapes.setColor(theme[12], theme[13], theme[14], .90f);
                shapes.rect(actionX, actionY, actionWidth, 1.0f * uiScale);
            }
            shapes.end();
            // Slots 0–4 are free while the pack owns the screen. The journal uses 5.
            for (int i = 0; i < packButtons.length; i++) {
                String caption = i == 4 ? lastAction
                        : i == 0 && isFieldThrowable(selection) ? packThrow
                        : i == 1 && isCampaignGearEquipped(selection) ? packRemove : packActions[i];
                positionOverlayLabel(i, caption, packButtons[i]);
            }
        }

        private void drawFailure(float width, float height) {
            positionInteractionLabel(null);
            Gdx.gl.glClearColor(0.075f, 0.018f, 0.018f, 1.0f);
            Gdx.gl.glClear(GL20.GL_COLOR_BUFFER_BIT);
            setupHudProjection(width, height);
            shapes.begin(ShapeRenderer.ShapeType.Filled);
            drawActionButton(shapes, FpsHudLayout.EXIT, width, height, true, false);
            shapes.end();

            batch.begin();
            font.setColor(Color.WHITE);
            drawLabel(batch, font, "EXIT", FpsHudLayout.EXIT, width, height);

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
            font.draw(batch, visibleTrace, width * 0.035f, height * 0.845f,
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
        if (redMoon && Game.incomingScene() instanceof RustFpsScene && pendingLevelSnapshot == null) {
            pendingRedMoon = true; // Preserve the lab scene across resize/recreation.
        }
        if (bridge != null && tacticalScrollToken != 0) {
            finishTacticalScroll();
            pumpWandRecharge();
            pumpArtifactRecharge();
            if (tacticalScrollToken != 0) bridge.tacticalScroll(tacticalScrollToken, 2);
        }
        clearTacticalScroll();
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
        parkAlchemySession(Game.incomingScene());
        if (bridge != null) {
            bridge.close();
            bridge = null;
        }
        RustGameModeBridge.leaveFpsMode();
        score.close();
        if (townJukebox != null) townJukebox.detach();
        if (musicStateCaptured) {
            Music.INSTANCE.enable(townJukebox == null ? previousMusicEnabled : SPDSettings.music());
            musicStateCaptured = false;
        }
        super.destroy();
    }
}
