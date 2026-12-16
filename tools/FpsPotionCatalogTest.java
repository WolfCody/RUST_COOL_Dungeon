package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Mob;
import com.shatteredpixel.shatteredpixeldungeon.items.Generator;
import com.shatteredpixel.shatteredpixeldungeon.items.Item;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.Potion;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.PotionOfPurity;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.PotionOfFrost;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.PotionOfParalyticGas;
import com.shatteredpixel.shatteredpixeldungeon.items.scrolls.Scroll;
import com.shatteredpixel.shatteredpixeldungeon.items.scrolls.ScrollOfIdentify;
import com.shatteredpixel.shatteredpixeldungeon.items.scrolls.ScrollOfRemoveCurse;
import com.shatteredpixel.shatteredpixeldungeon.items.scrolls.ScrollOfTransmutation;
import com.shatteredpixel.shatteredpixeldungeon.items.scrolls.ScrollOfUpgrade;
import com.shatteredpixel.shatteredpixeldungeon.items.weapon.melee.Shortsword;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.PotionOfStrength;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.PotionOfExperience;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.PotionOfMindVision;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;
import com.watabou.noosa.Game;

import java.lang.reflect.Field;
import java.lang.reflect.Method;

public final class FpsPotionCatalogTest {
    private static final float[] NO_ENEMY_ROLLS = {};

    private static void check(boolean value, String reason) {
        if (!value) throw new AssertionError(reason);
    }

    private static Field field(Class<?> type, String name) throws Exception {
        Field result = type.getDeclaredField(name);
        result.setAccessible(true);
        return result;
    }

    private static Method sceneMethod(String name, Class<?>... types) throws Exception {
        Method result = RustFpsScene.class.getDeclaredMethod(name, types);
        result.setAccessible(true);
        return result;
    }

    private static void step(RustFpsBridge bridge) {
        bridge.step(0.05f, 0, 0, 0, 0, 0, false, false, false,
                false, false, 5, 1, NO_ENEMY_ROLLS);
    }

    private static void standardCatalog() throws Exception {
        var pack = Dungeon.hero.belongings.backpack;
        Field token = field(RustFpsScene.class, "tacticalScrollToken");
        Method use = sceneMethod("useTacticalItem", Item.class);
        Method finish = sceneMethod("finishTacticalScroll");
        for (Generator.Category group : new Generator.Category[]{Generator.Category.POTION, Generator.Category.SCROLL}) {
            check(group.classes.length == 12, "catalog changed: audit the extra entries");
            for (Class<?> type : group.classes) {
                Item item = (Item) type.getDeclaredConstructor().newInstance();
                check(item.collect(pack), "could not collect " + type.getSimpleName());
                Item target = null;
                if (item instanceof ScrollOfTransmutation) {
                    target = new PotionOfFrost();
                } else if (item instanceof ScrollOfUpgrade || item instanceof ScrollOfIdentify
                        || item instanceof ScrollOfRemoveCurse) {
                    target = new Shortsword();
                    if (item instanceof ScrollOfRemoveCurse) target.cursed = true;
                }
                if (target != null) check(target.collect(pack), "could not collect target for " + type.getSimpleName());
                Dungeon.hero.HP = Dungeon.hero.HT;
                RustFpsScene scene = new RustFpsScene();
                field(Game.class, "scene").set(field(Game.class, "instance").get(null), scene);
                var floor = FpsLevelSnapshot.captureCurrentFloor();
                field(RustFpsScene.class, "activeLevelSnapshot").set(scene, floor);
                field(RustFpsScene.class, "live").setBoolean(scene, true);
                try (RustFpsBridge bridge = new RustFpsBridge(floor)) {
                    field(RustFpsScene.class, "bridge").set(scene, bridge);
                    step(bridge);
                    check((boolean) use.invoke(scene, item), "no tactical entry for " + type.getSimpleName());
                    if (target != null) {
                        check(token.getLong(scene) == 0, "targeted scroll cast without a target");
                        use.invoke(scene, target);
                    }
                    long cast = token.getLong(scene);
                    check(cast > 0, "native reservation failed for " + type.getSimpleName());
                    for (int i = 0; i < 5; i++) { step(bridge); finish.invoke(scene); }
                    check(token.getLong(scene) == cast && pack.contains(item),
                            "consumed before animation marker: " + type.getSimpleName());
                    for (int i = 0; i < 28; i++) { step(bridge); finish.invoke(scene); }
                    check(token.getLong(scene) == 0 && bridge.tacticalScroll(cast, 0) == -1 && !pack.contains(item),
                            "receipt not applied/debited exactly once for " + type.getSimpleName());
                    check(item instanceof Potion ? ((Potion) item).isKnown() : ((Scroll) item).isKnown(),
                            "unrevealed identity after " + type.getSimpleName());
                    if (item instanceof ScrollOfTransmutation) {
                        check(!pack.contains(target), "transmutation did not replace its target");
                    }
                } finally {
                    if (target != null && pack.contains(target)) target.detachAll(pack);
                }
            }
        }
        System.out.println("PASS every standard potion (12) and scroll (12) through the campaign scene and JNI");
    }

