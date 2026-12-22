// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.badlogic.gdx.Gdx;
import com.badlogic.gdx.Net;
import com.badlogic.gdx.graphics.GL20;
import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;
import com.watabou.utils.GameSettings;
import com.shatteredpixel.shatteredpixeldungeon.messages.Messages;
import com.shatteredpixel.shatteredpixeldungeon.ui.RenderedTextBlock;
import com.shatteredpixel.shatteredpixeldungeon.ui.StyledButton;
import com.shatteredpixel.shatteredpixeldungeon.ui.Window;
import com.shatteredpixel.shatteredpixeldungeon.windows.WndSettings;
import com.shatteredpixel.shatteredpixeldungeon.windows.WndWolfLab;
import com.watabou.input.PointerEvent;
import com.watabou.noosa.Camera;
import com.watabou.noosa.Game;
import com.watabou.noosa.Gizmo;
import com.watabou.noosa.Group;
import com.watabou.gltextures.SmartTexture;
import com.watabou.glwrap.Texture;
import com.watabou.utils.Point;

import java.lang.reflect.Proxy;
import java.util.HashMap;
import java.util.Map;

import static com.shatteredpixel.shatteredpixeldungeon.scenes.FpsCampaignDialogueTest.*;

public final class FpsTitleNavigationTest {
    private static void tap(Point p) {
        PointerEvent.addPointerEvent(new PointerEvent(p.x, p.y, 1, PointerEvent.Type.DOWN));
        PointerEvent.processPointerEvents();
        PointerEvent.addPointerEvent(new PointerEvent(p.x, p.y, 1, PointerEvent.Type.UP));
        PointerEvent.processPointerEvents();
    }

    private static void hold(WolfTitleMenu menu, Point p) {
        PointerEvent.addPointerEvent(new PointerEvent(p.x, p.y, 1, PointerEvent.Type.DOWN));
        PointerEvent.processPointerEvents();
        float elapsed = Game.elapsed;
        Game.elapsed = .15f;
        for (int i = 0; i < 4; i++) menu.update();
        Game.elapsed = elapsed;
        PointerEvent.addPointerEvent(new PointerEvent(p.x, p.y, 1, PointerEvent.Type.UP));
        PointerEvent.processPointerEvents();
    }

    private static byte[] pixels(SmartTexture texture) {
        var buffer = texture.pixelMap().getPixels().duplicate();
        buffer.clear();
        byte[] copy = new byte[buffer.remaining()];
        buffer.get(copy);
        return copy;
    }

    private static Point center(StyledButton button) {
        return Camera.main.cameraToScreen(button.left() + button.width() / 2f,
                button.top() + button.height() / 2f);
    }

    private static <T extends Window> T titleWindow(TitleScene title, Class<T> type) throws Exception {
        return members(title).stream().filter(type::isInstance).map(type::cast).findFirst().orElseThrow();
    }

    private static Map<String, StyledButton> buttons(Group menu) throws Exception {
        Map<String, StyledButton> actions = new HashMap<>();
        for (Gizmo actor : members(menu)) {
            if (actor instanceof StyledButton) {
                StyledButton button = (StyledButton) actor;
                actions.put(button.text(), button);
            } else if (actor instanceof Group) {
                actions.putAll(buttons((Group) actor));
            }
        }
        return actions;
    }

