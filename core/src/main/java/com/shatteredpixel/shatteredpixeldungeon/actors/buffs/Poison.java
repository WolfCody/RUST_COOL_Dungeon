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

package com.shatteredpixel.shatteredpixeldungeon.actors.buffs;

import com.shatteredpixel.shatteredpixeldungeon.Badges;
import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.actors.Char;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.Hero;
import com.shatteredpixel.shatteredpixeldungeon.effects.CellEmitter;
import com.shatteredpixel.shatteredpixeldungeon.effects.particles.PoisonParticle;
import com.shatteredpixel.shatteredpixeldungeon.messages.Messages;
import com.shatteredpixel.shatteredpixeldungeon.ui.BuffIndicator;
import com.shatteredpixel.shatteredpixeldungeon.utils.GLog;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustLibrary;
import com.watabou.noosa.Image;
import com.watabou.utils.Bundle;

public class Poison extends Buff implements Hero.Doom, Buff.DOTbuff {

	static {
		RustLibrary.ensureLoaded();
	}

	private static final int POISON_TICK_HAS_DAMAGE = 1;
	private static final int POISON_TICK_SPEND = 1 << 1;
	private static final int POISON_TICK_DETACH = 1 << 2;

	// JNI result layout: remaining float bits, tick damage, then action flags.
	private final int[] rustTickState = new int[3];

	private static native boolean nativeAdvanceTick(
			float remaining, float tick, boolean targetAlive, int[] output);
	private static native int nativeTotalIncomingDamage(float remaining);
	
	protected float left;
	
	private static final String LEFT	= "left";

	{
		type = buffType.NEGATIVE;
		announced = true;
	}
	
	@Override
	public void storeInBundle( Bundle bundle ) {
		super.storeInBundle( bundle );
		bundle.put( LEFT, left );
		
	}
	
	@Override
	public void restoreFromBundle( Bundle bundle ) {
		super.restoreFromBundle( bundle );
		left = bundle.getFloat( LEFT );
	}
	
	public void set( float duration ) {
		this.left = Math.max(duration, left);
		if (target != null) target.needsIncomingDOTUpdate = true;
	}

	public void extend( float duration ) {
		this.left += duration;
		if (target != null) target.needsIncomingDOTUpdate = true;
	}

	public void delay( float turns ){
		spend(turns);
	}
	
	@Override
	public int icon() {
		return BuffIndicator.POISON;
	}
	
	@Override
	public void tintIcon(Image icon) {
		icon.hardlight(0.6f, 0.2f, 0.6f);
	}

	public String iconTextDisplay(){
		return Integer.toString((int) left);
	}

	@Override
	public String desc() {
		return Messages.get(this, "desc", dispTurns(left));
	}

	@Override
	public boolean attachTo(Char target) {
		if (super.attachTo(target) && target.sprite != null){
			CellEmitter.center(target.pos).burst( PoisonParticle.SPLASH, 5 );
			return true;
		} else
			return false;
	}

	@Override
	public void detach() {
		target.needsIncomingDOTUpdate = true;
		super.detach();
	}

	@Override
	public boolean act() {
		if (!nativeAdvanceTick(left, TICK, target.isAlive(), rustTickState)) {
			throw new IllegalStateException("Rust Poison tick transition failed");
		}

		int flags = rustTickState[2];
		if ((flags & POISON_TICK_HAS_DAMAGE) != 0) {
			target.damage(rustTickState[1], this);
		}
		if ((flags & POISON_TICK_SPEND) != 0) {
			spend(TICK);
		}
		left = Float.intBitsToFloat(rustTickState[0]);
		if ((flags & POISON_TICK_DETACH) != 0) {
			detach();
		}
		if ((flags & POISON_TICK_SPEND) != 0) {
			target.needsIncomingDOTUpdate = true;
		}

		return true;
	}

	@Override
	public int totalIncomingDMG() {
		return nativeTotalIncomingDamage(left);
	}

	@Override
	public void onDeath() {
		Badges.validateDeathFromPoison();
		
		Dungeon.fail( this );
		GLog.n( Messages.get(this, "ondeath") );
	}
}
