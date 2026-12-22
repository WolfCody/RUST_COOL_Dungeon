package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.badlogic.gdx.Gdx;
import com.badlogic.gdx.graphics.GL20;
import com.shatteredpixel.shatteredpixeldungeon.Chrome;
import com.shatteredpixel.shatteredpixeldungeon.messages.Messages;
import com.shatteredpixel.shatteredpixeldungeon.ui.RenderedTextBlock;
import com.shatteredpixel.shatteredpixeldungeon.ui.StyledButton;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustTitleBridge;
import com.watabou.gltextures.SmartTexture;
import com.watabou.gltextures.TextureCache;
import com.watabou.glwrap.Texture;
import com.watabou.noosa.Camera;
import com.watabou.noosa.ColorBlock;
import com.watabou.noosa.Game;
import com.watabou.noosa.Group;
import com.watabou.noosa.Image;
import com.watabou.utils.DeviceCompat;
import com.watabou.utils.RectF;
import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;

/** The front page is static. Long-pressing its sole entry reveals the animated tools. */
final class WolfTitleMenu extends Group {
    private static final int ENTER = 0, SETTINGS = 4, GITHUB = 5, YOUTUBE = 6, LAB = 7, BADGES = 8, VIEW = 11;
    private static final int[] ACTIONS = {ENTER, LAB, BADGES, SETTINGS, GITHUB, YOUTUBE, VIEW};
    private final Object textureKey = new Object();
    private final float[] packet;
    private final float[] frontPage;
    private final int width, height, rasterWidth, rasterHeight;
    private byte[] fallbackPixels;
    private boolean expanded;
    private final Group controls = new Group();
    private final StyledButton[] actions = new StyledButton[12];
    private SmartTexture texture;
    private long clock;
    private boolean hidden;

    static WolfTitleMenu create(RectF safe) {
        return createWelcome(safe, null, RustFpsScene::startNewRunFromTitle);
    }

    static WolfTitleMenu createWelcome(RectF safe, String message, Runnable enter) {
        int w = Camera.main.width, h = Camera.main.height;
        try {
            float[] p = RustTitleBridge.layout(new float[]{w, h, safe.left, safe.top,
                    safe.right, safe.bottom, message == null ? 4f : 5f});
            if (terminalPacket(p)) {
                float[] front = RustTitleBridge.layout(new float[]{w, h, safe.left, safe.top,
                        safe.right, safe.bottom, message == null ? 6f : 7f});
                if (front != null && front[2] == p[2] && front[6] == 0f && front[18] == 0f) {
                    return new WolfTitleMenu(p, front, w, h, message, enter);
                }
            }
        } catch (LinkageError unavailable) {
            // A build missing the new title entrypoint still exposes the same actions.
        }
        return new WolfTitleMenu(fallbackLayout(safe, w, h), null, w, h, message, enter);
    }

    private static boolean terminalPacket(float[] p) {
        if (p == null || p.length != 65 || p[64] >= 0f) return false;
        for (int i = 0; i < 12; i++) {
            boolean expected = i == ENTER || i == LAB || i == BADGES || i == SETTINGS || i == GITHUB || i == YOUTUBE || i == VIEW;
            if (expected != (p[4 * i + 2] > 0f && p[4 * i + 3] > 0f)) return false;
        }
        return true;
    }

    // Recovery UI only: keep the controls reachable even with an older/no native library.
    private static float[] fallbackLayout(RectF safe, int w, int h) {
        float x = Math.min(safe.left, w * .2f), y = Math.min(safe.top, h * .2f);
        float sx = (w - x - Math.min(safe.right, w * .2f)) / w;
        float sy = (h - y - Math.min(safe.bottom, h * .2f)) / h;
        float[] result = new float[65];
        float[][] boxes = {
                {.065f, .625f, .54f, .135f}, {.625f, .611f, .31f, .073f}, {.625f, .697f, .31f, .073f},
                {.065f, .785f, .425f, .112f}, {.51f, .785f, .425f, .112f},
                {.065f, .065f, .87f, .125f}, {.065f, .202f, .87f, .063f},
                {.065f, .29f, .87f, .305f}, {.065f, .945f, .25f, .04f},
                {.68f, .912f, .255f, .076f}, {.365f, .912f, .27f, .076f}
        };
        int[] slots = {ENTER, LAB, BADGES, SETTINGS, GITHUB, 12, 13, 14, 15, VIEW, YOUTUBE};
        for (int i = 0; i < slots.length; i++) {
            int at = slots[i] * 4;
            result[at] = x / w + boxes[i][0] * sx;
            result[at + 1] = y / h + boxes[i][1] * sy;
            result[at + 2] = boxes[i][2] * sx;
            result[at + 3] = boxes[i][3] * sy;
        }
        return result;
    }

