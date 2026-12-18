// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.Assets;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.DM300;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.DwarfKing;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Goo;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Tengu;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.YogDzewa;
import com.shatteredpixel.shatteredpixeldungeon.levels.CavesBossLevel;
import com.shatteredpixel.shatteredpixeldungeon.levels.CityBossLevel;
import com.shatteredpixel.shatteredpixeldungeon.levels.HallsBossLevel;
import com.shatteredpixel.shatteredpixeldungeon.levels.Level;
import com.shatteredpixel.shatteredpixeldungeon.levels.PrisonBossLevel;
import com.shatteredpixel.shatteredpixeldungeon.levels.SewerBossLevel;
import com.shatteredpixel.shatteredpixeldungeon.messages.Messages;
import com.shatteredpixel.shatteredpixeldungeon.ui.RenderedTextBlock;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;
import com.watabou.input.KeyEvent;
import com.watabou.utils.Signal;
import com.watabou.noosa.Camera;
import com.watabou.noosa.ColorBlock;
import com.watabou.noosa.Group;
import com.watabou.noosa.Image;

/** Projects the Rust banner packet with the installed campaign sprite and localized name. */
final class FpsBossIntro extends Group implements Signal.Listener<KeyEvent> {
    private enum Boss {
        GOO(1, Goo.class, Assets.Sprites.GOO, 20, 14),
        TENGU(2, Tengu.class, Assets.Sprites.TENGU, 14, 16),
        DM300(3, DM300.class, Assets.Sprites.DM300, 25, 22),
        KING(4, DwarfKing.class, Assets.Sprites.KING, 16, 16),
        YOG(5, YogDzewa.class, Assets.Sprites.YOG, 20, 19);

        final int kind;
        final Class<?> actor;
        final String atlas;
        final int width;
        final int height;

        Boss(int kind, Class<?> actor, String atlas, int width, int height) {
            this.kind = kind;
            this.actor = actor;
            this.atlas = atlas;
            this.width = width;
            this.height = height;
        }

        static Boss forLevel(Level level) {
            if (level instanceof SewerBossLevel) return GOO;
            if (level instanceof PrisonBossLevel) return TENGU;
            if (level instanceof CavesBossLevel) return DM300;
            if (level instanceof CityBossLevel) return KING;
            if (level instanceof HallsBossLevel) return YOG;
            return null;
        }
    }

    private final RustFpsBridge bridge;
    private final Level arena;
    private final Boss boss;
    private final float[] rects;
    private final ColorBlock panel = new ColorBlock(1, 1, 0xF01D1A1E);
    private final ColorBlock red = new ColorBlock(1, 1, 0xFFD04450);
    private final ColorBlock divider = new ColorBlock(1, 1, 0xFF77343C);
    private final Image rim;
    private final Image silhouette;
    private final RenderedTextBlock title;
    private boolean exhausted;
    private boolean started;
    private boolean arranged;

    static FpsBossIntro create(RustFpsBridge bridge, Level floor, boolean redMoon) {
        if (redMoon || bridge == null) return null;
        Boss boss = Boss.forLevel(floor);
        if (boss == null) return null;
        float[] rects = new float[20];
        // Initial observation distinguishes a restored active fight from
        // the first gameplay frame that starts a fresh encounter.
        if (bridge.bossIntro(boss.kind, encounterStarted(boss, floor), System.nanoTime(), rects) != 0) {
            return null;
        }
        FpsBossIntro intro = new FpsBossIntro(bridge, floor, boss, rects);
        KeyEvent.addKeyListener(intro);
        return intro;
    }

    private static boolean encounterStarted(Boss boss, Level floor) {
        if (!floor.locked) return false;
        if (boss != Boss.YOG) return true;
        // Unlike the other boss arenas, the sealed entrance to the Halls
        // is not the fight start: Yog is still dormant until it notices us.
        for (var mob : floor.mobs) {
            if (mob instanceof YogDzewa) return ((YogDzewa)mob).fpsEncounterStarted();
        }
        return false;
    }

    private FpsBossIntro(RustFpsBridge bridge, Level floor, Boss boss, float[] rects) {
        this.bridge = bridge;
        this.arena = floor;
        this.boss = boss;
        this.rects = rects;
        camera = Camera.main;
        visible = false;
        active = false;
        add(panel);
        add(red);
        add(divider);
        rim = new Image(boss.atlas, 0, 0, boss.width, boss.height);
        rim.tint(0xA63C48, 1f);
        add(rim);
        silhouette = new Image(boss.atlas, 0, 0, boss.width, boss.height);
        silhouette.tint(0x070608, 0.92f);
        add(silhouette);
        title = PixelScene.renderTextBlock(Messages.get(boss.actor, "name"), 19);
        title.hardlight(0xFFF0E1);
        add(title);
    }

    void present(Level current, long nowNs) {
        visible = false;
        // Only actual encounter activation crosses JNI, and the Rust timer is
        // never polled again after completing this cue.
        if (exhausted || current != arena) return;
        boolean engaged = encounterStarted(boss, arena);
        if (!started && !engaged) return;
        started = true;
        int state = bridge.bossIntro(boss.kind, engaged, nowNs, rects);
        exhausted = state < 0;
        if (state != 1) return;
        if (!arranged) arrange();
        visible = true;
    }

    void dismissOnPress() {
        if (!visible) return;
        bridge.dismissBossIntro(boss.kind, rects);
        exhausted = true;
        visible = false;
    }

    @Override
    public boolean onSignal(KeyEvent event) {
        if (event.pressed) dismissOnPress();
        return false; // The underlying game action still receives its input.
    }

    @Override
    public synchronized void destroy() {
        KeyEvent.removeKeyListener(this);
        super.destroy();
    }

    private void arrange() {
        arranged = true;
        float w = camera.width, h = camera.height;
        place(panel, 0, w, h);
        place(red, 4, w, h);
        place(divider, 8, w, h);
        float scale = Math.min(rects[18] * w / boss.width, rects[19] * h / boss.height);
        silhouette.x = rects[16] * w + (rects[18] * w - boss.width * scale) / 2f;
        silhouette.y = rects[17] * h + (rects[19] * h - boss.height * scale) / 2f;
        silhouette.scale.set(scale, scale);
        rim.x = silhouette.x + h * .003f;
        rim.y = silhouette.y - h * .003f;
        rim.scale.set(scale, scale);
        float maxWidth = rects[14] * w;
        float maxHeight = rects[15] * h;
        float factor = Math.min(1f, Math.min(maxWidth / Math.max(1f, title.width()),
                maxHeight / Math.max(1f, title.height())));
        if (factor < 1f) title.zoom(factor / Math.max(1, Math.round(PixelScene.defaultZoom
                * com.watabou.utils.DeviceCompat.getRealPixelScaleX())));
        title.setPos(rects[12] * w, rects[13] * h + (maxHeight - title.height()) / 2f);
    }

    private void place(ColorBlock block, int offset, float w, float h) {
        block.x = rects[offset] * w;
        block.y = rects[offset + 1] * h;
        block.size(rects[offset + 2] * w, rects[offset + 3] * h);
    }
}
