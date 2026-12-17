// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.levels;

import com.shatteredpixel.shatteredpixeldungeon.levels.rooms.Room;
import com.shatteredpixel.shatteredpixeldungeon.levels.rooms.connection.MazeConnectionRoom;
import com.shatteredpixel.shatteredpixeldungeon.levels.painters.RegularPainter;
import com.watabou.utils.Point;
import com.watabou.utils.Random;
import com.shatteredpixel.shatteredpixeldungeon.levels.rooms.standard.CaveRoom;
import com.watabou.utils.Graph;

import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collection;
import java.util.List;

public final class RoomGraphParityTest {
    private static void check(boolean valid, String reason) {
        if (!valid) throw new AssertionError(reason);
    }

    private static Room.Door door(Room.Door.Type type) {
        Room.Door d = new Room.Door();
        d.type = type;
        return d;
    }

    private static final class DoorPainter extends RegularPainter {
        @Override public float hiddenDoorChance(Level l) { return 1; }
        @Override protected boolean mergeRooms(Level l, Room r, Room n, Point p, int terrain) { return false; }
        @Override protected void decorate(Level l, ArrayList<Room> rooms) { }
        void run(Level l, ArrayList<Room> rooms) { paintDoors(l, rooms); }
    }

    private static int hiddenDoors(Field enabled, java.util.Random input) throws Exception {
        DoorPainter painter = new DoorPainter();
        int total = 0;
        for (int f = 0; f < 720; f++) {
            ArrayList<Room> rooms = new ArrayList<>();
            int n = 2 + input.nextInt(30);
            for (int i = 0; i < n; i++) {
                Room r = input.nextBoolean() ? new CaveRoom() : new MazeConnectionRoom();
                r.price = input.nextInt(8);
                rooms.add(r);
            }
            // Only the selected door is REGULAR. Include shared door identities,
            // directed edges, islands, zero weights and connection-only rooms.
            for (int i = 0; i < n; i++) for (int j = 0; j < n; j++) {
                if (i != j && input.nextInt(7) == 0) {
                    Room.Door d = door(input.nextBoolean() ? Room.Door.Type.EMPTY : Room.Door.Type.LOCKED);
                    rooms.get(i).connected.put(rooms.get(j), d);
                }
            }
            Room from = rooms.get(0), to = rooms.get(1);
            Room.Door chosen = door(Room.Door.Type.REGULAR);
            from.connected.put(to, chosen);
            if (input.nextBoolean()) to.connected.put(from, chosen);
            for (boolean secrets : new boolean[]{false, true}) {
                Level level = new PrisonLevel();
                level.setSize(16, 16);
                level.feeling = secrets ? Level.Feeling.SECRETS : Level.Feeling.NONE;
                level.map = new int[level.length()];
                enabled.setBoolean(null, false);
                chosen.type = Room.Door.Type.REGULAR;
                Random.pushGenerator(791 + f);
                painter.run(level, rooms);
                long tail = Random.Long();
                Random.popGenerator();
                Room.Door.Type expected = chosen.type;
                int[] distances = rooms.stream().mapToInt(Room::distance).toArray();
                int[] map = level.map.clone();

                enabled.setBoolean(null, true);
                chosen.type = Room.Door.Type.HIDDEN;
                int result = Graph.tryHiddenDoor(rooms, from, to, chosen, secrets);
                check(result == (expected == Room.Door.Type.UNLOCKED ? 1 : 0), "native door accepted");
                check(Arrays.equals(distances, rooms.stream().mapToInt(Room::distance).toArray()), "door final map");

                chosen.type = Room.Door.Type.REGULAR;
                Arrays.fill(level.map, 0);
                Random.pushGenerator(791 + f);
                painter.run(level, rooms);
                check(Random.Long() == tail, "door RNG");
                Random.popGenerator();
                check(chosen.type == expected && Arrays.equals(map, level.map), "painter maps and door types");
                check(Arrays.equals(distances, rooms.stream().mapToInt(Room::distance).toArray()), "painter distances");
                total++;
            }
        }
        return total;
    }

