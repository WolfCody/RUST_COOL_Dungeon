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
        RuntimeDiagnostics.mark("PathFinder: loading dungeon_android");
        System.loadLibrary("dungeon_android");
        RuntimeDiagnostics.mark("PathFinder: dungeon_android loaded");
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

    private static native int nativeFleeStep(
            int width, int height, int current, int from, int lookahead,
            boolean[] passable, boolean[] occupied, boolean canApproachFromPos, boolean chars);

    private static native int nativeGetStep(
            int width, int height, int from, int to, boolean[] passable,
            int[] distance, int[] queue);

    private static native int[] nativeFindPath(
            int width, int height, int from, int to, boolean[] passable,
            int[] distance, int[] queue);

    private static native int[] nativeMobGetCloser(
            int width, int height, int position, int target, boolean rooted, int state,
            int[] currentPath, boolean[] fullPassable, boolean[] ignoreCharactersPassable,
            boolean[] passable, boolean[] avoid, boolean[] openSpace, boolean[] occupied,
            boolean flying, boolean amok, boolean large);

    /**
     * Resolve one complete Mob.getCloser path-cache operation in Rust.
     *
     * Result layout: [nextStep, remainingPathLength, remainingPathCells...].
     * A length of -1 is a null Path; zero is a non-null empty Path.
     */
    public static int[] getMobCloserPlan(
            int width, int height, int position, int target, boolean rooted, int state,
            int[] currentPath, boolean[] fullPassable, boolean[] ignoreCharactersPassable,
            boolean[] passable, boolean[] avoid, boolean[] openSpace, boolean[] occupied,
            boolean flying, boolean amok, boolean large) {
        return nativeMobGetCloser(width, height, position, target, rooted, state, currentPath,
                fullPassable, ignoreCharactersPassable, passable, avoid, openSpace, occupied,
                flying, amok, large);
    }
	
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
        RuntimeDiagnostics.mark("PathFinder: nativeBuildDistanceMap private search");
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
        RuntimeDiagnostics.mark("PathFinder: nativeFindPath");
        int[] pathCells = nativeFindPath(
                width, size / width, from, to, passable, distance, queue);
        if (pathCells == null) {
            return null;
        }

        Path result = new Path();
        for (int cell : pathCells) {
            result.add(cell);
        }
        return result;
    }

    public static int getStep( int from, int to, boolean[] passable ) {
        RuntimeDiagnostics.mark("PathFinder: nativeGetStep");
        return nativeGetStep(
                width, size / width, from, to, passable, distance, queue);
    }
    
	public static int getStepBack( int cur, int from, int lookahead, boolean[] passable, boolean canApproachFromPos ) {
        RuntimeDiagnostics.mark("PathFinder: nativeGetStepBack");
        return nativeGetStepBack(
                width, size / width, cur, from, lookahead, passable, canApproachFromPos);
    }

    public static void buildDistanceMap( int to, boolean[] passable, int limit ) {
        RuntimeDiagnostics.mark("PathFinder: nativeBuildDistanceMap limited");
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
		RuntimeDiagnostics.mark("PathFinder: nativeBuildDistanceMap");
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
    
    /** Resolves the complete legacy Dungeon.flee retry loop in one Rust call. */
    public static int getFleeStep(
            int cur, int from, int lookahead, boolean[] passable, boolean[] occupied,
            boolean canApproachFromPos, boolean chars) {
        RuntimeDiagnostics.mark("PathFinder: nativeFleeStep");
        return nativeFleeStep(width, size / width, cur, from, lookahead,
                passable, occupied, canApproachFromPos, chars);
    }
	

	@SuppressWarnings("serial")
	public static class Path extends LinkedList<Integer> {
	}
}
