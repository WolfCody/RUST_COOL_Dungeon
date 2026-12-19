// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.windows;

import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.shatteredpixel.shatteredpixeldungeon.messages.Messages;
import com.shatteredpixel.shatteredpixeldungeon.scenes.PixelScene;
import com.shatteredpixel.shatteredpixeldungeon.scenes.LabPhotoSize;
import com.shatteredpixel.shatteredpixeldungeon.ui.Button;
import com.shatteredpixel.shatteredpixeldungeon.ui.RenderedTextBlock;
import com.shatteredpixel.shatteredpixeldungeon.ui.Window;
import com.watabou.noosa.ColorBlock;
import com.watabou.noosa.Game;
import com.badlogic.gdx.Gdx;
import com.watabou.noosa.ui.Component;

/** The FPS console shares the HUD's mint, brass and dark glass palette. */
final class WolfSettings extends Component {
    private static final int MINT = 0x95F5D6, GOLD = 0xFFCE7E;
    private static final String ARTIST = "https://share.google/7pVshyd8mbwNUsBZP";
    private static String msg(String key) { return Messages.get(WolfSettings.class, key); }
    private static String toggle(boolean on) { return msg(on ? "on" : "off"); }

    private static RenderedTextBlock label(String text, int color) {
        RenderedTextBlock result = PixelScene.renderTextBlock(text, 7);
        result.hardlight(color);
        return result;
    }

    WolfSettings(int w, int h) {
        setSize(w, h);
        add(new ColorBlock(w, h, 0xFF081415));
        RenderedTextBlock title = label(msg("title"), MINT);
        title.setPos(5, 4);
        add(title);
        RenderedTextBlock tag = label("W / 03", GOLD);
        tag.setPos(w - tag.width() - 5, 4);
        add(tag);
        int columns = w >= 200 ? 2 : 1;
        int worldRows = SPDSettings.wolfDeveloperTools() ? 8 : 7;
        int rows = (worldRows + columns - 1) / columns;
        int stride = (h - 17) / (rows + 1);
        int span = (w - 6) / columns;
        String[] keys = {"world", "filter", "film", "look", "lean", "stats", "size", "alpha"};
        for (int i = 0, visible = 0; i < keys.length; i++) {
            final int slot = i;
            if (slot == 5 && !SPDSettings.wolfDeveloperTools()) continue;
            Row row = new Row(msg(keys[i]), () -> value(slot), () -> change(slot));
            row.setRect(4 + visible % columns * span, 15 + visible / columns * stride, span - 2, stride - 2);
            visible++;
            add(row);
        }
        Row about = new Row(msg("about"), () -> ">", () -> Game.scene().addToFront(new About()));
        about.setRect(4, 15 + rows * stride, w - 8, stride - 2);
        add(about);
    }

    private static String value(int index) {
        switch (index) {
            case 0:
                int w = Gdx.graphics.getWidth(), h = Gdx.graphics.getHeight();
                return SPDSettings.wolfWorldWidth() + "x"
                        + LabPhotoSize.height(SPDSettings.wolfWorldWidth(), Math.max(w,h), Math.min(w,h));
            case 1: return msg(SPDSettings.wolfSmooth() ? "smooth" : "sharp");
            case 2: return SPDSettings.wolfFilm() + "%";
            case 3: return SPDSettings.wolfLook() + "%";
            case 4: return toggle(SPDSettings.wolfTouchLean());
            case 5: return toggle(SPDSettings.wolfProfiler());
            case 6: return SPDSettings.wolfHudScale() + "%";
            default: return SPDSettings.wolfHudAlpha() + "%";
        }
    }

    private static void change(int index) {
        switch (index) {
            case 0: SPDSettings.cycleWolfResolution(); break;
            case 1: SPDSettings.wolfSmooth(!SPDSettings.wolfSmooth()); break;
            case 2: SPDSettings.wolfFilm((SPDSettings.wolfFilm()+50)%150); break;
            case 3: SPDSettings.wolfLook(SPDSettings.wolfLook() >= 150 ? 50 : SPDSettings.wolfLook()+25); break;
            case 4: SPDSettings.wolfTouchLean(!SPDSettings.wolfTouchLean()); break;
            case 5: SPDSettings.wolfProfiler(!SPDSettings.wolfProfiler()); break;
            case 6: SPDSettings.wolfHudScale(SPDSettings.wolfHudScale() >= 100 ? 75 : Math.min(100, SPDSettings.wolfHudScale()+5)); break;
            case 7: SPDSettings.wolfHudAlpha(SPDSettings.wolfHudAlpha() >= 100 ? 35 : Math.min(100, SPDSettings.wolfHudAlpha()+5)); break;
        }
    }

    private interface Value { String get(); }

    private static final class Row extends Button {
        final ColorBlock panel = new ColorBlock(1, 1, 0xFF142D2C);
        final ColorBlock edge = new ColorBlock(1, 1, 0xFF62B6A3);
        final RenderedTextBlock key, value;
        final Value getter;
        final Runnable action;

        Row(String name, Value getter, Runnable action) {
            this.getter = getter;
            this.action = action;
            add(panel);
            add(edge);
            add(key = label(name, 0xE1EAE4));
            add(value = label(getter.get(), GOLD));
        }

        @Override protected void layout() {
            super.layout();
            panel.x = edge.x = x;
            panel.y = edge.y = y;
            panel.size(width, height);
            edge.size(1, height);
            key.setPos(x+4, y+(height-key.height())/2);
            value.setPos(x+width-value.width()-4, y+(height-value.height())/2);
            PixelScene.align(key);
            PixelScene.align(value);
        }

        @Override protected void onPointerDown() { panel.hardlight(0x28544B); }
        @Override protected void onPointerUp() { panel.hardlight(0x142D2C); }
        @Override protected void onClick() {
            action.run();
            value.text(getter.get());
            layout();
        }
    }

    private static final class About extends Window {
        About() {
            super(200, 100);
            chrome.hardlight(0x547F79);
            RenderedTextBlock name = label("RUST COOL DUNGEON   /   " + Game.version, MINT);
            name.setPos(4, 4);
            RenderedTextBlock body = label(msg("intro") + "\n\n" + msg("music"), 0xECE7DA);
            body.maxWidth(width-8);
            body.setPos(4, name.bottom()+6);
            int y = (int)Math.ceil(body.bottom()+6);
            resize(width, y+24);
            add(new ColorBlock(width, height, 0xFF081415));
            add(name);
            add(body);
            Row artist = new Row("BaddySpring", () -> msg("link"), () -> Game.platform.openURI(ARTIST));
            artist.setRect(4, y, width-8, 20);
            add(artist);
        }
    }
}
