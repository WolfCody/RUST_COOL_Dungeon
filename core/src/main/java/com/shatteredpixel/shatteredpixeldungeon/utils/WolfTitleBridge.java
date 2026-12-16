package com.shatteredpixel.shatteredpixeldungeon.utils;

/** Stateless title art and geometry; no game or save state crosses JNI. */
public final class WolfTitleBridge {
    private WolfTitleBridge() {}

    public static float[] layout(float w, float h, float l, float t, float r, float b) {
        try {
            RustLibrary.ensureLoaded();
            float[] packet = new float[56];
            return nativeLayout(w, h, l, t, r, b, packet) ? packet : null;
        } catch (LinkageError | RuntimeException unavailable) {
            return null;
        }
    }

    public static native boolean nativeLayout(float w, float h, float l, float t, float r, float b, float[] out);
    public static native long nativeFrame(long clock, float dt, float aspect, boolean force, boolean pulse, byte[] out);
    public static native boolean nativeSkins(byte[] out);
    public static native boolean nativeRelease(int pressed, int released);
    public static native int nativeSkinRow(boolean primary, boolean pressed, boolean hovered);
}
