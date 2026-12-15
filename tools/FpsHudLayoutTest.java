package com.shatteredpixel.shatteredpixeldungeon.scenes;

import java.awt.image.BufferedImage;
import java.io.IOException;
import java.nio.file.Path;
import javax.imageio.ImageIO;

final class FpsHudLayoutTest {
    private static final int QUICKSLOTS = 6;

    public static void main(String[] args) throws IOException {
        checkHealthIcon(Path.of(args[0]));
        checkFireInput();
        checkTouchSprint();
        check(2048, 921); // screenshot / roughly 20:9
        check(1280, 720);
        check(480, 360); // compact 4:3 landscape
        System.out.println("FPS HUD layout and touch mapping OK for 20:9, 16:9 and 4:3");
    }

    private static void checkTouchSprint() {
        expect(!FpsHudLayout.touchSprint(0.93f, 0f, false), "partial stick should still be walking");
        expect(FpsHudLayout.touchSprint(0.98f, 0.1f, false), "full forward travel should sprint without overshoot");
        expect(FpsHudLayout.touchSprint(0.93f, 0.16f, true), "touch sprint lacks hysteresis");
        expect(!FpsHudLayout.touchSprint(0.88f, 0f, true), "return to normal range should stop sprinting");
        expect(!FpsHudLayout.touchSprint(1.3f, 0.55f, true), "sideways movement kept sprinting");
        expect(!FpsHudLayout.touchSprint(-1.3f, 0f, false), "backward drag triggered sprint");
    }

    private static void checkHealthIcon(Path assetRoot) throws IOException {
        BufferedImage icon = ImageIO.read(assetRoot.resolve(FpsHudLayout.HEALTH_ICON_ASSET).toFile());
        expect(icon != null && icon.getWidth() == 40 && icon.getHeight() == 40,
                "historical wolf health PNG does not decode");
        expect(icon.getColorModel().hasAlpha(), "health icon lost transparency");
        expect((icon.getRGB(0, 0) >>> 24) == 0 && (icon.getRGB(20, 17) >>> 24) > 0,
                "health icon is not a visible silhouette on a transparent background");
    }

    private static void checkFireInput() {
        FpsFireInput fire = new FpsFireInput();
        fire.touchDown();
        fire.touchUp(false);
        expect(fire.active(false) && !fire.touchHeld(), "short tap lost before rendering");

        fire.afterFrame(0);
        fire.afterFrame(0);
        expect(fire.active(false), "zero-tick frame consumed the tap");
        fire.afterFrame(1);
        expect(!fire.active(false), "released tap remained after a fixed tick");

        fire.touchDown();
        fire.afterFrame(8);
        expect(fire.active(false), "held trigger broke after catch-up ticks");
        fire.touchUp(false);
        expect(!fire.active(false), "released hold should stop firing");

        fire.touchDown();
        fire.touchUp(true);
        expect(!fire.active(false), "cancelled touch left a pending shot");

        fire.queuePress();
        fire.afterFrame(0);
        expect(fire.active(false), "short keyboard tap lost before a fixed tick");
        fire.clear();
        expect(!fire.active(false), "closing or leaving gameplay leaked a queued shot");
        expect(fire.active(true), "held keyboard still needs to fire");
    }

