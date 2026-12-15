package com.shatteredpixel.shatteredpixeldungeon.scenes;

public final class TitleMenuLayoutTest {
    public static void main(String[] args) {
        check(240, 160, true, 0, 0);
        check(356, 160, true, 14, 3); // 20:9 with a side inset
        check(240, 180, true, 4, 8); // 4:3
        check(135, 225, false, 0, 0);
        check(135, 290, false, 4, 9);
        System.out.println("Title menu: eight non-overlapping buttons in landscape and portrait");
    }

    private static void check(float safeWidth, float safeHeight, boolean wide, float left, float top) {
        float width = Math.min(safeWidth, wide ? 234 : 133);
        float x = left + (safeWidth - width) / 2f;
        float banner = TitleMenuLayout.bannerRegion(safeHeight, wide ? 70 : 110, wide);
        TitleMenuLayout.Box[] boxes = TitleMenuLayout.buttons(x, top, width, safeHeight, banner, wide);
        require(boxes.length == 8);
        require(boxes[7].y == boxes[1].y && boxes[7].x > boxes[1].x);
        require(boxes[5].width >= 130); // whole release label, including in compact portrait
        for (int i = 0; i < boxes.length; i++) {
            TitleMenuLayout.Box a = boxes[i];
            require(a.width >= (i == 7 ? 36 : 64) && a.height >= 20);
            require(a.x >= left && a.x + a.width <= left + safeWidth + 0.01f);
            require(a.y >= top + banner && a.y + a.height <= top + safeHeight - 18 + 0.01f);
            for (int j = 0; j < i; j++) {
                TitleMenuLayout.Box b = boxes[j];
                require(a.x >= b.x + b.width || b.x >= a.x + a.width
                        || a.y >= b.y + b.height || b.y >= a.y + a.height);
            }
        }
    }

    private static void require(boolean condition) {
        if (!condition) throw new AssertionError("Title menu layout failed");
    }
}
