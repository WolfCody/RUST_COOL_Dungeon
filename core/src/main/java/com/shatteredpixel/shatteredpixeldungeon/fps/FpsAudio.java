package com.shatteredpixel.shatteredpixeldungeon.fps;

import com.badlogic.gdx.Gdx;
import com.badlogic.gdx.audio.Sound;
import com.badlogic.gdx.files.FileHandle;
import com.badlogic.gdx.utils.Base64Coder;
import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;

/**
 * Recorded AK-47 shot and reload samples for Rust-owned FPS events.
 *
 * Rust decides when a shot or reload phase occurs. This class only loads,
 * synthesizes safe fallbacks and plays samples; it contains no weapon timers or rules.
 */
public final class FpsAudio implements AutoCloseable {

    private static final int SAMPLE_RATE = 22_050;
    // v4 forces old installs to replace previously cached synthesized fallbacks
    // with the bundled CC0 field recording and current reload samples.
    private static final String CACHE_DIRECTORY = "fps-audio-v5/";

    private final RustFpsBridge bridge;
    private final boolean nativeMixer;
    private final Sound[] shots;
    private final Sound magazineRelease;
    private final Sound magazineInsert;
    private final Sound boltRelease;
    private int shotSequence;

    public FpsAudio(RustFpsBridge bridge) {
        this.bridge = bridge;
        byte[][] shotWaves = new byte[4][];
        boolean loadedRecordings = true;
        for (int take = 0; take < shotWaves.length; take++) {
            shotWaves[take] = readBundledShot(take);
            loadedRecordings &= shotWaves[take] != null;
        }

        boolean initialized = false;
        try {
            byte[] reloadTake = Gdx.files.internal("fps_audio/ak47_reload.ogg").readBytes();
            byte[] insertWave = synthesizeMechanic(1);
            byte[] boltWave = synthesizeMechanic(2);
            initialized = loadedRecordings && bridge.initializeNativeAudio(
                    Gdx.app, shotWaves[0], shotWaves[1], shotWaves[2], shotWaves[3],
                    reloadTake, insertWave, boltWave);
        } catch (RuntimeException ignored) {
            // Keep the LibGDX Sound fallback if an asset or native device is unavailable.
        }
        nativeMixer = initialized;

        if (nativeMixer) {
            // Playback is owned by the Rust Kira mixer; don't keep duplicate OpenAL samples.
            shots = null;
            magazineRelease = null;
            magazineInsert = null;
            boltRelease = null;
        } else {
            shots = new Sound[4];
            for (int take = 0; take < shots.length; take++) {
                shots[take] = loadBundledSound("ak47-near-take-" + (take + 1) + ".wav",
                        "fps_audio/ak47_near_take_0" + (take + 1) + ".wav.b64",
                        shotWaves[take] != null ? shotWaves[take] : synthesizeShot());
            }
            magazineRelease = loadAssetSound("fps_audio/ak47_reload.ogg",
                    "ak47-mag-release.wav", synthesizeMechanic(0));
            magazineInsert = loadSound("ak47-mag-insert.wav", synthesizeMechanic(1));
            boltRelease = loadSound("ak47-bolt-release.wav", synthesizeMechanic(2));
        }
    }

    private static byte[] readBundledShot(int take) {
        try {
            String encoded = Gdx.files.internal(
                    "fps_audio/ak47_near_take_0" + (take + 1) + ".wav.b64")
                    .readString("UTF-8").replaceAll("\\s", "");
            return Base64Coder.decode(encoded);
        } catch (RuntimeException ignored) {
            return synthesizeShot();
        }
    }

    /** Play only the one-shot events newly emitted by the Rust simulation. */
    public void playEvents(int flags) {
        float volume = SPDSettings.soundFx()
                ? SPDSettings.SFXVol() * SPDSettings.SFXVol() / 100.0f : 0.0f;
        if (nativeMixer) {
            bridge.playNativeAudioEvents(flags, volume);
            return;
        }
        if ((flags & RustFpsBridge.EVENT_SHOT) != 0 && shots != null && shots.length > 0) {
            Sound selected = shots[shotSequence++ % shots.length];
            play(selected, flags, RustFpsBridge.EVENT_SHOT, volume);
        }
        play(magazineRelease, flags, RustFpsBridge.EVENT_RELOAD_STARTED, volume);
        play(magazineInsert, flags, RustFpsBridge.EVENT_MAGAZINE_INSERTED, volume);
        play(boltRelease, flags, RustFpsBridge.EVENT_BOLT_RELEASED, volume);
    }

    private static void play(Sound sound, int flags, int event, float volume) {
        if (sound != null && volume > 0.0f && (flags & event) != 0) {
            sound.play(volume);
        }
    }

