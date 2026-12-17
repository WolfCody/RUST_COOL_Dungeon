// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.utils;

import com.shatteredpixel.shatteredpixeldungeon.Assets;
import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.shatteredpixel.shatteredpixeldungeon.levels.SurfaceTownLevel;
import com.shatteredpixel.shatteredpixeldungeon.messages.Messages;
import com.watabou.noosa.Game;
import com.watabou.utils.PlatformSupport.SpatialTrack;
import com.watabou.utils.PlatformSupport.SpatialTrackEvents;

/** Render-thread controller; decoding and device output are owned by the platform. */
public final class TownJukebox {
    private static final int VALIDATE = 0, TOGGLE = 1, ADVANCE = 2, TRACK = 3, POWER = 4;
    private static final String[] TRACKS = {
            Assets.Music.WOLF_HAVEN_NORDIC,
            "music/wolf_haven_blue_hour.ogg",
            "music/wolf_haven_market_lanterns.ogg"
    };
    // Match the bundled tracks' average levels without modifying the recordings.
    private static final float[] TRACK_LEVELS = { 0.52f, 0.79f, 1f };
    private static native int nativeCell(int width, int height, boolean wall);
    private static native boolean nativeReachable(int width, int height, int selected, int hero);
    private static native int nativePlaylist(int saved, int action);
    private static native long nativeStepMix(int width, int height, float x, float y, float yaw,
            int volume, boolean driving, float elapsed, long previous);

    private final SurfaceTownLevel level;
    private long mixState;
    private volatile int saved;
    private boolean powered;
    private boolean powerKnown;
    private boolean speakerChecked, speakerAvailable;
    private boolean failed, fileError;
    // Session-only document URI. Do not copy audio or serialize the permission.
    private String localUri, localName;
    private SpatialTrack player, candidate;
    private String candidateUri, candidateName;
    private boolean candidateAutoPower;
    private float position;
    private float trackLevel = 1f;
    private boolean sentPlaying;
    private float sentGain = -1f, sentPan, nextMix;

    public TownJukebox(SurfaceTownLevel level) {
        this.level = level;
    }

    public int cell() {
        int cell = nativeCell(level.width(), level.height(), false);
        int wall = nativeCell(level.width(), level.height(), true);
        return cell >= 0 && wall >= 0 && cell < level.length() && wall < level.length()
                && level.passable[cell] && !level.solid[cell] && level.solid[wall] ? cell : -1;
    }

    public boolean reachable(int selected, int hero) {
        return nativeReachable(level.width(), level.height(), selected, hero) && cell() >= 0;
    }

    public int save() { return saved; }

    public void restore(int saved) {
        this.saved = nativePlaylist(saved, VALIDATE);
        powerKnown = false;
    }

    public boolean powered() {
        if (!powerKnown) {
            powered = nativePlaylist(saved, POWER) != 0;
            powerKnown = true;
        }
        return powered;
    }

    public String text(String key) {
        return Messages.get(this, key);
    }

    public boolean hasLocalTrack() { return localUri != null; }

    public String sourceText() {
        return hasLocalTrack() ? Messages.get(this, "local_source", localName) : text("town_source");
    }

    public void setPowered(boolean on) {
        if (powered() != on) toggle();
        if (!on) candidateAutoPower = false;
    }

    public void useTownTracks() {
        cancelCandidate();
        fileError = false;
        failed = false;
        if (!hasLocalTrack()) return;
        release(false);
        forgetLocalTrack();
    }

    private void forgetLocalTrack() {
        localUri = null;
        localName = null;
        position = 0f;
    }

    public boolean useLocalTrack(String uri, String name) {
        if (uri == null || Game.platform == null) return false;
        cancelCandidate();
        fileError = false;
        // Keep playing the existing source until the new file has actually prepared.
        candidate = Game.platform.openSpatialTrack(uri, true, true, 0f, events);
        if (candidate == null) return false;
        String label = name == null ? "" : name.replaceAll("[\\p{Cntrl}\\p{Cf}]", " ").trim();
        if (label.codePointCount(0, label.length()) > 28) {
            label = label.substring(0, label.offsetByCodePoints(0, 27)) + "…";
        }
        candidateUri = uri;
        candidateName = label.isEmpty() ? text("choose_file") : label;
        candidateAutoPower = true;
        return true;
    }

