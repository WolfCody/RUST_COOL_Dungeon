package com.shatteredpixel.shatteredpixeldungeon.scenes;

/** Screen-space layout shared by the FPS renderer and its touch handler. */
final class FpsHudLayout {
    static final String HEALTH_ICON_ASSET = "ui/wolf_health_icon.png";
    static final Rect LAB_PHOTO = new Rect(.45f, .885f, .10f, .095f);
    static final Rect STATUS = new Rect(0.024f, 0.250f, 0.270f, 0.145f);
    static final Rect ALPHA_CREDIT = new Rect(0.310f, 0.021f, 0.405f, 0.046f);
    static final Rect CONTACTS = new Rect(0.310f, 0.025f, 0.405f, 0.052f);
    static final Rect ALPHA_CONTACTS = new Rect(0.310f, 0.074f, 0.405f, 0.052f);
    static final Rect PACK = new Rect(0.024f, 0.865f, 0.138f, 0.115f);
    static final Rect EXIT = new Rect(0.838f, 0.865f, 0.138f, 0.115f);
    static final Rect LEAN_LEFT = new Rect(0.024f, 0.480f, 0.104f, 0.112f);
    static final Rect LEAN_RIGHT = new Rect(0.141f, 0.480f, 0.104f, 0.112f);
    static final Rect SWITCH = new Rect(0.720f, 0.250f, 0.108f, 0.105f);
    static final Rect THROW = new Rect(0.860f, 0.370f, 0.116f, 0.105f);
    static final Rect RESET_SHOP = new Rect(0.720f, 0.370f, 0.108f, 0.105f);
    static final Rect PARRY = new Rect(0.024f, 0.035f, 0.130f, 0.180f);
    static final Rect JUMP = new Rect(0.860f, 0.690f, 0.116f, 0.145f);
    static final Rect LIGHT = new Rect(0.860f, 0.250f, 0.116f, 0.105f);
    private static final Rect SIGHT = new Rect(.720f, .495f, .105f, .106f);
    static final Rect INTERACT = new Rect(0.860f, 0.490f, 0.116f, 0.110f);
    static final Rect RELOAD = new Rect(0.720f, 0.035f, 0.108f, 0.180f);
    static final Rect FIRE = new Rect(0.840f, 0.035f, 0.136f, 0.180f);
    static final Rect QUICK_SLOTS = new Rect(0.252f, 0.875f, 0.496f, 0.100f);
    static final Rect CLAW_QUICK_SLOTS = new Rect(.180f, .865f, .640f, .115f);
    static final Rect TACTICAL = new Rect(0.168f, 0.035f, 0.128f, 0.180f);

    /** A projection of Rust's wheel_choice coordinates. Both axes use the
     * same pixel scale. Cache the cells across the shape and sprite passes. */
    static final class Wheel {
        final float cx, cy, unitX, unitY;
        final boolean anchored;
        private final Rect[] cells = new Rect[8];
        private int cellCount;

        Wheel(float screenWidth, float screenHeight, Rect bounds) {
            anchored = bounds != null;
            if (anchored) {
                cx = bounds.left + bounds.width * .5f;
                cy = bounds.top + bounds.height * .5f;
                unitX = bounds.width / .66f;
                unitY = bounds.height / .66f;
            } else {
                cx = .5f;
                cy = .47f;
                unitX = screenHeight / Math.max(1f, screenWidth);
                unitY = 1f;
            }
        }

        float dx(float x, float width) { return (x / width - cx) / unitX; }
        float dy(float y, float height) { return (y / height - cy) / unitY; }

        boolean contains(float x, float y, float width, float height) {
            if (width <= 0 || height <= 0) return false;
            float dx = dx(x, width), dy = dy(y, height);
            // Includes the outer corners of the diagonal item cells.
            float radius = anchored ? .33f : .322f;
            return dx * dx + dy * dy <= radius * radius;
        }

