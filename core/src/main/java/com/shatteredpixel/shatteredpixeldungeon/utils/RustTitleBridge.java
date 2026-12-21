package com.shatteredpixel.shatteredpixeldungeon.utils;

/** Native title packet and raster. No campaign or FPS session is opened here. */
public final class RustTitleBridge {
    public static final long UPLOAD = 1L << 62;
    private RustTitleBridge() {}

    public static float[] roster(int width, int height, float left, float top, float right, float bottom, int mode) {
        try {
            return layout(new float[]{width, height, left, top, right, bottom, mode});
        } catch (LinkageError unavailable) {
            return null;
        }
    }

    public static float[] layout(float[] view) {
        RustLibrary.ensureLoaded();
        float[] result = new float[65];
        return nativeLayout(view, result) ? result : null;
    }

    /** Only pass the full buffer of a newly allocated, unshared RGBA8888 Pixmap. */
    public static boolean paint(boolean night, java.nio.ByteBuffer pixels) {
        RustLibrary.ensureLoaded();
        return nativePaint(night, pixels);
    }

    static native boolean nativePaint(boolean night, java.nio.ByteBuffer pixels);

    /** Render-thread only. A negative result requests the legacy array ABI. */
    public static native long nativeFrameDirect(float[] layout, int width, int height,
            long state, float elapsed, boolean hidden, java.nio.ByteBuffer pixels);

    public static native int nativeHit(float[] layout, float x, float y, boolean hidden);
    public static native long nativeFrame(float[] layout, int width, int height, long state,
            float elapsed, int pressed, int hovered, boolean tap, boolean hidden, byte[] pixels);
    static native boolean nativeLayout(float[] view, float[] result);
}
