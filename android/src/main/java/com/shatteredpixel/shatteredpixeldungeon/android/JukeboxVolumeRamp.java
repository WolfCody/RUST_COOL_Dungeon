// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.android;

/** Short monotonic stereo ramp on the audio worker, independent of frame rate. */
final class JukeboxVolumeRamp {
    private static final long DURATION_MS = 48L;
    private long since;
    private float fromLeft, fromRight, toLeft, toRight;
    float left, right;

    void reset() {
        left = right = fromLeft = fromRight = toLeft = toRight = 0f;
        since = 0L;
    }

    void target(float gain, float pan, long now) {
        gain = Float.isFinite(gain) ? Math.max(0f, Math.min(gain, 1f)) : 0f;
        pan = Float.isFinite(pan) ? Math.max(-1f, Math.min(pan, 1f)) : 0f;
        float l = gain * (1f - Math.max(0f, pan));
        float r = gain * (1f + Math.min(0f, pan));
        if (l == toLeft && r == toRight) return;
        advance(now);
        fromLeft = left;
        fromRight = right;
        toLeft = l;
        toRight = r;
        since = now;
    }

    boolean advance(long now) {
        long elapsed = now - since;
        if (elapsed >= DURATION_MS) {
            left = toLeft;
            right = toRight;
            return false;
        }
        float t = Math.max(0L, elapsed) / (float)DURATION_MS;
        left = fromLeft + (toLeft - fromLeft) * t;
        right = fromRight + (toRight - fromRight) * t;
        return left != toLeft || right != toRight;
    }
}