    private static void check(float width, float height) {
        FpsHudLayout.Rect[] gameplay = {
                FpsHudLayout.STATUS, FpsHudLayout.ALPHA_CREDIT, FpsHudLayout.ALPHA_CONTACTS,
                FpsHudLayout.PACK, FpsHudLayout.EXIT,
                FpsHudLayout.LEAN_LEFT, FpsHudLayout.LEAN_RIGHT, FpsHudLayout.SWITCH,
                FpsHudLayout.THROW, FpsHudLayout.RESET_SHOP, FpsHudLayout.PARRY, FpsHudLayout.JUMP, FpsHudLayout.LIGHT, FpsHudLayout.INTERACT, FpsHudLayout.RELOAD,
                FpsHudLayout.FIRE, FpsHudLayout.QUICK_SLOTS
        };
        FpsHudLayout.Rect[] radioButtons = {
                FpsHudLayout.RADIO_AMMO, FpsHudLayout.RADIO_MEDKIT, FpsHudLayout.RADIO_CLOSE
        };
        checkSeparated(gameplay, width, height);
        checkSeparated(radioButtons, width, height);
        checkPack(width, height);
        checkDriving(width, height);
        checkJukebox(width, height);
        for (FpsHudLayout.Rect rect : gameplay) {
            expect(!rect.contains(width / 2f, height / 2f, width, height), "aim center obstructed");
        }

        for (FpsHudLayout.Rect rect : radioButtons) {
            checkInside(rect, FpsHudLayout.RADIO);
        }
        checkInside(FpsHudLayout.DEATH_EXIT, FpsHudLayout.DEATH);
        checkProjectionMatchesTouch(FpsHudLayout.DEATH_EXIT, width, height);
        expect(FpsHudLayout.QUICK_SLOTS.top > 0.5f + FpsHudLayout.PACK_HEIGHT / 2f,
                "quick slots overlap the open inventory");

        for (int slot = 0; slot < QUICKSLOTS; slot++) {
            FpsHudLayout.Rect rect = FpsHudLayout.quickSlot(slot, QUICKSLOTS);
            checkInside(rect, FpsHudLayout.QUICK_SLOTS);
            checkProjectionMatchesTouch(rect, width, height);
            float x = rect.x(width) + rect.w(width) / 2f;
            float y = height - rect.bottom(height) - rect.h(height) / 2f;
            expect(FpsHudLayout.quickSlotAt(x, y, width, height, QUICKSLOTS) == slot,
                    "drawn quick slot resolves to wrong touch slot " + slot);
            if (slot + 1 < QUICKSLOTS) {
                FpsHudLayout.Rect next = FpsHudLayout.quickSlot(slot + 1, QUICKSLOTS);
                float gapX = (rect.x(width) + rect.w(width) + next.x(width)) / 2f;
                expect(FpsHudLayout.quickSlotAt(gapX, y, width, height, QUICKSLOTS) == -1,
                        "slot gap unexpectedly accepts touch");
            }
        }
    }

    private static void checkPack(float width, float height) {
        FpsHudLayout.PackLayout p = new FpsHudLayout.PackLayout(width, height);
        expect(p.rows >= 5, "field pack wastes list height");
        expect(p.clampOffset(999, 22) == 22 - p.rows, "overscroll");
        expect(p.clampOffset(-3, 22) == 0, "negative scroll");
        expect(p.clampOffset(5, 2) == 0, "short list scroll");
        for (int i = 0; i < p.rows; i++) {
            float y = p.firstRowY - i * p.rowHeight;
            expect(p.rowAt(p.x + p.width / 2, y, 0, 22) == i, "row mismatch");
            expect(p.rowAt(p.x + p.width / 2, y, 22 - p.rows, 22) == 22 - p.rows + i,
                    "last page mismatch");
        }
        expect(p.rowAt(p.x + p.width / 2, p.firstRowY - p.rows * p.rowHeight, 0, 22) == -1,
                "invisible row selected");
        for (int i = 0; i < 5; i++) {
            expect(p.actionAt(p.actionX(i) + p.actionWidth() / 2, p.actionY + p.actionHeight / 2) == i,
                    "action mismatch");
            if (i < 4) expect(p.actionAt(p.actionX(i) + p.actionWidth() + 2 * p.scale,
                    p.actionY + p.actionHeight / 2) == -1, "action gap clicked");
        }
    }

    private static void checkJukebox(float width, float height) {
        FpsHudLayout.Rect[] buttons = { FpsHudLayout.JUKEBOX_ON, FpsHudLayout.JUKEBOX_OFF,
                FpsHudLayout.JUKEBOX_LOCAL, FpsHudLayout.JUKEBOX_TOWN, FpsHudLayout.JUKEBOX_CLOSE };
        FpsHudLayout.JukeboxButton[] actions = { FpsHudLayout.JukeboxButton.ON,
                FpsHudLayout.JukeboxButton.OFF, FpsHudLayout.JukeboxButton.LOCAL,
                FpsHudLayout.JukeboxButton.TOWN, FpsHudLayout.JukeboxButton.CLOSE };
        checkSeparated(buttons, width, height);
        for (int i = 0; i < buttons.length; i++) {
            FpsHudLayout.Rect button = buttons[i];
            checkInside(button, FpsHudLayout.JUKEBOX);
            checkProjectionMatchesTouch(button, width, height);
            float x = button.x(width) + button.w(width) / 2f;
            float y = button.top * height + button.h(height) / 2f;
            expect(FpsHudLayout.jukeboxButtonAt(x, y, width, height) == actions[i],
                    "jukebox panel button resolves to wrong action");
        }
        expect(FpsHudLayout.jukeboxButtonAt(width / 2f, height / 2f, width, height)
                == FpsHudLayout.JukeboxButton.NONE, "space between on/off toggles playback");
        expect(FpsHudLayout.jukeboxButtonAt(2, 2, width, height) == FpsHudLayout.JukeboxButton.NONE,
                "outside tap operates jukebox");
    }

