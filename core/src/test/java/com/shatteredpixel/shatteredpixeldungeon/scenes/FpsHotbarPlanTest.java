package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustLibrary;

public final class FpsHotbarPlanTest {
    public static void main(String[] args) {
        RustLibrary.ensureLoaded();
        // Mixed hotbar: font/background stay visible for an empty slot.
        int sources = 2 | 1 << 2 | 2 << 4 | 3 << 6 | 1 << 10;
        int visible = 0b110111;
        int plan = RustFpsBridge.hotbarPlan(visible, sources);
        int expected = visible | 2 << 6 | 6 << 9 | 1 << 12 | 3 << 15;
        if (plan != expected || RustFpsBridge.hotbarPlan(0, sources) != 0
                || RustFpsBridge.hotbarPlan(0b111111, 0) != 0b111111) {
            throw new AssertionError("Rust hotbar texture groups or visibility do not match the renderer");
        }
        System.out.println("Hotbar JNI: texture grouping, slot order and empty HUD OK");
    }
}
