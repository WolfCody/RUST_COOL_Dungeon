package com.shatteredpixel.shatteredpixeldungeon.utils;

import java.util.Arrays;

/**
 * Opt-in CPU timestamps and submitted geometry. No GL queries, fences or
 * per-frame allocations. Rust reads the batch on the regular profile step.
 */
public final class FpsRenderStats {
    // frame_profile.rs: 9 legacy values, 6 render metrics, count, then rows.
    static final int WINDOW = 240, HEADER = 16, STRIDE = 6;
    static final int STALL_REPORT = HEADER + STRIDE * WINDOW;
    final float[] buffer = new float[STALL_REPORT + 5];
    // Java-only samples; the native stall report follows all render rows.
    private final float[] devMillis = new float[WINDOW];
    // Separate window: modal HUDs must not dilute the on-foot HUD percentiles.
    private final float[] controlsMillis = new float[WINDOW], readoutsMillis = new float[WINDOW],
            statusMillis = new float[WINDOW], slotsMillis = new float[WINDOW];
    private int gameHudCount;
    private boolean sampledGameHud;
    private long start, worldEnd, hudStart, controlsEnd, statusStart, statusEnd, readoutsEnd;
    private int vertices, submitted, draws, bytes;

    public void begin(long now) {
        start = now;
        sampledGameHud = false;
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

    /** Boundaries of the primary gameplay HUD; menus and inventory do not call this. */
    public void gameHud(long hudStart, long controlsEnd, long statusStart, long statusEnd,
                        long readoutsEnd) {
        this.hudStart = hudStart;
        this.controlsEnd = controlsEnd;
        this.statusStart = statusStart;
        this.statusEnd = statusEnd;
        this.readoutsEnd = readoutsEnd;
        sampledGameHud = true;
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
        if (sampledGameHud && hudStart - worldEnd >= 0 && controlsEnd - hudStart >= 0
                && statusStart - controlsEnd >= 0 && statusEnd - statusStart >= 0
                && readoutsEnd - statusEnd >= 0 && hudEnd - readoutsEnd >= 0) {
            int j = gameHudCount++;
            controlsMillis[j] = (controlsEnd - hudStart) / 1_000_000f;
            readoutsMillis[j] = ((statusStart - controlsEnd) + (readoutsEnd - statusEnd)) / 1_000_000f;
            statusMillis[j] = (statusEnd - statusStart) / 1_000_000f;
            slotsMillis[j] = (hudEnd - readoutsEnd) / 1_000_000f;
        }
    }

    float devP95() {
        return p95(devMillis, (int)buffer[HEADER - 1]);
    }

    String hudBreakdown() {
        int count = gameHudCount;
        if (count == 0) return null;
        return String.format(java.util.Locale.ROOT,
                "HUD p95: Pads %.2f Text %.2f Status %.2f Bar %.2f ms (%d)",
                p95(controlsMillis, count), p95(readoutsMillis, count),
                p95(statusMillis, count), p95(slotsMillis, count), count);
    }

    private static float p95(float[] values, int count) {
        if (count < 1 || count > WINDOW) return 0f;
        // Called only at publication, immediately before reset().
        Arrays.sort(values, 0, count);
        return values[(95 * count + 99) / 100 - 1];
    }

    void reset() {
        // Stale rows beyond count are never included in the next window.
        buffer[0] = buffer[HEADER - 1] = 0f;
        gameHudCount = 0;
        sampledGameHud = false;
    }
}
