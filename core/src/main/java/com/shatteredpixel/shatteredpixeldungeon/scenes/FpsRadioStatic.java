package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.badlogic.gdx.Gdx;
import com.badlogic.gdx.audio.Sound;
import com.badlogic.gdx.files.FileHandle;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;

/** Optional radio hiss. Audio backend failures must not abort GL teardown. */
final class FpsRadioStatic implements AutoCloseable {
    private static final String FILE = "wolf_radio_static.wav";
    private Sound sound;
    private boolean playing;

    FpsRadioStatic(Sound sound) {
        this.sound = sound;
    }

    static FpsRadioStatic load() {
        try {
            FileHandle file = Gdx.files.local(FILE);
            if (!file.exists() || file.length() != 44 + 22050 * 4 / 5 * 2) {
                file.writeBytes(buildRadioStaticWave(), false);
            }
            return new FpsRadioStatic(Gdx.audio.newSound(file));
        } catch (RuntimeException error) {
            report("load", error);
            return new FpsRadioStatic(null);
        }
    }

    private static void report(String operation, RuntimeException error) {
        if (Gdx.app != null) Gdx.app.error("FpsRadioStatic", operation + " " + FILE, error);
    }

    void play() {
        if (sound == null || playing) return;
        try {
            playing = sound.loop(0.42f) >= 0;
        } catch (RuntimeException error) {
            report("loop", error);
        }
    }

    void stop() {
        if (sound == null || !playing) return;
        playing = false;
        try {
            sound.stop();
        } catch (RuntimeException error) {
            report("stop", error);
        }
    }

    @Override
    public void close() {
        if (sound == null) return;
        stop();
        Sound owned = sound;
        sound = null;
        try {
            owned.dispose();
        } catch (RuntimeException error) {
            report("dispose", error);
        }
    }

    private static byte[] buildRadioStaticWave() {
        final int sampleRate = 22050;
        final int sampleCount = sampleRate * 4 / 5;
        final int dataBytes = sampleCount * 2;
        ByteBuffer wave = ByteBuffer.allocate(44 + dataBytes).order(ByteOrder.LITTLE_ENDIAN);
        wave.put("RIFF".getBytes(java.nio.charset.StandardCharsets.US_ASCII));
        wave.putInt(36 + dataBytes);
        wave.put("WAVE".getBytes(java.nio.charset.StandardCharsets.US_ASCII));
        wave.put("fmt ".getBytes(java.nio.charset.StandardCharsets.US_ASCII));
        wave.putInt(16);
        wave.putShort((short)1);
        wave.putShort((short)1);
        wave.putInt(sampleRate);
        wave.putInt(sampleRate * 2);
        wave.putShort((short)2);
        wave.putShort((short)16);
        wave.put("data".getBytes(java.nio.charset.StandardCharsets.US_ASCII));
        wave.putInt(dataBytes);

        int seed = 0x62D3A41B;
        float low = 0.0f;
        for (int i = 0; i < sampleCount; i++) {
            seed ^= seed << 13;
            seed ^= seed >>> 17;
            seed ^= seed << 5;
            float white = ((seed & 0xffff) / 32767.5f) - 1.0f;
            low += 0.19f * (white - low);
            float hiss = (white - low) * 0.72f + white * 0.12f;
            float crackle = ((i % 6200) < 26)
                    ? (((seed >>> 8) & 0xffff) / 32767.5f - 1.0f) * 0.34f : 0.0f;
            float flutter = 0.78f + 0.12f * (float)Math.sin(i * 0.00148f)
                    + 0.08f * (float)Math.sin(i * 0.00331f + 0.7f);
            float edge = Math.min(1.0f, Math.min(i / 240.0f, (sampleCount - 1 - i) / 240.0f));
            float sample = Math.max(-0.95f, Math.min(0.95f, (hiss + crackle) * flutter * edge));
            wave.putShort((short)Math.round(sample * 24500.0f));
        }
        return wave.array();
    }
}
