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

    // v10 separates unchanged owner-approved recordings from earlier processed caches.
    private static final String CACHE_DIRECTORY = "fps-audio-v10/";

    private final RustFpsBridge bridge;
    private final boolean nativeMixer;
    private final Sound[] shots;
    private final Sound saigaShot;
    private final Sound rifleCasing;
    private final Sound shotgunCasing;
    private final Sound[] footsteps;
    private final Sound magazineRelease;
    private final Sound magazineInsert;
    private final Sound boltRelease;
    private int shotSequence;
    private int footstepSequence;

    public FpsAudio(RustFpsBridge bridge) {
        this.bridge = bridge;
        byte[][] shotWaves = new byte[4][];
        for (int take = 0; take < shotWaves.length; take++) {
            shotWaves[take] = readBundledShot(take);
        }

        byte[] saigaShotWave = bridge.generateSaigaShot();
        byte[] rifleCasingWave = bridge.generateCasing(0);
        byte[] shotgunCasingWave = bridge.generateCasing(1);
        byte[][] footstepWaves = new byte[][] {
                bridge.generateFootstep(0),
                bridge.generateFootstep(1),
                bridge.generateFootstep(2)
        };

        boolean initialized = false;
        try {
            byte[] reloadTake = Gdx.files.internal("fps_audio/ak47_reload.ogg").readBytes();
            byte[] insertWave = bridge.generateFallbackMechanic(1);
            byte[] boltWave = bridge.generateFallbackMechanic(2);
            initialized = bridge.initializeNativeAudio(
                    Gdx.app, shotWaves[0], shotWaves[1], shotWaves[2], shotWaves[3],
                    saigaShotWave, rifleCasingWave, shotgunCasingWave,
                    footstepWaves[0], footstepWaves[1], footstepWaves[2],
                    reloadTake, insertWave, boltWave);
        } catch (RuntimeException ignored) {
            // Keep the LibGDX Sound fallback if an asset or native device is unavailable.
        }
        nativeMixer = initialized;

        if (nativeMixer) {
            // Playback is owned by the Rust Kira mixer; don't keep duplicate OpenAL samples.
            shots = null;
            saigaShot = null;
            rifleCasing = null;
            shotgunCasing = null;
            footsteps = null;
            magazineRelease = null;
            magazineInsert = null;
            boltRelease = null;
        } else {
            shots = new Sound[4];
            for (int take = 0; take < shots.length; take++) {
                shots[take] = loadBundledSound("ak102-near-take-" + (take + 1) + ".wav",
                        "fps_audio/ak47_near_take_0" + (take + 1) + ".wav.b64",
                        shotWaves[take]);
            }
            saigaShot = loadSound("saiga12-shot.wav", saigaShotWave);
            rifleCasing = loadSound("rifle-casing.wav", rifleCasingWave);
            shotgunCasing = loadSound("shotgun-hull.wav", shotgunCasingWave);
            footsteps = new Sound[footstepWaves.length];
            for (int index = 0; index < footsteps.length; index++) {
                footsteps[index] = loadSound("stone-footstep-" + index + ".wav", footstepWaves[index]);
            }
            magazineRelease = loadAssetSound("fps_audio/ak47_reload.ogg",
                    "ak47-mag-release.wav", bridge.generateFallbackMechanic(0));
            magazineInsert = loadSound("ak47-mag-insert.wav", bridge.generateFallbackMechanic(1));
            boltRelease = loadSound("ak47-bolt-release.wav", bridge.generateFallbackMechanic(2));
        }
    }

    private byte[] readBundledShot(int take) {
        String assetPath = "fps_audio/ak47_near_take_0" + (take + 1) + ".wav.b64";
        try {
            String encoded = Gdx.files.internal(assetPath)
                    .readString("UTF-8").replaceAll("\\s", "");
            byte[] sample = Base64Coder.decode(encoded);
            if (!isPcmWave(sample)) {
                throw new IllegalStateException("The approved AK recording is not a valid PCM WAV");
            }
            // Owner-approved source bytes must reach the mixer unchanged.
            return sample;
        } catch (RuntimeException error) {
            String message = "Required AK recording could not be loaded: " + assetPath
                    + ". A synthesized replacement is intentionally disabled.";
            if (Gdx.app != null) {
                Gdx.app.error("FpsAudio", message, error);
            }
            throw new IllegalStateException(message, error);
        }
    }

    private static boolean isPcmWave(byte[] wave) {
        return wave != null && wave.length > 44
                && wave[0] == 'R' && wave[1] == 'I' && wave[2] == 'F' && wave[3] == 'F'
                && wave[8] == 'W' && wave[9] == 'A' && wave[10] == 'V' && wave[11] == 'E';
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
        play(saigaShot, flags, RustFpsBridge.EVENT_SAIGA_SHOT, volume);
        play(rifleCasing, flags, RustFpsBridge.EVENT_RIFLE_CASING, volume);
        play(shotgunCasing, flags, RustFpsBridge.EVENT_SHOTGUN_HULL, volume);
        if (footsteps != null && footsteps.length > 0
                && (flags & RustFpsBridge.EVENT_FOOTSTEP) != 0) {
            Sound selectedStep = footsteps[footstepSequence];
            footstepSequence = (footstepSequence + 1) % footsteps.length;
            play(selectedStep, flags, RustFpsBridge.EVENT_FOOTSTEP, volume);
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
                        wave = isPcmWave(decoded) ? decoded : fallbackWave;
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
        dispose(saigaShot);
        dispose(rifleCasing);
        dispose(shotgunCasing);
        if (footsteps != null) {
            for (Sound sound : footsteps) {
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
