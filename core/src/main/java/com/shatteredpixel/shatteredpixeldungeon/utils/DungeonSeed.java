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

package com.shatteredpixel.shatteredpixeldungeon.utils;

import com.watabou.utils.Random;

//This class defines the parameters for seeds in ShatteredPD and contains a few convenience methods
public class DungeonSeed {

	public static final long TOTAL_SEEDS = 5429503678976L; //larges possible seed has a value of 26^9

	static {
		RustLibrary.ensureLoaded();
	}

	private static native long nativeConvertFromCode(String code);
	private static native String nativeConvertToCode(long seed);
	private static native long nativeConvertFromText(String inputText);
	private static native String nativeFormatText(String inputText);

	//Seed codes take the form @@@-@@@-@@@ where @ is any letter from A to Z (only uppercase)
	//This is effectively a base-26 number system, therefore 26^9 unique seeds are possible.

	//Seed codes exist to make sharing and inputting seeds easier
	//ZZZ-ZZZ-ZZZ is much easier to enter and share than 5,429,503,678,975

	//generates a random seed, omitting seeds that contain vowels (to minimize real words appearing randomly)
	//This means that there are 21^9 = 794,280,046,581 unique seeds that can be randomly generated
	public static long randomSeed(){
		long[] result = new long[1];
		if (Random.runNativeBatch((origin, draws) -> nativeRandomSeed(origin, draws, result))) {
			return result[0];
		}
		// Some platforms do not expose the initial unseeded stream to CampaignStream.
		long seed;
		do {
			seed = Random.Long(TOTAL_SEEDS);
		} while (!nativeAllowed(seed));
		return seed;
	}

	public static native long forDepth(long seed, int depth, int branch);
	private static native long nativeRandomSeed(long origin, long draws, long[] result);
	private static native boolean nativeAllowed(long seed);


	//Takes a seed code (@@@@@@@@@) and converts it to the equivalent long value
	public static long convertFromCode( String code ){
		return nativeConvertFromCode(code);
	}

	//Takes a long value and converts it to the equivalent seed code
	public static String convertToCode( long seed ){
		return nativeConvertToCode(seed);
	}

	//Creates a seed from arbitrary user text input
	public static long convertFromText( String inputText ){
		return nativeConvertFromText(inputText);
	}



	public static String formatText( String inputText ){
		return nativeFormatText(inputText);
	}


}
