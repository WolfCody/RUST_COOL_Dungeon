package com.shatteredpixel.shatteredpixeldungeon.utils;

import java.util.Arrays;
import static com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge.*;

/** Exercise the real JNI exports, including a complete 240-interval report. */
public final class WolfJniTest {
    private static void check(boolean ok) {
        if (!ok) throw new AssertionError("Wolf JNI frame or upload mismatch");
    }

    private static void world(long session) {
        int count = nativeWorldMeshVertexCount(session);
        check(count > 0 && count % 3 == 0);
        float[] out = new float[count * GPU_VERTEX_STRIDE];
        float[] bounds = new float[64 * 7];
        int[] empty = new int[0];
        check(nativeCopyWorldUpload(session, out, bounds, empty, empty) == 0);
        float[] original = out.clone();
        int[] tiles = new int[20 * 18]; // Rust training arena
        Arrays.fill(tiles, 17);
        check(nativeCopyWorldUpload(session, out, bounds, tiles, tiles) == 0);
        check(!Arrays.equals(out, original));
        check(nativeCopyWorldUpload(session, out, bounds, empty, empty) == 0);
        check(Arrays.equals(out, original));
        try {
            nativeCopyWorldUpload(session, out, bounds, tiles, empty);
            throw new AssertionError("incomplete visual tables accepted");
        } catch (IllegalArgumentException expected) {
            check(Arrays.equals(out, original));
        }
    }

    // Same legacy 25x19 parking fixture as the dungeon-render surface test.
    private static void town() {
        int w = 25, h = 19, n = w * h;
        int[] tiles = new int[n], direction = new int[n], none = new int[0];
        float[] ceiling = new float[n];
        boolean[] solid = new boolean[n], passable = new boolean[n];
        Arrays.fill(direction, -1);
        Arrays.fill(ceiling, 2.8f);
        for (int cell = 0; cell < n; cell++) {
            int x = cell % w, y = cell / w;
            boolean wall = x == 0 || y == 0 || x == w - 1 || y == h - 1;
            boolean bay = x >= 10 && x < 14 && y >= 4 && y < 6;
            solid[cell] = wall || bay;
            passable[cell] = !solid[cell];
            tiles[cell] = wall ? 4 : bay ? 23 : 1;
        }
        long session = nativeCreateFromLevelV2(w, h, w + 1, -1, 1L, 0, 0,
                1.5f, 1.5f, 0f, 20, 20, new float[n], ceiling, direction, new int[n],
                new float[n], solid, solid, passable, new boolean[n], none, tiles,
                none, none, none, "", new float[5], true);
        check(session != 0);
        try {
            int count = nativeWorldMeshVertexCount(session);
            float[] packed = new float[count * GPU_VERTEX_STRIDE];
            float[] bounds = new float[64 * 7];
            int car = nativeCopyWorldUpload(session, packed, bounds, tiles, tiles);
            check(car > 500 && car < 2500 && car % 3 == 0);
            for (int i = (count - car) * GPU_VERTEX_STRIDE; i < packed.length; i += GPU_VERTEX_STRIDE) {
                check(packed[i] >= 10 && packed[i] <= 14 && packed[i + 11] == 1f);
            }
            int last = 0;
            for (int i = 0; i < bounds.length && bounds[i] > 0; i += 7) {
                check(bounds[i] > last && bounds[i] <= count - car);
                last = (int)bounds[i];
            }
            if (count > 8190) check(last == count - car);
            System.out.println("Town JNI, static vertices " + (count - car) + ", car " + car);
        } finally {
            nativeDestroy(session);
        }
    }

    private static void profile(long session) {
        float[] state = new float[STATE_FLOATS];
        float[] model = new float[nativeAk47TriangleCount() * 3 * GPU_VERTEX_STRIDE
                + GPU_VIEWMODEL_METADATA_FLOATS];
        float[] modifiers = new float[0];
        FpsRenderStats stats = new FpsRenderStats();
        float[] out = stats.buffer;
        Arrays.fill(state, RAT_BILLBOARD_DATA_START, VIEWMODEL_MATRIX_START, -77f);
        for (int i = 0; i <= 240; i++) {
            if (i > 0) {
                stats.begin(0);
                stats.staticDraw(60);
                stats.meshWrite(64);
                stats.worldDone(2_000_000, 120);
                stats.finish(2_500_000);
            }
            check(nativeStepV2(session, 0f, 0f, 0f, 0f, 0f, 0f,
                    false, false, false, false, false, 0, 5, 1f,
                    modifiers, state, model, out) >= 0);
            if (i < 240) check(out[0] == 0f);
        }
        check(out[0] > 0 && out[9] == 2f && out[10] == 0.5f);
        check(out[11] == 50 && out[12] == 1 && out[13] == 256 && out[14] == 256 && out[15] == 240);
        for (int i = RAT_BILLBOARD_DATA_START; i < VIEWMODEL_MATRIX_START; i++) {
            check(state[i] == -77f);
        }
        check(state[VIEWMODEL_MATRIX_START + 15] == 1f && state[DEBRIS_COUNT] == 0f);
        int skipped = VIEWMODEL_MATRIX_START - RAT_BILLBOARD_DATA_START;
        System.out.println("Wolf JNI skipped " + (skipped * 4) + " B per training frame");
        check(nativeResetClock(session));
    }

    public static void main(String[] args) {
        System.load(args[0]);
        town();
        long session = nativeCreateV2(true);
        check(session != 0);
        try {
            world(session);
            profile(session);
            System.out.println("Wolf JNI training arena, atlas refresh and render metrics OK");
        } finally {
            nativeDestroy(session);
        }
    }
}
