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
        checkNativeLayoutPacket();
        checkLiveWheelRouting();
        checkClaw(480, 360);
        checkClaw(1536, 691);
        checkIndependentTouches();
        checkPocketWheel();
        checkLabPhoto();
        for (int width : new int[]{480, 1536, 2400}) {
            FpsHudLayout.Rect[] dev = new FpsHudLayout.Rect[17];
            dev[0] = FpsHudLayout.DEV_POTIONS;
            dev[1] = FpsHudLayout.DEV_SCROLLS;
            dev[2] = FpsHudLayout.DEV_PREVIEW;
            dev[3] = FpsHudLayout.DEV_CLOSE;
            dev[4] = FpsHudLayout.DEV_DZEK;
            for (int i = 0; i < 12; i++) dev[5+i] = FpsHudLayout.devItem(i);
            checkSeparated(dev, width, 691);
            checkSeparated(new FpsHudLayout.Rect[]{FpsHudLayout.DZEK_BACK,
                    FpsHudLayout.DZEK_STUDIO, FpsHudLayout.DZEK_ZOOM_IN,
                    FpsHudLayout.DZEK_ZOOM_OUT}, width, 691);
        }
        check(1536, 691); // Berserk on the owner's phone
        check(2400, 1080);
        check(2048, 921); // screenshot / roughly 20:9
        check(1280, 720);
        check(480, 360); // compact 4:3 landscape
        System.out.println("FPS HUD layout and touch mapping OK for 20:9, 16:9 and 4:3");
    }

    private static void checkLabPhoto() {
        FpsHudLayout.Rect camera = FpsHudLayout.LAB_PHOTO;
        FpsHudLayout.Controls blade = FpsHudLayout.onFoot(true);
        for (int[] dimensions : new int[][]{
                {480, 360}, {1280, 720}, {2048, 921}, {2400, 1080}, {3840, 2160}, {4000, 3000}}) {
            int w = dimensions[0], h = dimensions[1];
            int photoW = LabPhotoSize.width(w, h), photoH = LabPhotoSize.height(photoW, w, h);
            expect(photoW <= 2560 && photoH <= 1440, "capture memory bound");
            expect(Math.abs(photoH - photoW * (double)h / w) <= .501, "capture changed framing");
            checkSeparated(new FpsHudLayout.Rect[]{camera, blade.exit}, w, h);
            checkSeparated(new FpsHudLayout.Rect[]{camera, blade.parry, blade.primary,
                    blade.secondary, blade.swap, blade.jump, blade.light}, w, h);
            expect(camera.top > .875f, "capture button overlaps the ending dialogue");
        }
        expect(LabPhotoSize.width(2048, 921) == 2048, "phone native capture");
        expect(LabPhotoSize.width(1280, 720) == 1920, "small screen should still capture at HD");
    }

    private static void checkPocketWheel() {
        Object a = new Object(), b = new Object(), c = new Object(), pinned = new Object();
        Object[] next = new Object[8];
        next[2] = a;
        next[7] = pinned;
        FpsWheelInventory.retain(next, 5, b);
        FpsWheelInventory.retain(next, 0, a);
        expect(next[5] == b && next[0] == null, "stable identity or duplicate");
        expect(FpsWheelInventory.offer(next, c) && next[0] == c, "automatic pocket");
        expect(FpsWheelInventory.offer(next, c) && next[1] == null, "duplicate offer");
        expect(FpsWheelInventory.indexOf(next, pinned) == 7, "pinned pocket moved");
        expect(FpsWheelInventory.same(next, next.clone()), "unchanged wheel");
        Object[] full = new Object[8];
        for (int i = 0; i < full.length; i++) full[i] = new Object();
        expect(!FpsWheelInventory.offer(full, a), "wheel capacity exceeded");
        expect(!FpsWheelInventory.same(full, next), "changed wheel missed");
    }

    private static void checkLiveWheelRouting() {
        for (int width : new int[]{480, 640, 800, 1536}) {
            int height = 360;
            FpsHudLayout.Wheel wheel = new FpsHudLayout.Wheel(width, height, null);
            expect(wheel.contains(width * .5f, height * .47f, width, height),
                    "wheel center misses selection");
            for (boolean blade : new boolean[]{false, true}) {
                FpsHudLayout.Rect fire = FpsHudLayout.onFoot(blade).primary;
                expect(!wheel.contains(
                        (fire.left + fire.width * .5f) * width,
                        (fire.top + fire.height * .5f) * height, width, height),
                        "wheel captures primary attack");
            }
            expect(!wheel.contains(width * .08f, height * .8f, width, height),
                    "wheel captures movement pad");
            float radius = Math.min(height * .234f, width * .17f);
            FpsHudLayout.Wheel left = new FpsHudLayout.Wheel(width, height, new FpsHudLayout.Rect(
                    .21f - radius / width, .376f - radius / height, 2f * radius / width, 2f * radius / height));
            expect(!left.contains(width * .50f, height * .50f, width, height), "wheel covers aim");
            for (int count = 1; count <= 8; count++) {
                for (int i = 0; i < count; i++) {
                    FpsHudLayout.Rect cell = left.choice(i, count);
                    expect(cell == left.choice(i, count), "cell reallocated during draw");
                    float x = width * (cell.left + cell.width * .5f);
                    float y = height * (cell.top + cell.height * .5f);
                    double angle = Math.PI * 2.0 * i / count - Math.PI * .5;
                    expect(Math.abs(left.dx(x, width) - .22 * Math.cos(angle)) < .00001
                            && Math.abs(left.dy(y, height) - .22 * Math.sin(angle)) < .00001,
                            "projected wheel misses native coordinates");
                    expect(Math.abs(cell.w(width) - cell.h(height)) < .0001f, "wheel stretched");
                    for (int sx : new int[]{-1, 1}) for (int sy : new int[]{-1, 1}) {
                        expect(left.contains(x + sx * cell.w(width) / 2, y + sy * cell.h(height) / 2,
                                width, height), "outer corner of choice routes to movement");
                    }
                }
            }
        }
    }

    private static void checkClaw(float width, float height) {
        FpsHudLayout.Controls pads = FpsHudLayout.onFoot(false);
        FpsHudLayout.Rect[] targets = {pads.status, pads.pack, pads.exit, pads.leanLeft,
                pads.leanRight, pads.swap, pads.light, pads.jump, pads.grenade, pads.reset,
                pads.interact, pads.parry, pads.primary, pads.secondary, pads.tactical, pads.sight, pads.quickStrip};
        checkSeparated(targets, width, height);
        for (FpsHudLayout.Rect target : targets) {
            expect(!target.contains(.15f * width, .79f * height, width, height), "movement blocked");
            expect(!target.contains(.67f * width, .67f * height, width, height), "camera blocked");
        }
        for (FpsHudLayout.Rect key : new FpsHudLayout.Rect[]{pads.parry, pads.primary, pads.secondary, pads.tactical}) {
            expect(key.top + key.height <= .25f && key.w(width) >= 50f && key.h(height) >= 60f,
                    "claw index target too small or too far");
        }
        for (int i = 0; i < QUICKSLOTS; i++) {
            FpsHudLayout.Rect box = FpsHudLayout.quickSlot(i, QUICKSLOTS, pads.quickStrip);
            expect(FpsHudLayout.quickSlotAt((box.left + box.width / 2) * width,
                    (box.top + box.height / 2) * height, width, height, QUICKSLOTS, pads.quickStrip) == i,
                    "claw strip mismatch");
        }
    }

    private static void checkNativeLayoutPacket() {
        float[] data = new float[80];
        for (int i = 0; i < 16; i++) {
            data[i * 4] = i * .02f;
            data[i * 4 + 1] = .1f;
            data[i * 4 + 2] = .1f;
            data[i * 4 + 3] = .1f;
        }
        data[64] = .35f;
        FpsHudLayout.Controls pads = FpsHudLayout.nativeOnFoot(true, data);
        expect(pads.blade && pads.primary.left == data[48], "Rust primary pad index");
        expect(pads.tactical.left == data[60], "Rust tactical pad index");
        expect(pads.theme[0] == .35f, "Rust palette index");
        float[] modern = java.util.Arrays.copyOf(data, 88);
        float[] extra = {.252f, .875f, .496f, .100f, .066f, .707f, .078f, .156f};
        System.arraycopy(extra, 0, modern, 80, extra.length);
        FpsHudLayout.Controls bladeStyled = FpsHudLayout.nativeOnFoot(true, modern);
        expect(bladeStyled.bladeStick != null && bladeStyled.clawPacket == null && bladeStyled.readouts == null,
                "blade visual extension must not enable firearm input");
        expect(bladeStyled.parry.left == pads.parry.left && bladeStyled.primary.left == pads.primary.left
                && bladeStyled.secondary.left == pads.secondary.left, "blade style moved a combat control");
        expect(FpsHudLayout.nativeOnFoot(false, modern) == FpsHudLayout.onFoot(false),
                "firearm mode accepted blade extension");
        modern[87] = 0f;
        expect(FpsHudLayout.nativeOnFoot(true, modern) == FpsHudLayout.onFoot(true), "zero blade stick radius");
        float[] expanded = java.util.Arrays.copyOf(data, 144);
        for (int p = 80; p < expanded.length; p += 4) {
            expanded[p] = p * .001f;
            expanded[p + 1] = .1f;
            expanded[p + 2] = .06f;
            expanded[p + 3] = .11f;
        }
        expanded[110] = .84f;
        expanded[111] = .82f;
        FpsHudLayout.Controls claw = FpsHudLayout.nativeOnFoot(false, expanded);
        expect(claw.readouts != null && claw.readouts.ammo.left == expanded[116]
                && claw.readouts.contacts.left == expanded[120] && claw.readouts.nearest.left == expanded[124]
                && claw.readouts.debuffs.left == expanded[128] && claw.readouts.effects.left == expanded[132]
                && claw.readouts.stick.left == expanded[136] && claw.readouts.wheel.left == expanded[140],
                "readout positions");
        // A right-hand display cutout moves INTERACT into the original fixed ADS pad.
        for (float scale : new float[]{1f, .75f}) {
            float[] inset = expanded.clone();
            inset[108] = inset[109] = 0f;
            inset[110] = .92f;
            inset[111] = 1f;
            inset[40] = (.850f + .063f * (1f - scale)) * inset[110];
            inset[41] = .475f + .070f * (1f - scale);
            inset[42] = .126f * scale * inset[110];
            inset[43] = .140f * scale;
            FpsHudLayout.Controls controls = FpsHudLayout.nativeOnFoot(false, inset);
            expect(controls.clawPacket != null, "adaptive ADS layout fell back");
            checkSeparated(new FpsHudLayout.Rect[]{controls.sight, controls.interact}, 1536, 691);
            expect(Math.abs(controls.sight.height - .1064f * scale) < .00001f, "ADS ignored HUD scale");
        }
        FpsHudLayout.PackLayout pack = new FpsHudLayout.PackLayout(1536, 691, claw);
        expect(pack.y > 691f * (1f - expanded[109] - .872f * expanded[111]), "inset pack touches slots");
        expect(FpsHudLayout.nativeOnFoot(true, expanded) == FpsHudLayout.onFoot(true), "blade took adaptive packet");
        expanded[139] = 0;
        expect(FpsHudLayout.nativeOnFoot(false, expanded) == FpsHudLayout.onFoot(false), "zero radius accepted");
        data[64] = Float.NaN;
        expect(FpsHudLayout.nativeOnFoot(true, data) == FpsHudLayout.onFoot(true), "invalid packet fallback");
        expect(FpsHudLayout.nativeOnFoot(false, null) == FpsHudLayout.onFoot(false), "old native fallback");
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
        fire.touchDown(0, true);
        fire.touchUp(0, false);
        expect(fire.active(false) && !fire.touchHeld(), "short tap lost before rendering");

        fire.afterFrame(0);
        fire.afterFrame(0);
        expect(fire.active(false), "zero-tick frame consumed the tap");
        fire.afterFrame(1);
        expect(!fire.active(false), "released tap remained after a fixed tick");

        fire.touchDown(0, true);
        fire.afterFrame(8);
        expect(fire.active(false), "held trigger broke after catch-up ticks");
        fire.touchUp(0, false);
        expect(!fire.active(false), "released hold should stop firing");

        fire.touchDown(0, true);
        fire.touchUp(0, true);
        expect(!fire.active(false), "cancelled touch left a pending shot");

        fire.queuePress();
        fire.afterFrame(0);
        expect(fire.active(false), "short keyboard tap lost before a fixed tick");
        fire.clear();
        expect(!fire.active(false), "closing or leaving gameplay leaked a queued shot");
        expect(fire.active(true), "held keyboard still needs to fire");
    }

    private static void checkIndependentTouches() {
        FpsFireInput input = new FpsFireInput();
        // Thumb 0 is moving. Index 2 starts a sweep before thumb 1 touches down.
        expect(input.touchDown(2, false) && input.lookPointer() == -1, "sweep took camera");
        expect(input.startLook(1) && !input.startLook(3), "camera ownership");
        expect(!input.touchUp(3, false) && !input.touchUp(0, false), "guard or movement stole a touch");
        expect(!input.touchDown(3, false), "second index replaced held sweep");
        expect(input.lookPointer() == 1 && input.attackPointer() == 2, "independent fingers");
        expect(input.touchUp(1, false) && input.lookPointer() == -1, "camera returned to sweep");
        expect(input.startLook(0), "thumb could not re-engage");
        expect(input.changeLayout() == 2 && !input.active(false), "sweep leaked into next weapon");
        expect(input.lookPointer() == 0 && !input.touchUp(2, false), "look lost on switch");
        expect(input.touchDown(1, true) && input.lookPointer() == 0, "gun stole active look");
        expect(input.touchUp(0, false) && input.lookPointer() == 1, "gun did not resume aiming");
        expect(input.startLook(2) && input.lookPointer() == 2, "look takeover broken");
        expect(input.touchUp(2, true) && input.lookPointer() == 1, "cancelled look lost gun aim");
        input.changeLayout();
        expect(!input.active(false) && input.lookPointer() == -1, "gun touch became a sweep");
        expect(input.touchDown(0, true) && input.lookPointer() == 0, "gun no longer aims on press");
        input.clear();
        expect(input.startLook(1) && input.touchDown(2, false), "look first");
        expect(input.touchUp(2, true) && !input.active(false) && input.lookPointer() == 1, "cancelled sweep");
        input.clear();
        expect(!input.active(false) && input.lookPointer() == -1, "stale pointer on resume");
    }

    private static void checkBlade(float width, float height) {
        FpsHudLayout.Controls pads = FpsHudLayout.onFoot(true);
        FpsHudLayout.Rect[] gameplay = {
                pads.status, FpsHudLayout.ALPHA_CREDIT, FpsHudLayout.ALPHA_CONTACTS, pads.feedback,
                pads.pack, pads.exit, pads.leanLeft, pads.leanRight, pads.swap, pads.grenade, pads.reset,
                pads.parry, pads.jump, pads.light, pads.interact, pads.secondary, pads.primary,
                FpsHudLayout.QUICK_SLOTS
        };
        checkSeparated(gameplay, width, height);
        for (FpsHudLayout.Rect rect : gameplay) {
            expect(!rect.contains(.15f * width, .79f * height, width, height), "stick obstructed");
            expect(!rect.contains(.5f * width, .5f * height, width, height), "aim obstructed");
            for (float x = .51f; x < .84f; x += .02f) {
                for (float y = .45f; y < .87f; y += .02f) {
                    expect(!rect.contains(x * width, y * height, width, height), "right thumb obstructed");
                }
            }
        }
        for (FpsHudLayout.Rect key : new FpsHudLayout.Rect[] {pads.parry, pads.primary, pads.secondary}) {
            expect(key.top >= .03f && key.top + key.height <= .25f, "index finger reach");
            expect(key.w(width) >= 50 && key.h(height) >= 60, "blade target too small");
        }
        expect(pads.parry.left < .1f && pads.primary.left > .80f && pads.secondary.left > .7f,
                "wrong hand assignment");
        expect(pads.exit.top >= .875f && pads.pack.top >= .875f, "menu overlaps the backpack");
        FpsHudLayout.Controls normal = FpsHudLayout.onFoot(false);
        expect(normal.primary == FpsHudLayout.FIRE && normal.secondary == FpsHudLayout.RELOAD
                && normal.parry == FpsHudLayout.PARRY && normal.grenade == FpsHudLayout.THROW
                && normal.leanLeft == FpsHudLayout.LEAN_LEFT && normal.leanRight == FpsHudLayout.LEAN_RIGHT
                && normal.swap == FpsHudLayout.SWITCH && normal.light == FpsHudLayout.LIGHT
                && normal.jump == FpsHudLayout.JUMP && normal.interact == FpsHudLayout.INTERACT
                && normal.reset == FpsHudLayout.RESET_SHOP && normal.pack == FpsHudLayout.PACK
                && normal.exit == FpsHudLayout.EXIT && normal.status == FpsHudLayout.STATUS,
                "normal layout changed");
    }

    private static void check(float width, float height) {
        FpsHudLayout.Rect[] gameplay = {
                FpsHudLayout.STATUS, FpsHudLayout.ALPHA_CREDIT, FpsHudLayout.ALPHA_CONTACTS,
                FpsHudLayout.PACK, FpsHudLayout.EXIT,
                FpsHudLayout.LEAN_LEFT, FpsHudLayout.LEAN_RIGHT, FpsHudLayout.SWITCH,
                FpsHudLayout.THROW, FpsHudLayout.RESET_SHOP, FpsHudLayout.PARRY, FpsHudLayout.JUMP, FpsHudLayout.LIGHT, FpsHudLayout.INTERACT, FpsHudLayout.RELOAD,
                FpsHudLayout.FIRE, FpsHudLayout.CLAW_QUICK_SLOTS
        };
        FpsHudLayout.Rect[] radioButtons = {
                FpsHudLayout.RADIO_TITLE, FpsHudLayout.RADIO_ARCHIVE, FpsHudLayout.RADIO_NOTICE,
                FpsHudLayout.RADIO_AMMO, FpsHudLayout.RADIO_MEDKIT, FpsHudLayout.RADIO_CLOSE
        };
        FpsHudLayout.Rect[] archive = {
                FpsHudLayout.RADIO_TITLE, FpsHudLayout.RADIO_ARCHIVE, FpsHudLayout.RADIO_ENTRY,
                FpsHudLayout.RADIO_PREV, FpsHudLayout.RADIO_NEXT, FpsHudLayout.RADIO_CLOSE
        };
        checkSeparated(archive, width, height);
        for (FpsHudLayout.Rect rect : archive) checkInside(rect, FpsHudLayout.RADIO);
        checkSeparated(gameplay, width, height);
        checkSeparated(radioButtons, width, height);
        checkBlade(width, height);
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
            FpsHudLayout.Rect caption = p.actionBounds(i, width, height);
            checkProjectionMatchesTouch(caption, width, height);
            expect(p.actionAt(caption.x(width) + caption.w(width)/2, caption.bottom(height) + caption.h(height)/2) == i,
                    "pack label outside touch area");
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
