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

package com.shatteredpixel.shatteredpixeldungeon.levels.features;

import com.shatteredpixel.shatteredpixeldungeon.levels.rooms.Room;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustLibrary;
import com.watabou.utils.Random;
import com.watabou.utils.Rect;

import java.util.IdentityHashMap;

public class Maze {
	
	public static boolean EMPTY     = false;
	public static boolean FILLED    = true;
	
	private static volatile boolean available = true;
	private static final int[] NO_DOORS = new int[0];

	private static native long nativeGenerate(long seed, long draws, boolean diagonals,
			boolean[][] maze, int height, int[] doors, int[] terrain, int left, int top,
			int stride, int filled);

	// A null door list and null terrain select the caller's existing x-major mask.
	static boolean tryGenerate(boolean[][] maze, int[] doors, int[] terrain,
			int left, int top, int stride, int filled) {
		if (!available || !FILLED || EMPTY || maze.length == 0 || maze[0].length == 0) return false;
		try {
			RustLibrary.ensureLoaded();
			return Random.runNativeBatch((seed, draws) -> nativeGenerate(seed, draws, allowDiagonals,
					maze, maze[0].length, doors, terrain, left, top, stride, filled));
		} catch (UnsatisfiedLinkError missing) {
			available = false;
			return false;
		}
	}

	public static boolean[][] generate(Room r){
		boolean[][] maze = new boolean[r.width()][r.height()];
		int[] doors = new int[r.connected.size()*2];
		int i = 0;
		for (Room.Door door : r.connected.values()) {
			doors[i++] = door.x - r.left;
			doors[i++] = door.y - r.top;
		}
		if (tryGenerate(maze, doors, null, 0, 0, 0, 0)) return maze;
		return roomJava(maze, r);
	}

	private static boolean[][] roomJava(boolean[][] maze, Room r) {
		for (int x = 0; x < maze.length; x++) {
			for (int y = 0; y < maze[0].length; y++) {
				if (x == 0 || x == maze.length - 1 ||
						y == 0 || y == maze[0].length - 1) {
					
					maze[x][y] = FILLED;
					
				}
			}
		}
		
		//set spaces where there are doors
		if (r != null) {
			for (Room.Door d : r.connected.values()) {
				maze[d.x - r.left][d.y - r.top] = EMPTY;
			}
		}
		
		return generateJava(maze);
	}
	
	public static boolean[][] generate(Rect r){
		return generate(r.width()+1, r.height()+1);
	}
	
	public static boolean[][] generate(Rect r, int[] terrain, int width, int filledTerrainType){
		boolean[][] maze = new boolean[r.width()][r.height()];
		if (terrain != null && tryGenerate(maze, null, terrain, r.left, r.top, width, filledTerrainType)) return maze;
		for (int x = 0; x < maze.length; x++) {
			for (int y = 0; y < maze[0].length; y++) {
				if (terrain[x + r.left + (y + r.top)*width] == filledTerrainType){
					maze[x][y] = FILLED;
				}
			}
		}
		
		return generateJava(maze);
	}
	
	public static boolean[][] generate(int width, int height){
		// An unseeded empty array never yielded a starting wall in the old loop.
		boolean[][] maze = new boolean[width][height];
		if (tryGenerate(maze, NO_DOORS, null, 0, 0, 0, 0)) return maze;
		return roomJava(maze, null);
	}
	
	public static boolean[][] generate(boolean[][] maze){
		// User-provided masks may share column references. Preserve their aliasing.
		IdentityHashMap<boolean[], Boolean> columns = new IdentityHashMap<>(maze.length);
		for (boolean[] column : maze) {
			if (columns.put(column, Boolean.TRUE) != null) return generateJava(maze);
		}
		if (tryGenerate(maze, null, null, 0, 0, 0, 0)) return maze;
		return generateJava(maze);
	}

	private static boolean[][] generateJava(boolean[][] maze) {
		boolean hasWall = false;
		outer: for (boolean[] column : maze) {
			for (boolean wall : column) {
				if (wall) {
					hasWall = true;
					break outer;
				}
			}
		}
		if (!hasWall) return maze;
		int fails = 0;
		int x, y, moves;
		int[] mov;
		while (fails < 2500) {
			
			//find a random wall point
			do {
				x = Random.Int(maze.length);
				y = Random.Int(maze[0].length);
			} while (!maze[x][y]);
			
			//decide on how we're going to move
			mov = decideDirection(maze, x, y);
			if (mov == null) {
				fails++;
			} else {
				
				fails = 0;
				moves = 0;
				do {
					x += mov[0];
					y += mov[1];
					maze[x][y] = FILLED;
					moves++;
				} while (Random.Int(moves) == 0 && checkValidMove(maze, x, y, mov));
				
			}
			
		}
		
		return maze;
	}
	
	private static int[] decideDirection(boolean[][] maze, int x, int y){
		
		//attempts to move up
		if (Random.Int(4) == 0 && //1 in 4 chance
				checkValidMove(maze, x, y, new int[]{0, -1})){
			return new int[]{0, -1};
		}
		
		//attempts to move right
		if (Random.Int(3) == 0 && //1 in 3 chance
				checkValidMove(maze, x, y, new int[]{1, 0})){
			return new int[]{1, 0};
		}
		
		//attempts to move down
		if (Random.Int(2) == 0 && //1 in 2 chance
				checkValidMove(maze, x, y, new int[]{0, 1})){
			return new int[]{0, 1};
		}
		
		//attempts to move left
		if (
				checkValidMove(maze, x, y, new int[]{-1, 0})){
			return new int[]{-1, 0};
		}
		
		return null;
	}
	
	public static boolean allowDiagonals = false;
	
	private static boolean checkValidMove( boolean[][] maze, int x, int y, int[] mov){
		int sideX = 1 - Math.abs(mov[0]);
		int sideY = 1 - Math.abs(mov[1]);
		
		x += mov[0];
		y += mov[1];
		
		if ( x <= 0 || x >= maze.length-1 || y <= 0 || y >= maze[0].length-1){
			return false;
		} else if (maze[x][y] || maze[x + sideX][y + sideY] || maze[x - sideX][y - sideY]){
			return false;
		}
		
		x += mov[0];
		y += mov[1];
		
		if ( x <= 0 || x >= maze.length-1 || y <= 0 || y >= maze[0].length-1){
			return false;
		} else if (maze[x][y]){
			return false;
		} else if (!allowDiagonals && (maze[x + sideX][y + sideY] || maze[x - sideX][y - sideY])){
			return false;
		}
		
		return true;
	}
}
