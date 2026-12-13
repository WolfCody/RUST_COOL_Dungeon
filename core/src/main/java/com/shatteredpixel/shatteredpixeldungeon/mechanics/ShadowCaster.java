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

import com.shatteredpixel.shatteredpixeldungeon.ShatteredPixelDungeon;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustLibrary;
import com.watabou.utils.BArray;

// Android adapter for the canonical Rust recursive shadowcaster.
public final class ShadowCaster {

	public static final int MAX_DISTANCE = 20;

	// Other campaign callers read the unmodified circular rounding table.
	public static int[][] rounding;
	static {
		RustLibrary.ensureLoaded();
		int[] packed = nativeRounding();
		rounding = new int[MAX_DISTANCE + 1][];
		int offset = 0;
		for (int distance = 1; distance <= MAX_DISTANCE; distance++) {
			rounding[distance] = new int[distance + 1];
			System.arraycopy(packed, offset, rounding[distance], 0, distance + 1);
			offset += distance + 1;
		}
	}

	public static void castShadow(int x, int y, int w, boolean[] fieldOfView,
	                              boolean[] blocking, int distance) {
		try {
			nativeCast(x, y, w, fieldOfView, blocking, distance);
		} catch (RuntimeException error) {
			ShatteredPixelDungeon.reportException(error);
			BArray.setFalse(fieldOfView);
		}
	}

	private static native int[] nativeRounding();
	private static native void nativeCast(int x, int y, int width, boolean[] fieldOfView,
	                                      boolean[] blocking, int distance);
}
