package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.Chrome;
import com.shatteredpixel.shatteredpixeldungeon.messages.Messages;
import com.shatteredpixel.shatteredpixeldungeon.ui.RenderedTextBlock;
import com.shatteredpixel.shatteredpixeldungeon.ui.StyledButton;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustTitleBridge;
import com.watabou.gltextures.SmartTexture;
import com.watabou.gltextures.TextureCache;
import com.watabou.noosa.Camera;
import com.watabou.noosa.Game;
import com.watabou.noosa.Group;
import com.watabou.noosa.Image;
import com.watabou.utils.DeviceCompat;
import com.watabou.utils.RectF;

/** Single-entry, static Rust menu. No per-frame native raster or classic effects. */
final class WolfTitleMenu extends Group {
    private final Object textureKey = new Object();
    private final float[] packet;
    private final int width, height;

    static WolfTitleMenu create(RectF safe) {
        return createWelcome(safe, null, RustFpsScene::startNewRunFromTitle);
    }

    static WolfTitleMenu createWelcome(RectF safe, String message, Runnable enter) {
        try {
            int w = Camera.main.width, h = Camera.main.height;
            float[] p = RustTitleBridge.layout(new float[]{w, h, safe.left, safe.top,
                    safe.right, safe.bottom, message == null ? 2f : 3f});
            if (p == null || p[64] >= 0f || p[2] <= 0f || p[3] <= 0f) return null;
            // Older native builds must not resurrect hidden menu actions.
            for (int i = 4; i < 48; i++) if (p[i] != 0f) return null;
            return new WolfTitleMenu(p, w, h, message, enter);
        } catch (LinkageError unavailable) {
            return null;
        }
    }

    private WolfTitleMenu(float[] packet, int w, int h, String message, Runnable enter) {
        this.packet = packet;
        width = w;
        height = h;
        int rw = w >= h ? 256 : 144, rh = w >= h ? 144 : 256;
        byte[] pixels = new byte[rw * rh * 4];
        long state = RustTitleBridge.nativeFrame(packet, rw, rh, 0, 0f, -1, -1,
                false, false, pixels);
        if ((state & RustTitleBridge.UPLOAD) != 0) {
            SmartTexture texture = TextureCache.create(textureKey, rw, rh);
            texture.filter(SmartTexture.NEAREST, SmartTexture.NEAREST);
            java.nio.ByteBuffer buffer = texture.pixelMap().getPixels();
            buffer.clear();
            buffer.put(pixels);
            buffer.position(0);
            // Clear Noosa's binding cache before the one-shot pixel upload.
            com.watabou.glwrap.Texture.activate(0);
            com.watabou.glwrap.Texture.clear();
            texture.bitmap(texture.pixelMap());
            Image background = new Image(texture);
            background.scale.set(w / (float)rw, h / (float)rh);
            add(background);
        }
        label(12, "RUST COOL DUNGEON", 19, 0xF1DEC0);
        if (message != null) {
            RenderedTextBlock body = PixelScene.renderTextBlock(8);
            float bw = packet[58] * w, bh = packet[59] * h;
            body.text(message, Math.max(1, (int)bw));
            fit(body, bw, bh);
            body.hardlight(0xE5E8DE);
            body.setPos(packet[56] * w, packet[57] * h + (bh - body.height()) * .5f);
            add(body);
        }
        label(15, "v" + Game.version, 6, 0x9CA9A3);
        StyledButton button = new StyledButton(Chrome.Type.GREY_BUTTON_TR,
                Messages.get(TitleScene.class, "wolf_fps"), 11) {
            @Override protected void onClick() { enter.run(); }
            @Override protected boolean onLongClick() {
                TitleScene.openSettings();
                return true;
            }
            @Override protected void layout() {
                super.layout();
                fit(text, width() * .86f, height() * .65f);
                text.setPos(x + (width() - text.width()) / 2f, y + (height() - text.height()) / 2f);
                PixelScene.align(text);
            }
        };
        button.setRect(packet[0] * w, packet[1] * h, packet[2] * w, packet[3] * h);
        add(button);
    }

    private void label(int index, String value, int size, int color) {
        RenderedTextBlock block = PixelScene.renderTextBlock(value, size);
        int p = index * 4;
        fit(block, packet[p+2] * width, packet[p+3] * height);
        block.hardlight(color);
        block.setPos(packet[p] * width, packet[p+1] * height);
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
