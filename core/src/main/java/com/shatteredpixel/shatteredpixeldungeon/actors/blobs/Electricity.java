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

package com.shatteredpixel.shatteredpixeldungeon.actors.blobs;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.actors.Actor;
import com.shatteredpixel.shatteredpixeldungeon.actors.Char;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Buff;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Paralysis;
import com.shatteredpixel.shatteredpixeldungeon.effects.BlobEmitter;
import com.shatteredpixel.shatteredpixeldungeon.effects.particles.SparkParticle;
import com.shatteredpixel.shatteredpixeldungeon.items.Heap;
import com.shatteredpixel.shatteredpixeldungeon.items.Item;
import com.shatteredpixel.shatteredpixeldungeon.items.wands.Wand;
import com.shatteredpixel.shatteredpixeldungeon.items.weapon.melee.MagesStaff;
import com.shatteredpixel.shatteredpixeldungeon.messages.Messages;
import com.shatteredpixel.shatteredpixeldungeon.utils.GLog;
import com.watabou.utils.PathFinder;
import com.watabou.utils.Random;

public class Electricity extends Blob {
	
	{
		//acts after mobs, to give them a chance to resist paralysis
		actPriority = MOB_PRIO - 1;
	}
	
	private boolean[] water;

	private static volatile boolean rustConductionAvailable = true;
	private final int[] rustBounds = new int[4];

	static native boolean nativeSpread(int width, int[] current, boolean[] water, int[] bounds);

	private boolean spreadNative() {
		int width = Dungeon.level.width();
		int[] n = PathFinder.NEIGHBOURS4;
		if (!rustConductionAvailable || n == null || n.length != 4
				|| n[0] != -width || n[1] != -1 || n[2] != 1 || n[3] != width) {
			return false;
		}
		// Avoid transferring a whole level for a tiny inert field. This is
		// just a no-op test: any possible propagation goes to Rust.
		if (smallFieldCannotSpread(width, n)) return true;
		rustBounds[0] = area.left;
		rustBounds[1] = area.top;
		rustBounds[2] = area.right;
		rustBounds[3] = area.bottom;
		try {
			if (!nativeSpread(width, cur, water, rustBounds)) return false;
		} catch (UnsatisfiedLinkError unavailable) {
			rustConductionAvailable = false;
			return false;
		}
		area.set(rustBounds[0], rustBounds[1], rustBounds[2], rustBounds[3]);
		return true;
	}
	
	private boolean smallFieldCannotSpread(int width, int[] offsets) {
		int height = Dungeon.level.height();
		if (area.isEmpty() || area.width() > 4 || area.height() > 4
				|| area.left < 1 || area.top < 1 || area.right >= width || area.bottom >= height
				|| cur == null || water == null || cur.length != Dungeon.level.length()
				|| water.length != cur.length) return false;
		for (int x = area.left - 1; x <= area.right; x++) {
			for (int y = area.top - 1; y <= area.bottom; y++) {
				int cell = x + y * width;
				int power = cur[cell];
				if (power <= 0) continue;
				if (x == 0 || y == 0 || x == width - 1 || y == height - 1) return false;
				for (int offset : offsets) {
					if (water[cell + offset] && cur[cell + offset] < power) return false;
				}
			}
		}
		return true;
	}

	@Override
	protected void evolve() {
		
		water = Dungeon.level.water;
		int cell;
		
		// Propagation is deterministic and independent of actor callbacks.
		// Keep the original scan for unsupported/custom layouts.
		if (!spreadNative()) spreadLegacy();

		//..then decrement/shock
		for (int i = area.left-1; i <= area.right; i++) {
			for (int j = area.top-1; j <= area.bottom; j++) {
				cell = i + j*Dungeon.level.width();
				if (cur[cell] > 0) {
					Char ch = Actor.findChar( cell );
					if (ch != null && !ch.isImmune(this.getClass())) {
						if (ch.buff(Paralysis.class) == null){
							Buff.prolong( ch, Paralysis.class, cur[cell]);
						}
						if (cur[cell] % 2 == 1) {
							ch.damage(Math.round(Random.Float(2 + Dungeon.scalingDepth() / 5f)), this);
							if (!ch.isAlive() && ch == Dungeon.hero){
								Dungeon.fail( this );
								GLog.n( Messages.get(this, "ondeath") );
							}
						}
					}
					
					Heap h = Dungeon.level.heaps.get( cell );
					if (h != null){
						Item toShock = h.peek();
						if (toShock instanceof Wand){
							((Wand) toShock).gainCharge(0.333f);
						} else if (toShock instanceof MagesStaff){
							((MagesStaff) toShock).gainCharge(0.333f);
						}
					}
					
					off[cell] = cur[cell] - 1;
					volume += off[cell];
				} else {
					off[cell] = 0;
				}
			}
		}
		
	}
	
	private void spreadLegacy() {
		int cell;
		for (int i = area.left-1; i <= area.right; i++) {
			for (int j = area.top-1; j <= area.bottom; j++) {
				cell = i + j*Dungeon.level.width();

				if (cur[cell] > 0) {
					spreadFromCell(cell, cur[cell]);
				}
			}
		}

	}

	private void spreadFromCell( int cell, int power ){
		if (cur[cell] == 0) {
			area.union(cell % Dungeon.level.width(), cell / Dungeon.level.width());
		}
		cur[cell] = Math.max(cur[cell], power);
		
		for (int c : PathFinder.NEIGHBOURS4){
			if (water[cell + c] && cur[cell + c] < power){
				spreadFromCell(cell + c, power);
			}
		}
	}
	
	@Override
	public void use( BlobEmitter emitter ) {
		super.use( emitter );
		emitter.start( SparkParticle.FACTORY, 0.05f, 0 );
	}
	
	@Override
	public String tileDesc() {
		return Messages.get(this, "desc");
	}
	
}