    private WolfTitleMenu(float[] packet, float[] frontPage, int w, int h, String message, Runnable enter) {
        this.frontPage = frontPage;
        this.packet = packet;
        // Both Java hit targets and the Rust-painted panel use this packet.
        if (!SPDSettings.wolfDeveloperTools()) java.util.Arrays.fill(packet, LAB * 4, LAB * 4 + 4, 0f);
        width = w;
        height = h;
        rasterWidth = w >= h ? 256 : 144;
        rasterHeight = w >= h ? 144 : 256;
        if (frontPage != null) {
            texture = TextureCache.create(textureKey, rasterWidth, rasterHeight);
            texture.filter(SmartTexture.NEAREST, SmartTexture.NEAREST);
            renderCorridor(0f, true);
        }
        add(controls);
        if (texture == null) addToBack(new ColorBlock(w, h, 0xFF101719));
        label(12, "RUST COOL DUNGEON", 19, 0xF1DEC0, false);
        label(13, msg("wolf_byline"), 8, 0x95BFB1, false);
        label(14, message == null ? msg("wolf_description") : message, 8, 0xE5E8DE, true);
        label(15, "v" + Game.version, 6, 0x9CA9A3, false);

        addAction(ENTER, msg("wolf_fps"), enter, texture != null);
    }

    private void toggleTools() {
        expanded = !expanded;
        if (actions[SETTINGS] == null) {
            boolean painted = texture != null;
            if (SPDSettings.wolfDeveloperTools()) {
                addAction(LAB, "LAB", TitleScene::openLab, painted);
            }
            addAction(BADGES, msg("wolf_badges"), JournalScene::openBadgesFromTitle, painted);
            addAction(SETTINGS, msg("settings"), TitleScene::openSettings, painted);
            addAction(GITHUB, "GitHub", TitleScene::openProject, painted);
            addAction(YOUTUBE, "YouTube", TitleScene::openYouTube, painted);
            addAction(VIEW, msg("wolf_view"), this::toggleView, painted);
        }
        for (int id : ACTIONS) {
            if (id == ENTER || actions[id] == null) continue;
            actions[id].visible = expanded;
            actions[id].enable(expanded);
        }
        clock = 0;
        if (texture != null) renderCorridor(0f, false);
    }

    private void renderCorridor(float elapsed, boolean firstFrame) {
        var pixmap = texture.pixelMap();
        var buffer = pixmap.getPixels();
        float[] layout = expanded ? packet : frontPage;
        long state = -1;
        if (fallbackPixels == null) {
            try {
                state = RustTitleBridge.nativeFrameDirect(layout, rasterWidth, rasterHeight,
                        clock, elapsed, hidden, buffer);
            } catch (UnsatisfiedLinkError oldLibrary) {
                // The previous array ABI remains usable without a direct buffer.
            }
        }
        if (state < 0) {
            if (fallbackPixels == null) fallbackPixels = new byte[rasterWidth * rasterHeight * 4];
            state = RustTitleBridge.nativeFrame(layout, rasterWidth, rasterHeight, clock,
                    elapsed, -1, -1, false, hidden, fallbackPixels);
            if ((state & RustTitleBridge.UPLOAD) != 0) {
                buffer.clear();
                buffer.put(fallbackPixels);
            }
        }
        clock = state & ~RustTitleBridge.UPLOAD;
        if ((state & RustTitleBridge.UPLOAD) == 0) return;
        buffer.clear();
        // FreeType may have bound a glyph atlas outside Noosa's cache.
        Texture.activate(0);
        Texture.clear();
        if (firstFrame) {
            texture.bitmap(pixmap);
            Image background = new Image(texture);
            background.scale.set(width / (float) rasterWidth, height / (float) rasterHeight);
            addToBack(background);
        } else {
            texture.bind();
            Gdx.gl.glTexSubImage2D(GL20.GL_TEXTURE_2D, 0, 0, 0, rasterWidth, rasterHeight,
                    pixmap.getGLFormat(), pixmap.getGLType(), buffer);
        }
    }

    @Override public synchronized void update() {
        super.update();
        if (expanded && texture != null) renderCorridor(Game.elapsed, false);
    }

    boolean closePreview() {
        if (hidden) toggleView();
        else if (expanded) toggleTools();
        else return false;
        return true;
    }

    private void toggleView() {
        hidden = !hidden;
        controls.visible = !hidden;
        for (int id : ACTIONS) if (id != VIEW && actions[id] != null) actions[id].enable(!hidden);
        actions[VIEW].text(msg(hidden ? "wolf_menu" : "wolf_view"));
    }

    private void addAction(int id, String caption, Runnable action, boolean painted) {
        int tint = id == BADGES ? 0x9BFFEA : id == ENTER ? 0xFFF0D5 : id == YOUTUBE ? 0xFFF2EE : 0xE5EDE8;
        Chrome.Type chrome = id == YOUTUBE ? Chrome.Type.RED_BUTTON : Chrome.Type.GREY_BUTTON_TR;
        StyledButton button = new StyledButton(chrome, caption, id == ENTER ? 12 : 10) {
            { bg.visible = !painted; }
            @Override protected void onClick() { action.run(); }
            @Override protected boolean onLongClick() {
                if (id != ENTER) return false;
                toggleTools();
                return true;
            }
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
        if (id == VIEW) add(button);
        else controls.add(button);
        actions[id] = button;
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
        controls.add(block);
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