        Rect choice(int index, int count) {
            if (count != cellCount) {
                for (int i = 0; i < count; i++) {
                    double angle = 2.0 * Math.PI * i / count - Math.PI * .5;
                    cells[i] = new Rect(cx + ((float)Math.cos(angle) * .22f - .075f) * unitX,
                            cy + ((float)Math.sin(angle) * .22f - .075f) * unitY,
                            .15f * unitX, .15f * unitY);
                }
                cellCount = count;
            }
            return cells[index];
        }
    }

    static final Rect DEV = new Rect(.594f, .265f, .108f, .094f);
    static final Rect DEV_POTIONS = new Rect(.10f, .12f, .24f, .105f);
    static final Rect DEV_SCROLLS = new Rect(.35f, .12f, .24f, .105f);
    static final Rect DEV_PREVIEW = new Rect(.60f, .12f, .18f, .105f);
    static final Rect DEV_CLOSE = new Rect(.79f, .12f, .11f, .105f);
    static final Rect DEV_DZEK = new Rect(.10f, .79f, .30f, .105f);
    static final Rect DZEK_BACK = new Rect(.78f, .06f, .18f, .11f);
    static final Rect DZEK_STUDIO = new Rect(.04f, .06f, .20f, .11f);
    static final Rect DZEK_MODE = new Rect(.27f, .06f, .20f, .11f);
    static final Rect DZEK_FOCUS = new Rect(.51f, .06f, .20f, .11f);
    static final Rect DZEK_STICK = new Rect(.04f, .67f, .22f, .27f);
    static final Rect DZEK_UP = new Rect(.82f, .65f, .14f, .13f);
    static final Rect DZEK_DOWN = new Rect(.82f, .81f, .14f, .13f);
    static final Rect DZEK_ZOOM_OUT = new Rect(.04f, .82f, .11f, .12f);
    static final Rect DZEK_ZOOM_IN = new Rect(.16f, .82f, .11f, .12f);


    static Rect devItem(int code) {
        return new Rect(.10f + (code % 3) * .27f, .27f + (code / 3) * .125f,
                .26f, .112f);
    }

    private static final float[] DEFAULT_FIELD_THEME = {
            .035f, .044f, .047f, .60f, .055f, .060f, .050f, .80f,
            .23f, .17f, .09f, .92f, .65f, .52f, .31f, .75f
    };

    private static final float[] CLAW_THEME = {
            .025f, .040f, .044f, .48f, .045f, .080f, .081f, .76f,
            .12f, .28f, .25f, .92f, .40f, .69f, .62f, .85f
    };

    /** Extra display regions from Rust. All are decoded once per layout. */
    static final class Readouts {
        final Rect ammo, contacts, nearest, debuffs, effects, stick, wheel;

        Readouts(float[] data) {
            ammo = rect(data, 116);
            contacts = rect(data, 120);
            nearest = rect(data, 124);
            debuffs = rect(data, 128);
            effects = rect(data, 132);
            stick = rect(data, 136);
            wheel = data.length >= 144 ? rect(data, 140) : null;
        }
    }

    private static Rect rect(float[] data, int p) {
        return new Rect(data[p], data[p + 1], data[p + 2], data[p + 3]);
    }

    /** One immutable map per on-foot layout. Drawing and touch use the same instances. */
    static final class Controls {
        final Rect status, pack, exit, leanLeft, leanRight, swap, light, jump;
        final Rect grenade, reset, interact, parry, primary, secondary, feedback, tactical, sight;
        final float[] theme;
        final Rect quickStrip;
        final float[] clawPacket;
        final Rect[] clawSlots;
        final Rect clawWolf, bladeStick;
        final Readouts readouts;
        final boolean blade;

