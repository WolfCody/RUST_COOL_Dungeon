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
 * Rust decides event timing and generates fallback PCM samples. This class only loads
 * and plays samples; it contains no weapon timers, rules or waveform synthesis.
 */
public final class FpsAudio implements AutoCloseable {

    // v6 stores four independently recorded near-field takes and Rust-generated fallbacks.
    private static final String CACHE_DIRECTORY = "fps-audio-v8/";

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
        for (int take = 0; take < shotWaves.length; take++) {
            shotWaves[take] = readBundledShot(take);
        }

        boolean initialized = false;
        try {
            byte[] reloadTake = Gdx.files.internal("fps_audio/ak47_reload.ogg").readBytes();
            byte[] insertWave = bridge.generateFallbackMechanic(1);
            byte[] boltWave = bridge.generateFallbackMechanic(2);
            initialized = bridge.initializeNativeAudio(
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
                        shotWaves[take]);
            }
            magazineRelease = loadAssetSound("fps_audio/ak47_reload.ogg",
                    "ak47-mag-release.wav", bridge.generateFallbackMechanic(0));
            magazineInsert = loadSound("ak47-mag-insert.wav", bridge.generateFallbackMechanic(1));
            boltRelease = loadSound("ak47-bolt-release.wav", bridge.generateFallbackMechanic(2));
        }
    }

    private byte[] readBundledShot(int take) {
        try {
            String encoded = Gdx.files.internal(
                    "fps_audio/ak47_near_take_0" + (take + 1) + ".wav.b64")
                    .readString("UTF-8").replaceAll("\\s", "");
            byte[] sample = Base64Coder.decode(encoded);
            return isPcmWave(sample) ? enhanceShotWave(sample) : bridge.generateFallbackShot();
        } catch (RuntimeException ignored) {
            return bridge.generateFallbackShot();
        }
    }

    private static boolean isPcmWave(byte[] wave) {
        return wave != null && wave.length > 44
                && wave[0] == 'R' && wave[1] == 'I' && wave[2] == 'F' && wave[3] == 'F'
                && wave[8] == 'W' && wave[9] == 'A' && wave[10] == 'V' && wave[11] == 'E';
    }

    /**
     * Gently raises the perceived level of the bundled rifle recordings without
     * hard clipping their report transient. A restrained low shelf adds body,
     * followed by soft-knee peak compression and a true-peak safety ceiling.
     * Non-PCM or unsupported WAV formats are passed through unchanged.
     */
    private static byte[] enhanceShotWave(byte[] source) {
        if (!isPcmWave(source)) {
            return source;
        }

        int format = 0;
        int channels = 0;
        int sampleRate = 0;
        int bitsPerSample = 0;
        int dataOffset = -1;
        int dataLength = 0;
        int cursor = 12;

        while (cursor + 8 <= source.length) {
            int chunkLength = readInt32Le(source, cursor + 4);
            if (chunkLength < 0 || (long)cursor + 8L + chunkLength > source.length) {
                return source;
            }
            if (source[cursor] == 'f' && source[cursor + 1] == 'm'
                    && source[cursor + 2] == 't' && source[cursor + 3] == ' ') {
                if (chunkLength < 16) {
                    return source;
                }
                format = readUInt16Le(source, cursor + 8);
                channels = readUInt16Le(source, cursor + 10);
                sampleRate = readInt32Le(source, cursor + 12);
                bitsPerSample = readUInt16Le(source, cursor + 22);
            } else if (source[cursor] == 'd' && source[cursor + 1] == 'a'
                    && source[cursor + 2] == 't' && source[cursor + 3] == 'a') {
                dataOffset = cursor + 8;
                dataLength = chunkLength;
            }
            cursor += 8 + chunkLength + (chunkLength & 1);
        }

        if (format != 1 || channels < 1 || sampleRate < 8_000
                || bitsPerSample != 16 || dataOffset < 0 || dataLength < 2) {
            return source;
        }

        int sampleCount = dataLength / 2;
        if ((long)dataOffset + sampleCount * 2L > source.length) {
            return source;
        }

        byte[] enhanced = source.clone();
        float[] processed = new float[sampleCount];
        float[] lowPass = new float[channels];
        float lowShelfAlpha = 1.0f - (float)Math.exp(
                -2.0 * Math.PI * 125.0 / sampleRate);
        float peak = 0.0f;
        final float compressorThreshold = 0.14f;
        final float compressorRatio = 2.4f;
        final float lowShelfAmount = 0.18f;

        for (int index = 0; index < sampleCount; index++) {
            int channel = index % channels;
            int offset = dataOffset + index * 2;
            int raw = (short)((enhanced[offset] & 0xff)
                    | ((enhanced[offset + 1] & 0xff) << 8));
            float sample = raw / 32768.0f;

            lowPass[channel] += lowShelfAlpha * (sample - lowPass[channel]);
            float withBody = sample + lowPass[channel] * lowShelfAmount;
            float magnitude = Math.abs(withBody);
            float compressed = magnitude > compressorThreshold
                    ? compressorThreshold
                            + (magnitude - compressorThreshold) / compressorRatio
                    : magnitude;
            processed[index] = Math.copySign(compressed, withBody);
            peak = Math.max(peak, compressed);
        }

        if (!Float.isFinite(peak) || peak <= 0.000001f) {
            return source;
        }

        float makeupGain = Math.min(2.75f, 0.94f / peak);
        for (int index = 0; index < sampleCount; index++) {
            int value = Math.round(processed[index] * makeupGain * 32767.0f);
            value = Math.max(-32768, Math.min(32767, value));
            int offset = dataOffset + index * 2;
            enhanced[offset] = (byte)(value & 0xff);
            enhanced[offset + 1] = (byte)((value >>> 8) & 0xff);
        }
        return enhanced;
    }

    private static int readUInt16Le(byte[] data, int offset) {
        return (data[offset] & 0xff) | ((data[offset + 1] & 0xff) << 8);
    }

    private static int readInt32Le(byte[] data, int offset) {
        return (data[offset] & 0xff)
                | ((data[offset + 1] & 0xff) << 8)
                | ((data[offset + 2] & 0xff) << 16)
                | (data[offset + 3] << 24);
    }

    /** Play only the one-shot events newly emitted by the Rust simulation. */
    public void playEvents(int flags) {
        // FPS gunshots need a linear master-fader response. The legacy
        // square curve made mid-range SFX settings unnecessarily quiet.
        float volume = SPDSettings.soundFx()
                ? Math.max(0, Math.min(10, SPDSettings.SFXVol())) / 10.0f : 0.0f;
        if (nativeMixer) {
            bridge.playNativeAudioEvents(flags, volume);
            return;
        }
        if ((flags & RustFpsBridge.EVENT_SHOT) != 0 && shots != null && shots.length > 0) {
            Sound selected = shots[shotSequence];
            shotSequence = (shotSequence + 1) % shots.length;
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
                        String encoded = Gdx.files.internal(assetPath)
                                .readString("UTF-8").replaceAll("\\s", "");
                        byte[] decoded = Base64Coder.decode(encoded);
                        wave = isPcmWave(decoded) ? enhanceShotWave(decoded) : fallbackWave;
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
