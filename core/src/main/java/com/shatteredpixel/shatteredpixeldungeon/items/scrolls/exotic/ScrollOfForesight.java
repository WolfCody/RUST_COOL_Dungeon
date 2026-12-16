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

package com.shatteredpixel.shatteredpixeldungeon.items.scrolls.exotic;

import com.shatteredpixel.shatteredpixeldungeon.Assets;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Buff;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Foresight;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Invisibility;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.Hero;
import com.shatteredpixel.shatteredpixeldungeon.journal.Catalog;
import com.shatteredpixel.shatteredpixeldungeon.sprites.ItemSpriteSheet;
import com.watabou.noosa.audio.Sample;

public class ScrollOfForesight extends ExoticScroll {
	
	{
		icon = ItemSpriteSheet.Icons.SCROLL_FORESIGHT;
	}
	
	@Override
	public void doRead() {

		detach(curUser.belongings.backpack);
		Sample.INSTANCE.play( Assets.Sounds.READ );
		
		Buff.affect(curUser, Foresight.class, Foresight.DURATION);

		identify();
		
		readAnimation();
	}
	
	/** Cosmetic atlas index; the original Mapping identity is never dispatched. */
	public int fpsForesightVisualLabel() {
		if (anonymous || handler == null) return -1;
		int label = handler.fpsAppearanceForClass(exoToReg.get(getClass()));
		return label < 0 ? -1 : 12 + label;
	}

	/** Same persistent buff and campaign search, after successful Rust receipt. */
	public void applyForFps(Hero hero) {
		boolean refreshing = hero.buff(Foresight.class) != null;
		Buff.affect(hero, Foresight.class, Foresight.DURATION);
		// Initial attachment already searches. Refreshing does not attach again.
		if (refreshing) Foresight.searchForFps(hero);
		Invisibility.dispel(hero);
		if (!anonymous) Catalog.countUse(getClass());
		identify();
	}
}
