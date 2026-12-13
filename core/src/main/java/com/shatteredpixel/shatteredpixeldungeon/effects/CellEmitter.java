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

package com.shatteredpixel.shatteredpixeldungeon.effects;

import com.shatteredpixel.shatteredpixeldungeon.scenes.GameScene;
import com.shatteredpixel.shatteredpixeldungeon.tiles.DungeonTilemap;
import com.watabou.noosa.particles.Emitter;
import com.watabou.utils.PointF;

public class CellEmitter {

	public static Emitter floor( int cell ) {
		return atCell( GameScene.floorEmitter(), cell, 0, 0, DungeonTilemap.SIZE, DungeonTilemap.SIZE );
	}

	public static Emitter get( int cell ) {
		return atCell( GameScene.emitter(), cell, 0, 0, DungeonTilemap.SIZE, DungeonTilemap.SIZE );
	}

	public static Emitter center( int cell ) {
		int halfTile = DungeonTilemap.SIZE / 2;
		return atCell( GameScene.emitter(), cell, halfTile, halfTile, 0, 0 );
	}

	public static Emitter bottom( int cell ) {
		return atCell( GameScene.emitter(), cell, 0, DungeonTilemap.SIZE, DungeonTilemap.SIZE, 0 );
	}

	private static Emitter atCell( Emitter emitter, int cell, int dx, int dy, int width, int height ) {
		if (emitter == null) {
			// Campaign callbacks still run in FPS without a Noosa particle layer.
			// A fresh sink lets callers configure an effect without touching 2D or
			// sharing mutable emitter state with any other callback.
			return new DetachedEmitter();
		}
		PointF p = DungeonTilemap.tileToWorld( cell );
		emitter.pos( p.x + dx, p.y + dy, width, height );
		return emitter;
	}

	private static final class DetachedEmitter extends Emitter {
		@Override
		public void start( Factory factory, float interval, int quantity ) {
			// No visual work (or particle timing RNG) without a render host.
		}

		@Override
		public void startDelayed( Factory factory, float interval, int quantity, float delay ) {
			// Ditto for callers supplying their own effect delay.
		}
	}
}
