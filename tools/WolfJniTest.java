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
    private static void town(int[] backpack, String names, int expectedCapacity) {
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
                none, none, backpack, names, new float[5], true);
        check(session != 0);
        try {
            if (backpack.length > 0) {
                float[] state = new float[STATE_FLOATS];
                float[] model = new float[nativeAk47TriangleCount() * 3 * GPU_VERTEX_STRIDE
                        + GPU_VIEWMODEL_METADATA_FLOATS];
                check(nativeStepV2(session, 0f, 0f, 0f, 0f, 0f, 0f,
                        false, false, false, false, false, 0, 5, 1f,
                        new float[0], state, model, new FpsRenderStats().buffer) >= 0);
                check(state[BACKPACK_CAPACITY] == expectedCapacity && state[BACKPACK_ITEM_COUNT] == 21);
                for (int i = 0; i < 21; i++) {
                    int off = BACKPACK_ITEMS_START + i * BACKPACK_ITEM_STRIDE;
                    check(state[off] == i + 1 && state[off + 1] == i + 1 && state[off + 2] == 0);
                }
                System.out.println("Full campaign backpack JNI: 21 preserved slots");
                return;
            }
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

    private static void jackTheRipper(long session) {
        float[] state = new float[STATE_FLOATS];
        float[] modifiers = new float[0];
        float[] out = new FpsRenderStats().buffer;
        int tail = nativeAk47TriangleCount() * 3 * GPU_VERTEX_STRIDE;
        float[] model = new float[tail + GPU_VIEWMODEL_METADATA_FLOATS];
        for (int i = 1; i <= JACK_THE_RIPPER; i++) {
            check(nativeStepV2(session, 0f, 0f, 0f, 0f, 0f, 0f,
                    false, false, false, false, true, 0, 5, 1f,
                    modifiers, state, model, out) >= 0);
            check(state[ACTIVE_WEAPON] == i);
        }
        check(GPU_VIEWMODEL_METADATA_FLOATS == 163 && Math.abs(model[tail] - 0.795f) < 0.001f);
        float revision = state[WEAPON_GEOMETRY_REVISION];
        float[] rest = model.clone();
        // A sentinel in the Java copy must survive animated frames. JNI should
        // update only the trailing socket and palette after the initial upload.
        model[0] = 123f;
        int events = 0;
        for (int frame = 0; frame < 110; frame++) {
            check(nativeStepV2(session, 1f / 60f, 0f, 0f, 0f, 0f, 0f,
                    false, frame == 0, frame == 1, false, false, 0, 5, 1f,
                    modifiers, state, model, out) >= 0);
            check(state[WEAPON_GEOMETRY_REVISION] == revision && model[0] == 123f);
            // This arena has no debris. The volley starts immediately after its count.
            int header = DEBRIS_START;
            check(state[DEBRIS_COUNT] == 0 && state[SHOT_TRACER_DATA_START + 6] == 0);
            if (frame == 0) {
                check(state[header] == 10 && state[header + 1] > 0.9f);
                int p = header + PELLET_FX_HEADER;
                for (int i = 0; i < MAX_PELLET_IMPACTS; i++, p += PELLET_FX_STRIDE) {
                    check(Float.isFinite(state[p]) && Float.isFinite(state[p + 2]));
                    check(Math.abs(state[p + 1] - 9f) < 0.001f);
                    if (i > 0) check(state[p] != state[p - PELLET_FX_STRIDE]
                            || state[p + 2] != state[p + 2 - PELLET_FX_STRIDE]);
                }
            }
            if (frame == 15) check(state[header] == 10 && state[header + 1] < 0.55f);
            if (frame >= 31) check(state[header] == 0 && state[header + 1] == 0);
            if (frame == 2) check(Math.abs(model[tail + 1] - rest[tail + 1]) > 0.04f);
            if (state[EXTRA_AUDIO_FLAGS] != 0) {
                check(state[EXTRA_AUDIO_FLAGS] == 64);
                events++;
            }
        }
        check(events == 3);
        check(nativeStepV2(session, 0f, 0f, 0f, 0f, 0f, 0f,
                false, false, false, false, true, 0, 5, 1f,
                modifiers, state, model, out) >= 0);
        check(state[ACTIVE_WEAPON] == 0 && model[0] != 123f);
        System.out.println("Jack JNI: six slots, animated palette, ten distinct contacts, three fresh cues OK");
    }

    public static void main(String[] args) {
        System.load(args[0]);
        town(new int[0], "", 20);
        int[] full = new int[21 * 8];
        String[] names = new String[21];
        for (int i = 0; i < 21; i++) {
            int off = i * 8;
            full[off] = i + 1;
            full[off + 1] = i + 1;
            full[off + 2] = i + 1;
            full[off + 3] = i + 1;
            names[i] = "Item " + (i + 1);
        }
        // Identical class and similarity keys do not prove the campaign items
        // are interchangeable (e.g. each can carry different custom state).
        full[4] = 1;
        full[8 + 1] = full[1];
        full[8 + 2] = full[2];
        full[8 + 4] = 1;
        town(full, String.join("\n", names), 21); // old, unprefixed layout
        int[] withCapacity = new int[full.length + 1];
        withCapacity[0] = 20; // even an overfull existing save must load intact
        System.arraycopy(full, 0, withCapacity, 1, full.length);
        town(withCapacity, String.join("\n", names), 20);
        long session = nativeCreateV2(true);
        check(session != 0);
        try {
            world(session);
            profile(session);
            jackTheRipper(session);
            System.out.println("Wolf JNI training arena, atlas refresh and render metrics OK");
        } finally {
            nativeDestroy(session);
        }
    }
}
