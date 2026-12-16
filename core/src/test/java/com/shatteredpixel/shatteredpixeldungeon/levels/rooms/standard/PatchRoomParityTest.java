// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.levels.rooms.standard;

import com.shatteredpixel.shatteredpixeldungeon.levels.PrisonLevel;
import com.shatteredpixel.shatteredpixeldungeon.levels.rooms.Room;
import com.watabou.noosa.Game;
import com.watabou.utils.PathFinder;
import com.watabou.utils.Random;

import java.lang.reflect.Field;
import java.util.Arrays;

public final class PatchRoomParityTest {
    private static void check(boolean ok, String what, int n) {
        if (!ok) throw new AssertionError(what + " at " + n);
    }

    private static void seed(long seed) {
        Random.pushGenerator(seed);
        Random.Int(1073741825);
        Random.Float();
    }

    public static void main(String[] args) throws Exception {
        Game.version = "test";
        Field enabled = PatchRoom.class.getDeclaredField("available");
        enabled.setAccessible(true);
        PrisonLevel level = new PrisonLevel();
        level.setSize(38, 31);
        java.util.Random input = new java.util.Random(87412);
        PatchRoom[] rooms = { new CaveRoom(), new ChasmRoom(), new RegionDecoPatchRoom(),
                new RitualRoom(), new RuinsRoom(), new BurnedRoom(), new CircleBasinRoom() };
        int total = 0;
        for (PatchRoom room : rooms) {
            for (int n = 0; n < 160; n++, total++) {
                long seed = input.nextLong();
                int right = 8 + input.nextInt(14), bottom = 7 + input.nextInt(13);
                if (n == 159 && room instanceof RitualRoom) {
                    // A large, unclustered room forces many retries and fill reductions.
                    right = 31;
                    bottom = 26;
                }
                room.set(4, 3, right, bottom);
                room.connected.clear();
                Room.Door[] doors = { new Room.Door(4, 4), new Room.Door(right, bottom-1),
                        new Room.Door(right-1, 3), new Room.Door(5, bottom) };
                for (int i = 0; i < doors.length; i++) {
                    if ((n & (1 << i)) != 0) room.connected.put(new CaveRoom(), doors[i]);
                }
                int[] map = new int[level.length()];
                for (int i = 0; i < map.length; i++) map[i] = input.nextInt();
                level.map = map.clone();
                enabled.setBoolean(null, false);
                PathFinder.setMapSize(level.width(), level.height());
                Arrays.fill(PathFinder.distance, 42);
                seed(seed);
                room.setupPatch(level);
                boolean[] expected = room.patch.clone();
                int[] distance = PathFinder.distance.clone();
                long tail = Random.Long();
                Random.popGenerator();
                room.patch[n % expected.length] ^= true;
                room.fillPatch(level, 100);
                int[] expectedMap = level.map;

                enabled.setBoolean(null, true);
                level.map = map.clone();
                Arrays.fill(PathFinder.distance, 42);
                seed(seed);
                check(room.trySetup(level), "native entry", total);
                check(Arrays.equals(room.patch, expected), "mask", total);
                check(Arrays.equals(PathFinder.distance, distance), "pathfinder state", total);
                check(PathFinder.NEIGHBOURS4[3] == level.width(), "pathfinder width", total);
                check(Random.Long() == tail, "RNG", total);
                Random.popGenerator();
                room.patch[n % expected.length] ^= true;
                check(room.tryPaint(level, 100), "paint entry", total);
                check(Arrays.equals(level.map, expectedMap), "edited patch", total);

                seed(seed);
                level.map = map.clone();
                room.setupPatch(level);
                check(Arrays.equals(room.patch, expected) && Random.Long() == tail, "dispatch", total);
                Random.popGenerator();
                room.patch[n % expected.length] ^= true;
                room.fillPatch(level, 100);
                check(Arrays.equals(level.map, expectedMap) && enabled.getBoolean(null), "paint dispatch", total);
            }
        }
        CaveRoom custom = new CaveRoom() {
            @Override protected float fill() { return 0; }
        };
        custom.set(1, 1, 9, 10);
        check(!custom.trySetup(level), "mod hook bypassed", total);
        custom.setupPatch(level);
        check(Arrays.equals(custom.patch, new boolean[56]), "mod override", total);
        System.out.println("Patch rooms: " + total + " masks, pathfinder resets, maps and RNG tails");
    }
}