    private static Sound loadBundledSound(String name, String assetPath, byte[] fallbackWave) {
        try {
            FileHandle file = Gdx.files.local(CACHE_DIRECTORY + name);
            file.parent().mkdirs();
            if (!file.exists()) {
                byte[] wave = fallbackWave;
                if (assetPath != null) {
                    try {
                        String encoded = Gdx.files.internal(assetPath).readString("UTF-8").trim();
                        wave = normalizePcmWave(Base64Coder.decode(encoded));
                    } catch (RuntimeException ignored) {
                        // Retain the generated fallback if the bundled recording cannot be read.
                    }
                }
                file.writeBytes(wave, false);
            }
            return Gdx.audio.newSound(file);
        } catch (RuntimeException error) {
            // Missing audio support must not prevent the FPS scene from starting.
            return null;
        }
    }

    /** Raise the bundled 16-bit PCM field recording close to full digital range
     * without changing its timing or flattening its transient dynamics. */
    private static byte[] normalizePcmWave(byte[] wave) {
        if (wave == null || wave.length <= 44
                || wave[0] != 'R' || wave[1] != 'I' || wave[2] != 'F' || wave[3] != 'F'
                || wave[22] != 1 || wave[23] != 0 || wave[34] != 16 || wave[35] != 0) {
            return wave;
        }

        int peak = 0;
        for (int i = 44; i + 1 < wave.length; i += 2) {
            int sample = (short)((wave[i] & 0xff) | (wave[i + 1] << 8));
            peak = Math.max(peak, Math.abs(sample));
        }
        if (peak == 0) {
            return wave;
        }

        float gain = Math.min(1.55f, 31_100.0f / peak);
        if (gain <= 1.001f) {
            return wave;
        }
        byte[] normalized = wave.clone();
        for (int i = 44; i + 1 < normalized.length; i += 2) {
            int sample = (short)((normalized[i] & 0xff) | (normalized[i + 1] << 8));
            int amplified = Math.max(Short.MIN_VALUE,
                    Math.min(Short.MAX_VALUE, Math.round(sample * gain)));
            normalized[i] = (byte)(amplified & 0xff);
            normalized[i + 1] = (byte)((amplified >>> 8) & 0xff);
        }
        return normalized;
    }

    private static Sound loadAssetSound(String assetPath, String fallbackName, byte[] fallbackWave) {
        try {
            return Gdx.audio.newSound(Gdx.files.internal(assetPath));
        } catch (RuntimeException error) {
            // Preserve a working reload sound if the packaged OGG is unavailable.
            return loadSound(fallbackName, fallbackWave);
        }
    }

    private static Sound loadSound(String name, byte[] generatedWave) {
        try {
            FileHandle file = Gdx.files.local(CACHE_DIRECTORY + name);
            file.parent().mkdirs();
            if (!file.exists()) {
                file.writeBytes(generatedWave, false);
            }
            return Gdx.audio.newSound(file);
        } catch (RuntimeException error) {
            // Missing audio support must not prevent the FPS scene from starting.
            return null;
        }
    }

    private static byte[] synthesizeShot() {
        final float duration = 0.43f;
        final int count = Math.max(1, (int)(SAMPLE_RATE * duration));
        final short[] samples = new short[count];
        int random = 0x41C64E6D;

        for (int i = 0; i < count; i++) {
            float time = i / (float)SAMPLE_RATE;
            random ^= random << 13;
            random ^= random >>> 17;
            random ^= random << 5;
            float noise = ((random & 0xffff) / 32767.5f) - 1.0f;

            // A sharp muzzle crack over a heavier receiver/body impulse.
            float crackTransient = noise * 0.48f * (float)Math.exp(-time * 92.0f);
            float bodyEnvelope = (float)Math.exp(-time * 8.8f);
            float body = (float)Math.sin(2.0 * Math.PI * 92.0 * time) * 0.43f * bodyEnvelope;
            float receiver = (float)Math.sin(2.0 * Math.PI * 178.0 * time) * 0.18f
                    * (float)Math.exp(-time * 17.0f);
            float metallic = (float)Math.sin(2.0 * Math.PI * 1_180.0 * time) * 0.095f
                    * (float)Math.exp(-time * 24.0f);
            float roomNoise = noise * 0.10f * (float)Math.exp(-time * 21.0f);

            float echo = 0.0f;
            if (time > 0.085f) {
                float delay = time - 0.085f;
                echo += (float)Math.sin(2.0 * Math.PI * 112.0 * delay) * 0.16f
                        * (float)Math.exp(-delay * 15.0f);
            }
            if (time > 0.175f) {
                float delay = time - 0.175f;
                echo += (float)Math.sin(2.0 * Math.PI * 78.0 * delay) * 0.085f
                        * (float)Math.exp(-delay * 18.0f);
            }

            samples[i] = toPcm(crackTransient + body + receiver + metallic + roomNoise + echo);
        }
        return toWave(samples);
    }

