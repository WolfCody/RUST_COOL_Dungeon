// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.shatteredpixel.shatteredpixeldungeon.actors.Actor;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Mob;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.TormentedSpirit;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.shatteredpixel.shatteredpixeldungeon.items.Item;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.PotionOfFrost;
import com.shatteredpixel.shatteredpixeldungeon.items.scrolls.Scroll;
import com.shatteredpixel.shatteredpixeldungeon.items.scrolls.ScrollOfIdentify;
import com.shatteredpixel.shatteredpixeldungeon.items.scrolls.ScrollOfRemoveCurse;
import com.shatteredpixel.shatteredpixeldungeon.items.scrolls.ScrollOfTransmutation;
import com.shatteredpixel.shatteredpixeldungeon.items.scrolls.ScrollOfUpgrade;
import com.shatteredpixel.shatteredpixeldungeon.items.weapon.melee.Shortsword;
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
        }
        System.out.println("PASS 3D equipment scrolls, invalid/stale targets, marker and blade preservation");
    }
}
