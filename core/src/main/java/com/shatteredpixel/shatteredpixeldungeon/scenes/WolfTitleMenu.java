package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.badlogic.gdx.Gdx;
import com.shatteredpixel.shatteredpixeldungeon.Chrome;
import com.shatteredpixel.shatteredpixeldungeon.GamesInProgress;
import com.shatteredpixel.shatteredpixeldungeon.ShatteredPixelDungeon;
import com.shatteredpixel.shatteredpixeldungeon.messages.Languages;
import com.shatteredpixel.shatteredpixeldungeon.messages.Messages;
import com.shatteredpixel.shatteredpixeldungeon.ui.RenderedTextBlock;
import com.shatteredpixel.shatteredpixeldungeon.ui.StyledButton;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustTitleBridge;
import com.shatteredpixel.shatteredpixeldungeon.windows.WndSettings;
import com.shatteredpixel.shatteredpixeldungeon.windows.WndWolfLab;
import com.watabou.gltextures.SmartTexture;
import com.watabou.gltextures.TextureCache;
import com.watabou.input.GameAction;
import com.watabou.noosa.Camera;
import com.watabou.noosa.Game;
import com.watabou.noosa.Group;
import com.watabou.noosa.Image;
import com.watabou.noosa.Visual;
import com.watabou.utils.DeviceCompat;
import com.watabou.utils.PointF;
import com.watabou.utils.RectF;

/** Platform shell: existing scene actions, translated captions and one texture. */
final class WolfTitleMenu extends Group {
    private static final int VIEW = 11;
    private final float[] packet;
    private final int width, height, rasterWidth, rasterHeight;
    private final byte[] pixels;
    private final Object textureKey = new Object();
    private final SmartTexture texture;
    private final MenuButton[] buttons = new MenuButton[12];
    private final RenderedTextBlock[] labels = new RenderedTextBlock[4];
    private long clock;
    private int pressed = -1;
    private boolean hidden, tap;

    static WolfTitleMenu create(RectF safe) {
        try {
            int w = Camera.main.width, h = Camera.main.height;
            float[] layout = RustTitleBridge.layout(new float[]{w, h, safe.left, safe.top, safe.right, safe.bottom});
            return layout == null ? null : new WolfTitleMenu(layout, w, h);
        } catch (LinkageError unavailable) {
            return null;
        }
    }

    private WolfTitleMenu(float[] packet, int w, int h) {
        this.packet = packet;
        width = w;
        height = h;
        rasterWidth = w >= h ? 256 : 144;
        rasterHeight = w >= h ? 144 : 256;
        pixels = new byte[rasterWidth * rasterHeight * 4];
        texture = TextureCache.create(textureKey, rasterWidth, rasterHeight);
        texture.filter(SmartTexture.NEAREST, SmartTexture.NEAREST);
        Image background = new Image(texture);
        background.scale.set(w / (float)rasterWidth, h / (float)rasterHeight);
        add(background);
        boolean saves = !GamesInProgress.checkAll().isEmpty();
        String[] captions = {
                msg(saves ? "wolf_continue" : "enter"), "FPS MODE", msg("rankings"),
                msg("journal"), msg("settings"), msg("wolf_updates"), msg("about"), "LAB",
                msg("wolf_badges"), msg("wolf_exit"), msg("wolf_new"), msg("wolf_view")
        };
        for (int i = 0; i < buttons.length; i++) {
            buttons[i] = new MenuButton(i, captions[i]);
            add(buttons[i]);
            int p = i * 4;
            buttons[i].setRect(packet[p] * w, packet[p+1] * h, packet[p+2] * w, packet[p+3] * h);
        }
        labels[0] = label(12, "RUST COOL", 13, 0xC7D8CF);
        labels[1] = label(13, "DUNGEON", 17, 0xF1DEC0);
        labels[2] = label(14, msg("wolf_signal"), 8, 0x94BDB2);
        labels[3] = label(15, "v" + Game.version, 6, 0x9CA9A3);
        render(0f);
    }

    private static String msg(String key) {
        return Messages.get(TitleScene.class, key);
    }

    private RenderedTextBlock label(int index, String value, int size, int color) {
        RenderedTextBlock block = PixelScene.renderTextBlock(value, size);
        int p = index * 4;
        block.maxWidth(Math.max(1, (int)(packet[p+2] * width)));
        block.hardlight(color);
        block.setPos(packet[p] * width, packet[p+1] * height);
        add(block);
        return block;
    }

    private int target() {
        PointF pos = Camera.main.screenToCamera(Gdx.input.getX(), Gdx.input.getY());
        return RustTitleBridge.nativeHit(packet, pos.x / width, pos.y / height, hidden);
    }

