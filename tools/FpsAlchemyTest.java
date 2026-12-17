// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.shatteredpixel.shatteredpixeldungeon.items.Item;
import com.shatteredpixel.shatteredpixeldungeon.items.Recipe;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.Potion;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.PotionOfHaste;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.PotionOfInvisibility;
import com.shatteredpixel.shatteredpixeldungeon.levels.Level;
import com.shatteredpixel.shatteredpixeldungeon.levels.Terrain;
import com.shatteredpixel.shatteredpixeldungeon.plants.Blindweed;
import com.shatteredpixel.shatteredpixeldungeon.plants.Swiftthistle;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;
import com.watabou.noosa.Game;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.util.ArrayList;

public final class FpsAlchemyTest {
    private static void check(boolean ok, String why) {
        if (!ok) throw new AssertionError(why);
    }

    private static Field field(Class<?> type, String name) throws Exception {
        Field f = type.getDeclaredField(name);
        f.setAccessible(true);
        return f;
    }

    private static Method method(Class<?> type, String name, Class<?>... args) throws Exception {
        Method m = type.getDeclaredMethod(name, args);
        m.setAccessible(true);
        return m;
    }

    private static Item brew3(Item a, Item b, Item c, Class<? extends Potion> type) {
        ArrayList<Item> input = new ArrayList<>(java.util.List.of(a,b,c));
        Recipe recipe = Recipe.findRecipes(input).stream()
                .filter(r -> r instanceof Potion.SeedToPotion).findFirst().orElseThrow();
        check(recipe.cost(input) == 0, "normal seed recipe changed cost");
        Item result = recipe.brew(input);
        check(type.isInstance(result) && input.stream().allMatch(seed -> seed.quantity() == 0),
                "ordinary potion recipe failed or did not consume its ingredients");
        AlchemyScene.placeBrewedItem(result);
        return result;
    }

