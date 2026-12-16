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

package com.shatteredpixel.shatteredpixeldungeon.levels.rooms.standard;

import com.shatteredpixel.shatteredpixeldungeon.levels.Level;
import com.shatteredpixel.shatteredpixeldungeon.levels.Patch;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustLibrary;
import com.watabou.utils.BArray;
import com.watabou.utils.Random;
import com.watabou.utils.PathFinder;

//This room type uses the patch system to fill itself in in some manner
//it's still up to the specific room to implement paint, but utility methods are provided
public abstract class PatchRoom extends StandardRoom {
	
	protected boolean[] patch;

	protected abstract float fill();
	protected abstract int clustering();
	protected abstract boolean ensurePath();
	protected abstract boolean cleanEdges();
	
	private static volatile boolean available = true;
	private static final int[] NO_DOORS = new int[0];
	private static native long nativeSetup(long seed, long draws, int kind, int w, int h,
			int[] doors, boolean[] result);
	private static native boolean nativePaint(int w, int h, boolean[] mask, int[] map,
			int left, int top, int stride, int terrain);

	// Match exact built-in types only. Mods may override center(), fill(),
	// clustering(), cleanDiagonalEdges() or the patch coordinate mapping.
	private int nativeKind() {
		Class<?> type = getClass();
		if (type == CaveRoom.class) return 1;
		if (type == ChasmRoom.class) return 2;
		if (type == RegionDecoPatchRoom.class) return 3;
		if (type == RitualRoom.class) return 4;
		if (type == RuinsRoom.class) return 5;
		if (type == BurnedRoom.class) return 6;
		if (type == CircleBasinRoom.class) return 7;
		return 0;
	}

	final boolean trySetup(Level level) {
		int kind = nativeKind(), w = width()-2, h = height()-2;
		if (kind == 0 || w < 1 || h < 1 || (long) w*h > Integer.MAX_VALUE) return false;
		boolean paths = ensurePath();
		int[] doors = paths ? new int[connected.size()*2] : NO_DOORS;
		if (paths) {
			int n = 0;
			for (Door door : connected.values()) {
				doors[n++] = door.x-left;
				doors[n++] = door.y-top;
			}
		}
		boolean[] result = new boolean[w*h];
		try {
			RustLibrary.ensureLoaded();
			if (!Random.runNativeBatch((seed, draws) ->
					nativeSetup(seed, draws, kind, w, h, doors, result))) return false;
		} catch (UnsatisfiedLinkError missing) {
			available = false;
			return false;
		}
		patch = result;
		// Preserve the public work arrays visible after the old retry loop.
		if (paths) PathFinder.setMapSize(level.width(), level.height());
		return true;
	}

	protected void setupPatch(Level level){
		if (available && trySetup(level)) return;
		setupPatchJava(level);
	}

	private void setupPatchJava(Level level){

		int attempts = 0;
		if (ensurePath()){
			float fill = fill();
			PathFinder.setMapSize(width()-2, height()-2);
			boolean valid;
			do {
				patch = Patch.generate(width()-2, height()-2, fill, clustering(), true);
				int startPoint = level.pointToCell(center());
				for (Door door : connected.values()) {
					if (door.x == left) {
						startPoint = xyToPatchCoords(door.x + 1, door.y);
						patch[xyToPatchCoords(door.x + 1, door.y)] = false;
						patch[xyToPatchCoords(door.x + 2, door.y)] = false;
					} else if (door.x == right) {
						startPoint = xyToPatchCoords(door.x - 1, door.y);
						patch[xyToPatchCoords(door.x - 1, door.y)] = false;
						patch[xyToPatchCoords(door.x - 2, door.y)] = false;
					} else if (door.y == top) {
						startPoint = xyToPatchCoords(door.x, door.y + 1);
						patch[xyToPatchCoords(door.x, door.y + 1)] = false;
						patch[xyToPatchCoords(door.x, door.y + 2)] = false;
					} else if (door.y == bottom) {
						startPoint = xyToPatchCoords(door.x, door.y - 1);
						patch[xyToPatchCoords(door.x, door.y - 1)] = false;
						patch[xyToPatchCoords(door.x, door.y - 2)] = false;
					}
				}
				
				PathFinder.buildDistanceMap(startPoint, BArray.not(patch, null));
				
				valid = true;
				for (int i = 0; i < patch.length; i++){
					if (!patch[i] && PathFinder.distance[i] == Integer.MAX_VALUE){
						valid = false;
						break;
					}
				}
				attempts++;
				if (attempts > 100){
					fill -= 0.01f;
					attempts = 0;
				}
			} while (!valid);
			PathFinder.setMapSize(level.width(), level.height());
		} else {
			patch = Patch.generate(width()-2, height()-2, fill(), clustering(), true);
		}
		if (cleanEdges()){
			cleanDiagonalEdges();
		}
	}

	//convenience method for the common case of just setting all terrain in the patch to a value
	final boolean tryPaint(Level level, int terrain) {
		if (nativeKind() == 0) return false;
		try {
			RustLibrary.ensureLoaded();
			return nativePaint(width()-2, height()-2, patch, level.map,
					left+1, top+1, level.width(), terrain);
		} catch (UnsatisfiedLinkError missing) {
			available = false;
			return false;
		}
	}

	protected void fillPatch(Level level, int terrain){
		if (available && tryPaint(level, terrain)) return;
		for (int i = top + 1; i < bottom; i++) {
			for (int j = left + 1; j < right; j++) {
				if (patch[xyToPatchCoords(j, i)]) {
					int cell = i * level.width() + j;
					level.map[cell] = terrain;
				}
			}
		}
	}
	
	//removes all diagonal-only adjacent filled patch areas, handy for making things look cleaner
	//note that this will reduce the fill rate very slightly
	protected void cleanDiagonalEdges(){
		if (patch == null) return;
		
		int pWidth = width()-2;
		
		for (int i = 0; i < patch.length - pWidth; i++){
			if (!patch[i]) continue;
			
			//we don't need to check above because we are either at the top
			// or have already dealt with those tiles
			
			//down-left
			if (i % pWidth != 0){
				if (patch[i - 1 + pWidth] && !(patch[i - 1] || patch[i + pWidth])){
					patch[i - 1 + pWidth] = false;
				}
			}
			
			//down-right
			if ((i + 1) % pWidth != 0){
				if (patch[i + 1 + pWidth] && !(patch[i + 1] || patch[i + pWidth])){
					patch[i + 1 + pWidth] = false;
				}
			}
			
		}
	}
	
	protected int xyToPatchCoords(int x, int y){
		return (x-left-1) + ((y-top-1) * (width()-2));
	}
}