    public static void main(String[] args) throws Exception {
        FpsCatalystPickupTest.initialize(args[0]);
        SPDSettings.wolfLive(true);
        for (Mob mob : Dungeon.level.mobs.toArray(new Mob[0])) mob.destroy();
        Dungeon.level.mobs.clear();
        Dungeon.hero.HP = 1;
        RustFpsScene fps = new RustFpsScene();
        field(Game.class, "scene").set(field(Game.class, "instance").get(null), fps);
        FpsLevelSnapshot snapshot = FpsLevelSnapshot.captureCurrentFloor();
        field(RustFpsScene.class, "activeLevelSnapshot").set(fps, snapshot);
        field(RustFpsScene.class, "live").setBoolean(fps, true);
        Field token = field(RustFpsScene.class, "tacticalScrollToken");
        Method use = sceneMethod("useTacticalItem", Item.class);
        Method finish = sceneMethod("finishTacticalScroll");
        Method sync = sceneMethod("syncCampaignChangesToRust", float.class, float.class);
        float x = Dungeon.hero.pos % Dungeon.level.width() + 0.5f;
        float y = Dungeon.hero.pos / Dungeon.level.width() + 0.5f;

        try (RustFpsBridge bridge = new RustFpsBridge(snapshot)) {
            field(RustFpsScene.class, "bridge").set(fps, bridge);
            int beforeStr = Dungeon.hero.STR;
            int beforeLevel = Dungeon.hero.lvl;
            Potion[] potions = {new PotionOfStrength(), new PotionOfExperience(),
                    new PotionOfMindVision()};
            for (Potion potion : potions) {
                check(potion.collect(Dungeon.hero.belongings.backpack), "could not collect test potion");
                sync.invoke(fps, x, y);
                step(bridge);
                check((boolean) use.invoke(fps, potion), "tactical entry not handled");
                long current = token.getLong(fps);
                check(current > 0, "drink rejected: " + potion.getClass().getSimpleName());
                check(Dungeon.hero.belongings.backpack.contains(potion), "consumed before contact");
                for (int j = 0; j < 26; j++) {
                    step(bridge);
                    finish.invoke(fps);
                }
                check(token.getLong(fps) == 0 && bridge.tacticalScroll(current, 0) == -1,
                        "scene/native receipt not cleared");
                check(potion.isKnown() && !Dungeon.hero.belongings.backpack.contains(potion),
                        "revealing or exact last-bottle debit failed");
            }
            check(Dungeon.hero.STR == beforeStr + 1, "strength not persisted exactly once");
            check(Dungeon.hero.lvl == beforeLevel + 1, "XP potion did not give exactly one level");
            check(bridge.state()[RustFpsBridge.POTION_VISION_SECONDS] > 0f, "vision HUD timer missing");
            long[] effects = bridge.realtimeStatus();
            check(effects != null && effects.length == RustFpsBridge.REALTIME_STATUS_WORDS,
                    "extended save packet missing");
            for (int words : new int[]{21, 22, 27, 28, effects.length}) {
                check(bridge.restoreRealtimeStatus(java.util.Arrays.copyOf(effects, words)),
                        "rejected legacy save prefix length " + words);
            }
            check(!bridge.restoreRealtimeStatus(java.util.Arrays.copyOf(effects, 29)),
                    "accepted partial wand recharge payload");
            int previousThrow = 0;
            for (Potion vial : new Potion[]{new PotionOfParalyticGas(), new PotionOfPurity()}) {
                int flight = bridge.reservePotionThrow(Potion.fpsMapping(), Scroll.fpsMapping(),
                        vial.fpsAppearance(), 1);
                check(flight > previousThrow && bridge.confirmThrow(flight, true),
                        "throw did not reserve a fresh flight");
                previousThrow = flight;
                boolean impact = false;
                for (int ticks = 0; ticks < 75 && !impact; ticks++) {
                    step(bridge);
                    impact = bridge.pollThrowSound();
                }
                check(impact && !bridge.throwVisible() && bridge.sceneFxVisible(), "field blocked the next throw");
            }
            check(bridge.potionImpactReveals(), "purity impact should reveal the bottle");
            int[] cells = new int[49];
            check(bridge.pollPotionPurity(cells) > 0 && bridge.pollPotionPurity(cells) == 0,
                    "purity callback wasn't delivered exactly once");
        }
        System.out.println("FPS potion JNI: strength, experience, mind vision, gas and purity receipts OK");
        standardCatalog();
    }
}
