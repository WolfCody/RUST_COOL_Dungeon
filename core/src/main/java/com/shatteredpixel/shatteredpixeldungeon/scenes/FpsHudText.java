package com.shatteredpixel.shatteredpixeldungeon.scenes;

import java.util.Locale;

/**
 * Scratch text for one FPS frame layer. BitmapFont.draw consumes each label
 * synchronously. Never retain a result for an overlay or across another call.
 */
final class FpsHudText {
    // Static labels keep the compact pad and the original HUD in sync without
    // new strings per frame. Jam clearance works even with an empty reserve.
    enum Ammo {
        READY("AMMO", null, false),
        LOAD("LOAD", null, false),
        JAM("JAM", "STOPPAGE / RELOAD", true),
        LOW("LOW", "LOW AMMO", true),
        EMPTY("EMPTY", "MAGAZINE EMPTY", true),
        LAST("LAST", "LAST MAGAZINE", false),
        DRY("DRY", "NO AMMO / SWAP", false);

        final String heading, warning;
        final boolean reloadHint;

        Ammo(String heading, String warning, boolean reloadHint) {
            this.heading = heading;
            this.warning = warning;
            this.reloadHint = reloadHint;
        }

        String fireLabel() {
            return this == DRY ? "DRY" : "FIRE";
        }
    }

    static Ammo ammo(boolean blade, boolean reloading, boolean jammed, int magazine, int reserve) {
        if (blade) return Ammo.READY;
        if (reloading) return Ammo.LOAD;
        if (jammed) return Ammo.JAM;
        if (magazine <= 0) return reserve <= 0 ? Ammo.DRY : Ammo.EMPTY;
        if (reserve <= 0) return Ammo.LAST;
        return magazine <= 5 ? Ammo.LOW : Ammo.READY;
    }

    private final StringBuilder buffer = new StringBuilder(96);

    StringBuilder begin() {
        buffer.setLength(0);
        return buffer;
    }

    CharSequence packIndex(int oneBased) {
        begin();
        if (oneBased < 10) buffer.append('0');
        return buffer.append(oneBased);
    }

    CharSequence counter(String label, int value, int limit, boolean unlimited) {
        begin();
        if (!label.isEmpty()) buffer.append(label).append(' ');
        buffer.append(value).append('/');
        return unlimited ? buffer.append("INF") : buffer.append(limit);
    }

    CharSequence contacts(int alive, boolean showTotal, int total, int kills) {
        begin().append("CONTACTS ").append(alive);
        if (showTotal) buffer.append('/').append(total);
        if (kills > 0) buffer.append("   KILLS ").append(kills);
        return buffer;
    }

    CharSequence nearest(float distance, float hp) {
        // Preserve Formatter's handling of signed zero, non-finite and extreme values.
        if (!ordinaryValue(distance) || !ordinaryValue(hp)) {
            return String.format(Locale.ROOT, "NEAREST %.1fm / HP %.0f", distance, hp);
        }
        // Widen before scaling. A float multiplication could round 1.05f up
        // to exactly 10.5 and change the visible tenth relative to Formatter.
        int tenths = (int)Math.round((double)distance * 10.0);
        return begin().append("NEAREST ").append(tenths / 10).append('.')
                .append(tenths % 10).append("m / HP ").append(Math.round(hp));
    }

    private static boolean ordinaryValue(float value) {
        return Float.compare(value, 0f) >= 0 && value <= 1_000_000f;
    }

    static boolean isAscii(String text) {
        for (int i = 0; i < text.length(); i++) {
            if (text.charAt(i) > 0x7f) return false;
        }
        return true;
    }
}
