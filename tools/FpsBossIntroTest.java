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
import com.watabou.noosa.Camera;

import static com.shatteredpixel.shatteredpixeldungeon.scenes.FpsCampaignDialogueTest.*;

public final class FpsBossIntroTest {
    private static final long START = 872_000_000L;

    private static void boss(int depth, boolean wolfLive) throws Exception {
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
            intro.present(floor, START + 199_999_999L);
            check(intro.visible, "intro ended early " + depth);
            intro.present(floor, START + 200_000_000L);
            check(!intro.visible, "intro exceeded 200 ms " + depth);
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
        for (int depth : new int[]{5, 10, 15, 20, 25}) boss(depth, true);
        boss(5, false); // ordinary campaign with Wolf Live disabled
        initFloor(2, 7);
        try (RustFpsBridge bridge = new RustFpsBridge(FpsLevelSnapshot.captureCurrentFloor())) {
            Dungeon.level.locked = true;
            check(FpsBossIntro.create(bridge, Dungeon.level, false) == null, "normal floor received banner");
        }
        System.out.println("PASS five real boss activation points, original localized titles, 200 ms deadline, dormant Yog, phases, reload and exclusions");
    }
}