    public String statusText() {
        if (candidate != null) return text("file_loading");
        if (fileError || failed) return text("file_unavailable");
        return text(!powered() ? "off" : !SPDSettings.music() ? "muted" : "on");
    }

    public void toggle() {
        saved = nativePlaylist(saved, TOGGLE);
        powerKnown = false;
        fileError = false;
        failed = false;
        if (!powered()) {
            candidateAutoPower = false;
            pause();
        }
    }

    public void listen(float x, float y, float yaw) {
        listen(x, y, yaw, false);
    }

    public void listen(float x, float y, float yaw, boolean driving) {
        if (!speakerChecked) {
            speakerAvailable = cell() >= 0;
            speakerChecked = true;
        }
        int volume = SPDSettings.musicVol();
        if (failed || !speakerAvailable || !powered() || !SPDSettings.music() || volume == 0
                || com.watabou.noosa.audio.Music.INSTANCE.paused()) {
            pause();
            return;
        }

        mixState = nativeStepMix(level.width(), level.height(), x, y, yaw, volume, driving, Game.elapsed, mixState);
        if (mixState == 0) {
            pause();
            return;
        }
        if (player == null && Game.platform != null) {
            boolean local = hasLocalTrack();
            if (local) {
                trackLevel = 1f;
                player = Game.platform.openSpatialTrack(localUri, true, true, position, events);
                if (player == null) {
                    forgetLocalTrack();
                    fileError = true;
                }
            }
            if (player == null) {
                int track = nativePlaylist(saved, TRACK);
                trackLevel = TRACK_LEVELS[track];
                player = Game.platform.openSpatialTrack(TRACKS[track], false, false, position, events);
                if (player == null) failed = true;
            }
        }
        if (player != null) {
            nextMix -= Game.elapsed;
            float gain = Float.intBitsToFloat((int)(mixState >>> 32) & 0x7fff_ffff) * trackLevel;
            float pan = Float.intBitsToFloat((int)mixState);
            if (!sentPlaying || (nextMix <= 0f && (Math.abs(sentGain - gain) >= 0.001f
                    || Math.abs(sentPan - pan) >= 0.018f))) {
                player.mix(gain, pan, true);
                sentGain = gain;
                sentPan = pan;
                sentPlaying = true;
                nextMix = 1f / 30f;
            }
        }
    }

    private final SpatialTrackEvents events = new SpatialTrackEvents() {
        @Override public void ready(SpatialTrack track) {
            if (track != candidate) return;
            String uri = candidateUri, name = candidateName;
            boolean autoPower = candidateAutoPower;
            candidate = null;
            cancelCandidate();
            release(false);
            localUri = uri;
            localName = name;
            player = track;
            trackLevel = 1f;
            failed = false;
            if (autoPower) setPowered(true);
        }

        @Override public void finished(SpatialTrack track) {
            if (track != player || hasLocalTrack()) return;
            release(false);
            saved = nativePlaylist(saved, ADVANCE);
        }

        @Override public void failed(SpatialTrack track) {
            if (track == candidate) {
                cancelCandidate();
                fileError = true;
            } else if (track == player) {
                release(false);
                if (hasLocalTrack()) {
                    forgetLocalTrack();
                    fileError = true;
                } else {
                    failed = true; // Do not repeatedly open a failed asset while passing the box.
                }
            }
        }
    };

    private void cancelCandidate() {
        if (candidate != null) candidate.close();
        candidate = null;
        candidateUri = candidateName = null;
        candidateAutoPower = false;
    }

    public void pause() {
        if (player != null && sentPlaying) player.mix(0f, 0f, false);
        sentPlaying = false;
        mixState = 0;
    }

    /** The two scenes share this level and the last position, not a live player. */
    public void detach() {
        cancelCandidate();
        release(true);
        failed = false;
        speakerChecked = false;
    }

    private void release(boolean keepPosition) {
        SpatialTrack old = player;
        player = null;
        sentPlaying = false;
        sentGain = -1f;
        nextMix = 0f;
        mixState = 0;
        if (old != null) {
            if (keepPosition) {
                position = old.positionSeconds();
                // A completion may be queued on the render thread just as the scene
                // changes. Carry the Rust playlist forward even if that callback is stale.
                if (!hasLocalTrack() && old.finished()) {
                    saved = nativePlaylist(saved, ADVANCE);
                    position = 0f;
                }
            }
            old.close();
        }
        if (!keepPosition) position = 0f;
    }
}
