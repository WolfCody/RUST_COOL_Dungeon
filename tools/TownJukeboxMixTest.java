// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.utils;

public final class TownJukeboxMixTest {
    private static void check(boolean pass, String message) {
        if (!pass) throw new AssertionError(message);
    }

    public static void main(String[] args) {
        TownJukeboxMix mix = new TownJukeboxMix();
        float dt = 1f / 60f;
        mix.update(0.001f, 0.7f, 10, true, dt);
        check(!mix.audible, "inaudible approach must not open a stream");
        for (int i = 0; i < 70; i++) mix.update(1f, 0.85f, 10, true, dt);
        check(mix.audible && mix.gain <= 0.22f && mix.gain > 0.21f, "car headroom");
        float oldPan = mix.pan;
        mix.update(1f, -0.85f, 10, true, dt);
        check(mix.pan < oldPan && mix.pan > 0f, "a fast pass must not snap pan");
        for (int i = 0; i < 70; i++) mix.update(0.020f, 0f, 10, true, dt);
        check(mix.gain < 0.007f && mix.audible, "quieter exit threshold prevents chatter");
        for (int i = 0; i < 25; i++) mix.update(0f, 0f, 10, true, dt);
        check(mix.gain == 0f && !mix.audible, "fade to real pause outside range");
        for (int i = 0; i < 15; i++) mix.update(0.020f, 0f, 10, true, dt);
        check(!mix.audible, "restart should require more gain than an existing stream");
        for (int i = 0; i < 70; i++) mix.update(1f, 0f, 5, false, dt);
        check(Math.abs(mix.gain - 0.52f * 0.25f) < 0.001f, "game music slider remains quadratic");
        mix.reset();
        check(!mix.audible && mix.pan == 0f && mix.gain == 0f, "mute resets mix");
        System.out.println("Jukebox mix: entrance/exit hysteresis, car budget, panning and music slider OK");
    }
}
