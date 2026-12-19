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
            "music/last_shift.ogg",
            "music/dry_range.ogg" /* 11 */,
            "music/blind_corner.ogg" /* 12 */,
            "music/spillway.ogg" /* 13 */,
            "music/waterline.ogg" /* 14 */,
            "music/undertow.ogg" /* 15 */,
            "music/sludge.ogg" /* 16 */,
            "music/numbered.ogg" /* 17 */,
            "music/yard.ogg" /* 18 */,
            "music/wiretap.ogg" /* 19 */,
            "music/sentence.ogg" /* 20 */,
            "music/geode.ogg" /* 21 */,
            "music/bore.ogg" /* 22 */,
            "music/fault.ogg" /* 23 */,
            "music/turbine.ogg" /* 24 */,
            "music/balcony.ogg" /* 25 */,
            "music/procession.ogg" /* 26 */,
            "music/bell.ogg" /* 27 */,
            "music/crown.ogg" /* 28 */,
            "music/exile.ogg" /* 29 */,
            "music/static.ogg" /* 30 */,
            "music/eclipse.ogg" /* 31 */,
            "music/threshold.ogg" /* 32 */,
            "music/headlamp.ogg" /* 33 */,
            "music/shaft.ogg" /* 34 */,
            "music/seam.ogg" /* 35 */,
            "music/coal.ogg" /* 36 */ };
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
        float gain = (playing < LEVEL.length ? LEVEL[playing] : playing == 12 ? .27f : .38f) * volume;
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