    private static void checkDriving(float width, float height) {
        FpsHudLayout.Rect[] controls = {
                FpsHudLayout.CAR_LEFT, FpsHudLayout.CAR_RIGHT, FpsHudLayout.CAR_GAS,
                FpsHudLayout.CAR_BRAKE, FpsHudLayout.CAR_CAMERA, FpsHudLayout.CAR_EXIT,
                FpsHudLayout.CAR_SPEED, FpsHudLayout.ALPHA_CREDIT
        };
        checkSeparated(controls, width, height);
        for (int i = 0; i < controls.length; i++) {
            FpsHudLayout.Rect rect = controls[i];
            float x = rect.x(width) + rect.w(width) / 2f;
            float y = rect.top * height + rect.h(height) / 2f;
            expect(FpsHudLayout.carSteerAt(x, y, width, height) == (i == 0 ? -1 : i == 1 ? 1 : 0),
                    "car steer layout does not match touch input");
            expect(FpsHudLayout.carPedalAt(x, y, width, height) == (i == 2 ? 1 : i == 3 ? -1 : 0),
                    "car pedal layout does not match touch input");
            expect(!rect.contains(width * 0.5f, height * 0.5f, width, height),
                    "vehicle HUD obstructs the road center");
            if (i < 4) expect(rect.w(width) >= 44f && rect.h(height) >= 48f,
                    "primary driving touch target too small");
        }
    }

    private static void checkSeparated(FpsHudLayout.Rect[] rects, float width, float height) {
        for (int i = 0; i < rects.length; i++) {
            checkInside(rects[i], new FpsHudLayout.Rect(0f, 0f, 1f, 1f));
            checkProjectionMatchesTouch(rects[i], width, height);
            for (int j = i + 1; j < rects.length; j++) {
                FpsHudLayout.Rect a = rects[i];
                FpsHudLayout.Rect b = rects[j];
                expect(a.left + a.width <= b.left || b.left + b.width <= a.left
                        || a.top + a.height <= b.top || b.top + b.height <= a.top,
                        "touch targets overlap: " + i + " and " + j);
            }
        }
    }

    private static void checkInside(FpsHudLayout.Rect inner, FpsHudLayout.Rect outer) {
        float epsilon = 0.000001f;
        expect(inner.width > 0f && inner.height > 0f
                && inner.left >= outer.left - epsilon && inner.top >= outer.top - epsilon
                && inner.left + inner.width <= outer.left + outer.width + epsilon
                && inner.top + inner.height <= outer.top + outer.height + epsilon,
                "rect lies outside its intended area");
    }

    private static void checkProjectionMatchesTouch(FpsHudLayout.Rect rect, float width, float height) {
        float x = rect.x(width) + rect.w(width) / 2f;
        float y = height - rect.bottom(height) - rect.h(height) / 2f;
        expect(rect.contains(x, y, width, height), "drawn rect center misses touch bounds");
        expect(!rect.contains(rect.x(width) - 0.25f, y, width, height), "hit leaks left");
        expect(!rect.contains(x, y - rect.h(height) / 2f - 0.25f, width, height), "hit leaks up");
        expect(!rect.contains(x, y + rect.h(height) / 2f + 0.25f, width, height), "hit leaks down");
        expect(!rect.contains(rect.x(width) + rect.w(width) + 0.25f, y, width, height),
                "hit leaks right");
    }

    private static void expect(boolean condition, String message) {
        if (!condition) throw new AssertionError(message);
    }
}
