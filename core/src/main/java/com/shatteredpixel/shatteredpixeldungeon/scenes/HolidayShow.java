// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.Assets;
import com.shatteredpixel.shatteredpixeldungeon.levels.Level;
import com.shatteredpixel.shatteredpixeldungeon.levels.SurfaceTownLevel;
import com.shatteredpixel.shatteredpixeldungeon.levels.Terrain;
import com.watabou.noosa.audio.Sample;

/** Scene-local bridge for the Rust camera track and holiday triangle stream. */
final class HolidayShow {
    static final int HEADER = 12, MAX_VERTICES = 8192;
    static final FpsHudLayout.Rect SKIP = new FpsHudLayout.Rect(.76f, 0f, .24f, .12f);
    static final FpsHudLayout.Rect TITLE = new FpsHudLayout.Rect(.14f, .89f, .72f, .10f);
    final float[] frame = new float[HEADER + MAX_VERTICES * 12];
    final int kind;
    int floats;

    private static native int nativeFrame(int kind, float elapsed, float dt, float[] out);

    static int launcher(Level level, int cell) {
        if (!(level instanceof SurfaceTownLevel) || !((SurfaceTownLevel) level).holiday()
                || level.width() != SurfaceTownLevel.WIDTH || cell < 0 || cell >= level.length()
                || cell / level.width() != 10 || level.map[cell] != Terrain.WATER
                || level.map[9 * level.width() + 12] != Terrain.STATUE) return 0;
        int x = cell % level.width();
        return x == 11 ? 1 : x == 13 ? 2 : 0;
    }

    HolidayShow(int kind) { this.kind = kind; }

    boolean advance(float dt) {
        float previous = frame[5];
        floats = nativeFrame(kind, previous, dt, frame);
        if (floats <= 0 || floats % 36 != 0 || floats > frame.length - HEADER) return false;
        if (frame[8] == 1f) Sample.INSTANCE.play(Assets.Sounds.ZAP, .24f, 1.35f);
        if (frame[8] == 2f) Sample.INSTANCE.play(Assets.Sounds.BLAST, .38f, kind == 1 ? .91f : 1.18f);
        if (previous < 8f && frame[5] >= 8f) Sample.INSTANCE.play(Assets.Sounds.CHARMS, .52f);
        return true;
    }
}
