// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.android;

import android.content.res.AssetFileDescriptor;
import android.media.AudioAttributes;
import android.media.MediaPlayer;
import android.net.Uri;
import android.os.Handler;
import android.os.HandlerThread;
import android.os.Process;
import android.os.SystemClock;
import com.badlogic.gdx.backends.android.AndroidApplication;
import com.watabou.utils.PlatformSupport.SpatialTrack;
import com.watabou.utils.PlatformSupport.SpatialTrackEvents;

import java.io.IOException;
import java.util.concurrent.ArrayBlockingQueue;
import java.util.concurrent.Executor;
import java.util.concurrent.RejectedExecutionException;
import java.util.concurrent.ThreadPoolExecutor;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicBoolean;

/** One worker orders all jukebox streams and keeps media calls off the game/driver thread. */
final class AndroidJukeboxTrack implements SpatialTrack {
    private static final Handler AUDIO = createWorker();
    private static final Executor DOCUMENTS = new ThreadPoolExecutor(1, 1, 0L,
            TimeUnit.MILLISECONDS, new ArrayBlockingQueue<>(4), task -> {
                Thread thread = new Thread(task, "Wolf Haven audio files");
                thread.setDaemon(true);
                return thread;
            });

    static void startWorker() {} // Class initialization starts its process-wide worker.

    private static Handler createWorker() {
        HandlerThread thread = new HandlerThread("Wolf Haven audio", Process.THREAD_PRIORITY_DEFAULT);
        thread.start();
        return new Handler(thread.getLooper());
    }

    private static final class Mix {
        final float gain, pan;
        final boolean playing;

        Mix(float gain, float pan, boolean playing) {
            this.gain = gain;
            this.pan = pan;
            this.playing = playing;
        }
    }

    private static final class Position {
        final int millis, duration;
        final long advancingFrom;

        Position(int millis, int duration, long advancingFrom) {
            this.millis = millis;
            this.duration = duration;
            this.advancingFrom = advancingFrom;
        }
    }

    private final AndroidApplication app;
    private final boolean loop;
    private final int resumeMillis;
    private final SpatialTrackEvents events;
    private volatile Mix requested = new Mix(0f, 0f, false);
    private volatile Position position;
    private volatile boolean closed, failed, ended;
    private final AtomicBoolean mixQueued = new AtomicBoolean();

    // Only accessed on AUDIO. Prepared or seek callbacks also use its looper.
    private MediaPlayer player;
    private boolean ready, playing;
    private int duration;
    private float lastLeft = -1f, lastRight = -1f;
    private final JukeboxVolumeRamp volume = new JukeboxVolumeRamp();
    private final Runnable mixTick = this::apply;
    private final Runnable sample = this::samplePosition;
    private final Runnable timeout = this::fail;

    static SpatialTrack open(AndroidApplication app, String asset, Uri document,
            boolean loop, float resume, SpatialTrackEvents events) {
        AndroidJukeboxTrack track = new AndroidJukeboxTrack(app, loop, Math.round(resume * 1000f), events);
        AUDIO.postDelayed(track.timeout, 8000L);
        if (document == null) {
            // A broken or slow external provider cannot stall the bundled playlist.
            AUDIO.post(() -> track.openDescriptor(asset, null));
        } else {
            try {
                DOCUMENTS.execute(() -> track.openDescriptor(asset, document));
            } catch (RejectedExecutionException busy) {
                AUDIO.post(track::fail);
            }
        }
        return track;
    }

    private AndroidJukeboxTrack(AndroidApplication app, boolean loop, int resumeMillis, SpatialTrackEvents events) {
        this.app = app;
        this.loop = loop;
        this.resumeMillis = Math.max(0, resumeMillis);
        this.events = events;
        position = new Position(this.resumeMillis, 0, 0L);
    }

    private void openDescriptor(String asset, Uri document) {
        if (closed || failed) return;
        try {
            AssetFileDescriptor fd = document == null ? app.getAssets().openFd(asset)
                    : app.getContentResolver().openAssetFileDescriptor(document, "r");
            if (fd == null) throw new IOException("Audio source unavailable");
            if (document == null) prepare(fd);
            else AUDIO.post(() -> prepare(fd));
        } catch (IOException | RuntimeException error) {
            // Do not log document URIs, names, or media-provider errors.
            AUDIO.post(this::fail);
        }
    }

