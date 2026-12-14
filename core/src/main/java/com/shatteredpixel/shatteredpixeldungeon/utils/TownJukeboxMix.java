// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.utils;

/** Presentation-only smoothing, device mix budget and range hysteresis. */
final class TownJukeboxMix {
    static final float ON_FOOT_LIMIT = 0.52f;
    static final float DRIVING_LIMIT = 0.22f;
    private static final float START = 0.007f;
    private static final float STOP = 0.002f;

    float gain;
    float pan;
    boolean audible;

    void update(float spatialGain, float spatialPan, int volume, boolean driving, float elapsed) {
        float master = volume * 0.1f;
        float target = spatialGain * master * master * (driving ? DRIVING_LIMIT : ON_FOOT_LIMIT);
        float dt = Math.max(0f, Math.min(elapsed, 0.1f));
        if (!audible && target >= START) audible = true;
        if (audible) {
            float weight = (float)-Math.expm1(-dt / 0.070f);
            gain += (target - gain) * weight;
            pan += (spatialPan - pan) * weight;
            if (target <= STOP && gain <= STOP) reset();
        }
    }

    void reset() {
        gain = pan = 0f;
        audible = false;
    }
}
