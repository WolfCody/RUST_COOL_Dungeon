// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.badlogic.gdx.Gdx;
import com.badlogic.gdx.Graphics;
import com.badlogic.gdx.Input;
import com.badlogic.gdx.InputAdapter;
import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.HeroClass;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;

import java.lang.reflect.Field;
import java.lang.reflect.Proxy;
import java.util.Arrays;

public final class FpsSpectatorFlightTest {
    private static final int W = 1920, H = 1080;

    private static void check(boolean condition, String message) {
        if (!condition) throw new AssertionError(message);
    }

    private static Field field(String name) throws Exception {
        Field f = RustFpsScene.class.getDeclaredField(name);
        f.setAccessible(true);
        return f;
    }

    private static int x(FpsHudLayout.Rect rect) { return Math.round((rect.left + rect.width / 2f) * W); }
    private static int y(FpsHudLayout.Rect rect) { return Math.round((rect.top + rect.height / 2f) * H); }

    private static void click(InputAdapter input, FpsHudLayout.Rect rect, int pointer) {
        check(input.touchDown(x(rect), y(rect), pointer, 0), "spectator click escaped");
        input.touchUp(x(rect), y(rect), pointer, 0);
    }

    public static void main(String[] args) throws Exception {
        FpsCatalystPickupTest.initialize(args[0]);
        Gdx.graphics = (Graphics)Proxy.newProxyInstance(Graphics.class.getClassLoader(),
                new Class<?>[]{Graphics.class}, (self, method, params) -> switch (method.getName()) {
                    case "getWidth" -> W;
                    case "getHeight" -> H;
                    default -> throw new AssertionError("Unexpected graphics call: " + method.getName());
                });
        Gdx.input = (Input)Proxy.newProxyInstance(Input.class.getClassLoader(), new Class<?>[]{Input.class},
                (self, method, params) -> {
                    if (method.getName().equals("isKeyPressed")) return false;
                    throw new AssertionError("Unexpected input call: " + method.getName());
                });

        SPDSettings.wolfLive(true);
        SPDSettings.wolfDevConsole(true);
        Dungeon.hero.heroClass = HeroClass.WOLF_OPERATOR;
        var scene = new RustFpsScene();
        var ctor = Class.forName(RustFpsScene.class.getName() + "$FpsTouchInput")
                .getDeclaredConstructor(RustFpsScene.class);
        ctor.setAccessible(true);
        InputAdapter input = (InputAdapter)ctor.newInstance(scene);
        field("touchInput").set(scene, input);
        field("live").setBoolean(scene, true);
        field("hasValidFpsFrame").setBoolean(scene, true);
        var snapshot = FpsLevelSnapshot.captureCurrentFloor();
        field("activeLevelSnapshot").set(scene, snapshot);
        try (var bridge = new RustFpsBridge(snapshot, false, true)) {
            field("bridge").set(scene, bridge);
            bridge.step(.05f, 0f, 0f, 0f, 0f, 0f, false, false, false,
                    false, false, 5, 1f, new float[0]);
            var open = RustFpsScene.class.getDeclaredMethod("openDzekInspection");
            open.setAccessible(true);
            open.invoke(scene);
            var fly = input.getClass().getDeclaredMethod("flyInspector", float.class);
            fly.setAccessible(true);
            check(bridge.dzekInspectorFrame() != null
                    && bridge.dzekInspectorFrame()[RustFpsBridge.DZEK_INSPECTOR_FLIGHT] == 1f,
                    "DEV spectator did not open with flight controls: DEV=" + SPDSettings.wolfDevConsole()
                            + ", avatar=" + bridge.usesBlackWolfDzek()
                            + ", grounded=" + bridge.state()[RustFpsBridge.PLAYER_GROUNDED]
                            + ", chasm=" + bridge.state()[RustFpsBridge.CHASM_DARKNESS]
                            + ", feedback=" + field("devFeedback").get(scene));
            float[] start = bridge.dzekInspectorFrame().clone();
            float[] gameplay = bridge.state().clone();
            int sx = x(FpsHudLayout.DZEK_STICK), sy = y(FpsHudLayout.DZEK_STICK);
            int ux = x(FpsHudLayout.DZEK_UP), uy = y(FpsHudLayout.DZEK_UP);
            check(input.touchDown(sx, sy, 0, 0), "move pointer not captured");
            check(input.touchDown(ux, uy, 1, 0), "up pointer not captured");
            check(input.touchDown(W / 2, H / 2, 2, 0), "look pointer not captured");
            input.touchDragged(sx + 90, sy - 100, 0);
            input.touchDragged(W / 2 + 95, H / 2 - 110, 2);
            fly.invoke(input, .05f);
            float[] moved = bridge.dzekInspectorFrame().clone();
            check(!Arrays.equals(Arrays.copyOf(start, 2), Arrays.copyOf(moved, 2))
                            && moved[2] > start[2] && moved[3] != start[3] && moved[4] != start[4],
                    "simultaneous move, rise and look did not reach the real camera");
            check(Arrays.equals(Arrays.copyOfRange(start, 5, 21), Arrays.copyOfRange(moved, 5, 21))
                            && Arrays.equals(gameplay, bridge.state()), "spectator changed avatar or gameplay");
            input.touchCancelled(sx, sy, 0, 0);
            input.touchUp(ux, uy, 1, 0);
            input.touchUp(W / 2, H / 2, 2, 0);
            fly.invoke(input, .05f);
            check(Arrays.equals(moved, bridge.dzekInspectorFrame()), "released controls kept moving");
            click(input, FpsHudLayout.DZEK_FOCUS, 0);
            check(Arrays.equals(start, bridge.dzekInspectorFrame()), "recenter did not recover the starting view");
            click(input, FpsHudLayout.DZEK_MODE, 0);
            check(bridge.dzekInspectorFrame()[RustFpsBridge.DZEK_INSPECTOR_FLIGHT] == 0f, "could not go to orbit");
            click(input, FpsHudLayout.DZEK_MODE, 0);
            check(bridge.dzekInspectorFrame()[RustFpsBridge.DZEK_INSPECTOR_FLIGHT] == 1f, "could not return to flight");
            click(input, FpsHudLayout.DZEK_BACK, 0);
            check(bridge.dzekInspectorFrame() == null && Arrays.equals(gameplay, bridge.state()),
                    "closing spectator changed the paused gameplay frame");
        }
        var hashes = new java.util.HashSet<Integer>();
        var icons = new java.util.HashSet<Integer>();
        for (HeroClass hero : HeroClass.values()) {
            try (var bridge = new RustFpsBridge(snapshot, false, hero == HeroClass.WOLF_OPERATOR)) {
                bridge.bindOperator(hero.operatorId, null);
                bridge.step(.05f, 0f, 0f, 0f, 0f, 0f, false, false, false,
                        false, false, 5, 1f, new float[0]);
                float[] icon = new float[4096];
                int count = bridge.operatorHealthMesh(icon);
                check(count>0 && count%7==0 && icons.add(Arrays.hashCode(icon)), "HUD icon " + hero);
                check(bridge.dzekInspect(0, 0, 0), "orbit unavailable for " + hero);
                float[] mesh = bridge.dzekBodyVertices();
                check(mesh != null && mesh.length > 0 && mesh.length <= 8192 * 36 &&
                        mesh.length % 36 == 0 && hashes.add(Arrays.hashCode(mesh)), "body " + hero);
                check(bridge.dzekInspect(-1, 0, 0) && bridge.dzekBodyVertices() == null, "close " + hero);
            }
        }
        System.out.println("PASS DEV spectator three-finger flight, touch release, recenter and mode switching");
    }
}