        private Controls(boolean blade) {
            this.blade = blade;
            tactical = blade ? new Rect(.612f, .735f, .116f, .122f) : TACTICAL;
            theme = blade ? DEFAULT_FIELD_THEME : CLAW_THEME;
            quickStrip = blade ? QUICK_SLOTS : CLAW_QUICK_SLOTS;
            sight = SIGHT;
            clawPacket = null;
            clawSlots = null;
            clawWolf = null;
            bladeStick = null;
            readouts = null;
            // On a phone the two index fingers rest on the outside pads.
            // The heavy strike is one short move inwards from the sweep.
            parry = blade ? new Rect(.032f, .046f, .124f, .198f) : PARRY;
            primary = blade ? new Rect(.844f, .046f, .124f, .198f) : FIRE;
            secondary = blade ? new Rect(.718f, .046f, .112f, .198f) : RELOAD;
            status = blade ? new Rect(.170f, .046f, .136f, .198f) : STATUS;
            feedback = blade ? new Rect(.316f, .175f, .388f, .085f)
                    : new Rect(.310f, .175f, .388f, .085f);

            // Menu and equipment flank the unchanged quick slots. Keep the
            // exit away from the attack pads, even with the backpack open.
            exit = blade ? new Rect(.024f, .875f, .098f, .100f) : EXIT;
            pack = blade ? new Rect(.134f, .875f, .106f, .100f) : PACK;
            swap = blade ? new Rect(.760f, .875f, .106f, .100f) : SWITCH;
            light = blade ? new Rect(.878f, .875f, .098f, .100f) : LIGHT;
            leanLeft = blade ? new Rect(.026f, .520f, .104f, .108f) : LEAN_LEFT;
            leanRight = blade ? new Rect(.143f, .520f, .104f, .108f) : LEAN_RIGHT;
            jump = blade ? new Rect(.860f, .705f, .116f, .145f) : JUMP;
            interact = blade ? new Rect(.842f, .575f, .134f, .110f) : INTERACT;
            grenade = blade ? new Rect(.865f, .322f, .111f, .107f) : THROW;
            reset = blade ? new Rect(.742f, .322f, .111f, .107f) : RESET_SHOP;
        }

        private Controls(boolean blade, Rect[] rects, float[] theme, Rect quickStrip,
                float[] packet, Rect bladeStick) {
            this.blade = blade;
            this.bladeStick = bladeStick;
            this.theme = theme;
            this.quickStrip = quickStrip;
            this.clawPacket = packet;
            clawSlots = packet == null ? null : new Rect[6];
            clawWolf = packet == null || packet.length < 116 ? null : rect(packet, 112);
            readouts = packet != null && packet.length >= 140 ? new Readouts(packet) : null;
            if (clawSlots != null) {
                for (int i = 0; i < clawSlots.length; i++) {
                    int p = 84 + i * 4;
                    clawSlots[i] = rect(packet, p);
                }
            }
            status = rects[0]; pack = rects[1]; exit = rects[2];
            leanLeft = rects[3]; leanRight = rects[4]; swap = rects[5];
            light = rects[6]; jump = rects[7]; grenade = rects[8];
            reset = rects[9]; interact = rects[10]; parry = rects[11];
            primary = rects[12]; secondary = rects[13]; feedback = rects[14];
            tactical = rects[15];
            // The interaction pad already includes the cutout insets and user scale.
            // Keep ADS immediately to its left without adding a new JNI layout.
            sight = packet == null ? SIGHT : new Rect(
                    interact.left - 1.03f * interact.width, interact.top + .12f * interact.height,
                    .83f * interact.width, .76f * interact.height);
        }
    }

    private static final Controls STANDARD = new Controls(false);
    private static final Controls BERSERK = new Controls(true);

    static Controls onFoot(boolean blade) {
        return blade ? BERSERK : STANDARD;
    }

