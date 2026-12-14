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

    private static void profile(long session) {
        float[] state = new float[STATE_FLOATS];
        float[] model = new float[nativeAk47TriangleCount() * 3 * GPU_VERTEX_STRIDE
                + GPU_VIEWMODEL_METADATA_FLOATS];
        float[] modifiers = new float[0];
        FpsRenderStats stats = new FpsRenderStats();
        float[] out = stats.buffer;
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
        check(nativeResetClock(session));
    }

    public static void main(String[] args) {
        System.load(args[0]);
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