    private static void checkAnimatedPreview(TitleScene title, WolfTitleMenu terminal,
            Map<String, StyledButton> actions, String play) throws Exception {
        SmartTexture corridor = (SmartTexture) field(WolfTitleMenu.class, "texture").get(terminal);
        check(corridor != null, "native corridor not loaded");
        var gl = Gdx.gl;
        int[] bound = {0}, uploads = {0};
        Gdx.gl = Gdx.gl20 = (GL20) Proxy.newProxyInstance(GL20.class.getClassLoader(), new Class<?>[]{GL20.class},
                (proxy, method, values) -> {
                    if (method.getName().equals("glBindTexture")) bound[0] = (int) values[1];
                    if (method.getName().equals("glTexSubImage2D")) {
                        check(bound[0] == corridor.id, "animation uploaded to the wrong texture");
                        uploads[0]++;
                    }
                    return method.invoke(gl, values);
                });
        float elapsed = Game.elapsed;
        try {
            byte[] initial = pixels(corridor);
            Game.elapsed = .016f;
            terminal.update();
            check(uploads[0] == 0, "sub-frame update must not upload");
            corridor.bind();
            Gdx.gl.glBindTexture(GL20.GL_TEXTURE_2D, corridor.id + 1);
            Game.elapsed = .1f;
            terminal.update();
            check(uploads[0] == 1 && !java.util.Arrays.equals(initial,
                    pixels(corridor)), "corridor is frozen");

            String view = Messages.get(TitleScene.class, "wolf_view"), menu = Messages.get(TitleScene.class, "wolf_menu");
            StyledButton toggle = actions.get(view);
            tap(center(toggle));
            Group controls = (Group) field(WolfTitleMenu.class, "controls").get(terminal);
            check(!controls.visible && toggle.text().equals(menu), "background-only mode did not hide the menu");
            check(actions.values().stream().noneMatch(b -> b != toggle && b.active),
                    "invisible menu actions are still active");
            tap(center(actions.get(play)));
            tap(center(actions.get("LAB")));
            check(!Game.switchingScene() && members(title).stream().noneMatch(WndWolfLab.class::isInstance),
                    "hidden menu accepted a tap");
            terminal.update();
            terminal.update();
            check(uploads[0] == 3, "animation stopped in background-only mode");
            tap(center(toggle));
            check(controls.visible && toggle.text().equals(view)
                    && actions.values().stream().allMatch(b -> b.active), "menu did not return");
            Game.elapsed = 0f;
            terminal.update();
            check(uploads[0] == 4, "returning to the menu did not repaint its panels");
            tap(center(toggle));
            title.onBackPressed();
            check(controls.visible && toggle.text().equals(view), "Android Back must close the preview");
        } finally {
            Texture.clear();
            Gdx.gl = Gdx.gl20 = gl;
            Game.elapsed = elapsed;
        }
    }

    private static boolean hasLabel(Group group, String text) throws Exception {
        for (Gizmo actor : members(group)) {
            if (actor instanceof RenderedTextBlock && ((RenderedTextBlock) actor).text().equals(text)) return true;
            if (actor instanceof Group && hasLabel((Group) actor, text)) return true;
        }
        return false;
    }