    /** Validate the Rust packet once; retain the historical layout as fallback. */
    static Controls nativeOnFoot(boolean blade, float[] data) {
        if (data == null) return onFoot(blade);
        boolean adaptive = !blade && (data.length == 112 || data.length == 116 || data.length == 140 || data.length == 144);
        boolean styledBlade = blade && data.length == 88;
        if (!adaptive && !styledBlade && data.length != 80 && data.length != 84) return onFoot(blade);
        for (float value : data) {
            if (!Float.isFinite(value) || value < 0f || value > 1f) return onFoot(blade);
        }
        Rect[] rects = new Rect[16];
        for (int i = 0; i < rects.length; i++) {
            int p = i * 4;
            if (data[p + 2] <= 0f || data[p + 3] <= 0f
                    || data[p] + data[p + 2] > 1f || data[p + 1] + data[p + 3] > 1f) {
                return onFoot(blade);
            }
            rects[i] = rect(data, p);
        }
        float[] theme = new float[16];
        System.arraycopy(data, 64, theme, 0, theme.length);
        Rect strip = QUICK_SLOTS;
        if (data.length >= 84) {
            if (data[82] <= 0 || data[83] <= 0 || data[80] + data[82] > 1f
                    || data[81] + data[83] > 1f) return onFoot(blade);
            strip = rect(data, 80);
        }
        if (data.length >= 112) {
            for (int p = 84; p < data.length; p += 4) {
                if (data[p+2] <= 0 || data[p+3] <= 0 || data[p] + data[p+2] > 1.000001f
                        || data[p+1] + data[p+3] > 1.000001f) return onFoot(blade);
            }
        }
        Rect bladeStick = null;
        if (styledBlade) {
            if (data[86] <= 0 || data[87] <= 0 || data[84] + data[86] > 1f
                    || data[85] + data[87] > 1f) return onFoot(blade);
            bladeStick = rect(data, 84);
        }
        return new Controls(blade, rects, theme, strip, adaptive ? data : null, bladeStick);
    }

    static final Rect DEATH = new Rect(0.315f, 0.365f, 0.370f, 0.283f);
    static final Rect DEATH_EXIT = new Rect(0.373f, 0.505f, 0.254f, 0.110f);
    static final Rect RADIO = new Rect(0.242f, 0.170f, 0.516f, 0.662f);
    static final Rect RADIO_TITLE = new Rect(0.256f, 0.186f, 0.231f, 0.101f);
    static final Rect RADIO_ARCHIVE = new Rect(0.501f, 0.186f, 0.232f, 0.101f);
    static final Rect RADIO_NOTICE = new Rect(0.257f, 0.295f, 0.486f, 0.109f);
    static final Rect RADIO_ENTRY = new Rect(0.265f, 0.296f, 0.470f, 0.230f);
    static final Rect RADIO_PREV = new Rect(0.267f, 0.540f, 0.224f, 0.116f);
    static final Rect RADIO_NEXT = new Rect(0.509f, 0.540f, 0.224f, 0.116f);
    static final Rect RADIO_AMMO = new Rect(0.287f, 0.418f, 0.426f, 0.101f);
    static final Rect RADIO_MEDKIT = new Rect(0.287f, 0.536f, 0.426f, 0.101f);
    static final Rect SHOP_TRADE = new Rect(0.258f, 0.687f, 0.303f, 0.114f);
    static final Rect SHOP_LEAVE = new Rect(0.574f, 0.687f, 0.168f, 0.114f);
    static final Rect SHOP_TITLE = new Rect(0.257f, 0.183f, 0.486f, 0.071f);
    static final Rect SHOP_NOTICE = new Rect(0.257f, 0.255f, 0.486f, 0.151f);
    static final Rect RADIO_CLOSE = new Rect(0.372f, 0.701f, 0.256f, 0.100f);
    static final Rect JUKEBOX = new Rect(0.195f, 0.155f, 0.610f, 0.686f);
    static final Rect JUKEBOX_TITLE = new Rect(0.225f, 0.177f, 0.550f, 0.076f);
    static final Rect JUKEBOX_STATUS = new Rect(0.225f, 0.260f, 0.550f, 0.092f);
    static final Rect JUKEBOX_SOURCE = new Rect(0.225f, 0.364f, 0.550f, 0.080f);
    static final Rect JUKEBOX_ON = new Rect(0.226f, 0.466f, 0.263f, 0.105f);
    static final Rect JUKEBOX_OFF = new Rect(0.511f, 0.466f, 0.263f, 0.105f);
    static final Rect JUKEBOX_LOCAL = new Rect(0.226f, 0.594f, 0.263f, 0.105f);
    static final Rect JUKEBOX_TOWN = new Rect(0.511f, 0.594f, 0.263f, 0.105f);
    static final Rect JUKEBOX_CLOSE = new Rect(0.366f, 0.718f, 0.268f, 0.100f);

