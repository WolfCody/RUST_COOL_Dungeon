// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.shatteredpixel.shatteredpixeldungeon.actors.Actor;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.shatteredpixel.shatteredpixeldungeon.levels.Level;
import com.shatteredpixel.shatteredpixeldungeon.levels.Terrain;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;
import com.watabou.utils.Bundle;

import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.util.Arrays;

public final class FpsDoorFractureCampaignTest {
    private static void check(boolean ok, String why) {
        if (!ok) throw new AssertionError(why + " (depth " + Dungeon.depth + ", branch " + Dungeon.branch + ")");
    }

    private static Field field(String name) throws Exception {
        Field result = RustFpsScene.class.getDeclaredField(name);
        result.setAccessible(true);
        return result;
    }

    private static Method method(String name) throws Exception {
        Method result = RustFpsScene.class.getDeclaredMethod(name);
        result.setAccessible(true);
        return result;
    }

    private static void floor(int depth, int branch, boolean live) throws Exception {
        Dungeon.depth = depth;
        Dungeon.branch = branch;
        SPDSettings.wolfLive(live);
        Level level = Dungeon.newLevel();
        Dungeon.level = level;
        level.mobs.clear();
        level.heaps.clear();
        int door = (level.height() / 2) * level.width() + level.width() / 2;
        int adjacent = door - level.width();
        Level.set(adjacent, Terrain.EMPTY, level);
        Level.set(door, Terrain.DOOR, level);
        Level.set(door + 2, Terrain.LOCKED_DOOR, level);
        Level.set(door - 2, Terrain.SECRET_DOOR, level);
        Dungeon.hero.pos = adjacent;
        Actor.init();

        // Start with a real Level save record, then go through the same scene
        // adapter as entering the actual 3D view, not a direct native restore.
        int[] partial = {door, 0, 0, 2, 0, 0, 0};
        level.fpsFractureData(partial);
        RustFpsScene fps = new RustFpsScene();
        FpsLevelSnapshot snapshot = FpsLevelSnapshot.captureCurrentFloor();
        field("activeLevelSnapshot").set(fps, snapshot);
        field("live").setBoolean(fps, live);
        try (RustFpsBridge bridge = new RustFpsBridge(snapshot)) {
            field("bridge").set(fps, bridge);
            method("restoreCampaignFractures").invoke(fps);
            if (depth == 0 || !live) {
                check(bridge.fractureSaveData().length == 0, "inactive mode imported damage");
                check(!(boolean)method("syncFractureToCampaign").invoke(fps), "inactive mode changed terrain");
                check(Arrays.equals(level.fpsFractureData(), partial) && level.map[door] == Terrain.DOOR,
                        "inactive mode touched the original campaign record");
                return;
            }
            check(Arrays.equals(bridge.fractureSaveData(), partial) && bridge.fractureMeshData().length > 12,
                    "paused/re-entered level lost the Voronoi panel");
            check(!(boolean)method("syncFractureToCampaign").invoke(fps) && level.map[door] == Terrain.DOOR,
                    "partial fracture incorrectly opened the whole tile");

            int[] cleared = {door, 0xAAAAAAAA, 0xAAAAAAAA, 0xAAAAAAAA, 0xAAAAAAAA, 0xAAAAAAAA, 0xAAAAAAAA};
            check(bridge.restoreFractureData(cleared), "native complete fracture rejected");
            check((boolean)method("syncFractureToCampaign").invoke(fps), "cleared tile was not committed");
            check(level.map[door] == Terrain.OPEN_DOOR && !level.solid[door] && level.passable[door],
                    "fully broken tile did not become passable");
            check(!snapshot.closeDoorForFps(door), "normal door exit recreated the door");
            check(level.map[door + 2] == Terrain.LOCKED_DOOR && level.map[door - 2] == Terrain.SECRET_DOOR,
                    "fracture changed a protected door");
            Bundle save = new Bundle();
            level.storeInBundle(save);
            Level restored = level.getClass().getConstructor().newInstance();
            restored.restoreFromBundle(save);
            check(Arrays.equals(restored.fpsFractureData(), cleared)
                            && restored.map[door] == Terrain.OPEN_DOOR && !restored.solid[door],
                    "2D save round-trip rebuilt a destroyed doorway");
        }
    }

    private static void wood(int original, int replacement) throws Exception {
        Dungeon.depth = 2;
        Dungeon.branch = 0;
        SPDSettings.wolfLive(true);
        Level level = Dungeon.newLevel();
        Dungeon.level = level;
        level.mobs.clear();
        level.heaps.clear();
        int cell = (level.height() / 2) * level.width() + level.width() / 2;
        int adjacent = cell - level.width();
        Level.set(adjacent, Terrain.EMPTY, level);
        Level.set(cell, original, level);
        Dungeon.hero.pos = adjacent;
        Actor.init();
        FpsLevelSnapshot snapshot = FpsLevelSnapshot.captureCurrentFloor();
        RustFpsScene fps = new RustFpsScene();
        field("activeLevelSnapshot").set(fps, snapshot);
        field("live").setBoolean(fps, true);
        try (RustFpsBridge bridge = new RustFpsBridge(snapshot)) {
            field("bridge").set(fps, bridge);
            bridge.step(1f/60f, 0, 0, 0, 0, 0, false, true, false, false, false,
                    5, 1f, new float[0]);
            check(Arrays.equals(bridge.clearedWood(), new int[]{cell, original, replacement}),
                    "wood hit did not reach campaign bridge");
            check(bridge.fractureDebrisFloats() > 0, "Voronoi fragments not copied");
            check((boolean)method("syncFractureToCampaign").invoke(fps), "wood was not committed");
            check(level.map[cell] == replacement && !level.solid[cell] && level.passable[cell],
                    "destroyed wood blocks movement");
            check(!(boolean)method("syncFractureToCampaign").invoke(fps), "wood committed twice");
            Bundle save = new Bundle();
            level.storeInBundle(save);
            Level restored = level.getClass().getConstructor().newInstance();
            restored.restoreFromBundle(save);
            check(restored.map[cell] == replacement && !restored.solid[cell],
                    "saved floor recreated wooden obstacle");
        }
    }

    public static void main(String[] args) throws Exception {
        boolean publicAlpha = args.length == 2 && args[1].equals("--public-alpha");
        if (publicAlpha) {
            FpsCampaignDialogueTest.boot(args[0], true);
            FpsCampaignDialogueTest.initFloor(2, 311);
            check(SPDSettings.wolfPublicAlpha() && SPDSettings.wolfLive(), "public profile not in 3D");
        } else {
            FpsCatalystPickupTest.initialize(args[0]);
        }
        for (int depth : new int[]{2, 8, 12, 18, 23}) floor(depth, 0, true);
        floor(17, 1, true);
        floor(0, 0, true);
        if (!publicAlpha) floor(8, 0, false);
        wood(Terrain.BARRICADE, Terrain.EMPTY);
        wood(Terrain.REGION_DECO, Terrain.WATER);
        wood(Terrain.REGION_DECO_ALT, Terrain.EMPTY_SP);
        System.out.println("PASS campaign door and wood fracture, protected doors, saved floors and surface opt-out");
    }
}
