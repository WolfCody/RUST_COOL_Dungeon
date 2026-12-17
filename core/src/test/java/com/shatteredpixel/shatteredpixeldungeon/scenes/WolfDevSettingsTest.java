// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.badlogic.gdx.Preferences;
import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.Hero;
import com.watabou.utils.GameSettings;

import java.lang.reflect.Method;
import java.lang.reflect.Proxy;
import java.util.HashMap;
import java.util.Map;

public final class WolfDevSettingsTest {
    private static void check(boolean ok, String why) {
        if (!ok) throw new AssertionError(why);
    }

    private static Preferences preferences(Map<String, Boolean> stored) {
        return (Preferences) Proxy.newProxyInstance(Preferences.class.getClassLoader(),
                new Class<?>[]{Preferences.class}, (proxy, method, args) -> {
                    switch (method.getName()) {
                        case "getBoolean":
                            return stored.getOrDefault((String) args[0], (Boolean) args[1]);
                        case "putBoolean":
                            stored.put((String) args[0], (Boolean) args[1]);
                            return proxy;
                        case "flush":
                            return null;
                        default:
                            throw new AssertionError(method.getName());
                    }
                });
    }

    private static void flag(RustFpsScene scene, String name, boolean value) throws Exception {
        var field = RustFpsScene.class.getDeclaredField(name);
        field.setAccessible(true);
        field.setBoolean(scene, value);
    }

    private static boolean available(Method gate, RustFpsScene scene) throws Exception {
        return (boolean) gate.invoke(scene);
    }

    public static void main(String[] args) throws Exception {
        Map<String, Boolean> stored = new HashMap<>();
        GameSettings.set(preferences(stored));
        check(SPDSettings.wolfLive() && SPDSettings.wolfProfiler() && !SPDSettings.wolfDevConsole(),
                "fresh LAB defaults must enable live gameplay and profiling, not DEV");
        check(!SPDSettings.wolfTouchLean(), "fresh LAB must hide touch lean");
        SPDSettings.wolfTouchLean(true);
        SPDSettings.wolfLive(false);
        SPDSettings.wolfProfiler(false);
        GameSettings.set(preferences(stored));
        check(!SPDSettings.wolfLive() && !SPDSettings.wolfProfiler(),
                "new defaults overrode a player's saved opt-outs");
        check(SPDSettings.wolfTouchLean(), "LAB lean opt-in did not persist");
        SPDSettings.wolfTouchLean(false);
        check(!SPDSettings.wolfTouchLean(), "LAB lean opt-out did not persist");
        SPDSettings.wolfLive(true);
        Method gate = RustFpsScene.class.getDeclaredMethod("devAvailable");
        gate.setAccessible(true);
        RustFpsScene scene = new RustFpsScene();
        Dungeon.hero = new Hero();
        flag(scene, "live", true);
        check(!available(gate, scene), "fresh settings must hide DEV");

        SPDSettings.wolfProfiler(true);
        check(SPDSettings.wolfProfiler() && !available(gate, scene), "old profiler preference enabled DEV");
        SPDSettings.wolfDevConsole(true);
        SPDSettings.wolfProfiler(false);
        GameSettings.set(preferences(stored));
        check(available(gate, scene) && !SPDSettings.wolfProfiler(), "DEV did not persist independently");

        flag(scene, "redMoon", true);
        check(!available(gate, scene), "DEV leaked into the Red Moon test scene");
        flag(scene, "redMoon", false);
        flag(scene, "live", false);
        check(!available(gate, scene), "DEV leaked out of the live 3D campaign");
        flag(scene, "live", true);

        SPDSettings.wolfProfiler(true);
        SPDSettings.wolfDevConsole(false);
        check(!available(gate, scene) && SPDSettings.wolfProfiler(), "turning DEV off changed FPS profiling");
        System.out.println("PASS independent persisted LAB toggles and 3D DEV availability");
    }
}
