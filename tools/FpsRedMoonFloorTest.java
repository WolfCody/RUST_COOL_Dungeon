// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.GamesInProgress;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.LockedFloor;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.Belongings;
import com.shatteredpixel.shatteredpixeldungeon.items.Amulet;
import com.shatteredpixel.shatteredpixeldungeon.items.F1;
import com.shatteredpixel.shatteredpixeldungeon.items.Heap;
import com.shatteredpixel.shatteredpixeldungeon.items.Item;
import com.shatteredpixel.shatteredpixeldungeon.items.KingsCrown;
import com.shatteredpixel.shatteredpixeldungeon.items.bags.MagicalHolster;
import com.shatteredpixel.shatteredpixeldungeon.items.bombs.Bomb;
import com.shatteredpixel.shatteredpixeldungeon.items.bombs.FrostBomb;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.PotionOfHealing;
import com.shatteredpixel.shatteredpixeldungeon.items.weapon.AK102;
import com.shatteredpixel.shatteredpixeldungeon.items.weapon.SpiritBow;
import com.shatteredpixel.shatteredpixeldungeon.items.weapon.melee.Dagger;
import com.shatteredpixel.shatteredpixeldungeon.items.wands.WandOfMagicMissile;
import com.shatteredpixel.shatteredpixeldungeon.items.wands.Wand;
import com.shatteredpixel.shatteredpixeldungeon.items.weapon.melee.MagesStaff;
import com.shatteredpixel.shatteredpixeldungeon.items.weapon.missiles.ThrowingKnife;
import com.shatteredpixel.shatteredpixeldungeon.items.artifacts.SkeletonKey.KeyReplacementTracker;
import com.shatteredpixel.shatteredpixeldungeon.levels.LastLevel;
import com.shatteredpixel.shatteredpixeldungeon.levels.Level;
import com.shatteredpixel.shatteredpixeldungeon.levels.RedMoonLevel;
import com.shatteredpixel.shatteredpixeldungeon.levels.Terrain;
import com.shatteredpixel.shatteredpixeldungeon.levels.features.LevelTransition;
import com.watabou.utils.Bundle;

import java.util.Arrays;

import static com.shatteredpixel.shatteredpixeldungeon.scenes.FpsCampaignDialogueTest.*;

/** Exercise real on-disk campaign floor files independently of the GPU and boss AI. */
public final class FpsRedMoonFloorTest {
    private static RedMoonLevel reload() throws Exception {
        Dungeon.saveLevel(GamesInProgress.curSlot);
        Dungeon.level = Dungeon.loadLevel(GamesInProgress.curSlot);
        return (RedMoonLevel)Dungeon.level;
    }

    private static void ritual() throws Exception {
        initFloor(26, 412);
        RedMoonLevel court = (RedMoonLevel) Dungeon.level;
        Belongings gear = Dungeon.hero.belongings;
        AK102 rifle = new AK102();
        rifle.cursed = true;
        gear.weapon = rifle;
        Dagger melee = new Dagger();
        gear.secondWep = melee;
        MagicalHolster holster = new MagicalHolster();
        ThrowingKnife knife = new ThrowingKnife();
        holster.items.add(knife);
        Wand wand = new WandOfMagicMissile();
        holster.items.add(wand);
        wand.charge(Dungeon.hero);
        MagesStaff staff = new MagesStaff(new WandOfMagicMissile());
        gear.backpack.items.add(staff);
        staff.applyWandChargeBuff(Dungeon.hero);
        holster.quickUseItem = knife;
        gear.thrownWeapon = knife;
        Item grenades = new F1().quantity(4);
        Item healing = new PotionOfHealing().quantity(3);
        SpiritBow bow = new SpiritBow();
        KingsCrown crown = new KingsCrown();
        gear.backpack.items.addAll(Arrays.asList(holster, grenades, healing, bow, crown, new FrostBomb()));
        Dungeon.quickslot.setSlot(0, rifle);
        Dungeon.quickslot.setSlot(1, grenades);
        Dungeon.quickslot.setSlot(2, knife);
        Dungeon.quickslot.setSlot(3, new Bomb().virtual());
        Dungeon.quickslot.setSlot(4, healing);
        FpsCampaignPickup pickup = new FpsCampaignPickup();
        check(pickup.supports(grenades), "F-1 must be available before the ritual");
        court.syncRitual(Dungeon.hero, false);
        new RedMoonLevel().syncRitual(Dungeon.hero, true);
        check(gear.weapon == rifle && gear.backpack.contains(grenades), "unrelated ritual frame");
        court.syncRitual(Dungeon.hero, true);
        check(gear.weapon == null && gear.thrownWeapon == null && gear.secondWep == melee,
                "equipment disarm");
        check(holster.items.isEmpty() && holster.quickUseItem == null && gear.backpack.contains(holster)
                && !gear.backpack.contains(grenades) && gear.getItem(Bomb.class) == null, "nested weapon removal");
        check(staff.wandClass() == null && gear.backpack.contains(staff)
                && gear.getItem(Wand.class) == null && !wand.tryToZap(Dungeon.hero, Dungeon.hero.pos)
                && !wand.collect(), "wand or embedded wand escaped the ritual");
        for (int i = 0; i < 4; i++) check(Dungeon.quickslot.getItem(i) == null, "ordnance quickslot " + i);
        check(Dungeon.quickslot.getItem(4) == healing && healing.quantity() == 3
                && gear.backpack.contains(crown) && gear.backpack.contains(bow), "non-ordnance damage");
        Heap heap = new Heap();
        heap.items.add(grenades);
        heap.items.add(new Amulet());
        check(pickup.select(heap) instanceof Amulet && heap.items.size() == 2, "pickup obscures quest reward");
        check(!grenades.collect() && !knife.collect(holster) && !rifle.doEquip(Dungeon.hero)
                && !rifle.equipSecondary(Dungeon.hero), "reacquired disarmed weapon");
        knife.cast(Dungeon.hero, Dungeon.hero.pos);
        rifle.execute(Dungeon.hero, AK102.AC_SHOOT);
        court = reload();
        gear.backpack.items.add(new F1());
        court.onArrival(Dungeon.hero);
        check(RedMoonLevel.ritualActive() && gear.getItem(F1.class) == null && !new Bomb().collect(),
                "restored ritual bypass");
        court.syncBossState(null, true);
        check(!RedMoonLevel.ritualActive() && pickup.supports(grenades) && grenades.collect(),
                "temporary pickup restriction survived victory");
        court.syncRitual(Dungeon.hero, true);
        check(gear.backpack.contains(grenades), "stale cast replayed after victory");
    }

