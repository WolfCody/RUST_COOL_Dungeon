package com.shatteredpixel.shatteredpixeldungeon.utils;

/** Native title packet and raster. No campaign or FPS session is opened here. */
public final class RustTitleBridge {
    public static final long UPLOAD = 1L << 62;
    private RustTitleBridge() {}

    public static float[] roster(int width, int height, com.watabou.utils.RectF safe, int mode) {
        try {
            return layout(new float[]{width, height, safe.left, safe.top, safe.right, safe.bottom, mode});
        } catch (LinkageError unavailable) {
            return null;
        }
    }

    public static float[] layout(float[] view) {
        RustLibrary.ensureLoaded();
        float[] result = new float[65];
        return nativeLayout(view, result) ? result : null;
    }

    /** Render-thread only. A negative result requests the legacy array ABI. */
    public static native long nativeFrameDirect(float[] layout, int width, int height,
            long state, float elapsed, boolean hidden, java.nio.ByteBuffer pixels);

    public static native int nativeHit(float[] layout, float x, float y, boolean hidden);
    public static native long nativeFrame(float[] layout, int width, int height, long state,
            float elapsed, int pressed, int hovered, boolean tap, boolean hidden, byte[] pixels);
    static native boolean nativeLayout(float[] view, float[] result);
}
