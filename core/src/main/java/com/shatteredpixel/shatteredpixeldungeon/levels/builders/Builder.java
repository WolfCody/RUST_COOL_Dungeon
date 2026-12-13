/*
 * Pixel Dungeon
 * Copyright (C) 2012-2015 Oleg Dolya
 *
 * Shattered Pixel Dungeon
 * Copyright (C) 2014-2026 Evan Debenham
 *
 * This program is free software: you can redistribute it and/or modify
 * it under the terms of the GNU General Public License as published by
 * the Free Software Foundation, either version 3 of the License, or
 * (at your option) any later version.
 *
 * This program is distributed in the hope that it will be useful,
 * but WITHOUT ANY WARRANTY; without even the implied warranty of
 * MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
 * GNU General Public License for more details.
 *
 * You should have received a copy of the GNU General Public License
 * along with this program.  If not, see <http://www.gnu.org/licenses/>
 */

package com.shatteredpixel.shatteredpixeldungeon.levels.builders;

import com.shatteredpixel.shatteredpixeldungeon.levels.rooms.Room;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustLibrary;
import com.watabou.utils.Point;
import com.watabou.utils.PointF;
import com.watabou.utils.Rect;

import java.util.ArrayList;

public abstract class Builder {
	
	//If builders require additional parameters, they should
	// request them in their constructor or other methods
	
	//builders take a list of rooms and returns them as a connected map
	//returns null on failure
	public abstract ArrayList<Room> build(ArrayList<Room> rooms);
	
	protected static void findNeighbours(ArrayList<Room> rooms){
		RustLibrary.ensureLoaded();
		int[] pairs = nativeNeighbourPairs(collisionBounds(rooms));
		for (int i = 0; i < pairs.length; i += 2) {
			Room first = rooms.get(pairs[i]);
			Room second = rooms.get(pairs[i + 1]);
			// Retain the legacy reciprocal insertion order and existing links.
			if (!first.neigbours.contains(second)) {
				first.neigbours.add(second);
				second.neigbours.add(first);
			}
		}
	}

	// Snapshot room geometry in original list order, including empty rooms.
	private static int[] bounds(Room room) {
		return new int[]{room.left, room.top, room.right, room.bottom};
	}

	private static int[] collisionBounds(ArrayList<Room> rooms) {
		int[] data = new int[rooms.size() * 4];
		for (int i = 0; i < rooms.size(); i++) {
			Room room = rooms.get(i);
			int base = i * 4;
			data[base] = room.left;
			data[base + 1] = room.top;
			data[base + 2] = room.right;
			data[base + 3] = room.bottom;
		}
		return data;
	}

	protected static Rect findFreeSpace(Point start, ArrayList<Room> collision, int maxSize){
		RustLibrary.ensureLoaded();
		int[] space = nativeFreeSpace(start.x, start.y, collisionBounds(collision), maxSize);
		return new Rect(space[0], space[1], space[2], space[3]);
	}

	protected static float angleBetweenRooms(Room from, Room to){
		RustLibrary.ensureLoaded();
		return nativeRoomAngle(bounds(from), bounds(to));
	}

	protected static float angleBetweenPoints(PointF from, PointF to){
		RustLibrary.ensureLoaded();
		return nativePointAngle(from.x, from.y, to.x, to.y);
	}

	protected static float placeRoom(ArrayList<Room> collision, Room prev, Room next, float angle){
		RustLibrary.ensureLoaded();
		int[] previous = bounds(prev);
		int[] space = nativePlacementSpace(previous, collisionBounds(collision),
				Math.max(next.maxWidth(), next.maxHeight()), angle);
		// Concrete Room subclasses still own sizing and connection side effects.
		// Keep their original RNG calls after Rust free-space tie breaking.
		if (!next.setSizeWithLimit(space[2] - space[0] + 1, space[3] - space[1] + 1)){
			return -1;
		}
		int[] position = nativePosition(previous, space, angle, next.width(), next.height());
		next.setPos(position[0], position[1]);
		return next.connect(prev) ? angleBetweenRooms(prev, next) : -1;
	}

	protected static float loopTargetAngle(float percent, int exponent, float intensity, float offset) {
		RustLibrary.ensureLoaded();
		return nativeLoopTargetAngle(percent, exponent, intensity, offset);
	}

	protected static PointF loopCenter(ArrayList<Room> rooms) {
		RustLibrary.ensureLoaded();
		float[] center = nativeLoopCenter(collisionBounds(rooms));
		return center == null ? null : new PointF(center[0], center[1]);
	}

	protected static float loopBranchAngle(Room room, PointF center) {
		RustLibrary.ensureLoaded();
		return nativeLoopBranchAngle(bounds(room), center.x, center.y);
	}

	private static native float nativeLoopTargetAngle(float percent, int exponent, float intensity, float offset);
	private static native float[] nativeLoopCenter(int[] rooms);
	private static native float nativeLoopBranchAngle(int[] room, float centerX, float centerY);
	private static native int[] nativeNeighbourPairs(int[] bounds);
	private static native int[] nativeFreeSpace(int x, int y, int[] collisions, int maxSize);
	private static native int[] nativePlacementSpace(int[] prev, int[] collisions, int maxSize, float angle);
	private static native int[] nativePosition(int[] prev, int[] space, float angle, int width, int height);
	private static native float nativeRoomAngle(int[] from, int[] to);
	private static native float nativePointAngle(float fromX, float fromY, float toX, float toY);
}
