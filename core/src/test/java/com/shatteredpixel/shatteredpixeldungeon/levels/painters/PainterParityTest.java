// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.levels.painters;

import com.shatteredpixel.shatteredpixeldungeon.levels.LastLevel;
import com.watabou.utils.Point;
import java.util.Arrays;
import java.util.Random;
import java.util.zip.CRC32;

public final class PainterParityTest {
    public static void main(String[] args) {
        LastLevel level = new LastLevel();
        level.setSize(49, 47);
        CRC32 crc = new CRC32();
        Random random = new Random(57342);
        for (int i = 0; i < 6000; i++) {
            Arrays.fill(level.map, 0);
            int w = 2 + random.nextInt(40), h = 1 + random.nextInt(40);
            int x = random.nextInt(49-w), y = random.nextInt(47-h);
            if (i%3 == 0) Painter.fillEllipse(level,x,y,w,h,1);
            if (i%3 == 1) Painter.fillDiamond(level,x,y,w,h,2);
            if (i%3 == 2) Painter.drawLine(level,new Point(x,y),
                    i%23 == 0 ? new Point(x,y) : new Point(random.nextInt(49),random.nextInt(47)),3);
            for (int cell : level.map) crc.update(cell);
        }
        if (crc.getValue() != 2635634918L) throw new AssertionError("Legacy painter mismatch " + crc.getValue());
        System.out.println("Painter 6000 campaign shapes CRC " + crc.getValue());
    }
}
