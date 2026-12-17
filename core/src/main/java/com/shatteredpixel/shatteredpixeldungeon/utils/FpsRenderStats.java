package com.shatteredpixel.shatteredpixeldungeon.utils;

import java.util.Arrays;

/**
 * Opt-in CPU timestamps and submitted geometry. No GL queries, fences or
 * per-frame allocations. Rust reads the batch on the regular profile step.
 */
public final class FpsRenderStats {
    // frame_profile.rs: 9 legacy values, 6 render metrics, count, then rows.
    static final int WINDOW = 240, HEADER = 16, STRIDE = 6;
    final float[] buffer = new float[HEADER + STRIDE * WINDOW];
    // Java-only samples; the existing 1456-float JNI packet is unchanged.
    private final float[] devMillis = new float[WINDOW];
    private long start, worldEnd;
    private int vertices, submitted, draws, bytes;

    public void begin(long now) {
        start = now;
        vertices = submitted = draws = bytes = 0;
    }

    public void staticDraw(int count) {
        submitted += count;
        draws++;
    }

    public void meshWrite(int floats) {
        bytes += floats * Float.BYTES;
    }

    public void worldDone(long now, int totalVertices) {
        worldEnd = now;
        vertices = totalVertices;
    }

    public void finish(long hudEnd) {
        finish(hudEnd, hudEnd);
    }

    public void finish(long hudEnd, long devEnd) {
        int row = (int) buffer[HEADER - 1];
        if (row >= WINDOW || vertices <= 0 || submitted > vertices
                || worldEnd - start < 0 || hudEnd - worldEnd < 0
                || devEnd - hudEnd < 0) return;
        int base = HEADER + STRIDE * row;
        buffer[base] = (worldEnd - start) / 1_000_000f;
        buffer[base + 1] = (hudEnd - worldEnd) / 1_000_000f;
        devMillis[row] = (devEnd - hudEnd) / 1_000_000f;
        buffer[base + 2] = submitted;
        buffer[base + 3] = vertices;
        buffer[base + 4] = draws;
        buffer[base + 5] = bytes;
        buffer[HEADER - 1] = row + 1;
    }

    float devP95() {
        int count = (int)buffer[HEADER - 1];
        if (count < 1 || count > WINDOW) return 0f;
        // Called only at publication, immediately before reset().
        Arrays.sort(devMillis, 0, count);
        return devMillis[(95 * count + 99) / 100 - 1];
    }

    void reset() {
        // Stale rows beyond count are never included in the next window.
        buffer[0] = buffer[HEADER - 1] = 0f;
    }
}
