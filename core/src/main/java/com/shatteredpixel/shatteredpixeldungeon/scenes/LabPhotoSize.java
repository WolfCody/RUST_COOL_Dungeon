// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.scenes;

/** Native landscape framing, with bounded one-shot world, output and readback buffers. */
public final class LabPhotoSize {
    private LabPhotoSize() {}

    static int width(int screenWidth, int screenHeight) {
        int width = Math.max(1, screenWidth);
        int height = Math.max(1, Math.min(width, screenHeight));
        int preferred = Math.max(1920, Math.min(2560, width));
        return (int)Math.min(preferred, 1440L * width / height);
    }

    public static int height(int targetWidth, int screenWidth, int screenHeight) {
        float aspect = Math.max(1f, (float)screenWidth / Math.max(screenHeight, 1));
        return Math.max(1, Math.round(targetWidth / aspect));
    }
}
