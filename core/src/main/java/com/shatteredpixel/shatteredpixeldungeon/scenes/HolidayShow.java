// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.Assets;
import com.shatteredpixel.shatteredpixeldungeon.levels.Level;
import com.shatteredpixel.shatteredpixeldungeon.levels.SurfaceTownLevel;
import com.shatteredpixel.shatteredpixeldungeon.levels.Terrain;
import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.watabou.noosa.Game;
import com.watabou.noosa.audio.Music;
import com.watabou.noosa.audio.Sample;
import com.watabou.utils.PlatformSupport.SpatialTrack;
import com.watabou.utils.PlatformSupport.SpatialTrackEvents;

/** Scene-local bridge for the Rust camera track and holiday triangle stream. */
final class HolidayShow implements SpatialTrackEvents {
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

    private SpatialTrack music;
    private boolean paused;
    private float sentGain = -1f;

    void startMusic() {
        if (Game.platform == null || !SPDSettings.music() || SPDSettings.musicVol() <= 0) return;
        String path = kind == 1 ? "music/wolf_haven_new_year.ogg" : "music/wolf_haven_silent_night.ogg";
        music = Game.platform.openSpatialTrack(path, false, false, 0f, this);
    }

    private void mix() {
        if (music == null) return;
        int volume = SPDSettings.musicVol();
        float gain = paused || !SPDSettings.music() || Music.INSTANCE.paused()
                ? 0f : .76f * volume * volume / 100f;
        if (gain != sentGain) {
            music.mix(gain, 0f, gain > 0f);
            sentGain = gain;
        }
    }

    void pauseMusic(boolean pause) {
        paused = pause;
        mix();
    }

    void stopMusic() {
        SpatialTrack outgoing = music;
        music = null;
        if (outgoing != null) outgoing.fadeOutAndClose();
    }

    @Override public void ready(SpatialTrack track) {
        if (track == music) mix();
    }

    @Override public void finished(SpatialTrack track) {
        if (track == music) {
            music = null;
            track.close();
        }
    }

    @Override public void failed(SpatialTrack track) { finished(track); }

    boolean advance(float dt) {
        mix();
        float previous = frame[5];
        floats = nativeFrame(kind, previous, dt, frame);
        if (floats <= 0 || floats % 36 != 0 || floats > frame.length - HEADER) return false;
        if (frame[8] == 1f) Sample.INSTANCE.play(Assets.Sounds.ZAP, .24f, 1.35f);
        if (frame[8] == 2f) Sample.INSTANCE.play(Assets.Sounds.BLAST, .38f, kind == 1 ? .91f : 1.18f);
        if (previous < 8f && frame[5] >= 8f) Sample.INSTANCE.play(Assets.Sounds.CHARMS, .52f);
        return true;
    }
}
