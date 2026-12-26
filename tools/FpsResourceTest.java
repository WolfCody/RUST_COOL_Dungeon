// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.badlogic.gdx.Application;
import com.badlogic.gdx.Audio;
import com.badlogic.gdx.Files;
import com.badlogic.gdx.Gdx;
import com.badlogic.gdx.audio.Sound;
import com.badlogic.gdx.files.FileHandle;
import com.badlogic.gdx.graphics.GL20;
import com.badlogic.gdx.graphics.Mesh;
import com.badlogic.gdx.utils.GdxNativesLoader;
import java.lang.reflect.Proxy;
import java.nio.file.Path;

/** Real native mesh storage with a recording GL backend, no Android context. */
public final class FpsResourceTest {
    private static void check(boolean ok) {
        if (!ok) throw new AssertionError();
    }

    private static void testRadio(Path save) {
        int[] calls = new int[3];
        Sound sound = (Sound) Proxy.newProxyInstance(Sound.class.getClassLoader(),
                new Class<?>[]{Sound.class}, (proxy, method, args) -> {
                    switch (method.getName()) {
                        case "loop": return ++calls[0] == 1 ? -1L : 5L;
                        case "stop": calls[1]++; throw new IllegalStateException("device lost");
                        case "dispose": calls[2]++; throw new IllegalStateException("device lost");
                        default: throw new AssertionError(method);
                    }
                });
        FileHandle file = new FileHandle(save.resolve("wolf_radio_static.wav").toFile());
        file.writeBytes(new byte[]{1}, false);
        Gdx.files = (Files) Proxy.newProxyInstance(Files.class.getClassLoader(),
                new Class<?>[]{Files.class}, (proxy, method, args) -> file);
        Gdx.audio = (Audio) Proxy.newProxyInstance(Audio.class.getClassLoader(),
                new Class<?>[]{Audio.class}, (proxy, method, args) -> {
                    throw new IllegalStateException("no sound device");
                });
        try (FpsRadioStatic radio = FpsRadioStatic.load()) {
            radio.play();
            radio.stop();
        }
        check(file.length() == 35324 && file.readBytes()[0] == 'R');
        Gdx.audio = (Audio) Proxy.newProxyInstance(Audio.class.getClassLoader(),
                new Class<?>[]{Audio.class}, (proxy, method, args) -> sound);
        FpsRadioStatic radio = FpsRadioStatic.load();
        radio.play(); // backend busy
        radio.play();
        radio.play(); // no overlapping loop
        radio.close();
        radio.close();
        radio.play();
        check(calls[0] == 2 && calls[1] == 1 && calls[2] == 1);
    }

    private static void testRadioRecovery(Path save) {
        FileHandle file = new FileHandle(save.resolve("wolf_radio_static.wav").toFile());
        check(file.delete());
        int[] calls = new int[4];
        Gdx.app = (Application) Proxy.newProxyInstance(Application.class.getClassLoader(),
                new Class<?>[]{Application.class}, (proxy, method, args) -> {
                    if (method.getName().equals("error")) calls[3]++;
                    return null;
                });
        Sound recovering = (Sound) Proxy.newProxyInstance(Sound.class.getClassLoader(),
                new Class<?>[]{Sound.class}, (proxy, method, args) -> {
                    switch (method.getName()) {
                        case "loop":
                            if (++calls[0] == 1) throw new IllegalStateException("transient error");
                            return 7L;
                        case "stop": calls[1]++; return null;
                        case "dispose": calls[2]++; return null;
                        default: throw new AssertionError(method);
                    }
                });
        Gdx.files = (Files) Proxy.newProxyInstance(Files.class.getClassLoader(),
                new Class<?>[]{Files.class}, (proxy, method, args) -> file);
        Gdx.audio = (Audio) Proxy.newProxyInstance(Audio.class.getClassLoader(),
                new Class<?>[]{Audio.class}, (proxy, method, args) -> recovering);
        try (FpsRadioStatic radio = FpsRadioStatic.load()) {
            check(file.length() == 35324);
            radio.stop();
            radio.play();
            radio.play();
            radio.stop();
            radio.play();
        } finally {
            Gdx.app = null;
        }
        check(calls[0] == 3 && calls[1] == 2 && calls[2] == 1 && calls[3] == 1);
    }

    private static void testBuffers() {
        GdxNativesLoader.load();
        int[] buffers = new int[2];
        Gdx.gl = Gdx.gl20 = (GL20) Proxy.newProxyInstance(GL20.class.getClassLoader(),
                new Class<?>[]{GL20.class}, (proxy, method, args) -> {
                    if (method.getName().equals("glGenBuffer")) return ++buffers[0];
                    if (method.getName().equals("glDeleteBuffer")) buffers[1]++;
                    return null;
                });
        for (int limit : new int[]{4608, 6912, 16384}) {
            Mesh m = FpsGpuRenderer.ensureBatch(null, 0, limit);
            check(m == null);
            m = FpsGpuRenderer.ensureBatch(m, 108, limit);
            check(m.getMaxVertices() == 256 && m.getVertexSize() == 48);
            check(m == FpsGpuRenderer.ensureBatch(m, 256, limit));
            check(m == FpsGpuRenderer.ensureBatch(m, 0, limit));
            m = FpsGpuRenderer.ensureBatch(m, 288, limit);
            check(m.getMaxVertices() == 512);
            m = FpsGpuRenderer.ensureBatch(m, limit, limit);
            check(m.getMaxVertices() == limit);
            m.setVertices(new float[limit * 12]);
            check(m.getNumVertices() == limit);
            for (int invalid : new int[]{-1, limit + 1}) {
                try {
                    FpsGpuRenderer.ensureBatch(m, invalid, limit);
                    throw new AssertionError();
                } catch (IllegalArgumentException expected) {
                    check(m.getNumVertices() == limit);
                }
            }
            m.dispose();
        }
        check(buffers[0] > 0 && buffers[0] == buffers[1]);
        float[] fx = new float[4609 * 12];
        fx[0] = Float.NaN;
        check(!FpsGpuRenderer.validSceneFx(fx, 0));
        fx[0] = 2f;
        fx[4] = -1f;
        check(FpsGpuRenderer.validSceneFx(fx, 0));
        check(FpsGpuRenderer.validSceneFx(fx, 4608 * 12));
        check(!FpsGpuRenderer.validSceneFx(fx, -36));
        check(!FpsGpuRenderer.validSceneFx(fx, 4608 * 12 + 36));
        check(!FpsGpuRenderer.validSceneFx(fx, 37));
        check(!FpsGpuRenderer.validSceneFx(new float[12], 36));
        fx[4] = Float.POSITIVE_INFINITY;
        check(!FpsGpuRenderer.validSceneFx(fx, 36));
    }

    public static void main(String[] args) {
        testRadio(Path.of(args[0]));
        testRadioRecovery(Path.of(args[0]));
        testBuffers();
        System.out.println("PASS: radio failures, mesh growth, disposal and FX headers");
    }
}
