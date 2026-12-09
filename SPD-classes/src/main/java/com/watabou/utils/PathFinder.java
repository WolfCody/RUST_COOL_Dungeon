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

package com.watabou.utils;

import java.util.LinkedList;

public class PathFinder {

    static {
        // Android is the only supported runtime; the Rust cdylib is packaged
        // for every configured Android ABI.
        System.loadLibrary("dungeon_android");
    }

    private static native boolean nativeBuildDistanceMap(
            int width, int height, int destination, int stopAt,
            boolean[] passable, int[] distance, int[] queue, int limit);

    private static native boolean nativeBuildDistanceMapToAny(
            int width, int height, int stopAt, boolean[] goals,
            boolean[] passable, int[] distance, int[] queue);

    private static native int nativeGetStepBack(
            int width, int height, int current, int from, int lookahead,
            boolean[] passable, boolean canApproachFromPos);
	
	public static int[] distance;
	
	private static boolean[] goals;
	private static int[] queue;
	
	private static int size = 0;
	private static int width = 0;

	private static int[] dir;

	//performance-light shortcuts for some common pathfinder cases
	//they are in array-access order for increased memory performance
	public static int[] NEIGHBOURS4;
	public static int[] NEIGHBOURS8;
	public static int[] NEIGHBOURS9;

	//similar to their equivalent neighbour arrays, but the order is clockwise.
	//Useful for some logic functions, but is slower due to lack of array-access order.
	public static int[] CIRCLE4;
	public static int[] CIRCLE8;
	
	public static void setMapSize( int width, int height ) {
		
		PathFinder.width = width;
		PathFinder.size = width * height;
		
		distance = new int[size];
		goals = new boolean[size];
		queue = new int[size];


		dir = new int[]{-1, +1, -width, +width, -width-1, -width+1, +width-1, +width+1};

		NEIGHBOURS4 = new int[]{-width, -1, +1, +width};
		NEIGHBOURS8 = new int[]{-width-1, -width, -width+1, -1, +1, +width-1, +width, +width+1};
		NEIGHBOURS9 = new int[]{-width-1, -width, -width+1, -1, 0, +1, +width-1, +width, +width+1};

		CIRCLE4 = new int[]{-width, +1, +width, -1};
		CIRCLE8 = new int[]{-width-1, -width, -width+1, +1, +width+1, +width, +width-1, -1};
	}

	private static boolean buildDistanceMap( int from, int to, boolean[] passable ) {
        return nativeBuildDistanceMap(
                width,
                size / width,
                to,
                from,
                passable,
                distance,
                queue,
                Integer.MAX_VALUE);
    }

    public static Path find( int from, int to, boolean[] passable ) {

		if (!buildDistanceMap( from, to, passable )) {
			return null;
		}
		
		Path result = new Path();
		int s = from;

		// From the starting position we are moving downwards,
		// until we reach the ending point
		do {
			int minD = distance[s];
			int mins = s;
			
			for (int i=0; i < dir.length; i++) {
				
				int n = s + dir[i];
				
				int thisD = distance[n];
				if (thisD < minD) {
					minD = thisD;
					mins = n;
				}
			}
			s = mins;
			result.add( s );
		} while (s != to);
		
		return result;
	}
	
	public static int getStep( int from, int to, boolean[] passable ) {
		
		if (!buildDistanceMap( from, to, passable )) {
			return -1;
		}
		
		// From the starting position we are making one step downwards
		int minD = distance[from];
		int best = from;
		
		int step, stepD;
		
		for (int i=0; i < dir.length; i++) {

			if ((stepD = distance[step = from + dir[i]]) < minD) {
				minD = stepD;
				best = step;
			}
		}

		return best;
	}
	
	public static int getStepBack( int cur, int from, int lookahead, boolean[] passable, boolean canApproachFromPos ) {
        return nativeGetStepBack(
                width, size / width, cur, from, lookahead, passable, canApproachFromPos);
    }

    public static void buildDistanceMap( int to, boolean[] passable, int limit ) {
        nativeBuildDistanceMap(
                width,
                size / width,
                to,
                -1,
                passable,
                distance,
                queue,
                limit);
    }

    public static void buildDistanceMap( int to, boolean[] passable ) {
		nativeBuildDistanceMap(
				width,
				size / width,
				to,
				-1,
				passable,
				distance,
				queue,
				Integer.MAX_VALUE);
	}
	

	@SuppressWarnings("serial")
	public static class Path extends LinkedList<Integer> {
	}
}
