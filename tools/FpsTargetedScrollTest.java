// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.GamesInProgress;
import com.shatteredpixel.shatteredpixeldungeon.Statistics;
import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.shatteredpixel.shatteredpixeldungeon.actors.Actor;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Degrade;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Mob;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.TormentedSpirit;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Warlock;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.shatteredpixel.shatteredpixeldungeon.items.Item;
import com.shatteredpixel.shatteredpixeldungeon.items.armor.LeatherArmor;
import com.shatteredpixel.shatteredpixeldungeon.items.rings.RingOfAccuracy;
import com.shatteredpixel.shatteredpixeldungeon.items.wands.WandOfMagicMissile;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.PotionOfFrost;
import com.shatteredpixel.shatteredpixeldungeon.items.scrolls.Scroll;
import com.shatteredpixel.shatteredpixeldungeon.items.scrolls.ScrollOfIdentify;
import com.shatteredpixel.shatteredpixeldungeon.items.scrolls.ScrollOfRemoveCurse;
import com.shatteredpixel.shatteredpixeldungeon.items.scrolls.ScrollOfTransmutation;
import com.shatteredpixel.shatteredpixeldungeon.items.scrolls.ScrollOfUpgrade;
import com.shatteredpixel.shatteredpixeldungeon.items.weapon.melee.Shortsword;
import com.shatteredpixel.shatteredpixeldungeon.levels.Level;
import com.shatteredpixel.shatteredpixeldungeon.levels.Terrain;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;
import com.watabou.noosa.Game;
import com.watabou.utils.PathFinder;

import java.lang.reflect.Field;
import java.lang.reflect.Method;

public final class FpsTargetedScrollTest {
    private static final float[] NO_ROLLS = {};
    private static void check(boolean ok, String why) {
        if (!ok) throw new AssertionError(why);
    }

    private static Field field(Class<?> type, String name) throws Exception {
        var f = type.getDeclaredField(name);
        f.setAccessible(true);
        return f;
    }

    private static Method method(String name, Class<?>... args) throws Exception {
        var m = RustFpsScene.class.getDeclaredMethod(name, args);
        m.setAccessible(true);
        return m;
    }

    private static void step(RustFpsBridge bridge) {
        bridge.step(0.05f, 0, 0, 0, 0, 0, false, false, false,
                false, false, 5, 1, NO_ROLLS);
    }

    private static void upgradeStack(RustFpsScene scene, RustFpsBridge bridge,
                                     Field token, Method use, Method finish) throws Exception {
        var hero = Dungeon.hero;
        var pack = hero.belongings.backpack;
        var armor = new LeatherArmor();
        var wand = new WandOfMagicMissile();
        var ring = new RingOfAccuracy();
        var stack = new ScrollOfUpgrade();
        stack.quantity(3);
        check(wand.collect(pack) && ring.collect(pack) && stack.collect(pack), "upgrade stack fixtures");
        hero.belongings.armor = armor;
        int upgrades = Statistics.upgradesUsed;
        var selected = field(RustFpsScene.class, "selectedBackpackReference");
        var useSelected = method("useSelectedBackpackItem");
        var showPack = method("setInventoryOpen", boolean.class);
        showPack.invoke(scene, true);
        selected.set(scene, stack);
        useSelected.invoke(scene);
        check(token.getLong(scene) == 0, "pack read reserved before target");
        showPack.invoke(scene, false);
        check(stack.quantity() == 3 && Statistics.upgradesUsed == upgrades, "cancel spent upgrade or counted it");
        check(field(RustFpsScene.class, "tacticalScrollSource").get(scene) == null, "closed pack kept targeting");

        use.invoke(scene, stack);
        selected.set(scene, armor);
        useSelected.invoke(scene);
        long stale = token.getLong(scene);
        check(stale > 0, "could not select equipped armor from pack");
        for (int n = 0; n < 16 && bridge.tacticalScroll(stale, 0) == 0; n++) step(bridge);
        check(bridge.tacticalScroll(stale, 0) == 1, "missing completed receipt");
        stack.detachAll(pack);
        finish.invoke(scene); // Scene teardown can finish a queued receipt before the next validation frame.
        check(armor.level() == 0 && Statistics.upgradesUsed == upgrades
                        && token.getLong(scene) == 0 && bridge.tacticalScroll(stale, 0) < 0,
                "a completed receipt for a removed scroll gave a free upgrade");
        check(stack.collect(pack), "could not restore removed scroll stack");
        for (int n = 0; n < 24; n++) step(bridge); // Let the canceled rune animation lower the hands.

        for (Item target : new Item[]{armor, wand, ring}) {
            int before = stack.quantity();
            use.invoke(scene, stack);
            selected.set(scene, target);
            useSelected.invoke(scene);
            check(token.getLong(scene) > 0, "pack cannot target " + target.getClass());
            for (int n = 0; n < 32; n++) { step(bridge); finish.invoke(scene); }
            finish.invoke(scene); // Repeated polling must not apply a receipt again.
            check(target.level() == 1 && (before == 1 ? !pack.contains(stack) : stack.quantity() == before - 1),
                    "stack debit or single +1 failed for " + target.getClass());
        }
        check(Statistics.upgradesUsed == upgrades + 3, "upgrade statistics double counted");
        check(bridge.state()[RustFpsBridge.ACTIVE_WEAPON] == RustFpsBridge.BERSERK,
                "gear scroll altered the active 3D weapon");
    }

