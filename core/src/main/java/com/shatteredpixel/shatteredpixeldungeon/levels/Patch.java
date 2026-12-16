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

package com.shatteredpixel.shatteredpixeldungeon.levels;

import com.shatteredpixel.shatteredpixeldungeon.utils.RustLibrary;
import com.watabou.utils.Random;

public class Patch {

	private static volatile boolean batchAvailable = true;

	private static native long nativeBatch(long seed, long draws, int w, int h, float fill,
			int clustering, boolean force, boolean[] output);

	static boolean tryBatch(int w, int h, float fill, int clustering, boolean force, boolean[] output) {
		try {
			return Random.runNativeBatch((seed, draws) ->
					nativeBatch(seed, draws, w, h, fill, clustering, force, output));
		} catch (UnsatisfiedLinkError missing) {
			batchAvailable = false;
			return false;
		}
	}

	/*
	 * fill is the initial seeded fill rate when creating a random boolean array.
	 *
	 * clustering is the number of clustering passes done on then array, to create patches.
	 * each clustering pass is basically a 3x3 mask filter but with rounding to true or false
	 * high clustering values will produce more concentrated patches,
	 * but any amount of clustering will rapidly push fill rates towards 1.0f or 0.0f
	 * The closer the fill rate is to 0.5f the weaker this pushing will be.
	 *
	 * forceFillRate adjusts the algorithm to force fill rate to be consistent despite clustering.
	 * this is achieved by firstly pulling the initial fill value towards 0.5f
	 * and then by manually filling in or emptying cells after clustering, until the fill rate is
	 * achieved. This is tracked with the fillDiff variable.
	*/
	public static boolean[] generate( int w, int h, float fill, int clustering, boolean forceFillRate ) {
		RustLibrary.ensureLoaded();
		if (batchAvailable && w >= 0 && h >= 0 && (long) w * h <= Integer.MAX_VALUE) {
			boolean[] output = new boolean[w*h];
			if (tryBatch(w, h, fill, clustering, forceFillRate, output)) return output;
		}
		return nativeGenerate( w, h, fill, clustering, forceFillRate );
	}

	//implemented in rust/crates/dungeon-core/src/patch.rs
	private static native boolean[] nativeGenerate( int w, int h, float fill, int clustering, boolean forceFillRate );
}
