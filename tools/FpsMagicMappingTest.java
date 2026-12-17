// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.GamesInProgress;
import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.shatteredpixel.shatteredpixeldungeon.items.Item;
import com.shatteredpixel.shatteredpixeldungeon.items.scrolls.ScrollOfMagicMapping;
import com.shatteredpixel.shatteredpixeldungeon.levels.Level;
import com.shatteredpixel.shatteredpixeldungeon.levels.Terrain;
import com.shatteredpixel.shatteredpixeldungeon.levels.traps.PoisonDartTrap;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;
import com.watabou.noosa.Game;

import java.lang.reflect.Field;
import java.lang.reflect.Method;

public final class FpsMagicMappingTest {
    private static void check(boolean ok, String why) {
        if (!ok) throw new AssertionError(why);
    }

    private static Field field(Class<?> owner, String name) throws Exception {
        var f = owner.getDeclaredField(name);
        f.setAccessible(true);
        return f;
    }

    private static Method method(String name, Class<?>... args) throws Exception {
        var m = RustFpsScene.class.getDeclaredMethod(name, args);
        m.setAccessible(true);
        return m;
    }

    private static void step(RustFpsBridge bridge) {
        bridge.step(0.05f, 0, 0, 0, 0, 0, false, false, false,
                false, false, 5, 1, new float[0]);
    }

    public static void main(String[] args) throws Exception {
        FpsCatalystPickupTest.initialize(args[0]);
        SPDSettings.wolfLive(true);
        Level level = Dungeon.level;
        int[] cells = {-1, -1, -1};
        int found = 0;
        for (int c = 0; c < level.length() && found < 3; c++) {
            if (c != Dungeon.hero.pos && level.passable[c] && !level.traps.containsKey(c)
                    && level.discoverable[c] && level.map[c] == Terrain.EMPTY) {
                cells[found++] = c;
            }
        }
        check(found == 3, "missing mapping fixtures");
        int door = cells[0], trap = cells[1], undiscoverable = cells[2];
        Level.set(door, Terrain.SECRET_DOOR);
        level.setTrap(new PoisonDartTrap().hide(), trap);
        Level.set(trap, Terrain.SECRET_TRAP);
        for (int c : cells) level.mapped[c] = false;
        level.discoverable[undiscoverable] = false;
        var pack = Dungeon.hero.belongings.backpack;
        var scroll = new ScrollOfMagicMapping();
        check(scroll.collect(pack), "could not collect mapping scroll");

        RustFpsScene scene = new RustFpsScene();
        field(Game.class, "scene").set(field(Game.class, "instance").get(null), scene);
        field(RustFpsScene.class, "live").setBoolean(scene, true);
        var snapshot = FpsLevelSnapshot.captureCurrentFloor();
        field(RustFpsScene.class, "activeLevelSnapshot").set(scene, snapshot);
        Field token = field(RustFpsScene.class, "tacticalScrollToken");
        Method use = method("useTacticalItem", Item.class);
        Method finish = method("finishTacticalScroll");
        try (RustFpsBridge bridge = new RustFpsBridge(snapshot)) {
            field(RustFpsScene.class, "bridge").set(scene, bridge);
            step(bridge);
            use.invoke(scene, scroll);
            long canceled = token.getLong(scene);
            check(canceled > 0, "could not reserve mapping scroll");
            for (int n = 0; n < 4; n++) { step(bridge); finish.invoke(scene); }
            check(!level.mapped[door] && level.map[trap] == Terrain.SECRET_TRAP,
                    "mapping applied before rune marker");
            bridge.tacticalScroll(canceled, 2);
            finish.invoke(scene);
            for (int n = 0; n < 30; n++) { step(bridge); finish.invoke(scene); }
            check(pack.contains(scroll) && !level.mapped[trap]
                    && bridge.state()[RustFpsBridge.SCANNER_SECONDS] == 0f,
                    "cancel spent scroll, mapped floor or enabled scanner");

            use.invoke(scene, scroll);
            check(token.getLong(scene) > 0, "could not reserve second mapping cast");
            for (int n = 0; n < 32; n++) { step(bridge); finish.invoke(scene); }
            finish.invoke(scene);
            check(!pack.contains(scroll) && token.getLong(scene) == 0, "receipt did not consume one scroll");
            check(level.mapped[door] && level.mapped[trap] && !level.mapped[undiscoverable],
                    "mapping ignored discoverable mask");
            check(level.map[door] == Terrain.DOOR && level.map[trap] == Terrain.TRAP
                    && level.traps.get(trap).visible, "mapping did not expose secret terrain and trap");
            check(bridge.state()[RustFpsBridge.SCANNER_SECONDS] > 0f, "native scan pulse missing");
        }
        int slot = GamesInProgress.curSlot;
        Dungeon.saveAll();
        Dungeon.loadGame(slot, false);
        Level restored = Dungeon.loadLevel(slot);
        check(restored.mapped[door] && restored.mapped[trap]
                && restored.map[door] == Terrain.DOOR && restored.map[trap] == Terrain.TRAP
                && restored.traps.get(trap).visible, "mapping did not persist across campaign load");
        check(Dungeon.hero.belongings.getItem(ScrollOfMagicMapping.class) == null,
                "spent mapping scroll came back on load");
        System.out.println("PASS 3D Magic Mapping marker, cancellation, secret door/trap and save/load");
    }
}