    /**
     * 0 = magazine release, 1 = magazine insertion, 2 = charging-handle release.
     * Each sample has a different click/scrape/thud envelope.
     */
    private static byte[] synthesizeMechanic(int kind) {
        final float duration = kind == 1 ? 0.29f : 0.24f;
        final int count = Math.max(1, (int)(SAMPLE_RATE * duration));
        final short[] samples = new short[count];
        int random = 0x6D2B79F5 ^ (kind * 0x9E3779B9);

        for (int i = 0; i < count; i++) {
            float time = i / (float)SAMPLE_RATE;
            random ^= random << 13;
            random ^= random >>> 17;
            random ^= random << 5;
            float noise = ((random & 0xffff) / 32767.5f) - 1.0f;
            float value;

            if (kind == 0) {
                // A springy latch click, followed by a short metallic scrape.
                value = click(time, 0.012f, 0.070f, 0.22f, 1_650.0f)
                        + click(time, 0.105f, 0.045f, 0.16f, 920.0f);
                if (time > 0.025f && time < 0.115f) {
                    float phase = (time - 0.025f) / 0.09f;
                    value += noise * 0.12f * (float)Math.sin(Math.PI * phase);
                    value += (float)Math.sin(2.0 * Math.PI * (1_050.0f - 480.0f * phase) * time)
                            * 0.075f * (float)Math.sin(Math.PI * phase);
                }
            } else if (kind == 1) {
                // The fresh magazine seats with a low polymer/metal thud and two retaining clicks.
                value = click(time, 0.018f, 0.075f, 0.22f, 138.0f)
                        + click(time, 0.105f, 0.050f, 0.20f, 1_320.0f)
                        + click(time, 0.168f, 0.035f, 0.10f, 2_050.0f);
                value += noise * 0.075f * (float)Math.exp(-Math.abs(time - 0.12f) * 45.0f);
            } else {
                // Charging handle travel: short metallic sliding friction, then a hard release.
                if (time > 0.015f && time < 0.135f) {
                    float phase = (time - 0.015f) / 0.12f;
                    float envelope = (float)Math.sin(Math.PI * phase);
                    float sweep = 470.0f + phase * 1_050.0f;
                    value = noise * 0.15f * envelope
                            + (float)Math.sin(2.0 * Math.PI * sweep * time) * 0.09f * envelope;
                } else {
                    value = 0.0f;
                }
                value += click(time, 0.148f, 0.060f, 0.24f, 1_480.0f);
                value += click(time, 0.194f, 0.035f, 0.08f, 2_100.0f);
            }

            samples[i] = toPcm(value);
        }
        return toWave(samples);
    }

    private static float click(float time, float start, float decay, float amplitude, float frequency) {
        float local = time - start;
        if (local < 0.0f) {
            return 0.0f;
        }
        float envelope = (float)Math.exp(-local / Math.max(0.001f, decay));
        float fundamental = (float)Math.sin(2.0 * Math.PI * frequency * local);
        float overtone = (float)Math.sin(2.0 * Math.PI * frequency * 2.37f * local);
        return amplitude * envelope * (0.72f * fundamental + 0.28f * overtone);
    }

    private static short toPcm(float sample) {
        // Soft clipping keeps the transient punchy without hard digital clipping.
        float clipped = (float)Math.tanh(sample * 1.35f) / (float)Math.tanh(1.35f);
        return (short)Math.round(Math.max(-1.0f, Math.min(1.0f, clipped)) * 30_500.0f);
    }

    private static byte[] toWave(short[] samples) {
        int dataLength = samples.length * 2;
        byte[] wave = new byte[44 + dataLength];
        ascii(wave, 0, "RIFF");
        littleInt(wave, 4, 36 + dataLength);
        ascii(wave, 8, "WAVE");
        ascii(wave, 12, "fmt ");
        littleInt(wave, 16, 16);
        littleShort(wave, 20, 1); // PCM
        littleShort(wave, 22, 1); // Mono
        littleInt(wave, 24, SAMPLE_RATE);
        littleInt(wave, 28, SAMPLE_RATE * 2);
        littleShort(wave, 32, 2);
        littleShort(wave, 34, 16);
        ascii(wave, 36, "data");
        littleInt(wave, 40, dataLength);

        for (int i = 0; i < samples.length; i++) {
            littleShort(wave, 44 + i * 2, samples[i]);
        }
        return wave;
    }

    private static void ascii(byte[] target, int offset, String text) {
        for (int i = 0; i < text.length(); i++) {
            target[offset + i] = (byte)text.charAt(i);
        }
    }

    private static void littleInt(byte[] target, int offset, int value) {
        target[offset] = (byte)(value & 0xff);
        target[offset + 1] = (byte)((value >>> 8) & 0xff);
        target[offset + 2] = (byte)((value >>> 16) & 0xff);
        target[offset + 3] = (byte)((value >>> 24) & 0xff);
    }

    private static void littleShort(byte[] target, int offset, int value) {
        target[offset] = (byte)(value & 0xff);
        target[offset + 1] = (byte)((value >>> 8) & 0xff);
    }

    @Override
    public void close() {
        if (nativeMixer) {
            bridge.shutdownNativeAudio();
            return;
        }
        if (shots != null) {
            for (Sound sound : shots) {
                dispose(sound);
            }
        }
        dispose(magazineRelease);
        dispose(magazineInsert);
        dispose(boltRelease);
    }

    private static void dispose(Sound sound) {
        if (sound != null) {
            sound.dispose();
        }
    }
}
