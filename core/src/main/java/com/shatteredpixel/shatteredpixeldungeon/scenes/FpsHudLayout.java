package com.shatteredpixel.shatteredpixeldungeon.scenes;

/** Screen-space layout shared by the FPS renderer and its touch handler. */
final class FpsHudLayout {
    static final String HEALTH_ICON_ASSET = "ui/wolf_health_icon.png";
    static final Rect STATUS = new Rect(0.024f, 0.022f, 0.270f, 0.159f);
    static final Rect ALPHA_CREDIT = new Rect(0.310f, 0.021f, 0.405f, 0.046f);
    static final Rect CONTACTS = new Rect(0.310f, 0.025f, 0.405f, 0.052f);
    static final Rect ALPHA_CONTACTS = new Rect(0.310f, 0.074f, 0.405f, 0.052f);
    static final Rect PACK = new Rect(0.746f, 0.024f, 0.108f, 0.106f);
    static final Rect EXIT = new Rect(0.868f, 0.024f, 0.108f, 0.106f);
    static final Rect LEAN_LEFT = new Rect(0.026f, 0.605f, 0.104f, 0.103f);
    static final Rect LEAN_RIGHT = new Rect(0.143f, 0.605f, 0.104f, 0.103f);
    static final Rect SWITCH = new Rect(0.714f, 0.528f, 0.136f, 0.099f);
    static final Rect PARRY = new Rect(0.714f, 0.419f, 0.136f, 0.098f);
    static final Rect JUMP = new Rect(0.865f, 0.419f, 0.111f, 0.098f);
    static final Rect LIGHT = new Rect(0.865f, 0.528f, 0.111f, 0.099f);
    static final Rect INTERACT = new Rect(0.714f, 0.638f, 0.136f, 0.099f);
    static final Rect RELOAD = new Rect(0.714f, 0.748f, 0.136f, 0.101f);
    static final Rect FIRE = new Rect(0.865f, 0.638f, 0.111f, 0.211f);
    static final Rect QUICK_SLOTS = new Rect(0.252f, 0.875f, 0.496f, 0.100f);
    static final Rect DEATH = new Rect(0.315f, 0.365f, 0.370f, 0.283f);
    static final Rect DEATH_EXIT = new Rect(0.373f, 0.505f, 0.254f, 0.110f);
    static final Rect RADIO = new Rect(0.242f, 0.170f, 0.516f, 0.662f);
    static final Rect RADIO_AMMO = new Rect(0.287f, 0.418f, 0.426f, 0.101f);
    static final Rect RADIO_MEDKIT = new Rect(0.287f, 0.536f, 0.426f, 0.101f);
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

    /** Push past full walking travel to sprint; a small margin prevents flickering. */
    static boolean touchSprint(float forwardTravel, float rightTravel, boolean wasSprinting) {
        return forwardTravel >= (wasSprinting ? 1.02f : 1.14f)
                && Math.abs(rightTravel) <= (wasSprinting ? 0.33f : 0.28f);
    }

    static final float PACK_HEIGHT = 0.720f;

    static int quickSlotAt(float x, float y, float width, float height, int count) {
        for (int slot = 0; slot < count; slot++) {
            if (quickSlot(slot, count).contains(x, y, width, height)) {
                return slot;
            }
        }
        return -1;
    }

    static Rect quickSlot(int index, int count) {
        float gap = 0.008f;
        float width = (QUICK_SLOTS.width - (count - 1) * gap) / count;
        return new Rect(QUICK_SLOTS.left + index * (width + gap), QUICK_SLOTS.top,
                width, QUICK_SLOTS.height);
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