    private static void upgradeClearsDegrade() throws Exception {
        var floor = Dungeon.level;
        for (Mob mob : floor.mobs.toArray(new Mob[0])) mob.destroy();
        floor.mobs.clear();
        var hero = Dungeon.hero;
        hero.HP = hero.HT = 1000;
        int x = floor.width() / 2;
        int y = floor.height() / 2;
        for (int dy = -2; dy <= 2; dy++) {
            for (int dx = -3; dx <= 3; dx++) {
                int cell = (y + dy) * floor.width() + x + dx;
                Level.set(cell, Terrain.EMPTY, floor);
            }
        }
        hero.pos = y * floor.width() + x;
        Warlock warlock = new Warlock();
        warlock.pos = hero.pos + 3;
        floor.mobs.add(warlock);
        int level = hero.belongings.armor.level();
        ScrollOfUpgrade upgrade = new ScrollOfUpgrade();
        check(upgrade.collect(hero.belongings.backpack), "missing Degrade fixture scroll");

        RustFpsScene scene = new RustFpsScene();
        field(Game.class, "scene").set(field(Game.class, "instance").get(null), scene);
        field(RustFpsScene.class, "live").setBoolean(scene, true);
        FpsLevelSnapshot snapshot = FpsLevelSnapshot.captureCurrentFloor();
        field(RustFpsScene.class, "activeLevelSnapshot").set(scene, snapshot);
        Field token = field(RustFpsScene.class, "tacticalScrollToken");
        Method use = method("useTacticalItem", Item.class);
        Method finish = method("finishTacticalScroll");
        var statuses = method("applyFpsStatusEffects", hero.getClass(), float[].class);

        try (RustFpsBridge bridge = new RustFpsBridge(snapshot)) {
            field(RustFpsScene.class, "bridge").set(scene, bridge);
            for (int n = 0; n < 500
                    && bridge.state()[RustFpsBridge.STATUS_DEGRADE_SECONDS] <= 0f; n++) step(bridge);
            check(bridge.state()[RustFpsBridge.STATUS_DEGRADE_SECONDS] > 0f,
                    "Warlock did not apply native Degrade");
            statuses.invoke(scene, hero, bridge.state());
            check(hero.buff(Degrade.class) != null, "did not mirror Degrade to the hero");

            use.invoke(scene, upgrade);
            use.invoke(scene, hero.belongings.armor);
            check(token.getLong(scene) > 0, "upgrade while degraded did not reserve");
            for (int n = 0; n < 6; n++) { step(bridge); finish.invoke(scene); }
            check(bridge.state()[RustFpsBridge.STATUS_DEGRADE_SECONDS] > 0f
                            && hero.belongings.armor.level() == level
                            && hero.belongings.contains(upgrade),
                    "Upgrade consumed or cured Degrade before the marker");
            for (int n = 0; n < 16 && token.getLong(scene) > 0; n++) {
                step(bridge);
                finish.invoke(scene);
            }
            check(token.getLong(scene) == 0 && hero.belongings.armor.level() == level + 1
                            && !hero.belongings.contains(upgrade),
                    "Upgrade did not commit exact gear change and debit");
            check(bridge.state()[RustFpsBridge.STATUS_DEGRADE_SECONDS] == 0f
                            && hero.buff(Degrade.class) == null,
                    "Upgrade did not clear Degrade in both modes");
            step(bridge);
            statuses.invoke(scene, hero, bridge.state());
            check(hero.buff(Degrade.class) == null, "native Degrade reappeared after the next frame");
        }
    }

