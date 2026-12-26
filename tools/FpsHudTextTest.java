package com.shatteredpixel.shatteredpixeldungeon.scenes;

import java.util.Locale;

final class FpsHudTextTest {
    public static void main(String[] args) {
        FpsHudText text = new FpsHudText();
        for (int mag = 0; mag <= 30; mag++) {
            for (int reserve : new int[]{0, 1, 30, 65535}) {
                FpsHudText.Ammo status = FpsHudText.ammo(false, false, false, mag, reserve);
                check(mag == 0 ? (reserve == 0 ? "DRY" : "EMPTY")
                        : reserve == 0 ? "LAST" : mag <= 5 ? "LOW" : "AMMO", status.heading);
                check(mag == 0 && reserve == 0 ? "DRY" : "FIRE", status.fireLabel());
                if (status.reloadHint != (mag <= 5 && reserve > 0)) throw new AssertionError();
                check("AMMO", FpsHudText.ammo(true, false, false, mag, reserve).heading);
                check("LOAD", FpsHudText.ammo(false, true, true, mag, reserve).heading);
                check("JAM", FpsHudText.ammo(false, false, true, mag, reserve).heading);
            }
        }
        check("NO AMMO / SWAP", FpsHudText.ammo(false, false, false, 0, 0).warning);
        check("01", text.packIndex(1));
        check("10", text.packIndex(10));
        check("123", text.packIndex(123));
        check("9/INF", text.counter("", 9, 65_000, true));
        check("0/42", text.counter("", 0, 42, false));
        check("HP 20/20", text.counter("HP", 20, 20, false));
        check("SLOT 15/INF", text.counter("SLOT", 15, 65_000, true));
        check("SLOT 0/64999", text.counter("SLOT", 0, 64_999, false));
        check("HP 0/70000", text.counter("HP", 0, 70_000, false));
        check("CONTACTS 2/4   KILLS 2", text.contacts(2, true, 4, 2));
        check("CONTACTS 0", text.contacts(0, false, 4, 0));
        check("CONTACTS 0/0", text.contacts(0, true, 0, 0));
        check("CONTACTS 1   KILLS 3", text.contacts(1, false, 0, 3));
        check("", text.begin());
        check("92%", text.begin().append(92).append('%'));
        for (String label : new String[]{"", "\0\r\n\u007f", "item", "Лифт", "x\u0080", "🐺"}) {
            if (FpsHudText.isAscii(label) != label.matches("\\p{ASCII}*")) {
                throw new AssertionError("Quick slot fallback for " + label);
            }
        }
        // Both sides of decimal half steps must agree with the previous label.
        for (int i = 0; i < 1_000; i++) {
            float distance = (i + 0.5f) / 10f;
            float hp = i + 0.5f;
            nearest(text, Math.nextDown(distance), Math.nextDown(hp));
            nearest(text, distance, hp);
            nearest(text, Math.nextUp(distance), Math.nextUp(hp));
        }
        for (float value : new float[]{0f, -0f, -1.5f, Float.MIN_VALUE, 1_000_000f,
                Float.MAX_VALUE, Float.POSITIVE_INFINITY, Float.NEGATIVE_INFINITY, Float.NaN}) {
            nearest(text, value, 12f);
            nearest(text, 1.05f, value);
        }
        System.out.println("FPS HUD counters, quick slot fallback and target rounding OK");
    }

    private static void nearest(FpsHudText text, float distance, float hp) {
        check(String.format(Locale.ROOT, "NEAREST %.1fm / HP %.0f", distance, hp),
                text.nearest(distance, hp));
    }

    private static void check(String expected, CharSequence actual) {
        if (!expected.contentEquals(actual)) {
            throw new AssertionError("Expected " + expected + " but got " + actual);
        }
    }
}
