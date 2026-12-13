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

package com.shatteredpixel.shatteredpixeldungeon.mechanics;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.ShatteredPixelDungeon;
import com.shatteredpixel.shatteredpixeldungeon.actors.Actor;
import com.shatteredpixel.shatteredpixeldungeon.actors.Char;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustLibrary;

import java.util.ArrayList;
import java.util.List;

public class Ballistica {

	//note that the path is the FULL path of the projectile, including tiles after collision.
	//make sure to generate a subPath for the common case of going source to collision.
	public ArrayList<Integer> path = new ArrayList<>();
	public Integer sourcePos = null;
	public Integer collisionPos = null;
	public Integer collisionProperties = null;
	public Integer dist = 0;

	//parameters to specify the colliding cell
	public static final int STOP_TARGET = 1;    //ballistica will stop at the target cell
	public static final int STOP_CHARS = 2;     //ballistica will stop on first char hit
	public static final int STOP_SOLID = 4;     //ballistica will stop on solid terrain
	public static final int IGNORE_SOFT_SOLID = 8; //ballistica will ignore soft solid terrain, such as doors and webs

	public static final int PROJECTILE =  	STOP_TARGET	| STOP_CHARS	| STOP_SOLID;

	public static final int MAGIC_BOLT =    STOP_CHARS  | STOP_SOLID;

	public static final int WONT_STOP =     0;


	public Ballistica( int from, int to, int params ){
		sourcePos = from;
		collisionProperties = params;
		RustLibrary.ensureLoaded();
		int width = Dungeon.level.width();
		int height = Dungeon.level.height();
		int[] result = nativeBuild(width, height, from, to, params,
				Dungeon.level.passable, Dungeon.level.avoid, Dungeon.level.solid, occupiedSnapshot());
		collisionPos = result[0];
		dist = result[1];
		path.ensureCapacity(result.length - 2);
		for (int i = 2; i < result.length; i++) {
			path.add(result[i]);
		}
	}

	// Rebuild a ray from the batch returned by the Rust cone kernel.
	Ballistica(int from, int params, int collision, int distance, int[] packed, int offset, int count) {
		sourcePos = from;
		collisionProperties = params;
		collisionPos = collision;
		dist = distance;
		path.ensureCapacity(count);
		for (int i = 0; i < count; i++) {
			path.add(packed[offset + i]);
		}
	}

	static boolean[] occupiedSnapshot() {
		boolean[] occupied = new boolean[Dungeon.level.length()];
		for (Char ch : Actor.chars()) {
			if (ch.pos >= 0 && ch.pos < occupied.length) {
				occupied[ch.pos] = true;
			}
		}
		return occupied;
	}

	private static native int[] nativeBuild(int width, int height, int from, int to,
			int params, boolean[] passable, boolean[] avoid, boolean[] solid, boolean[] occupied);

	//returns a segment of the path from start to end, inclusive.
	//if there is an error, returns an empty arraylist instead.
	public List<Integer> subPath(int start, int end){
		try {
			end = Math.min( end, path.size()-1);
			return path.subList(start, end+1);
		} catch (Exception e){
			ShatteredPixelDungeon.reportException(e);
			return new ArrayList<>();
		}
	}
}