    enum JukeboxButton { ON, OFF, LOCAL, TOWN, CLOSE, NONE }

    static JukeboxButton jukeboxButtonAt(float x, float y, float width, float height) {
        if (JUKEBOX_ON.contains(x, y, width, height)) return JukeboxButton.ON;
        if (JUKEBOX_OFF.contains(x, y, width, height)) return JukeboxButton.OFF;
        if (JUKEBOX_LOCAL.contains(x, y, width, height)) return JukeboxButton.LOCAL;
        if (JUKEBOX_TOWN.contains(x, y, width, height)) return JukeboxButton.TOWN;
        if (JUKEBOX_CLOSE.contains(x, y, width, height)) return JukeboxButton.CLOSE;
        return JukeboxButton.NONE;
    }

    static final Rect CAR_SPEED = new Rect(0.032f, 0.036f, 0.245f, 0.104f);
    static final Rect CAR_CAMERA = new Rect(0.725f, 0.036f, 0.109f, 0.117f);
    static final Rect CAR_EXIT = new Rect(0.845f, 0.036f, 0.123f, 0.117f);
    static final Rect CAR_LEFT = new Rect(0.035f, 0.738f, 0.130f, 0.193f);
    static final Rect CAR_RIGHT = new Rect(0.179f, 0.738f, 0.130f, 0.193f);
    static final Rect CAR_GAS = new Rect(0.801f, 0.542f, 0.164f, 0.180f);
    static final Rect CAR_BRAKE = new Rect(0.801f, 0.741f, 0.164f, 0.190f);

    static int carSteerAt(float x, float y, float width, float height) {
        if (CAR_LEFT.contains(x, y, width, height)) return -1;
        if (CAR_RIGHT.contains(x, y, width, height)) return 1;
        return 0;
    }

    static int carPedalAt(float x, float y, float width, float height) {
        if (CAR_BRAKE.contains(x, y, width, height)) return -1;
        if (CAR_GAS.contains(x, y, width, height)) return 1;
        return 0;
    }

    /** Sprint near the forward edge; a small margin prevents flickering. */
    static boolean touchSprint(float forwardTravel, float rightTravel, boolean wasSprinting) {
        return forwardTravel >= (wasSprinting ? 0.89f : 0.97f)
                && Math.abs(rightTravel) <= (wasSprinting ? 0.33f : 0.28f);
    }

    static final float PACK_HEIGHT = 0.720f;

    /** Shared pixel geometry for rendering, hit testing and scrolling. */
    static final class PackLayout {
        static final int MAX_ROWS = 5;
        final float scale, x, y, width, height, rowHeight, firstRowY, actionY, actionHeight;
        final int rows;

        PackLayout(float screenWidth, float screenHeight) {
            this(screenWidth, screenHeight, null);
        }