    private void render(float elapsed) {
        int hover = DeviceCompat.isDesktop() ? target() : -1;
        long next = RustTitleBridge.nativeFrame(packet, rasterWidth, rasterHeight, clock,
                elapsed, pressed, hover, tap, hidden, pixels);
        tap = false;
        clock = next & ~RustTitleBridge.UPLOAD;
        if ((next & RustTitleBridge.UPLOAD) != 0) {
            java.nio.ByteBuffer buffer = texture.bitmap.getPixels();
            buffer.clear();
            buffer.put(pixels);
            buffer.position(0);
            texture.bind();
            Gdx.gl.glTexSubImage2D(com.badlogic.gdx.graphics.GL20.GL_TEXTURE_2D, 0, 0, 0,
                    rasterWidth, rasterHeight, texture.bitmap.getGLFormat(), texture.bitmap.getGLType(), buffer);
        }
    }

    @Override
    public synchronized void update() {
        super.update();
        render(Game.elapsed);
    }

    private void start(boolean newRun) {
        int slot = GamesInProgress.firstEmpty();
        if ((newRun || GamesInProgress.checkAll().isEmpty()) && slot > 0) {
            GamesInProgress.selectedClass = null;
            GamesInProgress.curSlot = slot;
            ShatteredPixelDungeon.switchScene(HeroSelectScene.class);
        } else {
            ShatteredPixelDungeon.switchNoFade(StartScene.class);
        }
    }

    private void choose(int id) {
        switch (id) {
            case 0: start(false); break;
            case 1: RustFpsScene.startNewRunFromTitle(); break;
            case 2: ShatteredPixelDungeon.switchNoFade(RankingsScene.class); break;
            case 3: ShatteredPixelDungeon.switchNoFade(JournalScene.class); break;
            case 4:
                if (Messages.lang().status() == Languages.Status.X_UNFINISH) WndSettings.last_index = 5;
                ShatteredPixelDungeon.scene().add(new WndSettings());
                break;
            case 5: ShatteredPixelDungeon.platform.openURI(TitleScene.PROJECT_URL + "/releases"); break;
            case 6: ShatteredPixelDungeon.switchScene(AboutScene.class); break;
            case 7: ShatteredPixelDungeon.scene().add(new WndWolfLab()); break;
            case 8: JournalScene.openBadgesFromTitle(); break;
            case 9: Game.instance.finish(); break;
            case 10: start(true); break;
            case VIEW:
                hidden = !hidden;
                for (int i = 0; i < buttons.length; i++) {
                    if (i != VIEW) {
                        buttons[i].visible = !hidden;
                        buttons[i].enable(!hidden);
                    }
                }
                for (RenderedTextBlock label : labels) label.visible = !hidden;
                buttons[VIEW].text(msg(hidden ? "wolf_menu" : "wolf_view"));
                tap = true;
                break;
            default: break;
        }
    }

    @Override
    public synchronized void destroy() {
        super.destroy();
        TextureCache.remove(textureKey);
    }

    private final class MenuButton extends StyledButton {
        private final int id;

        MenuButton(int id, String caption) {
            super(Chrome.Type.GREY_BUTTON_TR, caption, id == 0 ? 11 : 8);
            this.id = id;
            multiline = true;
            bg.visible = false;
            textColor(id == 0 ? 0xFFF0D5 : 0xDCE9DF);
            if (id == 4 && Messages.lang().status() == Languages.Status.X_UNFINISH) textColor(0xF6BE77);
            // Route the actual event coordinates through the Rust hit test.
            // Noosa continues to own modal priority, cancellation and keyboard actions.
            hotArea.target = new Visual(0, 0, 0, 0) {
                @Override public boolean overlapsScreenPoint(int x, int y) {
                    if (!MenuButton.this.visible || !MenuButton.this.active
                            || !Camera.main.hitTest(x, y)) return false;
                    PointF pos = Camera.main.screenToCamera(x, y);
                    return RustTitleBridge.nativeHit(packet, pos.x / WolfTitleMenu.this.width,
                            pos.y / WolfTitleMenu.this.height, hidden) == MenuButton.this.id;
                }
            };
        }

        @Override
        protected void onPointerDown() {
            super.onPointerDown();
            pressed = id;
            tap = true;
        }

        @Override
        protected void onPointerUp() {
            super.onPointerUp();
            if (pressed == id) pressed = -1;
        }

        @Override
        protected void onClick() {
            // The pointer target was already resolved by Rust. Keyboard BACK
            // is deliberately independent of the mouse location.
            if (!hidden || id == VIEW) choose(id);
        }

        @Override
        protected boolean onLongClick() {
            if (id == 0 && DeviceCompat.isDebug()) {
                start(true);
                return true;
            }
            return false;
        }

        @Override
        public GameAction keyAction() {
            return id == 9 && !hidden ? GameAction.BACK : null;
        }
    }
}
