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
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Chill;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Frost;
import com.shatteredpixel.shatteredpixeldungeon.effects.BlobEmitter;
import com.shatteredpixel.shatteredpixeldungeon.effects.CellEmitter;
import com.shatteredpixel.shatteredpixeldungeon.effects.particles.SnowParticle;
import com.shatteredpixel.shatteredpixeldungeon.items.Heap;
import com.shatteredpixel.shatteredpixeldungeon.levels.rooms.special.MagicalFireRoom;
import com.shatteredpixel.shatteredpixeldungeon.messages.Messages;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustLibrary;

public class Freezing extends Blob {

    static {
        RustLibrary.ensureLoaded();
    }

    private static native long nativeCharacterEffect(boolean alreadyFrosted, boolean alreadyChilled,
            float chillCooldown, float chillResistance, boolean inWater, boolean frostImmune);
    private static native long nativeEvolveCell(int freezing, int fire);
	
	@Override
	protected void evolve() {

		int cell;
		int width = Dungeon.level.width();

		Fire fire = (Fire)Dungeon.level.blobs.get( Fire.class );
		boolean hasFire = fire != null && fire.volume > 0;

		for (int i = area.left-1; i <= area.right; i++) {
			for (int j = area.top-1; j <= area.bottom; j++) {
				cell = i + j * width;
				int fireVolume = hasFire ? fire.cur[cell] : 0;
				long outcome = nativeEvolveCell(cur[cell], fireVolume);
				long flags = outcome >>> 32;

				if ((flags & 1L) != 0L) {
					fire.clear(cell);
					off[cell] = cur[cell] = 0;
					continue;
				}

				if ((flags & 2L) != 0L) {
					freeze(cell);
				}

				int nextFreezing = (int)outcome;
				volume += (off[cell] = nextFreezing);
			}
		}
	}
	

	public static void freeze( int cell ){
		Char ch = Actor.findChar( cell );
		if (ch != null && !ch.isImmune(Freezing.class)) {
			boolean alreadyFrosted = ch.buff(Frost.class) != null;
			Chill chill = alreadyFrosted ? null : ch.buff(Chill.class);
			long effects = nativeCharacterEffect(
					alreadyFrosted,
					chill != null,
					chill != null ? chill.cooldown() : 0f,
					chill != null ? ch.resist(Chill.class) : 1f,
					Dungeon.level.water[cell],
					chill != null && ch.isImmune(Frost.class)
			);
			float chillDuration = Float.intBitsToFloat((int)effects);
			float frostDuration = Float.intBitsToFloat((int)(effects >>> 32));
			if (chillDuration > 0f) {
				Buff.affect(ch, Chill.class, chillDuration);
			}
			if (frostDuration > 0f) {
				Buff.affect(ch, Frost.class, frostDuration);
			}
		}

		Heap heap = Dungeon.level.heaps.get( cell );
		if (heap != null) heap.freeze();
	}
	
	@Override
	public void use( BlobEmitter emitter ) {
		super.use( emitter );
		emitter.start( SnowParticle.FACTORY, 0.05f, 0 );
	}
	
	@Override
	public String tileDesc() {
		return Messages.get(this, "desc");
	}
	
	//legacy functionality from before this was a proper blob. Returns true if this cell is visible
	public static boolean affect( int cell ) {
		
		Char ch = Actor.findChar( cell );
		if (ch != null) {
			if (Dungeon.level.water[ch.pos]){
				Buff.prolong(ch, Frost.class, Frost.DURATION * 3);
			} else {
				Buff.prolong(ch, Frost.class, Frost.DURATION);
			}
		}

		Fire fire = (Fire) Dungeon.level.blobs.get(Fire.class);
		if (fire != null && fire.volume > 0) {
			fire.clear( cell );
		}

		MagicalFireRoom.EternalFire eternalFire = (MagicalFireRoom.EternalFire)Dungeon.level.blobs.get(MagicalFireRoom.EternalFire.class);
		if (eternalFire != null && eternalFire.volume > 0) {
			eternalFire.clear( cell );
		}
		
		Heap heap = Dungeon.level.heaps.get( cell );
		if (heap != null) {
			heap.freeze();
		}
		
		if (Dungeon.level.heroFOV[cell]) {
			CellEmitter.get( cell ).start( SnowParticle.FACTORY, 0.2f, 6 );
			return true;
		} else {
			return false;
		}
	}
}
