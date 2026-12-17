package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.badlogic.gdx.Gdx;
import com.badlogic.gdx.Files;
import com.badlogic.gdx.files.FileHandle;
import com.badlogic.gdx.graphics.GL20;
import com.badlogic.gdx.graphics.Pixmap;
import com.badlogic.gdx.graphics.PixmapIO;
import com.badlogic.gdx.utils.GdxNativesLoader;
import com.watabou.gltextures.SmartTexture;
import com.watabou.gltextures.TextureCache;

import java.lang.reflect.Proxy;
import java.nio.file.Path;

/** Real native Pixmap allocation/decoding; fake GL only records texture uploads. */
public final class TextureMemoryTest {
    private static void check(boolean value, String message) {
        if (!value) throw new AssertionError(message);
    }

    public static void main(String[] args) throws Exception {
        GdxNativesLoader.load();
        Path path = java.nio.file.Files.createTempFile("wolf-texture-", ".png");
        int[] uploads = {0};
        int[] id = {0};
        Gdx.files = (Files) Proxy.newProxyInstance(Files.class.getClassLoader(),
                new Class<?>[]{Files.class}, (proxy, method, values) -> new FileHandle((String) values[0]));
        Gdx.gl = (GL20) Proxy.newProxyInstance(GL20.class.getClassLoader(),
                new Class<?>[]{GL20.class}, (proxy, method, values) -> {
                    if (method.getName().equals("glGenTexture")) return ++id[0];
                    if (method.getName().equals("glTexImage2D")) uploads[0]++;
                    return null;
                });
        try {
            Pixmap source = new Pixmap(2048, 1024, Pixmap.Format.RGBA8888);
            source.drawPixel(17, 24, 0x12345678);
            PixmapIO.writePNG(new FileHandle(path.toFile()), source);
            source.dispose();
            SmartTexture asset = TextureCache.get(path.toString());
            long bytes = 2048L * 1024 * 4;
            check(TextureCache.residentPixmapBytes() == bytes, "initial pixel allocation");
            asset.bind();
            check(uploads[0] == 1 && asset.bitmap == null && TextureCache.residentPixmapBytes() == 0,
                    "upload must release decoded storage");
            check(asset.getPixel(17, 24) == 0x78123456, "redecoded pixel must match");
            check(TextureCache.trimFilePixels() == bytes && asset.bitmap == null, "FPS trim");
            SmartTexture mutable = TextureCache.create("mutable", 2, 2);
            mutable.bitmap.drawPixel(0, 0, 0x11223344);
            mutable.bind();
            int before = uploads[0];
            TextureCache.reload();
            check(uploads[0] == before + 1 && asset.id == -1, "restore mutable only");
            check(mutable.getPixel(0, 0) == 0x44112233, "mutable pixels survive");
            asset.bind();
            check(uploads[0] == before + 2 && asset.bitmap == null, "asset restored lazily");
            Pixmap replacement = new Pixmap(4, 4, Pixmap.Format.RGBA8888);
            replacement.drawPixel(0, 0, 0xABCDEF12);
            asset.bitmap(replacement);
            check(TextureCache.trimFilePixels() == 0 && asset.getPixel(0, 0) == 0x12ABCDEF,
                    "edited asset must retain pixels");
            check(TextureCache.createGradient(1, 2, 3) == TextureCache.createGradient(1, 2, 3),
                    "gradients cache by value");
            TextureCache.clear();
            check(TextureCache.residentPixmapBytes() == 0, "all storage released");
            System.out.println("Texture cache: 8 MiB released after upload and FPS trim; exact pixels and lazy EGL restore verified");
        } finally {
            TextureCache.clear();
            java.nio.file.Files.deleteIfExists(path);
        }
    }
}
