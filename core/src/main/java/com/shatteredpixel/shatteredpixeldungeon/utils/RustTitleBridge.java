package com.shatteredpixel.shatteredpixeldungeon.utils;

/** Native title packet and raster. No campaign or FPS session is opened here. */
public final class RustTitleBridge {
    public static final long UPLOAD = 1L << 62;
    private RustTitleBridge() {}

    public static float[] layout(float[] view) {
        RustLibrary.ensureLoaded();
        float[] result = new float[64];
        return nativeLayout(view, result) ? result : null;
    }

    public static native int nativeHit(float[] layout, float x, float y, boolean hidden);
    public static native long nativeFrame(float[] layout, int width, int height, long state,
            float elapsed, int pressed, int hovered, boolean tap, boolean hidden, byte[] pixels);
    private static native boolean nativeLayout(float[] view, float[] result);
}
