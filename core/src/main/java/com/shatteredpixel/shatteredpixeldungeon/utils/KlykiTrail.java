// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.utils;

/** Small, frame-rate-independent visual ribbon attached to the imported sickle edge.
 * Model-space samples keep camera motion from painting a false trail. No gameplay
 * data, native calls, textures, per-frame allocations, or persistent save state. */
public final class KlykiTrail {
    // Preserve comparable history at 30/60/120/240 Hz without per-frame allocation.
    private static final int CAPACITY = 26;
    private static final float LIFE = 0.105f;
    public static final float MAX_ALPHA = .54f;
    private static final int STRIDE = 7;
    public static final int MAX_FLOATS = (CAPACITY - 1) * 6 * STRIDE;
    private final float[] edges = new float[CAPACITY * 6];
    private final float[] age = new float[CAPACITY];
    private final float[] next = new float[6];
    private int count, active = -1;

    public void clear() {
        count = 0;
        active = -1;
    }

    public int update(float marker, float dt, float[] palette, int offset,
                      float[] model, float[] out) {
        int blade = marker == -1f ? 5 : marker == -2f ? 6 : -1;
        if (blade < 0 || !Float.isFinite(dt) || dt <= 0f || dt > LIFE) {
            clear();
            return 0;
        }
        if (blade != active) {
            clear();
            active = blade;
        }
        // Edge points from the imported shared crescent silhouette (hilt space).
        int joint = offset + blade * 16;
        point(palette, joint, -.108f, .596f, 0f, next, 0);
        point(palette, joint, -.22f, .495f, 0f, next, 3);
        for (int i = 0; i < 6; ++i) {
            if (!Float.isFinite(next[i])) {
                clear();
                return 0;
            }
        }
        for (int i = 0; i < count; ++i) age[i] += dt;
        while (count > 0 && age[count - 1] >= LIFE) --count;
        float delta = 0f;
        if (count > 0) {
            for (int i = 0; i < 6; ++i) {
                float d = next[i] - edges[i];
                delta += d * d;
            }
        }
        // A held/paused pose must not generate a ribbon; let previous samples fade.
        if (count == 0 || delta > 0.00016f) {
            count = Math.min(count + 1, CAPACITY);
            System.arraycopy(edges, 0, edges, 6, (count - 1) * 6);
            System.arraycopy(age, 0, age, 1, count - 1);
            System.arraycopy(next, 0, edges, 0, 6);
            age[0] = 0f;
        }
        int used = 0;
        for (int i = 0; i + 1 < count; ++i) {
            int a = i * 6, b = a + 6;
            float fa = fade(age[i]), fb = fade(age[i + 1]);
            used = put(model, a, fa, out, used);
            used = put(model, a + 3, fa * .34f, out, used);
            used = put(model, b, fb, out, used);
            used = put(model, b, fb, out, used);
            used = put(model, a + 3, fa * .34f, out, used);
            used = put(model, b + 3, fb * .34f, out, used);
        }
        return used;
    }

    private static float fade(float t) {
        float f = Math.max(0f, 1f - t / LIFE);
        return MAX_ALPHA * f * (float)Math.sqrt(f);
    }

    private static void point(float[] m, int o, float x, float y, float z,
                              float[] out, int p) {
        for (int i = 0; i < 3; ++i)
            out[p + i] = m[o + i] * x + m[o + 4 + i] * y + m[o + 8 + i] * z + m[o + 12 + i];
    }

    private int put(float[] model, int p, float alpha, float[] out, int o) {
        point(model, 0, edges[p], edges[p + 1], edges[p + 2], out, o);
        out[o + 3] = 1f;
        out[o + 4] = .045f;
        out[o + 5] = .065f;
        out[o + 6] = alpha;
        return o + STRIDE;
    }
}
