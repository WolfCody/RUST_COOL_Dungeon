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

package com.shatteredpixel.shatteredpixeldungeon;

import com.badlogic.gdx.graphics.Pixmap;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustTitleBridge;
import com.watabou.gltextures.TextureCache;
import com.watabou.noosa.NinePatch;

public class Chrome {

	public enum  Type {
		TOAST,
		TOAST_TR,
		TOAST_TR_HEAVY,
		TOAST_WHITE,
		WINDOW,
		WINDOW_SILVER,
		RED_BUTTON,
		DANGER_BUTTON,
		GREY_BUTTON,
		GREY_BUTTON_TR,
		TAG,
		GEM,
		SCROLL,
		TAB_SET,
		TAB_SELECTED,
		TAB_UNSELECTED,
		BLANK
	}
	
	// TextureCache owns the Pixmap and disposes it on clear. Rebuild only after eviction.
	private static Pixmap skin;
	private static boolean unavailable;

	private static synchronized Pixmap windowSkin() {
		if (unavailable) return null;
		if (skin != null && TextureCache.contains(skin)) return skin;
		try {
			skin = createBackdrop(false);
		} catch (LinkageError missing) {
			unavailable = true;
			return null;
		}
		return skin;
	}

	public static Pixmap createBackdrop(boolean night) {
		Pixmap image = new Pixmap(night ? 192 : 64, night ? 128 : 74, Pixmap.Format.RGBA8888);
		boolean cached = false;
		try {
			if (!RustTitleBridge.paint(night, image.getPixels())) return null;
			TextureCache.get(image);
			cached = true;
			return image;
		} finally {
			if (!cached) image.dispose();
		}
	}

	public static NinePatch get(Type type) {
		Pixmap atlas = windowSkin();
		if (atlas == null) return classic(type);
		switch (type) {
		case TAG: return new NinePatch(atlas, 0, 28, 16, 14, 3);
		case GEM: return new NinePatch(atlas, 0, 42, 32, 32, 13);
		case SCROLL: return new NinePatch(atlas, 32, 42, 32, 32, 5, 11, 5, 11);
		case BLANK: return new NinePatch(atlas, 63, 40, 1, 1, 0);
		case TOAST_WHITE: return new NinePatch(atlas, 34, 31, 9, 9, 4);
		case WINDOW: return new NinePatch(atlas, 0, 0, 20, 20, 6);
		case WINDOW_SILVER: return new NinePatch(atlas, 20, 0, 22, 22, 7);
		case TAB_SET: return new NinePatch(atlas, 42, 0, 20, 20, 6);
		case RED_BUTTON: return new NinePatch(atlas, 0, 22, 6, 6, 2);
		case GREY_BUTTON: return new NinePatch(atlas, 6, 22, 6, 6, 2);
		case DANGER_BUTTON: return new NinePatch(atlas, 12, 22, 6, 6, 2);
		case TAB_SELECTED: return new NinePatch(atlas, 18, 22, 8, 13, 3, 7, 3, 5);
		case TAB_UNSELECTED: return new NinePatch(atlas, 26, 22, 8, 13, 3, 7, 3, 5);
		case TOAST: return new NinePatch(atlas, 34, 22, 9, 9, 4);
		case GREY_BUTTON_TR:
		case TOAST_TR: return new NinePatch(atlas, 43, 22, 9, 9, 4);
		case TOAST_TR_HEAVY: return new NinePatch(atlas, 52, 22, 9, 9, 4);
		default: return classic(type);
		}
	}

	private static NinePatch classic(Type type) {
		String Asset = Assets.Interfaces.CHROME;
		switch (type) {
		case WINDOW:
			return new NinePatch( Asset, 0, 0, 20, 20, 6 );
		case WINDOW_SILVER:
			return new NinePatch( Asset, 86, 0, 22, 22, 7 );
		case TOAST:
			return new NinePatch( Asset, 20, 0, 9, 9, 4 );
		case TOAST_TR:
		case GREY_BUTTON_TR:
			return new NinePatch( Asset, 20, 9, 9, 9, 4 );
		case TOAST_TR_HEAVY:
			return new NinePatch( Asset, 29, 9, 9, 9, 4 );
		case TOAST_WHITE:
			return new NinePatch( Asset, 29, 0, 9, 9, 4 );
		case DANGER_BUTTON:
		case RED_BUTTON:
			return new NinePatch( Asset, 38, 0, 6, 6, 2 );
		case GREY_BUTTON:
			return new NinePatch( Asset, 38, 6, 6, 6, 2 );
		case TAG:
			return new NinePatch( Asset, 22, 18, 16, 14, 3 );
		case GEM:
			return new NinePatch( Asset, 0, 32, 32, 32, 13 );
		case SCROLL:
			return classic(Type.WINDOW);
		case TAB_SET:
			return new NinePatch( Asset, 64, 0, 20, 20, 6 );
		case TAB_SELECTED:
			return new NinePatch( Asset, 65, 22, 8, 13, 3, 7, 3, 5 );
		case TAB_UNSELECTED:
			return new NinePatch( Asset, 75, 22, 8, 13, 3, 7, 3, 5 );
		case BLANK:
			return new NinePatch( Asset, 45, 0, 1, 1, 0, 0, 0, 0 );
		default:
			return null;
		}
	}
}