    private static void checkPublicProfile(String dir) throws Exception {
        boot(dir, true);
        check(!com.watabou.utils.DeviceCompat.isDebug(), "public package inherited INDEV behavior");
        // Seed actual old preferences, bypassing the now-disabled setters.
        GameSettings.put("wolf_live", false);
        GameSettings.put("wolf_profiler", true);
        GameSettings.put("wolf_dev_console", true);
        RustFpsBridge.profileFrames = true;
        check(SPDSettings.wolfLive() && !SPDSettings.wolfProfiler() && !SPDSettings.wolfDevConsole(),
                "legacy debug/live preferences overrode public profile");
        SPDSettings.wolfLive(false);
        SPDSettings.wolfProfiler(true);
        SPDSettings.wolfDevConsole(true);
        check(SPDSettings.wolfLive() && !SPDSettings.wolfProfiler() && !SPDSettings.wolfDevConsole(),
                "debug setters overrode public profile");

        TitleScene title = new TitleScene();
        scene(title);
        field(Game.class, "sceneClass").set(null, TitleScene.class);
        title.create();
        WolfTitleMenu menu = members(title).stream().filter(WolfTitleMenu.class::isInstance)
                .map(WolfTitleMenu.class::cast).findFirst().orElseThrow();
        String play = Messages.get(TitleScene.class, "wolf_fps");
        check(buttons(menu).keySet().equals(java.util.Set.of(play)), "unexpanded public title changed");
        hold(menu, center(buttons(menu).get(play)));
        var actions = buttons(menu);
        String settings = Messages.get(TitleScene.class, "settings");
        String badges = Messages.get(TitleScene.class, "wolf_badges");
        check(actions.keySet().equals(java.util.Set.of(play, badges, settings, "GitHub", "YouTube",
                Messages.get(TitleScene.class, "wolf_view"))), "public title changed or leaked LAB");
        float[] painted = (float[]) field(WolfTitleMenu.class, "packet").get(menu);
        check(painted[7 * 4 + 2] == 0f && painted[7 * 4 + 3] == 0f, "Rust still paints the LAB tile");
        var view = actions.get(Messages.get(TitleScene.class, "wolf_view"));
        tap(center(view));
        tap(center(view)); // No null hit region when restoring without LAB.
        TitleScene.openLab();
        RustFpsScene.enterRedMoonFromLab();
        check(!Game.switchingScene() && members(title).stream().noneMatch(WndWolfLab.class::isInstance),
                "direct caller bypassed public LAB gate");
        tap(center(actions.get(settings)));
        WndSettings prefs = titleWindow(title, WndSettings.class);
        Class<?> console = Class.forName("com.shatteredpixel.shatteredpixeldungeon.windows.WolfSettings");
        check(!hasLabel(prefs, Messages.get(console, "stats")), "Settings exposed performance metrics");
        check(hasLabel(prefs, Messages.get(console, "world")), "ordinary 3D settings vanished");
        prefs.hide();
        tap(center(actions.get(badges)));
        check(Game.switchingScene() && field(Game.class, "sceneClass").get(null) == JournalScene.class
                && field(JournalScene.class, "lastIDX").getInt(null) == 0, "public achievement archive route");
        field(Game.class, "requestedReset").setBoolean(game(), false);
        field(Game.class, "sceneClass").set(null, TitleScene.class);
        title.onBackPressed();
        tap(center(actions.get(play)));
        check(Game.switchingScene() && field(Game.class, "sceneClass").get(null) == HeroSelectScene.class
                && field(RustFpsScene.class, "launchNewRunOnFirstFloor").getBoolean(null),
                "public title stopped entering the 3D campaign");
        title.destroy();

        try (RustFpsBridge arena = new RustFpsBridge(null, true)) {
            throw new AssertionError("public bridge instantiated a standalone Red Moon arena");
        } catch (IllegalStateException expected) { }
        com.shatteredpixel.shatteredpixeldungeon.GamesInProgress.selectedClass =
                com.shatteredpixel.shatteredpixeldungeon.actors.hero.HeroClass.ROGUE;
        initFloor(26, 24751);
        FpsLevelSnapshot floor = FpsLevelSnapshot.captureCurrentFloor();
        try (RustFpsBridge bridge = new RustFpsBridge(floor)) {
            check(bridge.renderStats() == null && bridge.profileLine() == null,
                    "public bridge allocated FPS profiling despite stale prefs and log flag");
            check(bridge.moonBossFrame() != null, "public build lost the campaign Red Moon encounter");
            check(!bridge.devPreview(true, 0, 0) && !bridge.dzekInspect(0, 0f, 0f),
                    "public bridge executed a debug command");
            bridge.step(1f / 60f, 0f, 0f, 0f, 0f, 0f, false, false, false, false, false, 5, 1f, new float[0]);
            check(bridge.state()[RustFpsBridge.FIXED_STEPS] > 0f, "native 3D campaign did not advance");
        }
        System.out.println("PASS public title, preferences, Lab gates, no FPS profiling and campaign Red Moon JNI");
    }

