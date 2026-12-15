// SPDX-License-Identifier: GPL-3.0-or-later

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.GamesInProgress;
import com.shatteredpixel.shatteredpixeldungeon.actors.Actor;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.HeroClass;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.npcs.Ghost;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.shatteredpixel.shatteredpixeldungeon.items.Gold;
import com.shatteredpixel.shatteredpixeldungeon.items.Heap;
import com.shatteredpixel.shatteredpixeldungeon.items.Item;
import com.shatteredpixel.shatteredpixeldungeon.items.artifacts.DriedRose;
import com.shatteredpixel.shatteredpixeldungeon.items.food.Food;
import com.shatteredpixel.shatteredpixeldungeon.items.keys.IronKey;
import com.shatteredpixel.shatteredpixeldungeon.scenes.RustFpsScene;
import com.shatteredpixel.shatteredpixeldungeon.sprites.ItemSpriteSheet;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;
import com.watabou.noosa.Game;
import com.watabou.utils.Bundle;
import java.lang.reflect.Field;
import java.lang.reflect.Method;

public final class FpsRosePetalTest {
    private static void check(boolean value, String message) {
        if (!value) throw new AssertionError(message);
    }
    private static Field field(Class<?> type, String name) throws Exception {
        Field f = type.getDeclaredField(name);
        f.setAccessible(true);
        return f;
    }
    private static Method method(Class<?> type, String name, Class<?>... argTypes) throws Exception {
        Method m = type.getDeclaredMethod(name, argTypes);
        m.setAccessible(true);
        return m;
    }

    private static DriedRose newFloor(boolean equipped, boolean identified, boolean cursed,
                                     boolean questDone) throws Exception {
        GamesInProgress.curSlot = 1;
        GamesInProgress.selectedClass = HeroClass.ROGUE;
        Dungeon.seed = 6600665;
        Dungeon.init();
        field(Ghost.Quest.class, "spawned").setBoolean(null, questDone);
        field(Ghost.Quest.class, "processed").setBoolean(null, questDone);
        if (questDone) Ghost.Quest.complete();
        DriedRose rose = new DriedRose();
        if (identified) rose.identify();
        rose.cursed = cursed;
        if (equipped) Dungeon.hero.belongings.artifact = rose;
        else Dungeon.hero.belongings.backpack.items.add(rose);
        Dungeon.depth = 8;
        Dungeon.level = Dungeon.newLevel();
        Dungeon.hero.pos = Dungeon.level.entrance();
        Actor.init();
        Dungeon.observe();
        return rose;
    }

    private static int petals() {
        int count = 0;
        for (Heap heap : Dungeon.level.heaps.valueList()) {
            for (Item item : heap.items) if (item instanceof DriedRose.Petal) count += item.quantity();
        }
        return count;
    }

    public static void main(String[] args) throws Exception {
        method(FpsYogEncounterTest.class, "boot", String.class).invoke(null, args[0]);
        newFloor(false, false, false, true);
        check(petals() == 0, "unidentified rose generated petals");
        newFloor(false, true, true, true);
        check(petals() == 0, "cursed rose generated petals");
        newFloor(false, true, false, false);
        check(petals() == 0, "incomplete prerequisite generated petals");

        DriedRose equipped = newFloor(true, true, false, true);
        check(petals() == 2 && equipped.droppedPetals == 2, "equipped rose generation wrong");
        DriedRose carried = newFloor(false, true, false, true);
        check(petals() == 2 && carried.droppedPetals == 2, "carried rose generation differs from equipped");

        int petalCell = -1;
        for (Heap h : Dungeon.level.heaps.valueList()) {
            if (FpsLevelSnapshot.visibleRosePetal(h) != null) {
                petalCell = h.pos;
                break;
            }
        }
        check(petalCell >= 0, "generation didn't leave an accessible petal");
        Dungeon.level.drop(new Gold(19), petalCell);
        Dungeon.level.drop(new DriedRose.Petal(), petalCell); // Real merged stack under an ordinary heap item.
        for (int c = 0; c < Dungeon.level.length(); c++) {
            if (Dungeon.level.insideMap(c) && Dungeon.level.passable[c] && !Dungeon.level.solid[c]
                    && Dungeon.level.heaps.get(c) == null && Dungeon.level.findMob(c) == null) {
                Dungeon.level.drop(new Gold(1), c);
            }
        }
        check(Dungeon.level.heaps.size > FpsLevelSnapshot.MAX_ITEMS, "fixture didn't exercise render budget");
        Dungeon.saveLevel(1);
        Dungeon.level = Dungeon.loadLevel(1);
        Actor.init();
        check(petals() == 3 && Dungeon.level.heaps.get(petalCell).peek() instanceof Gold,
                "reload changed petals or heap sorting");

        FpsLevelSnapshot snapshot = FpsLevelSnapshot.captureCurrentFloor();
        int[] sprites = snapshot.captureCurrentItemSpriteIds();
        int index = -1;
        for (int i = 0; i < snapshot.itemData.length / 5; i++) {
            int offset = i * 5;
            if (snapshot.itemData[offset] + snapshot.width * snapshot.itemData[offset+1] == petalCell) index = i;
        }
        check(index >= 0 && sprites[index] == ItemSpriteSheet.PETAL, "hidden or budget-capped 3D petal");

        // The original boss key priority still wins if a key shares the tile.
        Heap pile = Dungeon.level.heaps.get(petalCell);
        IronKey key = new IronKey(Dungeon.depth);
        Dungeon.level.drop(key, petalCell);
        check(FpsLevelSnapshot.visibleRosePetal(pile) == null, "petal beat a key");
        pile.remove(key);

        for (int i = 0; i < Dungeon.hero.belongings.backpack.capacity(); i++)
            Dungeon.hero.belongings.backpack.items.add(new Food());
        Dungeon.hero.pos = petalCell;
        snapshot = FpsLevelSnapshot.captureCurrentFloor();
        RustFpsScene fps = new RustFpsScene();
        field(Game.class,"scene").set(Game.instance, fps);
        field(RustFpsScene.class,"activeCampaignScene").set(null, fps);
        field(RustFpsScene.class,"activeLevelSnapshot").set(fps,snapshot);
        try (RustFpsBridge bridge = new RustFpsBridge(snapshot)) {
            field(RustFpsScene.class,"bridge").set(fps,bridge);
            Object target = method(RustFpsScene.class,"currentInteractionTarget",float[].class)
                    .invoke(fps,(Object)bridge.state());
            check(target != null && field(target.getClass(),"pickup").get(target) instanceof DriedRose.Petal,
                    "another interaction covered an underfoot 3D petal");
            Method perform = method(RustFpsScene.class, "performFpsInteraction",target.getClass());
            check((boolean)perform.invoke(fps,target), "3D couldn't collect petals with full pack");
            check(carried.level() == 2 && petals() == 1 && pile.peek() instanceof Gold,
                    "stack was lost, didn't upgrade twice or consumed unrelated loot");
            check(!(boolean)perform.invoke(fps,target) && carried.level() == 2,
                    "stale pickup duplicated rose upgrade");
        }
        Bundle savedRose = new Bundle();
        savedRose.put("rose",carried);
        DriedRose reloaded = (DriedRose)savedRose.get("rose");
        check(reloaded.level() == 2 && reloaded.droppedPetals == 2, "rose state didn't survive save");
        System.out.println("PASS generation rules, carried/equipped, persisted heaps, 3D render budget, buried stacked petals, full pack pickup and rose save");
    }
}
