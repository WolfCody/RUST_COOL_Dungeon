// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.utils;

import com.badlogic.gdx.Gdx;
import com.badlogic.gdx.audio.Music;
import com.shatteredpixel.shatteredpixeldungeon.Assets;
import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.shatteredpixel.shatteredpixeldungeon.levels.SurfaceTownLevel;
import com.shatteredpixel.shatteredpixeldungeon.messages.Messages;
import com.watabou.noosa.Game;

/** Android streaming adapter for the Rust-authored town source and playlist. */
public final class TownJukebox {
    private static final int VALIDATE = 0, TOGGLE = 1, ADVANCE = 2, TRACK = 3, POWER = 4;
    private static final String[] TRACKS = {
            Assets.Music.WOLF_HAVEN_NORDIC,
            "music/wolf_haven_blue_hour.ogg",
            "music/wolf_haven_market_lanterns.ogg"
    };
    private static native int nativeCell(int width, int height, boolean wall);
    private static native boolean nativeReachable(int width, int height, int selected, int hero);
    private static native int nativePlaylist(int saved, int action);
    private static native long nativeMix(int width, int height, float x, float y, float yaw);

    private final SurfaceTownLevel level;
    private volatile int saved;
    private boolean powered;
    private boolean powerKnown;
    private boolean streaming;
    private boolean failed;
    // Keep the Android-selected document for this town session only. No
    // path, permission, or file name is written to campaign saves.
    private String localUri;
    private String localName;
    private Music player;
    private volatile Music completed;
    private float position;
    private float volume = -1f, pan;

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
    }

    public void useTownTracks() {
        if (!hasLocalTrack()) return;
        detach();
        forgetLocalTrack();
    }

    private void forgetLocalTrack() {
        localUri = null;
        localName = null;
        position = 0f;
    }

    public boolean useLocalTrack(String uri, String name) {
        if (uri == null || Game.platform == null) return false;
        Music replacement = null;
        try {
            // Verify the scoped URI before dropping the working source.
            replacement = Game.platform.openLocalAudio(uri);
            if (replacement == null) return false;
            replacement.setLooping(true);
        } catch (RuntimeException invalidFile) {
            if (replacement != null) {
                try { replacement.dispose(); } catch (RuntimeException ignored) {}
            }
            return false;
        }
        detach();
        forgetLocalTrack();
        player = replacement;
        localUri = uri;
        String label = name == null ? "" : name.replaceAll("[\\p{Cntrl}\\p{Cf}]", " ").trim();
        if (label.codePointCount(0, label.length()) > 28) {
            label = label.substring(0, label.offsetByCodePoints(0, 27)) + "…";
        }
        localName = label.isEmpty() ? text("choose_file") : label;
        setPowered(true);
        return true;
    }

    public String statusText() {
        return Messages.get(this, !powered() ? "off" : !SPDSettings.music() ? "muted" : "on");
    }

    public void toggle() {
        saved = nativePlaylist(saved, TOGGLE);
        powerKnown = false;
        if (!powered()) pause();
    }

    public void listen(float x, float y, float yaw) {
        if (failed) return;
        try {
            if (player != null && completed == player) {
                // LibGDX's completion event only requests a track change;
                // Rust owns the actual ordered playlist and wrap.
                release(false);
                saved = nativePlaylist(saved, ADVANCE);
            }
            if (!powered() || !SPDSettings.music()
                    || com.watabou.noosa.audio.Music.INSTANCE.paused()) {
                pausePlayer();
                return;
            }
            long mix = nativeMix(level.width(), level.height(), x, y, yaw);
            float gain = Float.intBitsToFloat((int)(mix >>> 32));
            int userVolume = SPDSettings.musicVol();
            float nextVolume = gain * userVolume * userVolume * 0.008f;
            if (nextVolume < 0.002f) {
                pausePlayer();
                return;
            }
            float nextPan = Float.intBitsToFloat((int)mix);
            if (player == null) {
                if (hasLocalTrack()) {
                    player = Game.platform == null ? null : Game.platform.openLocalAudio(localUri);
                    if (player == null) forgetLocalTrack();
                }
                if (player == null) {
                    int track = nativePlaylist(saved, TRACK);
                    player = Gdx.audio.newMusic(Gdx.files.internal(TRACKS[track]));
                    player.setOnCompletionListener(music -> completed = music);
                }
                player.setLooping(hasLocalTrack());
                if (position > 0f) player.setPosition(position);
            }
            if (!streaming || Math.abs(nextVolume - volume) >= 0.006f
                    || Math.abs(nextPan - pan) >= 0.02f) {
                player.setPan(nextPan, nextVolume);
                volume = nextVolume;
                pan = nextPan;
            }
            if (!streaming) {
                player.play();
                streaming = true;
            }
        } catch (RuntimeException error) {
            boolean local = hasLocalTrack();
            detach();
            if (local) forgetLocalTrack();
            failed = !local;
            Game.reportException(error);
        }
    }

    private void pausePlayer() {
        if (player != null && streaming) {
            player.pause();
            streaming = false;
        }
    }

    public void pause() {
        try {
            pausePlayer();
        } catch (RuntimeException error) {
            detach();
            failed = true;
            Game.reportException(error);
        }
    }

    /** The two scenes share this level object, not a live Android player. */
    public void detach() {
        try {
            release(true);
        } catch (RuntimeException error) {
            Game.reportException(error);
        } finally {
            failed = false;
        }
    }

    private void release(boolean keepPosition) {
        Music old = player;
        player = null;
        streaming = false;
        volume = -1f;
        if (old != null) {
            boolean finished = completed == old;
            completed = null;
            try {
                if (keepPosition && finished) saved = nativePlaylist(saved, ADVANCE);
                position = keepPosition && !finished ? old.getPosition() : 0f;
            } finally {
                try {
                    old.setOnCompletionListener(null);
                } finally {
                    old.dispose();
                }
            }
        }
    }
}