    public static void main(String[] args) throws Exception {
        FpsCatalystPickupTest.initialize(args[0]);
        Level floor = Dungeon.level;
        int vessel = -1;
        for (int cell = 0; cell < floor.length() - floor.width(); cell++) {
            int front = cell + floor.width();
            if (floor.insideMap(cell) && floor.insideMap(front)
                    && floor.map[cell] == Terrain.EMPTY && floor.map[front] == Terrain.EMPTY
                    && floor.heaps.get(cell) == null && floor.heaps.get(front) == null
                    && floor.findMob(cell) == null && floor.findMob(front) == null) {
                Dungeon.hero.pos = cell;
                vessel = front;
                break;
            }
        }
        check(vessel != -1, "no adjacent station fixture");
        Level.set(vessel, Terrain.ALCHEMY);
        FpsLevelSnapshot floorSnapshot = FpsLevelSnapshot.captureCurrentFloor();
        RustFpsScene fps = new RustFpsScene();
        field(Game.class, "scene").set(Game.instance, fps);
        field(Game.class, "requestedReset").setBoolean(Game.instance, false);
        field(RustFpsScene.class,"activeLevelSnapshot").set(fps,floorSnapshot);
        field(RustFpsScene.class,"activeCampaignScene").set(null,fps);

        try (RustFpsBridge bridge = new RustFpsBridge(floorSnapshot)) {
            field(RustFpsScene.class, "bridge").set(fps, bridge);
            check(bridge.facingCell() == vessel, "Rust did not face original station tile");
            bridge.step(0f,0f,0f,0f,0f,0f,false,false,false,false,false,5,1f,
                    floorSnapshot.captureCurrentEnemyAttackRollMultipliers());
            bridge.addReserveAmmo(7);
            int ammo = (int)bridge.state()[RustFpsBridge.RESERVE_AMMO];
            float x = bridge.state()[RustFpsBridge.PLAYER_X];
            float y = bridge.state()[RustFpsBridge.PLAYER_Y];

            Method interact = method(RustFpsScene.class, "currentInteractionTarget", float[].class);
            Object target = interact.invoke(fps, (Object)bridge.state());
            check(target != null && field(target.getClass(),"cell").getInt(target) == vessel,
                    "station is not a real 3D interaction");
            Method perform = method(RustFpsScene.class,"performFpsInteraction",target.getClass());
            Level.set(vessel, Terrain.EMPTY);
            check(!(boolean)perform.invoke(fps,target), "stale station target opened from empty tile");
            Level.set(vessel, Terrain.ALCHEMY);
            bridge.state()[RustFpsBridge.PLAYER_GROUNDED] = 0f;
            check(!(boolean)perform.invoke(fps,target), "station opened while airborne");
            bridge.state()[RustFpsBridge.PLAYER_GROUNDED] = 1f;
            check((boolean)perform.invoke(fps,target), "brew action did not open");
            check(field(Game.class,"sceneClass").get(null) == AlchemyScene.class, "went via the 2D game map");

            AlchemyScene overlay = new AlchemyScene();
            field(Game.class,"requestedScene").set(Game.instance,overlay);
            fps.parkAlchemySession(Game.incomingScene());
            RustFpsScene.AlchemyPause parked = (RustFpsScene.AlchemyPause)field(AlchemyScene.class,"fpsPause").get(overlay);
            check(parked != null && parked.isCurrentFloor(), "parked floor not current: hp=" + Dungeon.hero.HP + " live=" + Dungeon.hero.isAlive());
            check(field(RustFpsScene.class,"bridge").get(fps) == null, "old scene still owns parked handle");
            field(Game.class,"scene").set(Game.instance,overlay);

            Item crafted = brew3(new Swiftthistle.Seed(),new Swiftthistle.Seed(),
                    new Swiftthistle.Seed(),PotionOfHaste.class);
            check(Dungeon.hero.belongings.backpack.contains(crafted), "brew did not enter campaign inventory");

            // A resize must hand off the still-live FPS run to the new alchemy view.
            AlchemyScene resized = new AlchemyScene();
            overlay.transferFpsSession(resized);
            check(field(AlchemyScene.class,"fpsPause").get(resized) == parked, "resize lost live session");
            field(Game.class,"scene").set(Game.instance,resized);

            var bag = Dungeon.hero.belongings.backpack;
            while (bag.items.size() < bag.capacity()) bag.items.add(new Item());
            Item dropped = brew3(new Blindweed.Seed(),new Blindweed.Seed(),new Blindweed.Seed(),PotionOfInvisibility.class);
            int playerCell = Dungeon.hero.pos;
            check(floor.heaps.get(playerCell).items.contains(dropped), "full-pack output lost its potion");

            resized.onBackPressed();
            check(field(Game.class,"sceneClass").get(null) == RustFpsScene.class, "back from alchemy switched to 2D");
            RustFpsScene live = new RustFpsScene();
            resized.transferFpsSession(live);
            RustFpsScene.AlchemyPause pause = (RustFpsScene.AlchemyPause)
                    field(RustFpsScene.class,"returningFromAlchemy").get(live);
            check(pause != null && pause.bridge == bridge && pause.isCurrentFloor(), "resume replaced Rust run");
            method(RustFpsScene.class,"restoreAlchemyPause",RustFpsScene.AlchemyPause.class).invoke(live,pause);
            check(bridge.state()[RustFpsBridge.RESERVE_AMMO] == ammo
                            && bridge.state()[RustFpsBridge.PLAYER_X] == x
                            && bridge.state()[RustFpsBridge.PLAYER_Y] == y,
                    "brewing reset ammo or the camera position");
            float[] state = bridge.state();
            boolean nativeDrop = false;
            for (int i = 0; i < state[RustFpsBridge.ITEM_COUNT]; i++) {
                int at = RustFpsBridge.ITEM_DATA_START + i * RustFpsBridge.ITEM_DATA_STRIDE;
                if ((int)state[at] == playerCell % floor.width()
                        && (int)state[at+1] == playerCell / floor.width()) nativeDrop = true;
            }
            check(nativeDrop, "Rust did not see the brewed potion on the floor");

            AlchemyScene legacy = new AlchemyScene();
            legacy.onBackPressed();
            check(field(Game.class,"sceneClass").get(null) == FpsRecoveryScene.class,
                    "missing alchemy session opened a classic map");
        }
        System.out.println("PASS 3D alchemy action, original potion recipes, full-pack drop, resize and same-session 3D return");
    }
}
