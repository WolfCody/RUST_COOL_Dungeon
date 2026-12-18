// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.watabou.noosa.Game;
import com.watabou.noosa.audio.Music;
import com.watabou.utils.PlatformSupport.SpatialTrack;
import com.watabou.utils.PlatformSupport.SpatialTrackEvents;

/** Stream the native cue on the same Android audio thread as Wolf Haven.
 * Keep the outgoing track until the new decoder is ready. */
final class FpsScore implements SpatialTrackEvents {
    private static final String[] ASSETS = { null, "music/under_the_stone.ogg",
            "music/blood_meridian.ogg", "music/saiga_requiem.ogg",
            "music/third_watch.ogg", "music/hollow_veins.ogg", "music/ashen_foundry.ogg",
            "music/no_sun_below.ogg", "music/blind_orbit.ogg", "music/first_light.ogg",
            "music/last_shift.ogg" };
    private static final float[] LEVEL = { 0f, .43f, .40f, .49f, .43f, .45f, .40f, .43f, .40f, .45f, .43f };
    private SpatialTrack player, pending;
    private int requested, playing;
    private float volume, sent = -1f;

    void present(int cue) {
        int setting = SPDSettings.musicVol();
        if (cue <= 0 || cue >= ASSETS.length || Game.platform == null) {
            close();
            return;
        }
        if (!SPDSettings.music() || setting <= 0 || Music.INSTANCE.paused()) {
            pause();
            return;
        }
        volume = setting * setting / 100f;
        if (cue != requested) {
            if (pending != null) pending.close();
            pending = null;
            requested = cue;
            if (playing != cue) {
                pending = Game.platform.openSpatialTrack(ASSETS[cue], false, true, 0f, this);
                if (pending == null) releasePlayer();
            }
        }
        mix();
    }

    private void mix() {
        float gain = LEVEL[playing] * volume;
        if (player != null && gain != sent) {
            player.mix(gain, 0f, gain > 0f);
            sent = gain;
        }
    }

    @Override public void ready(SpatialTrack track) {
        if (track != pending) return;
        releasePlayer();
        player = track;
        pending = null;
        playing = requested;
        mix();
    }

    @Override public void failed(SpatialTrack track) {
        if (track == pending) {
            pending.close();
            pending = null;
            releasePlayer();
        } else if (track == player) {
            releasePlayer();
        }
    }

    @Override public void finished(SpatialTrack track) {
        if (track == player) releasePlayer();
    }

    void pause() {
        volume = 0f;
        mix();
    }

    private void releasePlayer() {
        if (player != null) player.close();
        player = null;
        playing = 0;
        sent = -1f;
    }

    void close() {
        if (pending != null) pending.close();
        pending = null;
        requested = 0;
        releasePlayer();
    }
}
