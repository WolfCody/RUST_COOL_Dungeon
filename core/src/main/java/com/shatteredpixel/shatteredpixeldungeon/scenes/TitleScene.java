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
import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.shatteredpixel.shatteredpixeldungeon.ShatteredPixelDungeon;
import com.shatteredpixel.shatteredpixeldungeon.windows.WndSettings;
import com.shatteredpixel.shatteredpixeldungeon.windows.WndWolfLab;
import com.shatteredpixel.shatteredpixeldungeon.windows.WndVictoryCongrats;
import com.watabou.noosa.Game;
import com.watabou.noosa.audio.Music;
import com.watabou.utils.RectF;
import com.watabou.utils.PlatformSupport;

public class TitleScene extends PixelScene {
    private WolfTitleMenu terminal;
    static final String PROJECT_URL = "https://github.com/WolfCody/RUST_COOL_Dungeon";

    static final String YOUTUBE_URL = "https://youtube.com/@dzekiwolf";

    @Override public void create() {
        super.create();
        Music.INSTANCE.playTracks(new String[]{Assets.Music.THEME_1, Assets.Music.THEME_2},
                new float[]{1, 1}, false);
        uiCamera.visible = false;
        RectF safe = Game.platform.getSafeInsets(PlatformSupport.INSET_ALL).scale(1f / defaultZoom);
        terminal = WolfTitleMenu.create(safe);
        add(terminal);
        Dungeon.daily = Dungeon.dailyReplay = false;
        Badges.loadGlobal();
        if (Badges.isUnlocked(Badges.Badge.VICTORY) && !SPDSettings.victoryNagged()) {
            SPDSettings.victoryNagged(true);
            add(new WndVictoryCongrats());
        }
        fadeIn();
    }

    static void openSettings() {
        WndSettings.last_index = 6;
        ShatteredPixelDungeon.scene().addToFront(new WndSettings());
    }

    static void openLab() {
        ShatteredPixelDungeon.scene().addToFront(new WndWolfLab());
    }

    static void openProject() {
        Game.platform.openURI(PROJECT_URL);
    }

    static void openYouTube() {
        Game.platform.openURI(YOUTUBE_URL);
    }

    @Override protected void onBackPressed() {
        if (terminal == null || !terminal.closePreview()) Game.instance.finish();
    }
}
