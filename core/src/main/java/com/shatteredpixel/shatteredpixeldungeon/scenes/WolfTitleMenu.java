package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.Chrome;
import com.shatteredpixel.shatteredpixeldungeon.messages.Messages;
import com.shatteredpixel.shatteredpixeldungeon.ui.RenderedTextBlock;
import com.shatteredpixel.shatteredpixeldungeon.ui.StyledButton;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustTitleBridge;
import com.watabou.gltextures.SmartTexture;
import com.watabou.gltextures.TextureCache;
import com.watabou.noosa.Camera;
import com.watabou.noosa.ColorBlock;
import com.watabou.noosa.Game;
import com.watabou.noosa.Group;
import com.watabou.noosa.Image;
import com.watabou.utils.DeviceCompat;
import com.watabou.utils.RectF;

/** Static Rust terminal with one campaign entrance and Noosa utility controls. */
final class WolfTitleMenu extends Group {
    private static final int ENTER = 0, SETTINGS = 4, GITHUB = 5, LAB = 7;
    private static final int[] ACTIONS = {ENTER, LAB, SETTINGS, GITHUB};
    private final Object textureKey = new Object();
    private final float[] packet;
    private final int width, height;

    static WolfTitleMenu create(RectF safe) {
        return createWelcome(safe, null, RustFpsScene::startNewRunFromTitle);
    }

    static WolfTitleMenu createWelcome(RectF safe, String message, Runnable enter) {
        int w = Camera.main.width, h = Camera.main.height;
        try {
            float[] p = RustTitleBridge.layout(new float[]{w, h, safe.left, safe.top,
                    safe.right, safe.bottom, message == null ? 4f : 5f});
            if (terminalPacket(p)) return new WolfTitleMenu(p, w, h, message, enter, true);
        } catch (LinkageError unavailable) {
            // A build missing the new title entrypoint still exposes the same actions.
        }
        return new WolfTitleMenu(fallbackLayout(safe, w, h), w, h, message, enter, false);
    }

    private static boolean terminalPacket(float[] p) {
        if (p == null || p[64] >= 0f) return false;
        for (int i = 0; i < 12; i++) {
            boolean expected = i == ENTER || i == LAB || i == SETTINGS || i == GITHUB;
            if (expected != (p[4 * i + 2] > 0f && p[4 * i + 3] > 0f)) return false;
        }
        return true;
    }

    // Recovery UI only: keep all four controls reachable even with an older/no native library.
    private static float[] fallbackLayout(RectF safe, int w, int h) {
        float x = Math.min(safe.left, w * .2f), y = Math.min(safe.top, h * .2f);
        float sx = (w - x - Math.min(safe.right, w * .2f)) / w;
        float sy = (h - y - Math.min(safe.bottom, h * .2f)) / h;
        float[] result = new float[65];
        float[][] boxes = {
                {.065f, .625f, .54f, .135f}, {.625f, .625f, .31f, .135f},
                {.065f, .785f, .425f, .112f}, {.51f, .785f, .425f, .112f},
                {.065f, .065f, .87f, .125f}, {.065f, .202f, .87f, .063f},
                {.065f, .29f, .87f, .305f}, {.065f, .945f, .87f, .04f}
        };
        int[] slots = {ENTER, LAB, SETTINGS, GITHUB, 12, 13, 14, 15};
        for (int i = 0; i < slots.length; i++) {
            int at = slots[i] * 4;
            result[at] = x / w + boxes[i][0] * sx;
            result[at + 1] = y / h + boxes[i][1] * sy;
            result[at + 2] = boxes[i][2] * sx;
            result[at + 3] = boxes[i][3] * sy;
        }
        return result;
    }

