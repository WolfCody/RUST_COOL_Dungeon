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
        ramp.target(.5f, 0f, 300L);
        ramp.advance(348L);
        ramp.target(0f, 0f, 348L);
        if (!ramp.advance(372L)) throw new AssertionError("would pause before silence");
        near(ramp.left, .25f);
        // Rapid range re-entry reverses the fade without a gain step.
        ramp.target(.5f, 0f, 372L);
        ramp.advance(372L);
        near(ramp.left, .25f);
        ramp.advance(420L);
        ramp.target(0f, 0f, 420L);
        if (ramp.advance(468L)) throw new AssertionError("silence must permit pause");
        near(ramp.left + ramp.right, 0f);
        System.out.println("Jukebox stereo ramp: smooth startup, reversal, fade to pause, invalid gain OK");
    }
}
