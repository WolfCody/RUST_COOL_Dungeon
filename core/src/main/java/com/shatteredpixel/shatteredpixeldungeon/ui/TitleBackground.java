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

package com.shatteredpixel.shatteredpixeldungeon.ui;

import com.badlogic.gdx.graphics.Pixmap;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustTitleBridge;
import com.watabou.gltextures.TextureCache;
import com.watabou.noosa.Image;
import com.watabou.noosa.ui.Component;

/** The same cached night skyline behind the journal, records and secondary screens. */
public final class TitleBackground extends Component {
    private static Pixmap night;

    public TitleBackground(int width, int height) {
        setSize(width, height);
        Image image = new Image(texture());
        float scale = Math.max(width / image.width, height / image.height);
        image.scale.set(scale);
        image.x = (width - image.width()) / 2f;
        image.y = (height - image.height()) / 2f;
        add(image);
    }

    private static synchronized Object texture() {
        if (night != null && TextureCache.contains(night)) return night;
        byte[] pixels;
        try {
            pixels = RustTitleBridge.night();
        } catch (LinkageError missing) {
            return TextureCache.createSolid(0xFF091719);
        }
        if (pixels == null || pixels.length != 192 * 128 * 4) return TextureCache.createSolid(0xFF091719);
        night = new Pixmap(192, 128, Pixmap.Format.RGBA8888);
        night.getPixels().put(pixels).rewind();
        TextureCache.get(night);
        return night;
    }
}
