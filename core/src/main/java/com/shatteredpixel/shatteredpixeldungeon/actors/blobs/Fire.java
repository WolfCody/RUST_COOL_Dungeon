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
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Burning;
import com.shatteredpixel.shatteredpixeldungeon.effects.BlobEmitter;
import com.shatteredpixel.shatteredpixeldungeon.effects.particles.FlameParticle;
import com.shatteredpixel.shatteredpixeldungeon.items.Heap;
import com.shatteredpixel.shatteredpixeldungeon.messages.Messages;
import com.shatteredpixel.shatteredpixeldungeon.plants.Plant;
import com.shatteredpixel.shatteredpixeldungeon.scenes.GameScene;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustLibrary;

public class Fire extends Blob {

    static {
        RustLibrary.ensureLoaded();
    }

    private static native long nativeEvolveCell(
            int fire, int freezing, boolean flammable,
            int northFire, int westFire, int eastFire, int southFire);

	@Override
	protected void evolve() {

		boolean[] flamable = Dungeon.level.flamable;
		int cell;
		int width = Dungeon.level.width();

		Freezing freeze = (Freezing)Dungeon.level.blobs.get( Freezing.class );
		boolean observe = false;

		for (int i = area.left-1; i <= area.right; i++) {
			for (int j = area.top-1; j <= area.bottom; j++) {
				cell = i + j * width;
				int freezing = freeze != null && freeze.volume > 0 ? freeze.cur[cell] : 0;
				int currentFire = cur[cell];

				// The legacy short-circuit checks neighbours only for an empty,
				// unfrozen, flammable cell. Keep border reads inside the map.
				int northFire = 0;
				int westFire = 0;
				int eastFire = 0;
				int southFire = 0;
				if (currentFire <= 0 && freezing <= 0 && flamable[cell]) {
					if (j > 0) northFire = cur[cell - width];
					if (i > 0) westFire = cur[cell - 1];
					if (i + 1 < width) eastFire = cur[cell + 1];
					if (j + 1 < Dungeon.level.height()) southFire = cur[cell + width];
				}

				long outcome = nativeEvolveCell(
						currentFire,
						freezing,
						flamable[cell],
						northFire,
						westFire,
						eastFire,
						southFire);
				long flags = outcome >>> 32;
				int nextFire = (int)outcome;

				if ((flags & 1L) != 0L) {
					freeze.clear(cell);
					off[cell] = cur[cell] = 0;
					continue;
				}

				if ((flags & 2L) != 0L) {
					burn(cell);
				}
				if ((flags & 4L) != 0L) {
					Dungeon.level.destroy(cell);
					observe = true;
					GameScene.updateMap(cell);
				}
				if ((flags & 8L) != 0L) {
					area.union(i, j);
				}

				volume += (off[cell] = nextFire);
			}
		}

		if (observe) {
			Dungeon.observe();
		}
	}
	

	public static void burn( int pos ) {
		Char ch = Actor.findChar( pos );
		if (ch != null && !ch.isImmune(Fire.class)) {
			Buff.affect( ch, Burning.class ).reignite( ch );
		}
		
		Heap heap = Dungeon.level.heaps.get( pos );
		if (heap != null) {
			heap.burn();
		}

		Plant plant = Dungeon.level.plants.get( pos );
		if (plant != null){
			plant.wither();
		}
	}
	
	@Override
	public void use( BlobEmitter emitter ) {
		super.use( emitter );
		emitter.pour( FlameParticle.FACTORY, 0.03f );
	}
	
	@Override
	public String tileDesc() {
		return Messages.get(this, "desc");
	}
}
