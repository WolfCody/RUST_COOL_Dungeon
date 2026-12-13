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
import com.shatteredpixel.shatteredpixeldungeon.utils.RustLibrary;

import java.util.ArrayList;
import java.util.HashSet;

//a cone made of up several ballisticas scanning in an arc
public class ConeAOE {

	public Ballistica coreRay;

	public ArrayList<Ballistica> outerRays = new ArrayList<>();
	public ArrayList<Ballistica> rays = new ArrayList<>();
	public HashSet<Integer> cells = new HashSet<>();

	public ConeAOE( Ballistica core, float degrees ){
		this( core, Float.POSITIVE_INFINITY, degrees, core.collisionProperties );
	}

	public ConeAOE( Ballistica core, float maxDist, float degrees, int ballisticaParams ){

		coreRay = core;

		RustLibrary.ensureLoaded();
		int[] packed = nativeBuild(Dungeon.level.width(), Dungeon.level.height(),
				core.sourcePos, core.collisionPos, maxDist, degrees, ballisticaParams,
				Dungeon.level.passable, Dungeon.level.avoid, Dungeon.level.solid,
				Ballistica.occupiedSnapshot());
		int cursor = 1;
		for (int i = 0; i < packed[0]; i++) {
			boolean outer = packed[cursor++] != 0;
			int collision = packed[cursor++];
			int distance = packed[cursor++];
			int count = packed[cursor++];
			Ballistica ray = new Ballistica(core.sourcePos, ballisticaParams,
					collision, distance, packed, cursor, count);
			cursor += count;
			// Keep legacy HashSet insertion order for existing effect callers.
			cells.addAll(ray.subPath(1, ray.dist));
			rays.add(ray);
			if (outer) outerRays.add(ray);
		}
	}

	private static native int[] nativeBuild(int width, int height, int source, int collision,
			float maxDist, float degrees, int params, boolean[] passable, boolean[] avoid,
			boolean[] solid, boolean[] occupied);

}
