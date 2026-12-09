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

import com.shatteredpixel.shatteredpixeldungeon.utils.RustLibrary;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.Statistics;
import com.shatteredpixel.shatteredpixeldungeon.actors.Actor;
import com.shatteredpixel.shatteredpixeldungeon.actors.Char;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Buff;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Paralysis;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.FetidRat;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Mob;
import com.shatteredpixel.shatteredpixeldungeon.effects.BlobEmitter;
import com.shatteredpixel.shatteredpixeldungeon.effects.Speck;
import com.shatteredpixel.shatteredpixeldungeon.messages.Messages;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustLibrary;

public class StenchGas extends Blob {

    private static final int EFFECT_PARALYSIS = 1;
    private static final int EFFECT_QUEST_SCORE_PENALTY = 1 << 1;

    static {
        RustLibrary.ensureLoaded();
    }

    private static native int nativeEffectFlagsAtCell(
            int volume,
            boolean immune,
            boolean isHero,
            boolean alreadyParalysed,
            boolean fetidRatPresent);

	@Override
	protected void evolve() {
		super.evolve();

		Char ch;
		int cell;

		boolean fetidRatSpawned = false;
		for (Mob m : Dungeon.level.mobs){
			if (m instanceof FetidRat){
				fetidRatSpawned = true;
				break;
			}
		}

		for (int i = area.left; i < area.right; i++){
			for (int j = area.top; j < area.bottom; j++){
				cell = i + j*Dungeon.level.width();
				if (cur[cell] > 0 && (ch = Actor.findChar( cell )) != null) {
					boolean isHero = ch == Dungeon.hero;
					int effects = nativeEffectFlagsAtCell(
							cur[cell],
							ch.isImmune(this.getClass()),
							isHero,
							isHero && ch.buff(Paralysis.class) != null,
							fetidRatSpawned);

					if ((effects & EFFECT_QUEST_SCORE_PENALTY) != 0) {
						Statistics.questScores[0] -= 100;
					}
					if ((effects & EFFECT_PARALYSIS) != 0) {
						Buff.prolong(ch, Paralysis.class, Paralysis.DURATION / 5);
					}
				}
			}
		}
	}

	@Override
	public void use( BlobEmitter emitter ) {
		super.use( emitter );

		emitter.pour( Speck.factory(Speck.STENCH), 0.4f );
	}

	@Override
	public String tileDesc() {
		return Messages.get(this, "desc");
	}
}
