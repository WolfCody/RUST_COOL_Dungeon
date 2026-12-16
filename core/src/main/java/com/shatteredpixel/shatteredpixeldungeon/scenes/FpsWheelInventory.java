package com.shatteredpixel.shatteredpixeldungeon.scenes;

/** Presentation-only projection of campaign item references into a fixed wheel. */
final class FpsWheelInventory {
    private FpsWheelInventory() {}

    static int indexOf(Object[] items, Object item) {
        if (item != null) {
            for (int i = 0; i < items.length; i++) if (items[i] == item) return i;
        }
        return -1;
    }

    static <T> void retain(T[] items, int slot, T item) {
        if (item != null && items[slot] == null && indexOf(items, item) < 0) items[slot] = item;
    }

    static <T> boolean offer(T[] items, T item) {
        if (item == null || indexOf(items, item) >= 0) return true;
        for (int i = 0; i < items.length; i++) {
            if (items[i] == null) {
                items[i] = item;
                return true;
            }
        }
        return false;
    }

    static boolean same(Object[] a, Object[] b) {
        if (a.length != b.length) return false;
        for (int i = 0; i < a.length; i++) if (a[i] != b[i]) return false;
        return true;
    }
}