    public static void main(String[] args) throws Exception {
        FpsCatalystPickupTest.initialize(args[0]);
        SPDSettings.wolfLive(true);
        for (Mob mob : Dungeon.level.mobs.toArray(new Mob[0])) mob.destroy();
        Dungeon.level.mobs.clear();
        var pack = Dungeon.hero.belongings.backpack;
        Shortsword sword = new Shortsword();
        PotionOfFrost potion = new PotionOfFrost();
        Scroll[] scrolls = {new ScrollOfUpgrade(), new ScrollOfRemoveCurse(),
                new ScrollOfIdentify(), new ScrollOfTransmutation()};
        check(sword.collect(pack) && potion.collect(pack), "missing campaign test items");
        for (Scroll s : scrolls) check(s.collect(pack), "missing source scroll");

        RustFpsScene scene = new RustFpsScene();
        field(Game.class, "scene").set(field(Game.class, "instance").get(null), scene);
        field(RustFpsScene.class, "live").setBoolean(scene, true);
        FpsLevelSnapshot floor = FpsLevelSnapshot.captureCurrentFloor();
        field(RustFpsScene.class, "activeLevelSnapshot").set(scene, floor);
        Field token = field(RustFpsScene.class, "tacticalScrollToken");
        Field ready = field(RustFpsScene.class, "tacticalScrollSource");
        Method use = method("useTacticalItem", Item.class);
        Method finish = method("finishTacticalScroll");
        Method validate = method("validateTacticalScroll");

        try (RustFpsBridge bridge = new RustFpsBridge(floor)) {
            field(RustFpsScene.class, "bridge").set(scene, bridge);
            int[] loadout = bridge.campaignLoadout();
            loadout[1] = RustFpsBridge.BERSERK;
            bridge.restoreCampaignLoadout(loadout);
            step(bridge);

            check((boolean) use.invoke(scene, scrolls[0]), "failed to request target");
            check(ready.get(scene) == scrolls[0] && token.getLong(scene) == 0,
                    "started upgrade without a target");
            use.invoke(scene, potion);
            check(ready.get(scene) == scrolls[0] && token.getLong(scene) == 0,
                    "accepted a non-upgradable potion");
            use.invoke(scene, sword);
            long cancelled = token.getLong(scene);
            check(cancelled > 0L, "could not reserve upgrade");
            sword.detach(pack);
            validate.invoke(scene);
            check(bridge.tacticalScroll(cancelled, 0) < 0 && token.getLong(scene) == 0,
                    "stale target did not cancel reservation");
            check(pack.contains(scrolls[0]) && sword.level() == 0, "stale cast mutated inventory");
            check(sword.collect(pack), "could not restore test sword");

            for (int i = 0; i < scrolls.length; i++) {
                Scroll scroll = scrolls[i];
                if (i == 1) sword.cursed = true;
                use.invoke(scene, scroll);
                use.invoke(scene, i == 3 ? potion : sword);
                long reservation = token.getLong(scene);
                check(reservation > cancelled, "valid cast did not reserve " + scroll.getClass());
                for (int n = 0; n < 6; n++) { step(bridge); finish.invoke(scene); }
                check(pack.contains(scroll) && token.getLong(scene) == reservation,
                        "scroll spent before rune marker");
                if (i == 0) check(sword.level() == 0, "upgrade happened before marker");
                for (int n = 0; n < 26; n++) { step(bridge); finish.invoke(scene); }
                check(!pack.contains(scroll) && token.getLong(scene) == 0, "receipt spent incorrectly");
                check(bridge.state()[RustFpsBridge.ACTIVE_WEAPON] == RustFpsBridge.BERSERK,
                        "cast changed selected blade");
                if (i == 0) check(sword.level() == 1, "missing equipment upgrade");
                if (i == 1) check(!sword.cursed && sword.cursedKnown, "missing curse removal");
                if (i == 2) check(sword.isIdentified(), "missing full gear identification");
                if (i == 3) check(!pack.contains(potion), "missing transmutation of carried item");
            }
            ScrollOfTransmutation equippedScroll = new ScrollOfTransmutation();
            check(equippedScroll.collect(pack), "missing equipped transmutation scroll");
            sword.detach(pack);
            Dungeon.hero.belongings.weapon = sword;
            use.invoke(scene, equippedScroll);
            use.invoke(scene, sword);
            check(token.getLong(scene) > 0, "could not target equipped weapon");
            for (int n = 0; n < 32; n++) { step(bridge); finish.invoke(scene); }
            check(!pack.contains(equippedScroll) && Dungeon.hero.belongings.weapon != null
                            && Dungeon.hero.belongings.weapon != sword
                            && Dungeon.hero.belongings.weapon.level() == sword.level(),
                    "equipped transmutation failed to preserve usable upgraded gear");
            ScrollOfRemoveCurse spiritScroll = new ScrollOfRemoveCurse();
            check(spiritScroll.collect(pack), "missing spirit scroll");
            TormentedSpirit spirit = new TormentedSpirit();
            for (int next : PathFinder.NEIGHBOURS8) {
                int cell = Dungeon.hero.pos + next;
                if (Dungeon.level.passable[cell] && !Dungeon.level.heaps.containsKey(cell)) {
                    spirit.pos = cell;
                    break;
                }
            }
            check(spirit.pos > 0, "missing adjacent passable test cell");
            Dungeon.level.mobs.add(spirit);
            Actor.add(spirit);
            use.invoke(scene, spiritScroll);
            check(token.getLong(scene) > 0, "nearby spirit should reserve immediately");
            for (int n = 0; n < 6; n++) { step(bridge); finish.invoke(scene); }
            check(pack.contains(spiritScroll) && Dungeon.level.mobs.contains(spirit),
                    "spirit relief happened before the marker");
            for (int n = 0; n < 26; n++) { step(bridge); finish.invoke(scene); }
            check(!pack.contains(spiritScroll) && !Dungeon.level.mobs.contains(spirit)
                            && Dungeon.level.heaps.containsKey(spirit.pos),
                    "spirit relief did not commit exactly one scroll and a legacy reward");
            upgradeStack(scene, bridge, token, use, finish);
        }
        int slot = GamesInProgress.curSlot;
        Dungeon.saveAll();
        Dungeon.loadGame(slot, false);
        check(Dungeon.hero.belongings.armor.level() == 1
                        && Dungeon.hero.belongings.getItem(WandOfMagicMissile.class).level() == 1
                        && Dungeon.hero.belongings.getItem(RingOfAccuracy.class).level() == 1
                        && Dungeon.hero.belongings.getItem(ScrollOfUpgrade.class) == null,
                "save/load lost upgraded gear or restored spent scrolls");
        Dungeon.level = Dungeon.loadLevel(slot);
        upgradeClearsDegrade();
        System.out.println("PASS 3D equipment scrolls, invalid/stale targets, marker and blade preservation");
    }
}