    private WolfTitleMenu(float[] packet, int w, int h, String message, Runnable enter, boolean nativeLayout) {
        this.packet = packet;
        width = w;
        height = h;
        boolean painted = nativeLayout && addCorridor(w, h);
        if (!painted) add(new ColorBlock(w, h, 0xFF101719));
        label(12, "RUST COOL DUNGEON", 19, 0xF1DEC0, false);
        label(13, msg("wolf_byline"), 8, 0x95BFB1, false);
        label(14, message == null ? msg("wolf_description") : message, 8, 0xE5E8DE, true);
        label(15, "v" + Game.version, 6, 0x9CA9A3, false);

        for (int id : ACTIONS) {
            switch (id) {
                case ENTER: addAction(id, msg("wolf_fps"), enter, painted); break;
                case LAB: addAction(id, "LAB", TitleScene::openLab, painted); break;
                case SETTINGS: addAction(id, msg("settings"), TitleScene::openSettings, painted); break;
                case GITHUB: addAction(id, "GitHub", TitleScene::openProject, painted); break;
                default: throw new IllegalStateException("Unknown terminal action");
            }
        }
    }

    private boolean addCorridor(int w, int h) {
        int rw = w >= h ? 256 : 144, rh = w >= h ? 144 : 256;
        byte[] pixels = new byte[rw * rh * 4];
        long state = RustTitleBridge.nativeFrame(packet, rw, rh, 0, 0f, -1, -1,
                false, false, pixels);
        if ((state & RustTitleBridge.UPLOAD) == 0) return false;
        SmartTexture texture = TextureCache.create(textureKey, rw, rh);
        texture.filter(SmartTexture.NEAREST, SmartTexture.NEAREST);
        java.nio.ByteBuffer buffer = texture.pixelMap().getPixels();
        buffer.clear();
        buffer.put(pixels);
        buffer.position(0);
        com.watabou.glwrap.Texture.activate(0);
        com.watabou.glwrap.Texture.clear();
        texture.bitmap(texture.pixelMap());
        Image background = new Image(texture);
        background.scale.set(w / (float)rw, h / (float)rh);
        add(background);
        return true;
    }

    private void addAction(int id, String caption, Runnable action, boolean painted) {
        int tint = id == ENTER ? 0xFFF0D5 : 0xE5EDE8;
        StyledButton button = new StyledButton(Chrome.Type.GREY_BUTTON_TR, caption, id == ENTER ? 12 : 10) {
            { bg.visible = !painted; }
            @Override protected void onClick() { action.run(); }
            @Override protected void onPointerDown() {
                super.onPointerDown();
                textColor(0xFFFFFF);
            }
            @Override protected void onPointerUp() {
                super.onPointerUp();
                textColor(tint);
            }
            @Override protected void layout() {
                super.layout();
                fit(text, width() * .84f, height() * .68f);
                text.setPos(x + (width() - text.width()) / 2f, y + (height() - text.height()) / 2f);
                PixelScene.align(text);
            }
        };
        // Raster and input use the same rectangles; no background uploads on taps.
        button.textColor(tint);
        int p = id * 4;
        button.setRect(packet[p] * width, packet[p + 1] * height,
                packet[p + 2] * width, packet[p + 3] * height);
        add(button);
    }

    private static String msg(String key) {
        return Messages.get(TitleScene.class, key);
    }

    private void label(int index, String value, int size, int color, boolean wrap) {
        int p = index * 4;
        float w = packet[p + 2] * width, h = packet[p + 3] * height;
        RenderedTextBlock block = PixelScene.renderTextBlock(value, size);
        if (wrap) {
            float zoom = 1f / Math.max(1, Math.round(PixelScene.defaultZoom * DeviceCompat.getRealPixelScaleX()));
            block.zoom(zoom);
            block.maxWidth(Math.max(1, (int)w));
        }
        fit(block, w, h);
        block.hardlight(color);
        block.setPos(packet[p] * width, packet[p + 1] * height);
        add(block);
    }

    private static void fit(RenderedTextBlock block, float width, float height) {
        float zoom = 1f / Math.max(1, Math.round(PixelScene.defaultZoom * DeviceCompat.getRealPixelScaleX()));
        block.zoom(zoom);
        float factor = Math.min(Math.max(1f, width) / Math.max(1f, block.width()),
                Math.max(1f, height) / Math.max(1f, block.height()));
        if (factor < 1f) block.zoom(zoom * factor);
    }

    @Override public synchronized void destroy() {
        super.destroy();
        TextureCache.remove(textureKey);
    }
}
