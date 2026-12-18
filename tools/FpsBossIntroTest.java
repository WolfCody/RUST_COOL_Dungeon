// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.Hero;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Goo;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.YogDzewa;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.shatteredpixel.shatteredpixeldungeon.levels.CavesBossLevel;
import com.shatteredpixel.shatteredpixeldungeon.levels.CityBossLevel;
import com.shatteredpixel.shatteredpixeldungeon.levels.Level;
import com.shatteredpixel.shatteredpixeldungeon.levels.PrisonBossLevel;
import com.shatteredpixel.shatteredpixeldungeon.ui.BossHealthBar;
import com.shatteredpixel.shatteredpixeldungeon.ui.RenderedTextBlock;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;
import com.badlogic.gdx.Input;
import com.badlogic.gdx.InputProcessor;
import com.watabou.input.KeyEvent;
import com.watabou.noosa.Camera;

import static com.shatteredpixel.shatteredpixeldungeon.scenes.FpsCampaignDialogueTest.*;

public final class FpsBossIntroTest {
    private static final long START = 872_000_000L;

    private static void boss(int depth, boolean wolfLive, int dismissMode) throws Exception {
        field(BossHealthBar.class, "boss").set(null, null);
        SPDSettings.wolfLive(wolfLive);
        initFloor(depth, 131621);
        Level floor = Dungeon.level;
        var snapshot = FpsLevelSnapshot.captureCurrentFloor();
        RustFpsScene fps = new RustFpsScene();
        scene(fps);
        field(RustFpsScene.class, "activeCampaignScene").set(null, fps);
        field(RustFpsScene.class, "activeLevelSnapshot").set(fps, snapshot);
        try (RustFpsBridge bridge = new RustFpsBridge(snapshot)) {
            field(RustFpsScene.class, "bridge").set(fps, bridge);
            check(FpsBossIntro.create(bridge, floor, true) == null, "Red Moon requested an intro");
            check(bridge.bossIntro(8, false, 0L, new float[20]) == -1, "unknown boss ID accepted");

            FpsBossIntro intro = FpsBossIntro.create(bridge, floor, false);
            check(!floor.locked && intro != null && !intro.visible, "fresh boss not armed " + depth);
            field(RustFpsScene.class, "bossIntro").set(fps, intro);
            var inputType = Class.forName(RustFpsScene.class.getName() + "$FpsTouchInput");
            var ctor = inputType.getDeclaredConstructor(RustFpsScene.class);
            ctor.setAccessible(true);
            InputProcessor inputs = (InputProcessor)ctor.newInstance(fps);
            check(!inputs.keyDown(Input.Keys.A), "ordinary key was consumed");
            intro.present(floor, START - 1);
            check(!intro.visible, "intro before encounter " + depth);

            var entry = method(RustFpsScene.class, "applyCampaignCellEntry", Level.class, Hero.class, int.class);
            switch (depth) {
                case 5:
                    mob(Goo.class).notice();
                    break;
                case 10:
                    ((PrisonBossLevel)floor).progress();
                    break;
                case 15:
                    entry.invoke(fps, floor, Dungeon.hero, CavesBossLevel.pylonPositions[0] + floor.width());
                    break;
                case 20:
                    int door = field(CityBossLevel.class, "bottomDoor").getInt(null);
                    entry.invoke(fps, floor, Dungeon.hero, door - floor.width());
                    break;
                case 25:
                    for (int cell = 0; cell < floor.length(); cell++) {
                        if (floor.passable[cell] && floor.distance(cell, floor.entrance()) == 2) {
                            entry.invoke(fps, floor, Dungeon.hero, cell);
                            break;
                        }
                    }
                    check(floor.locked && mob(YogDzewa.class) != null, "Halls did not seal");
                    intro.present(floor, START - 1);
                    check(!intro.visible, "dormant Yog already showed intro");
                    mob(YogDzewa.class).notice();
                    break;
                default:
                    throw new AssertionError("bad fixture");
            }

            check(floor.locked, "original trigger did not start encounter " + depth);
            intro.present(floor, START);
            check(intro.visible, "intro missing at activation " + depth);
            RenderedTextBlock title = (RenderedTextBlock)field(FpsBossIntro.class, "title").get(intro);
            check(!title.text().contains("NO TEXT") && title.width() > 0
                    && title.width() < Camera.main.width * .47f, "boss title missing or clipped " + depth);
            if (dismissMode == 0) {
                intro.present(floor, START + 599_999_999L);
                check(intro.visible, "intro ended early " + depth);
                intro.present(floor, START + 600_000_000L);
                check(!intro.visible, "intro exceeded 600 ms " + depth);
            } else {
                if (dismissMode == 1) {
                    check(!inputs.keyDown(Input.Keys.A), "dismissal blocked gameplay key");
                } else if (dismissMode == 2) {
                    inputs.touchDown(490, 270, 0, Input.Buttons.LEFT);
                } else {
                    KeyEvent.addKeyEvent(new KeyEvent(Input.Keys.BUTTON_B, false));
                    KeyEvent.processKeyEvents();
                    check(intro.visible, "release alone dismissed the intro");
                    KeyEvent.addKeyEvent(new KeyEvent(Input.Keys.BUTTON_B, true));
                    KeyEvent.processKeyEvents();
                }
                check(!intro.visible, "input did not dismiss immediately: " + dismissMode);
                intro.present(floor, START + 1);
                check(!intro.visible, "dismissed banner replayed before its deadline");
                check(bridge.bossIntro(depth / 5, true, START + 1, new float[20]) == -1,
                        "engine still reporting an active cue after input");
            }
            if (depth == 10) {
                PrisonBossLevel prison = (PrisonBossLevel)floor;
                prison.progress();
                prison.progress();
                check(prison.state() == PrisonBossLevel.State.FIGHT_ARENA, "Tengu phase did not change");
            }
            intro.present(floor, START + 800_000_000L);
            check(!intro.visible, "banner replayed during a live encounter " + depth);

            // Restore the current real Level lock through a newly loaded 3D bridge.
            var reloaded = FpsLevelSnapshot.captureCurrentFloor();
            try (RustFpsBridge reloadBridge = new RustFpsBridge(reloaded)) {
                check(FpsBossIntro.create(reloadBridge, floor, false) == null,
                        "active fight repeated intro after reload " + depth);
            }
            intro.destroy();
        }
        drain();
    }

    public static void main(String[] args) throws Exception {
        boot(args[0]);
        Camera.reset(new Camera(0, 0, 320, 180, 3f));
        PixelScene.defaultZoom = 3;
        for (int depth : new int[]{5, 10, 15, 20, 25}) boss(depth, true, 0);
        boss(5, false, 0); // ordinary campaign with Wolf Live disabled
        for (int mode = 1; mode <= 3; mode++) boss(5, true, mode);
        initFloor(2, 7);
        try (RustFpsBridge bridge = new RustFpsBridge(FpsLevelSnapshot.captureCurrentFloor())) {
            Dungeon.level.locked = true;
            check(FpsBossIntro.create(bridge, Dungeon.level, false) == null, "normal floor received banner");
        }
        System.out.println("PASS five real boss activation points, original localized titles, 600 ms deadline, keyboard/touch/controller dismissal, dormant Yog, phases, reload and exclusions");
    }
}