        PackLayout(float screenWidth, float screenHeight, Controls pads) {
            float[] safe = pads != null && pads.readouts != null ? pads.clawPacket : null;
            float viewWidth = safe == null ? screenWidth : screenWidth * safe[110];
            float viewHeight = safe == null ? screenHeight : screenHeight * safe[111];
            scale = Math.max(0.1f, viewHeight / 360f);
            width = Math.min(viewWidth * 0.82f, 620f * scale);
            height = viewHeight * PACK_HEIGHT;
            x = (viewWidth - width) * 0.5f + (safe == null ? 0f : safe[108] * screenWidth);
            y = (viewHeight - height) * 0.5f + (safe == null ? 0f : (1f - safe[109] - safe[111]) * screenHeight);
            rowHeight = 24f * scale;
            actionHeight = 25f * scale;
            actionY = y + height - 66f * scale;
            firstRowY = actionY - 12f * scale;
            rows = Math.max(1, Math.min(MAX_ROWS,
                    (int)((firstRowY - y - 58f * scale) / rowHeight) + 1));
        }

        int clampOffset(int offset, int count) {
            return Math.max(0, Math.min(offset, Math.max(0, count - rows)));
        }

        float actionWidth() { return (width - 12f * scale - 16f * scale) / 5f; }

        float actionX(int action) { return x + 6f * scale + action * (actionWidth() + 4f * scale); }

        Rect actionBounds(int index, float screenWidth, float screenHeight) {
            return new Rect(actionX(index) / screenWidth, (screenHeight - actionY - actionHeight) / screenHeight,
                    actionWidth() / screenWidth, actionHeight / screenHeight);
        }

        int actionAt(float px, float py) {
            if (py < actionY || py >= actionY + actionHeight) return -1;
            for (int i = 0; i < 5; i++) {
                if (px >= actionX(i) && px < actionX(i) + actionWidth()) return i;
            }
            return -1;
        }

        int rowAt(float px, float py, int offset, int count) {
            if (px < x + 12f * scale || px >= x + width - 12f * scale) return -1;
            int row = (int)Math.floor((firstRowY + 10f * scale - py) / rowHeight);
            int index = clampOffset(offset, count) + row;
            float rowY = firstRowY - row * rowHeight;
            return row >= 0 && row < rows && index < count && py >= rowY - 12f * scale
                    ? index : -1;
        }

        boolean inList(float px, float py) {
            return px >= x + 12f * scale && px < x + width - 12f * scale
                    && py < firstRowY + 10f * scale
                    && py >= firstRowY + 10f * scale - rows * rowHeight;
        }
    }

    static int quickSlotAt(float x, float y, float width, float height, int count) {
        return quickSlotAt(x, y, width, height, count, QUICK_SLOTS);
    }

    static int quickSlotAt(float x, float y, float width, float height, int count, Rect strip) {
        for (int slot = 0; slot < count; slot++) {
            if (quickSlot(slot, count, strip).contains(x, y, width, height)) {
                return slot;
            }
        }
        return -1;
    }

    static Rect quickSlot(int index, int count) {
        return quickSlot(index, count, QUICK_SLOTS);
    }

    static Rect quickSlot(int index, int count, Rect strip) {
        float gap = 0.008f;
        float width = (strip.width - (count - 1) * gap) / count;
        return new Rect(strip.left + index * (width + gap), strip.top,
                width, strip.height);
    }

    private FpsHudLayout() {}

    /** Normalized top-left logical bounds, with a bottom-left GL conversion. */
    static final class Rect {
        final float left, top, width, height;

        Rect(float left, float top, float width, float height) {
            this.left = left;
            this.top = top;
            this.width = width;
            this.height = height;
        }

        boolean contains(float x, float y, float screenWidth, float screenHeight) {
            return screenWidth > 0f && screenHeight > 0f
                    && x >= x(screenWidth) && x < (left + width) * screenWidth
                    && y >= top * screenHeight && y < (top + height) * screenHeight;
        }

        float x(float screenWidth) { return left * screenWidth; }
        float bottom(float screenHeight) { return (1f - top - height) * screenHeight; }
        float w(float screenWidth) { return width * screenWidth; }
        float h(float screenHeight) { return height * screenHeight; }
    }
}
