// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.ui.RenderedTextBlock;
import com.watabou.noosa.Camera;
import com.watabou.noosa.Game;
import com.watabou.utils.DeviceCompat;

/** Non-interactive in-game credit for the public alpha build. */
final class AlphaTestCredit {
    private static final String TEXT = "Альфа тест создал DzekiWolf";

    private AlphaTestCredit() {
    }

    static boolean visibleInBuild() {
        return Game.version != null && DeviceCompat.isDebug();
    }

    static RenderedTextBlock create(Camera camera, float left, float top, float width, float height) {
        // The system font supports Cyrillic; the game's bitmap HUD font does not.
        int pixelScale = Math.max(1, Math.round(PixelScene.defaultZoom * DeviceCompat.getRealPixelScaleX()));
        RenderedTextBlock label = new RenderedTextBlock(TEXT, 6 * pixelScale);
        label.zoom(1.0f / pixelScale);
        float fit = Math.min(1.0f, Math.min(width / Math.max(1.0f, label.width()),
                height / Math.max(1.0f, label.height())));
        if (fit < 1.0f) {
            label.zoom(fit / pixelScale);
        }
        label.hardlight(0xF1DEB6);
        label.camera = camera;
        label.setPos(PixelScene.align(camera, left + (width - label.width()) * 0.5f),
                PixelScene.align(camera, top + (height - label.height()) * 0.5f));
        return label;
    }
}
