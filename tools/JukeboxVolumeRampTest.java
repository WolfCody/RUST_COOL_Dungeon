package com.shatteredpixel.shatteredpixeldungeon.android;

public final class JukeboxVolumeRampTest {
    private static void near(float actual, float expected) {
        if (Math.abs(actual - expected) > 0.0001f || !Float.isFinite(actual)) {
            throw new AssertionError(actual + " != " + expected);
        }
    }

    public static void main(String[] args) {
        JukeboxVolumeRamp ramp = new JukeboxVolumeRamp();
        ramp.target(0.5f, 0f, 100L);
        ramp.advance(100L);
        near(ramp.left, 0f);
        ramp.advance(124L);
        near(ramp.left, 0.25f);
        ramp.target(0.5f, 1f, 124L);
        near(ramp.left, 0.25f); // retargeting must not jump
        ramp.advance(148L);
        near(ramp.left, 0.125f);
        near(ramp.right, 0.375f);
        ramp.target(0.5f, 1f, 150L); // identical update must not restart the ramp
        if (ramp.advance(172L)) throw new AssertionError("ramp never settles");
        near(ramp.left, 0f);
        near(ramp.right, 0.5f);
        ramp.target(Float.NaN, Float.POSITIVE_INFINITY, 180L);
        ramp.advance(228L);
        near(ramp.right, 0f);
        ramp.reset();
        near(ramp.left + ramp.right, 0f);
        System.out.println("Jukebox stereo ramp: startup, retarget, settle and invalid gain OK");
    }
}