    public static void main(String[] args) throws Exception {
        if (args.length == 2 && args[1].equals("--public-alpha")) {
            checkPublicProfile(args[0]);
            return;
        }
        boot(args[0]);
        check(SPDSettings.wolfLive() && SPDSettings.wolfProfiler() && !SPDSettings.wolfDevConsole(),
                "first-install LAB settings");
        Game.version = "4.0.3-INDEV";
        TitleScene title = new TitleScene();
        scene(title);
        field(Game.class, "sceneClass").set(null, TitleScene.class);
        title.create();
        var terminal = members(title).stream().filter(WolfTitleMenu.class::isInstance)
                .map(WolfTitleMenu.class::cast).findFirst().orElseThrow();
        var actions = buttons(terminal);
        String play = Messages.get(TitleScene.class, "wolf_fps");
        String settings = Messages.get(TitleScene.class, "settings");
        check(actions.keySet().equals(java.util.Set.of(play)), "main menu should only contain 3D");
        SmartTexture corridor = (SmartTexture) field(WolfTitleMenu.class, "texture").get(terminal);
        check(corridor != null && field(WolfTitleMenu.class, "fallbackPixels").get(terminal) == null,
                "not using direct Pixmap");
        byte[] initial = pixels(corridor);
        float elapsed = Game.elapsed;
        Game.elapsed = .2f;
        for (int i = 0; i < 10; i++) terminal.update();
        Game.elapsed = elapsed;
        check(java.util.Arrays.equals(initial, pixels(corridor)), "idle menu started animating");
        hold(terminal, center(actions.get(play)));
        check(!Game.switchingScene(), "long press accidentally entered campaign");
        actions = buttons(terminal);
        String badges = Messages.get(TitleScene.class, "wolf_badges");
        check(actions.keySet().equals(java.util.Set.of(play, badges, settings, "LAB", "GitHub", "YouTube",
                Messages.get(TitleScene.class, "wolf_view"))), "expected one campaign entrance and menu utilities");
        check(center(actions.get(play)).x < Game.width / 2, "3D play is not left-aligned");
        check(members((Group) field(WolfTitleMenu.class, "controls").get(terminal)).stream().filter(RenderedTextBlock.class::isInstance)
                .map(RenderedTextBlock.class::cast)
                .anyMatch(l -> l.text().equals(Messages.get(TitleScene.class, "wolf_description"))),
                "missing project description");

        checkAnimatedPreview(title, terminal, actions, play);
        tap(center(actions.get("LAB")));
        var lab = titleWindow(title, WndWolfLab.class);
        check(Game.scene() == title && !Game.switchingScene(), "LAB entered campaign");
        lab.hide();

        String[] opened = {null};
        var previousNet = Gdx.net;
        try {
            Gdx.net = (Net) Proxy.newProxyInstance(Net.class.getClassLoader(), new Class<?>[]{Net.class},
                    (proxy, method, values) -> {
                        if (!method.getName().equals("openURI")) throw new AssertionError(method);
                        opened[0] = (String) values[0];
                        return true;
                    });
            tap(center(actions.get("GitHub")));
            check(TitleScene.PROJECT_URL.equals(opened[0]), "wrong GitHub target");
            tap(center(actions.get("YouTube")));
            check("https://youtube.com/@dzekiwolf".equals(opened[0]), "wrong YouTube target");
            var view = actions.get(Messages.get(TitleScene.class, "wolf_view"));
            tap(center(view));
            opened[0] = null;
            tap(center(actions.get("YouTube")));
            check(opened[0] == null, "hidden YouTube badge opened a URL");
            tap(center(view));
        } finally {
            Gdx.net = previousNet;
        }

        tap(center(actions.get(settings)));
        var prefs = titleWindow(title, WndSettings.class);
        tap(new Point(1, 1));
        check(!members(title).contains(prefs) && Game.scene() == title && !Game.switchingScene(),
                "settings window failed to dismiss in place");
        tap(center(actions.get(badges)));
        check(Game.switchingScene() && field(Game.class, "sceneClass").get(null) == JournalScene.class
                && field(JournalScene.class, "lastIDX").getInt(null) == 0, "achievement archive route");
        field(Game.class, "requestedReset").setBoolean(game(), false);
        field(Game.class, "sceneClass").set(null, TitleScene.class);
        title.onBackPressed();
        for (var entry : actions.entrySet()) {
            if (!entry.getKey().equals(play)) {
                check(!entry.getValue().visible && !entry.getValue().active, "collapsed tool still active");
            }
        }
        tap(center(actions.get("LAB")));
        check(members(title).stream().noneMatch(WndWolfLab.class::isInstance), "hidden LAB is clickable");
        tap(center(actions.get(play)));
        check(Game.switchingScene() && field(Game.class, "sceneClass").get(null) == HeroSelectScene.class
                && field(RustFpsScene.class, "launchNewRunOnFirstFloor").getBoolean(null),
                "play must schedule the new 3D campaign, not 2D");
        title.destroy();
        System.out.println("PASS animated title and background-only view; LAB, achievements, GitHub, YouTube, Settings, and sole 3D campaign entry");
    }
}
