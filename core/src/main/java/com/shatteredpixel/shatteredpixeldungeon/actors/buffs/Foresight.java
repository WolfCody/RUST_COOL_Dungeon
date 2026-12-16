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

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.actors.Char;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.Hero;
import com.shatteredpixel.shatteredpixeldungeon.levels.Level;
import com.shatteredpixel.shatteredpixeldungeon.scenes.GameScene;
import com.shatteredpixel.shatteredpixeldungeon.ui.BuffIndicator;

public class Foresight extends FlavourBuff {

	public static final float DURATION = 400f;

	public static final int DISTANCE = 8;

	{
		type = buffType.POSITIVE;
	}
	
	@Override
	public int icon() {
		return BuffIndicator.FORESIGHT;
	}

	@Override
	public boolean attachTo(Char target) {
		if (super.attachTo(target)){
			//this way we get a nice VFX sweep on initial activation
			if (target == Dungeon.hero && Dungeon.level != null
					&& target.pos >= 0 && target.pos < Dungeon.level.length()){
				Dungeon.level.mapped[target.pos] = false;
				if (GameScene.isGameSceneActive()) Dungeon.hero.search(false);
				else searchForFps(Dungeon.hero);
			}
			return true;
		} else {
			return false;
		}
	}

	/** In 3D the 2D actor queue has not attached the hero's FOV buffer. */
	public static void searchForFps(Hero hero) {
		Level level = Dungeon.level;
		if (level == null || hero.pos < 0 || hero.pos >= level.length()) return;
		boolean[] old = hero.fieldOfView;
		level.updateFieldOfView(hero, level.heroFOV);
		try {
			hero.fieldOfView = level.heroFOV;
			hero.search(false);
		} finally {
			hero.fieldOfView = old;
		}
	}

	/** The original actor queue is paused while Rust advances 3D gameplay. */
	public void advanceForFps(int fixedSteps) {
		if (fixedSteps <= 0) return;
		float elapsed = fixedSteps / 120f;
		if (cooldown() <= elapsed) {
			detach();
		} else {
			spendConstant(-elapsed);
		}
	}

	@Override
	public float iconFadePercent() {
		return Math.max(0, (DURATION - visualcooldown()) / DURATION);
	}

}
