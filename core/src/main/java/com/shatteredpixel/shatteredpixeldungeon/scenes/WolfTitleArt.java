package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.utils.WolfTitleBridge;
import com.watabou.gltextures.SmartTexture;
import com.watabou.gltextures.TextureCache;
import com.watabou.glwrap.Texture;
import com.watabou.noosa.Game;
import com.watabou.noosa.Image;

/** Existing Noosa texture submission; every pixel and frame cadence comes from Rust. */
final class WolfTitleArt extends Image {
    private final Object backgroundKey = new Object(), skinKey = new Object();
    private final byte[] pixels = new byte[240 * 112 * 4];
    private final SmartTexture background, skins;
    private final float aspect;
    private long clock;
    private boolean pulse;
    void tap() { pulse = true; }

    WolfTitleArt(float w, float h) {
        aspect = w / h;
        background = TextureCache.create(backgroundKey, 240, 112);
        skins = TextureCache.create(skinKey, 96, 128);
        try {
            byte[] atlas = new byte[96 * 128 * 4];
            if (!WolfTitleBridge.nativeSkins(atlas)) throw new IllegalStateException("title skin");
            upload(skins, atlas);
            skins.filter(Texture.NEAREST, Texture.NEAREST);
            clock = WolfTitleBridge.nativeFrame(0L, 0f, aspect, true, false, pixels);
            upload(background, pixels);
            background.filter(Texture.NEAREST, Texture.NEAREST);
            texture(background);
            scale.set(w / 240f, h / 112f);
        } catch (LinkageError | RuntimeException e) {
            TextureCache.remove(backgroundKey);
            TextureCache.remove(skinKey);
            throw e;
        }
    }

    private static void upload(SmartTexture texture, byte[] bytes) {
        java.nio.ByteBuffer buffer = texture.bitmap.getPixels();
        buffer.clear();
        buffer.put(bytes);
        buffer.position(0);
        texture.bitmap(texture.bitmap);
    }

    Image skin() { return new Image(skins, 0, 0, 96, 32); }

    @Override public void update() {
        super.update();
        long next = WolfTitleBridge.nativeFrame(clock, Game.elapsed, aspect, false, pulse, pixels);
        if (pulse || (next >>> 32) != (clock >>> 32)) upload(background, pixels);
        clock = next;
        pulse = false;
    }

    @Override public void destroy() {
        super.destroy();
        TextureCache.remove(backgroundKey);
        TextureCache.remove(skinKey);
    }
}