    public static void main(String[] args) throws Exception {
        com.watabou.noosa.Game.version = "test";
        Field enabled = Graph.class.getDeclaredField("available");
        enabled.setAccessible(true);
        Method nativeMap = Graph.class.getDeclaredMethod("tryDistanceMap", Collection.class, Graph.Node.class);
        nativeMap.setAccessible(true);
        Method nativePath = Graph.class.getDeclaredMethod("tryPath", Collection.class, Graph.Node.class,
                Graph.Node.class, List.class);
        nativePath.setAccessible(true);
        java.util.Random input = new java.util.Random(719283);
        int maps = 0, paths = 0;
        for (int fixture = 0; fixture < 720; fixture++) {
            int n = fixture % 10 == 0 ? 100 : 1 + input.nextInt(42);
            ArrayList<Room> rooms = new ArrayList<>();
            for (int i = 0; i < n; i++) {
                Room room = new CaveRoom();
                room.price = input.nextInt(12);
                rooms.add(room);
            }
            for (Room room : rooms) {
                for (int j = 0; j < n; j++) {
                    if (input.nextInt(5) == 0) {
                        Room.Door.Type[] types = Room.Door.Type.values();
                        room.connected.put(rooms.get(input.nextInt(n)), door(types[input.nextInt(types.length)]));
                    }
                }
                check(room.supportsNativeGraph(), "built-in room");
            }
            for (int run = 0; run < 4; run++) {
                Room focus = rooms.get(input.nextInt(n));
                // Mutate in place between runs: no stale cache when door types or prices change.
                Room change = rooms.get(input.nextInt(n));
                change.price = input.nextInt(15);
                if (!change.connected.isEmpty()) change.connected.values().iterator().next().type = Room.Door.Type.HIDDEN;
                enabled.setBoolean(null, false);
                Graph.buildDistanceMap(rooms, focus);
                int[] expected = rooms.stream().mapToInt(Room::distance).toArray();
                enabled.setBoolean(null, true);
                for (Room room : rooms) room.distance = -71;
                check((Boolean) nativeMap.invoke(null, rooms, focus), "native map accepted");
                check(Arrays.equals(expected, rooms.stream().mapToInt(Room::distance).toArray()), "distances");
                Graph.buildDistanceMap(rooms, focus);
                check(Arrays.equals(expected, rooms.stream().mapToInt(Room::distance).toArray()), "map dispatch");
                maps++;
                for (int p = 0; p < 3; p++) {
                    Room from = rooms.get(input.nextInt(n));
                    Room to = rooms.get(input.nextInt(n));
                    enabled.setBoolean(null, false);
                    List<Room> expectedPath = Graph.buildPath(rooms, from, to);
                    enabled.setBoolean(null, true);
                    ArrayList<Room> actual = new ArrayList<>();
                    check((Boolean) nativePath.invoke(null, rooms, from, to, actual), "native path accepted");
                    check(expectedPath == null ? actual.isEmpty() : expectedPath.equals(actual), "path order");
                    List<Room> dispatched = Graph.buildPath(rooms, from, to);
                    check(expectedPath == null ? dispatched == null : expectedPath.equals(dispatched), "path dispatch");
                    paths++;
                }
            }
        }

        Room a = new CaveRoom(), b = new CaveRoom(), c = new CaveRoom(), d = new CaveRoom();
        a.connected.put(c, door(Room.Door.Type.EMPTY));
        a.connected.put(b, door(Room.Door.Type.REGULAR));
        b.connected.put(d, door(Room.Door.Type.UNLOCKED));
        c.connected.put(d, door(Room.Door.Type.TUNNEL));
        a.connected.put(d, door(Room.Door.Type.LOCKED));
        a.distance = 2; b.distance = c.distance = 1; d.distance = 0;
        check(Graph.buildPath(Arrays.asList(a, b, c, d), a, d).equals(Arrays.asList(c, d)), "ordered tie");
        check(!(Boolean) nativeMap.invoke(null, Arrays.asList(a, b), a), "external edge fallback");
        check(Graph.buildPath(Arrays.asList(a, b), a, d).equals(Arrays.asList(c, d)), "legacy external path");
        c.price = -2;
        check(!(Boolean) nativeMap.invoke(null, Arrays.asList(a, b, c, d), a), "negative cost fallback");
        Graph.buildDistanceMap(Arrays.asList(a, b, c, d), a);
        check(d.distance == -1, "legacy negative edge");
        c.price = Integer.MAX_VALUE;
        check(!(Boolean) nativeMap.invoke(null, Arrays.asList(a, b, c, d), a), "overflow risk fallback");

        final int[] edgeReads = {0};
        Room custom = new CaveRoom() {
            @Override public Collection<Room> edges() {
                edgeReads[0]++;
                return Arrays.asList(b);
            }
        };
        check(!custom.supportsNativeGraph(), "override detection");
        check(!(Boolean) nativeMap.invoke(null, Arrays.asList(custom, b, d), custom), "mod fallback");
        check(edgeReads[0] == 0, "mod hook not called speculatively");
        Graph.buildDistanceMap(Arrays.asList(custom, b, d), custom);
        check(edgeReads[0] == 1 && b.distance == 1 && d.distance == 2, "mod hook preserved");

        // Rejected malformed snapshots must not leak previous buffers or mutate rooms.
        Room broken = new CaveRoom();
        broken.connected.put(a, null);
        check(!(Boolean) nativeMap.invoke(null, Arrays.asList(a, b, c, d, broken), a), "null door fallback");
        check(!(Boolean) nativeMap.invoke(null, Arrays.asList(a, a), a), "duplicate fallback");
        check(Graph.buildPath(null, a, a).isEmpty(), "legacy null inputs for trivial path");
        check(enabled.getBoolean(null), "JNI remained enabled");
        int doors = hiddenDoors(enabled, input);
        System.out.println("Room graph: " + maps + " distance maps, " + paths + " ordered paths and " + doors + " hidden doors");
    }
}
