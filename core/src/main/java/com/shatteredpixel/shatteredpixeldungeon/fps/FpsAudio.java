package com.shatteredpixel.shatteredpixeldungeon.fps;

import com.badlogic.gdx.Gdx;
import com.badlogic.gdx.utils.Base64Coder;

import java.util.Arrays;
import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;

/**
 * Rust-only sound event adapter for the first-person 3D world.
 *
 * Java may read packaged recordings and forward them through JNI, but it never
 * creates or plays LibGDX Sound instances for FPS-world events. If the native
 * Kira/AAudio backend is unavailable, FPS SFX remain silent while gameplay
 * continues; the ordinary 2D game's audio path is unaffected.
 */
public final class FpsAudio implements AutoCloseable {

    private final RustFpsBridge bridge;
    private final boolean nativeMixer;
    private boolean[] lastAcousticGrid;

    public FpsAudio(RustFpsBridge bridge, int levelWidth, int levelHeight, boolean[] solid) {
        this.bridge = bridge;

        boolean initialized = false;
        try {
            byte[][] shotWaves = new byte[4][];
            for (int take = 0; take < shotWaves.length; take++) {
                shotWaves[take] = readBundledShot(take);
            }

            byte[] saigaShotWave = readBundledMp3("fps_audio/saiga12_report.mp3.b64");
            byte[][] rifleCasingTakes = new byte[5][];
            for (int take = 0; take < rifleCasingTakes.length; take++) {
                rifleCasingTakes[take] = readBundledMp3(
                        "fps_audio/casing_drop_0" + (take + 1) + ".mp3.b64");
            }
            // Casing playback is intentionally disabled. The legacy Rust JNI generator
            // now returns an empty array, so do not call it during mixer initialization.
            byte[] shotgunCasingWave = new byte[0];
            byte[] footstepOneWave = readBundledOgg("fps_audio/fantozzi_stonel1.ogg.b64");
            byte[] footstepTwoWave = readBundledOgg("fps_audio/fantozzi_stonel2.ogg.b64");
            byte[] footstepThreeWave = readBundledOgg("fps_audio/fantozzi_stonel3.ogg.b64");
            byte[] footstepFourWave = readBundledOgg("fps_audio/fantozzi_stoner1.ogg.b64");
            byte[] footstepFiveWave = readBundledOgg("fps_audio/fantozzi_stoner2.ogg.b64");
            byte[] footstepSixWave = readBundledOgg("fps_audio/fantozzi_stoner3.ogg.b64");
            byte[] reloadTake = Gdx.files.internal("fps_audio/ak47_reload.ogg").readBytes();
            byte[] mechanicalClick = readBundledOgg("fps_audio/ak47_click.ogg.b64");

            initialized = bridge.initializeNativeAudio(
                    Gdx.app, shotWaves[0], shotWaves[1], shotWaves[2], shotWaves[3],
                    saigaShotWave, rifleCasingTakes[0], rifleCasingTakes[1],
                    rifleCasingTakes[2], rifleCasingTakes[3], rifleCasingTakes[4],
                    shotgunCasingWave, footstepOneWave, footstepTwoWave, footstepThreeWave,
                    footstepFourWave, footstepFiveWave, footstepSixWave,
                    reloadTake, mechanicalClick);
        } catch (RuntimeException error) {
            logNativeAudioUnavailable(error);
        }
        nativeMixer = initialized;
        if (nativeMixer) {
            updateAcousticGrid(levelWidth, levelHeight, solid);
        }

        if (!nativeMixer) {
            // Deliberately do not fall back to LibGDX/OpenAL for the 3D world.
            // A silent, playable scene is preferable to a second cartoonish mixer.
            logNativeAudioUnavailable(null);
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
            // Preserve the attributed CC0 recording bytes; processing belongs in Rust/Kira.
            return sample;
        } catch (RuntimeException error) {
            String message = "Required AK recording could not be loaded: " + assetPath;
            throw new IllegalStateException(message, error);
        }
    }

    private byte[] readBundledMp3(String assetPath) {
        try {
            String encoded = Gdx.files.internal(assetPath)
                    .readString("UTF-8").replaceAll("\\s", "");
            byte[] sample = Base64Coder.decode(encoded);
            if (sample.length < 128 || sample[0] != 'I'
                    || sample[1] != 'D' || sample[2] != '3') {
                throw new IllegalStateException("The bundled recording is not MP3 data");
            }
            return sample;
        } catch (RuntimeException error) {
            throw new IllegalStateException(
                    "Required MP3 recording could not be loaded: " + assetPath, error);
        }
    }

    private byte[] readBundledOgg(String assetPath) {
        try {
            String encoded = Gdx.files.internal(assetPath)
                    .readString("UTF-8").replaceAll("\\s", "");
            byte[] sample = Base64Coder.decode(encoded);
            if (sample.length < 32 || sample[0] != 'O' || sample[1] != 'g'
                    || sample[2] != 'g' || sample[3] != 'S') {
                throw new IllegalStateException("The approved mechanical recording is not OGG data");
            }
            return sample;
        } catch (RuntimeException error) {
            throw new IllegalStateException(
                    "Required AK mechanical recording could not be loaded: " + assetPath, error);
        }
    }

    private static boolean isPcmWave(byte[] wave) {
        return wave != null && wave.length > 44
                && wave[0] == 'R' && wave[1] == 'I' && wave[2] == 'F' && wave[3] == 'F'
                && wave[8] == 'W' && wave[9] == 'A' && wave[10] == 'V' && wave[11] == 'E';
    }

    private static void logNativeAudioUnavailable(RuntimeException error) {
        if (Gdx.app == null) {
            return;
        }
        String message = "Rust/Kira FPS audio is unavailable; 3D-world sounds are disabled "
                + "instead of falling back to LibGDX.";
        if (error == null) {
            Gdx.app.error("FpsAudio", message);
        } else {
            Gdx.app.error("FpsAudio", message, error);
        }
    }

    /**
     * Send level collision topology only when it changes. The JNI call copies
     * primitive cells; all tracing, filtering and room classification stay in Rust.
     */
    public void updateAcousticGrid(int width, int height, boolean[] solid) {
        if (!nativeMixer || solid == null || width <= 0 || height <= 0
                || (long)width * height != solid.length) {
            return;
        }
        if (Arrays.equals(lastAcousticGrid, solid)) {
            return;
        }
        bridge.updateNativeAudioAcousticGrid(width, height, solid);
        lastAcousticGrid = solid.clone();
    }

    /**
     * Keep the spatial listener attached to the current first-person camera.
     * This does not start sounds and is safe to call on frames with no events.
     */
    public void updateListenerPose(float playerX, float playerY, float playerYaw) {
        if (nativeMixer) {
            bridge.updateNativeAudioListenerPose(playerX, playerY, playerYaw);
        }
    }

    /** Play only the one-shot events emitted by the Rust simulation. */
    public void playEvents(int flags, float playerX, float playerY, float playerYaw) {
        if (!nativeMixer || flags == 0) {
            return;
        }
        float volume = SPDSettings.soundFx()
                ? Math.max(0, Math.min(10, SPDSettings.SFXVol())) / 10.0f : 0.0f;
        bridge.playNativeAudioEvents(flags, volume, playerX, playerY, playerYaw);
    }

    @Override
    public void close() {
        if (nativeMixer) {
            bridge.shutdownNativeAudio();
        }
    }
}
