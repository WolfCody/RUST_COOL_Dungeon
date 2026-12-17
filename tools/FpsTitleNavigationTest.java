// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.badlogic.gdx.Gdx;
import com.badlogic.gdx.Net;
import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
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

    private static Point center(StyledButton button) {
        return Camera.main.cameraToScreen(button.left() + button.width() / 2f,
                button.top() + button.height() / 2f);
    }

    private static <T extends Window> T titleWindow(TitleScene title, Class<T> type) throws Exception {
        return members(title).stream().filter(type::isInstance).map(type::cast).findFirst().orElseThrow();
    }

    private static Map<String, StyledButton> buttons(WolfTitleMenu menu) throws Exception {
        Map<String, StyledButton> actions = new HashMap<>();
        for (Gizmo actor : members(menu)) {
            if (actor instanceof StyledButton) {
                StyledButton button = (StyledButton) actor;
                actions.put(button.text(), button);
            }
        }
        return actions;
    }

    public static void main(String[] args) throws Exception {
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
        check(actions.keySet().equals(java.util.Set.of(play, settings, "LAB", "GitHub")),
                "title must have exactly four actions (only one campaign entrance)");
        check(center(actions.get(play)).x < Game.width / 2, "3D play is not left-aligned");
        check(members(terminal).stream().filter(RenderedTextBlock.class::isInstance)
                .map(RenderedTextBlock.class::cast)
                .anyMatch(l -> l.text().equals(Messages.get(TitleScene.class, "wolf_description"))),
                "missing project description");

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
        } finally {
            Gdx.net = previousNet;
        }

        tap(center(actions.get(settings)));
        var prefs = titleWindow(title, WndSettings.class);
        tap(new Point(1, 1));
        check(!members(title).contains(prefs) && Game.scene() == title && !Game.switchingScene(),
                "settings window failed to dismiss in place");
        tap(center(actions.get(play)));
        check(Game.switchingScene() && field(Game.class, "sceneClass").get(null) == HeroSelectScene.class
                && field(RustFpsScene.class, "launchNewRunOnFirstFloor").getBoolean(null),
                "play must schedule the new 3D campaign, not 2D");
        title.destroy();
        System.out.println("PASS title touch navigation: LAB, GitHub, Settings, and the sole 3D campaign entry");
    }
}
