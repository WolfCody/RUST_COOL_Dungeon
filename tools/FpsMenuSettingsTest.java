// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.badlogic.gdx.Gdx;
import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.watabou.noosa.Group;
import com.badlogic.gdx.graphics.GL20;
import com.badlogic.gdx.graphics.g2d.BitmapFont;
import com.badlogic.gdx.graphics.g2d.freetype.FreeTypeFontGenerator;
import com.shatteredpixel.shatteredpixeldungeon.windows.WndSettings;
import com.watabou.glwrap.Texture;
import com.watabou.noosa.Game;
import com.watabou.noosa.RenderedText;
import com.watabou.utils.PlatformSupport;
import java.lang.reflect.Proxy;

import static com.shatteredpixel.shatteredpixeldungeon.scenes.FpsCampaignDialogueTest.*;

public final class FpsMenuSettingsTest {
    private static void dismissalKeepsScene(PixelScene menu) throws Exception {
        scene(menu);
        field(Game.class, "sceneClass").set(null, menu.getClass());
        menu.create();
        TitleScene.openSettings();
        WndSettings settings = members(menu).stream().filter(WndSettings.class::isInstance)
                .map(WndSettings.class::cast).findFirst().orElseThrow();
        Group console = (Group)members(settings).stream().filter(g -> g.getClass().getSimpleName().equals("WolfSettings"))
                .findFirst().orElseThrow();
        check(console.visible && console.active, "Operator panel must open first");
        Group about = (Group)members(console).stream().filter(g -> g.getClass().getSimpleName().equals("Row"))
                .reduce((left,right) -> right).orElseThrow();
        var click = about.getClass().getDeclaredMethod("onClick");
        click.setAccessible(true);
        click.invoke(about);
        var info = (com.shatteredpixel.shatteredpixeldungeon.ui.Window)members(menu).stream()
                .filter(g -> g.getClass().getSimpleName().equals("About")).findFirst().orElseThrow();
        info.onBackPressed();
        settings.onBackPressed();
        check(Game.scene() == menu && !Game.switchingScene() && !members(menu).contains(settings),
                "Closing front-menu settings must remove only the overlay");
        menu.destroy();
    }

    private static void atlasUploadInvalidatesCachedBinding() {
        GL20 previous = Gdx.gl20;
        int[] actual = {0};
        Gdx.gl20 = Gdx.gl = (GL20) Proxy.newProxyInstance(GL20.class.getClassLoader(),
                new Class<?>[] {GL20.class}, (proxy, method, args) -> {
                    if (method.getName().equals("glBindTexture")) actual[0] = (int) args[1];
                    return method.invoke(previous, args);
                });
        PlatformSupport platform = Game.platform;
        try {
            Game.platform = new PlatformSupport() {
                public void updateDisplaySize() {}
                public void updateSystemUI() {}
                public boolean connectedToUnmeteredNetwork() { return true; }
                public boolean supportsVibration() { return false; }
                public void setupFontGenerators(int pageSize, boolean systemFont) {}
                protected FreeTypeFontGenerator getGeneratorForString(String input) { return null; }
                public String[] splitforTextBlock(String text, boolean multiline) { return new String[] {text}; }
                public BitmapFont getFont(int size, String text, boolean flipped, boolean border) {
                    // LibGDX bypasses Noosa's cache during incremental glyph texture uploads.
                    Gdx.gl.glBindTexture(GL20.GL_TEXTURE_2D, 87);
                    return platform.getFont(size, text, flipped, border);
                }
            };
            Texture background = new Texture();
            background.id = 42;
            Texture.clear();
            background.bind();
            check(actual[0] == 42, "Initial background bind");
            new RenderedText("Settings", 8);
            check(actual[0] != 42, "Font path must simulate a foreign bind");
            background.bind();
            check(actual[0] == 42, "Background must not sample the glyph atlas");
        } finally {
            Game.platform = platform;
            Gdx.gl = Gdx.gl20 = previous;
            Texture.clear();
        }
    }

    public static void main(String[] args) throws Exception {
        boot(args[0]);
        for (int expected : new int[]{720,960,1280,480}) {
            check(SPDSettings.wolfWorldWidth()==expected, "3D resolution preset");
            check(SPDSettings.wolfWorldHeight(expected,2048,921)==Math.round(expected*921f/2048f),
                    "ultrawide aspect");
            SPDSettings.cycleWolfResolution();
        }
        dismissalKeepsScene(new TitleScene());
        dismissalKeepsScene(new WelcomeScene());
        atlasUploadInvalidatesCachedBinding();
        System.out.println("PASS menu Settings dismissal and post-atlas background texture binding");
    }
}