    private void prepare(AssetFileDescriptor descriptor) {
        try (AssetFileDescriptor fd = descriptor) {
            if (closed || failed) return;
            player = new MediaPlayer();
            player.setAudioAttributes(new AudioAttributes.Builder()
                    .setUsage(AudioAttributes.USAGE_GAME)
                    .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC).build());
            player.setOnPreparedListener(this::prepared);
            player.setOnCompletionListener(this::completed);
            player.setOnErrorListener((media, what, extra) -> {
                fail();
                return true;
            });
            if (fd.getLength() < 0L) player.setDataSource(fd.getFileDescriptor());
            else player.setDataSource(fd.getFileDescriptor(), fd.getStartOffset(), fd.getLength());
            if (closed) {
                releaseOnWorker();
                return;
            }
            player.prepareAsync();
        } catch (IOException | RuntimeException error) {
            fail();
        }
    }

    private void prepared(MediaPlayer media) {
        if (closed || media != player) return;
        try {
            duration = Math.max(0, media.getDuration());
            media.setLooping(loop);
            int seek = Math.min(resumeMillis, Math.max(0, duration - 1));
            if (seek > 0) {
                media.setOnSeekCompleteListener(result -> {
                    if (closed || result != player) return;
                    result.setOnSeekCompleteListener(null);
                    makeReady();
                });
                // Seeking can be slow with some document providers. Never start the song at
                // zero while an earlier position is still being restored across scenes.
                media.seekTo(seek);
            } else {
                makeReady();
            }
        } catch (RuntimeException unavailable) {
            fail();
        }
    }

    private void makeReady() {
        if (closed) return;
        try {
            AUDIO.removeCallbacks(timeout);
            ready = true;
            position = new Position(player.getCurrentPosition(), duration, 0L);
            app.postRunnable(() -> { if (!closed) events.ready(this); });
            apply();
        } catch (RuntimeException unavailable) {
            fail();
        }
    }

    @Override
    public void mix(float gain, float pan, boolean play) {
        if (closed) return;
        requested = new Mix(gain, pan, play);
        if (mixQueued.compareAndSet(false, true)) {
            AUDIO.post(() -> {
                mixQueued.set(false);
                apply();
            });
        }
    }

    private void apply() {
        if (closed || !ready || player == null) return;
        Mix mix = requested;
        if (!playing && !mix.playing) return;
        try {
            long now = SystemClock.uptimeMillis();
            volume.target(mix.playing ? mix.gain : 0f, mix.pan, now);
            AUDIO.removeCallbacks(mixTick);
            boolean ramping = writeVolume(now);
            if (!playing) {
                // The device's default/stale volume must never leak into the
                // first decoded samples when a track starts or resumes.
                player.start();
                playing = true;
                samplePosition();
            } else if (!mix.playing && !ramping) {
                // Do not cut across a nonzero waveform on a range/power change.
                player.pause();
                playing = false;
                AUDIO.removeCallbacks(sample);
                position = new Position(player.getCurrentPosition(), duration, 0L);
                return;
            }
            if (ramping) AUDIO.postDelayed(mixTick, 12L);
        } catch (RuntimeException unavailable) {
            fail();
        }
    }

    private boolean writeVolume(long now) {
        boolean ramping = volume.advance(now);
        if (volume.left != lastLeft || volume.right != lastRight) {
            player.setVolume(volume.left, volume.right);
            lastLeft = volume.left;
            lastRight = volume.right;
        }
        return ramping;
    }

    private void samplePosition() {
        if (closed || !playing || player == null) return;
        try {
            position = new Position(player.getCurrentPosition(), duration, SystemClock.elapsedRealtime());
            AUDIO.postDelayed(sample, 250L);
        } catch (RuntimeException unavailable) {
            fail();
        }
    }

    @Override
    public float positionSeconds() {
        Position sampled = position;
        long ms = sampled.millis;
        if (sampled.advancingFrom != 0L) ms += SystemClock.elapsedRealtime() - sampled.advancingFrom;
        if (sampled.duration > 0) ms = loop ? ms % sampled.duration : Math.min(ms, sampled.duration);
        return Math.max(0L, ms) / 1000f;
    }

    @Override public boolean finished() { return ended; }

    private void completed(MediaPlayer media) {
        if (closed || media != player || loop) return;
        ended = true;
        ready = false;
        playing = false;
        position = new Position(duration, duration, 0L);
        AUDIO.removeCallbacks(mixTick);
        AUDIO.removeCallbacks(sample);
        app.postRunnable(() -> { if (!closed) events.finished(this); });
    }

    private void fail() {
        if (closed || failed) return;
        failed = true;
        releaseOnWorker();
        app.postRunnable(() -> { if (!closed) events.failed(this); });
    }

    @Override
    public void fadeOutAndClose() {
        if (closed) return;
        // Allow the existing 48 ms ramp to finish on the audio thread, even
        // when the scene no longer receives frames after a skip.
        mix(0f, 0f, false);
        AUDIO.postDelayed(this::close, JukeboxVolumeRamp.DURATION_MS + 24L);
    }

    @Override
    public void close() {
        if (closed) return;
        closed = true;
        AUDIO.post(this::releaseOnWorker);
    }

    private void releaseOnWorker() {
        AUDIO.removeCallbacks(timeout);
        AUDIO.removeCallbacks(mixTick);
        AUDIO.removeCallbacks(sample);
        ready = false;
        playing = false;
        MediaPlayer old = player;
        player = null;
        if (old != null) {
            try { old.release(); } catch (RuntimeException ignored) { /* Honor stale invalidation. */ }
        }
    }
}
