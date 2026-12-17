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

package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.Assets;
import com.shatteredpixel.shatteredpixeldungeon.Badges;
import com.shatteredpixel.shatteredpixeldungeon.Chrome;
import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.shatteredpixel.shatteredpixeldungeon.ShatteredPixelDungeon;
import com.shatteredpixel.shatteredpixeldungeon.messages.Languages;
import com.shatteredpixel.shatteredpixeldungeon.messages.Messages;
import com.shatteredpixel.shatteredpixeldungeon.ui.RenderedTextBlock;
import com.shatteredpixel.shatteredpixeldungeon.ui.StyledButton;
import com.shatteredpixel.shatteredpixeldungeon.windows.WndSettings;
import com.shatteredpixel.shatteredpixeldungeon.windows.WndVictoryCongrats;
import com.watabou.noosa.Camera;
import com.watabou.noosa.ColorBlock;
import com.watabou.noosa.Game;
import com.watabou.noosa.audio.Music;
import com.watabou.utils.RectF;
import com.watabou.utils.PlatformSupport;

public class TitleScene extends PixelScene {
    static final String PROJECT_URL = "https://github.com/WolfCody/RUST_COOL_Dungeon";

    @Override public void create() {
        super.create();
        Music.INSTANCE.playTracks(new String[]{Assets.Music.THEME_1, Assets.Music.THEME_2},
                new float[]{1, 1}, false);
        uiCamera.visible = false;
        RectF safe = Game.platform.getSafeInsets(PlatformSupport.INSET_ALL).scale(1f / defaultZoom);
        WolfTitleMenu terminal = WolfTitleMenu.create(safe);
        if (terminal != null) add(terminal);
        else addSingleEntryFallback(this, safe, null, RustFpsScene::startNewRunFromTitle);
        Dungeon.daily = Dungeon.dailyReplay = false;
        Badges.loadGlobal();
        if (Badges.isUnlocked(Badges.Badge.VICTORY) && !SPDSettings.victoryNagged()) {
            SPDSettings.victoryNagged(true);
            add(new WndVictoryCongrats());
        }
        fadeIn();
    }

    // The fallback has the same single entry, even when native is unavailable.
    static void addSingleEntryFallback(PixelScene scene, RectF safe, String message, Runnable enter) {
        int w = Camera.main.width, h = Camera.main.height;
        scene.add(new ColorBlock(w, h, 0xFF101719));
        float left = safe.left, top = safe.top;
        float sw = Math.max(1f, w - left - safe.right), sh = Math.max(1f, h - top - safe.bottom);
        RenderedTextBlock title = renderTextBlock("RUST COOL DUNGEON", 12);
        title.setPos(left + (sw - title.width()) / 2f, top + sh * .08f);
        scene.add(title);
        if (message != null) {
            RenderedTextBlock body = renderTextBlock(6);
            body.text(message, Math.max(1, (int)(sw * .85f)));
            body.setPos(left + (sw - body.width()) / 2f, top + sh * .25f);
            scene.add(body);
        }
        StyledButton button = new StyledButton(Chrome.Type.GREY_BUTTON_TR,
                Messages.get(TitleScene.class, "wolf_fps")) {
            @Override protected void onClick() { enter.run(); }
            @Override protected boolean onLongClick() { openSettings(); return true; }
        };
        button.setRect(left + sw * .075f, top + sh * .79f, sw * .85f, sh * .14f);
        scene.add(button);
    }

    static void openSettings() {
        if (Messages.lang().status() == Languages.Status.X_UNFINISH) WndSettings.last_index = 5;
        ShatteredPixelDungeon.scene().add(new WndSettings());
    }

    @Override protected void onBackPressed() {
        Game.instance.finish();
    }
}
