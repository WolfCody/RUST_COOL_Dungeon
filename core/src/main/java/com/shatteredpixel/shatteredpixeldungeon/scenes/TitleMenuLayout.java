package com.shatteredpixel.shatteredpixeldungeon.scenes;

/** Title menu geometry in logical UI pixels, inside the safe area. */
final class TitleMenuLayout {
    private static final float BUTTON_HEIGHT = 20f;
    private static final float COLUMN_GAP = 2f;
    private static final float FOOTER_HEIGHT = 18f;
    private static final float MIN_ROW_GAP = 2f;

    private TitleMenuLayout() {
    }

    static float bannerRegion(float height, float bannerHeight, boolean wide) {
        int rows = wide ? 3 : 5;
        return Math.min(Math.max(bannerHeight - 6, height * 0.45f),
                height - FOOTER_HEIGHT - rows * (BUTTON_HEIGHT + MIN_ROW_GAP));
    }

    // Order: play, FPS, rankings, journal, settings, releases, about, LAB.
    static Box[] buttons(float x, float y, float width, float height, float banner, boolean wide) {
        int rows = wide ? 3 : 5;
        float gap = Math.max(MIN_ROW_GAP,
                Math.min(8f, (height - FOOTER_HEIGHT - banner - rows * BUTTON_HEIGHT) / rows));
        float first = y + banner + gap;
        float dy = BUTTON_HEIGHT + gap;
        float lab = 36f;
        if (wide) {
            float play = (width - 2 * COLUMN_GAP) * 0.50f;
            float fps = width - play - lab - 2 * COLUMN_GAP;
            float third = (width - 2 * COLUMN_GAP) / 3f;
            float releases = 2 * third + COLUMN_GAP;
            return new Box[]{
                    box(x, first, play),
                    box(x + play + COLUMN_GAP, first, fps),
                    box(x, first + dy, third),
                    box(x + third + COLUMN_GAP, first + dy, third),
                    box(x + releases + COLUMN_GAP, first + dy, third),
                    box(x, first + 2 * dy, releases),
                    box(x + releases + COLUMN_GAP, first + 2 * dy, third),
                    box(x + width - lab, first, lab)
            };
        }
        float half = (width - COLUMN_GAP) / 2f;
        float right = x + half + COLUMN_GAP;
        return new Box[]{
                box(x, first, width),
                box(x, first + dy, width - lab - COLUMN_GAP),
                box(x, first + 2 * dy, half),
                box(right, first + 2 * dy, half),
                box(x, first + 4 * dy, half),
                box(x, first + 3 * dy, width),
                box(right, first + 4 * dy, half),
                box(x + width - lab, first + dy, lab)
        };
    }

    private static Box box(float x, float y, float width) {
        return new Box(x, y, width, BUTTON_HEIGHT);
    }

    static final class Box {
        final float x;
        final float y;
        final float width;
        final float height;

        private Box(float x, float y, float width, float height) {
            this.x = x;
            this.y = y;
            this.width = width;
            this.height = height;
        }
    }
}
