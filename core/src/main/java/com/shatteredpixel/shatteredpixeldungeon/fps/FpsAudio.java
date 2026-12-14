package com.shatteredpixel.shatteredpixeldungeon.fps;

import com.badlogic.gdx.Gdx;
import com.badlogic.gdx.utils.Base64Coder;

import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;

import java.io.IOException;
import java.util.Arrays;

/**
 * Rust-only sound event adapter for the first-person 3D world.
 *
 * Java may read packaged recordings and forward them through JNI, but it never
 * creates or plays LibGDX Sound instances for FPS-world events. If the native
 * Kira/AAudio backend is unavailable, FPS SFX remain silent while gameplay
 * continues; the ordinary 2D game's audio path is unaffected.
 */
public final class FpsAudio implements AutoCloseable {

    private static final int PLAYABLE_EVENT_FLAGS = RustFpsBridge.EVENT_SHOT
            | RustFpsBridge.EVENT_SAIGA_SHOT | RustFpsBridge.EVENT_MK14_REPORT
            | RustFpsBridge.EVENT_MK14_RELOAD_END | RustFpsBridge.EVENT_RELOAD_STARTED
            | RustFpsBridge.EVENT_MAGAZINE_INSERTED | RustFpsBridge.EVENT_BOLT_RELEASED
            | RustFpsBridge.EVENT_FOOTSTEP;

    private final RustFpsBridge bridge;
    private final boolean nativeMixer;
    private boolean[] lastAcousticGrid;
    private boolean vehicleActive;

    public FpsAudio(RustFpsBridge bridge, int levelWidth, int levelHeight, boolean[] solid) {
        this.bridge = bridge;

        boolean initialized = false;
        RuntimeException initializationError = null;
        try {
            byte[][] shotWaves = readRifleBank();

            byte[] saigaShotWave = readBundledMp3("fps_audio/saiga12_report.mp3.b64");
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
                    saigaShotWave, footstepOneWave, footstepTwoWave, footstepThreeWave,
                    footstepFourWave, footstepFiveWave, footstepSixWave,
                    reloadTake, mechanicalClick, readMk14Report(), readMk14Mechanical());
        } catch (RuntimeException error) {
            initializationError = error;
        }
        nativeMixer = initialized;
        if (nativeMixer) {
            updateAcousticGrid(levelWidth, levelHeight, solid);
        }

        if (!nativeMixer) {
            // Deliberately do not fall back to LibGDX/OpenAL for the 3D world.
            // A silent, playable scene is preferable to a second cartoonish mixer.
            logNativeAudioUnavailable(initializationError);
        }
    }

    private byte[] readMk14Mechanical() {
        String path = "fps_audio/mk14_mechanical.wav";
        if (!Gdx.files.internal(path).exists()) {
            if (Gdx.app != null) {
                Gdx.app.log("FpsAudio", "No dedicated Mk14 mechanics recording; using legacy cue");
            }
            return new byte[0];
        }
        if (Gdx.files.internal(path).length() > 2_000_000) {
            throw new IllegalStateException("Oversized Mk14 mechanics recording: " + path);
        }
        try {
            return FpsReportBank.verifyDedicatedReport(Gdx.files.internal(path).readBytes(),
                    "844a79e88847f978ff7df16ccb9b4fbc74f9103d2b759b69e7a219210d9b9b1d");
        } catch (IOException error) {
            throw new IllegalStateException("Invalid Mk14 mechanics recording: " + path, error);
        }
    }

    private byte[] readMk14Report() {
        String path = "fps_audio/mk14_report.wav";
        if (!Gdx.files.internal(path).exists()) {
            if (Gdx.app != null) {
                Gdx.app.log("FpsAudio", "No dedicated Mk14 recording; using legacy rifle bank");
            }
            return new byte[0];
        }
        if (Gdx.files.internal(path).length() > 2_000_000) {
            throw new IllegalStateException("Oversized dedicated Mk14 recording: " + path);
        }
        byte[] sample = Gdx.files.internal(path).readBytes();
        String checksumPath = path + ".sha256";
        if (!Gdx.files.internal(checksumPath).exists()
                || Gdx.files.internal(checksumPath).length() > 128) {
            throw new IllegalStateException("Missing or invalid Mk14 checksum: " + checksumPath);
        }
        try {
            return FpsReportBank.verifyDedicatedReport(sample,
                    Gdx.files.internal(checksumPath).readString("UTF-8").trim());
        } catch (IOException error) {
            throw new IllegalStateException("Invalid dedicated Mk14 recording: " + path, error);
        }
    }

    private byte[][] readRifleBank() {
        if (Gdx.files.internal(FpsReportBank.ASSET_PATH).exists()) {
            try {
                byte[][] reports = FpsReportBank.read(
                        Gdx.files.internal(FpsReportBank.ASSET_PATH).read());
                if (Gdx.app != null) Gdx.app.log("FpsAudio", "Loaded four verified bodycam AK takes");
                return reports;
            } catch (IOException error) {
                throw new IllegalStateException("Invalid approved bodycam report bank", error);
            }
        }
        // Preserve the original approved recordings until the new bank is packaged.
        if (Gdx.app != null) Gdx.app.log("FpsAudio", "Bodycam bank absent; using original approved AK takes");
        byte[][] reports = new byte[4][];
        for (int take = 0; take < reports.length; take++) {
            reports[take] = readBundledShot(take);
        }
        return reports;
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

    /** Update the live listener and forward only playable, fresh Rust one-shots. */
    public void updateFrame(int flags, float playerX, float playerY, float playerYaw) {
        if (!nativeMixer) {
            return;
        }
        int playableFlags = flags & PLAYABLE_EVENT_FLAGS;
        if (playableFlags == 0) {
            // Existing spatial tails follow the listener even without new sounds.
            bridge.updateNativeAudioListenerPose(playerX, playerY, playerYaw);
            return;
        }
        bridge.playNativeAudioEvents(playableFlags, sfxVolume(), playerX, playerY, playerYaw);
    }

    /** Forward a driving frame (or one final dismount frame) to the Rust mixer. */
    public void updateVehicle(boolean driving, float speed, float maxSpeed,
                              float throttle, boolean impact) {
        if (!nativeMixer || (!driving && !vehicleActive)) {
            return;
        }
        vehicleActive = driving;
        bridge.updateNativeVehicleAudio(driving, speed, maxSpeed, throttle, impact, sfxVolume());
    }

    /** Cut the car immediately on app pause without generating a dismount cue. */
    public void suspendVehicle() {
        vehicleActive = false;
        if (nativeMixer) {
            bridge.suspendNativeVehicleAudio();
        }
    }

    private static float sfxVolume() {
        return SPDSettings.soundFx()
                ? Math.max(0, Math.min(10, SPDSettings.SFXVol())) / 10.0f : 0.0f;
    }

    @Override
    public void close() {
        if (nativeMixer) {
            bridge.shutdownNativeAudio();
        }
    }
}