    public static void main(String[] args) throws Exception {
        boot(args[0]);
        initFloor(26, 24751);
        RedMoonLevel court = (RedMoonLevel) Dungeon.level;
        check(Dungeon.bossLevel() && court.width() == 32 && court.height() == 30, "court dimensions");
        check(court.mobs.isEmpty() && court.heaps.size == 0 && !court.spawnMob(0), "unexpected encounter");
        for (int i = 0; i < court.length(); i++) {
            boolean edge = i % 32 == 0 || i % 32 == 31 || i < 32 || i >= 29 * 32;
            check(court.solid[i] == edge && court.passable[i] != edge, "campaign/LAB collision mismatch");
        }
        LevelTransition up = court.getTransition(LevelTransition.Type.REGULAR_ENTRANCE);
        LevelTransition down = court.getTransition(LevelTransition.Type.REGULAR_EXIT);
        check(up.destDepth == 25 && down.destDepth == 27 && court.map[up.cell()] == Terrain.ENTRANCE
                && court.map[down.cell()] == Terrain.EXIT, "stair destinations");
        court.onArrival(Dungeon.hero);
        court.unseal();
        check(!court.activateTransition(Dungeon.hero, down) && !court.activateTransition(Dungeon.hero, up)
                && court.locked && Dungeon.hero.buff(LockedFloor.class) != null, "premature escape");

        int[] state = new int[32];
        Arrays.fill(state, 854);
        court.syncBossState(state, false);
        state[0] = 42;
        court = reload();
        check(court.locked && !court.defeated() && court.bossState()[0] == 854, "resume state");
        check(court.entrance == up.cell() && court.exit == down.cell(), "restored FPS stair cells");
        court.syncBossState(state, true);
        court.syncBossState(new int[32], false);
        court = reload();
        check(!court.locked && court.defeated() && court.bossState()[0] == 42
                && Dungeon.hero.buff(LockedFloor.class) == null, "persistent victory");

        Dungeon.depth = 27;
        Level last = Dungeon.level = Dungeon.newLevel();
        check(last instanceof LastLevel && !Dungeon.bossLevel() && last.getTransition(null).destDepth == 26
                && last.heaps.get(LastLevel.AMULET_POS).peek() instanceof Amulet, "Amulet and return");
        Bundle old = new Bundle();
        int[] keys = new int[26];
        keys[25] = 7;
        old.put(KeyReplacementTracker.IRON_NEEDED, keys);
        old.put(KeyReplacementTracker.GOLDEN_NEEDED, keys);
        old.put(KeyReplacementTracker.CRYSTAL_NEEDED, keys);
        KeyReplacementTracker tracker = new KeyReplacementTracker();
        tracker.restoreFromBundle(old);
        tracker.clearDepth();
        check(tracker.ironKeysNeeded[25] == 7 && tracker.goldenKeysNeeded[26] == -1
                && tracker.crystalKeysNeeded[27] == -1, "legacy key tracker");
        Dungeon.depth = 26;
        Dungeon.level = Dungeon.loadLevel(GamesInProgress.curSlot);
        check(((RedMoonLevel)Dungeon.level).defeated() && Dungeon.level.getTransition(null).destDepth == 25,
                "return from Amulet");
        // A pre-migration slot has a serialized LastLevel at 26, with stairs leading directly to 25.
        Dungeon.level = new LastLevel();
        Dungeon.level.create();
        Dungeon.saveLevel(GamesInProgress.curSlot);
        Dungeon.level = Dungeon.loadLevel(GamesInProgress.curSlot);
        check(Dungeon.level instanceof LastLevel && !Dungeon.bossLevel()
                && Dungeon.level.getTransition(null).destDepth == 25, "legacy Amulet save");
        ritual();
        System.out.println("PASS Red Moon stairs, seal, disarm, disk saves, Amulet, ascent and legacy saves");
    }
}
