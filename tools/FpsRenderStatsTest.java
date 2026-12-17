package com.shatteredpixel.shatteredpixeldungeon.utils;

public final class FpsRenderStatsTest {
    private static void check(boolean ok) {
        if (!ok) throw new AssertionError("Render profile ABI or window mismatch");
    }

    public static void main(String[] args) {
        FpsRenderStats stats = new FpsRenderStats();
        float[] data = stats.buffer;
        check(FpsRenderStats.STALL_REPORT == 1456 && data.length == 1461);
        for (int i = 0; i < 241; i++) {
            long start = 8_000_000_000_000L + 10_000_000L * i;
            stats.begin(start);
            stats.meshWrite(12);
            stats.meshWrite(24);
            stats.staticDraw(300);
            stats.staticDraw(600);
            stats.worldDone(start + 2_500_000, 1200);
            stats.finish(start + 3_000_000, start + 3_000_000 + i * 10_000L);
        }
        check(stats.buffer == data && data[15] == 240);
        for (int i = 16; i < FpsRenderStats.STALL_REPORT; i += 6) {
            check(data[i] == 2.5f && data[i + 1] == 0.5f);
            check(data[i + 2] == 900 && data[i + 3] == 1200);
            check(data[i + 4] == 2 && data[i + 5] == 144);
        }
        // DEV has its own P95 and never enters the existing HUD column.
        check(Math.abs(stats.devP95() - 2.27f) < 0.001f);
        data[0] = 8f;
        stats.reset();
        check(data[0] == 0 && data[15] == 0 && stats.devP95() == 0f);
        stats.begin(10);
        stats.worldDone(9, 1200);
        stats.finish(11);
        check(data[15] == 0);
        stats.begin(0);
        stats.worldDone(1, 1200);
        stats.finish(2);
        check(data[15] == 1 && data[18] == 0 && data[20] == 0 && data[21] == 0);
        check(stats.devP95() == 0f);
        stats.begin(10);
        stats.worldDone(11, 1200);
        stats.finish(13, 12);
        check(data[15] == 1);
        stats.reset();
        // Twenty gameplay frames, followed by modal and invalid samples.
        for (int i = 1; i <= 20; i++) {
            long start = 8_000_000_000_000L;
            stats.begin(start);
            stats.worldDone(start + 1_000_000, 100);
            stats.gameHud(start + 2_000_000, start + 2_000_000 + i * 100_000L,
                    start + 5_000_000, start + 5_250_000, start + 6_000_000);
            stats.finish(start + 7_500_000, start + 8_000_000);
        }
        stats.begin(0);
        stats.worldDone(1, 100);
        stats.finish(2);
        stats.begin(0);
        stats.worldDone(10, 100);
        stats.gameHud(20, 30, 35, 34, 40); // non-monotonic status timestamps
        stats.finish(50);
        check(data[15] == 22);
        check("HUD p95: Pads 1.90 Text 3.55 Status 0.25 Bar 1.50 ms (20)"
                .equals(stats.hudBreakdown()));
        stats.reset();
        check(stats.hudBreakdown() == null);
        System.out.println("Wolf render profile: HUD parts, DEV timing, ABI, window and culling OK");
    }
}
