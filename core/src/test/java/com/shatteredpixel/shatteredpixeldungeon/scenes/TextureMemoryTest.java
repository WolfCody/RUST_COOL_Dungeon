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
import com.watabou.glwrap.Vertexbuffer;
import com.watabou.noosa.TextureFilm;
import com.watabou.noosa.Tilemap;
import java.nio.FloatBuffer;

import java.lang.reflect.Proxy;
import java.nio.file.Path;

/** Real native Pixmap allocation/decoding; fake GL only records texture uploads. */
public final class TextureMemoryTest {
    private static void check(boolean value, String message) {
        if (!value) throw new AssertionError(message);
    }

    private static final class Layer extends Tilemap {
        Layer(SmartTexture texture) {
            super(texture, new TextureFilm(texture, 1, 1));
        }
        FloatBuffer storage() { return quads; }
        Vertexbuffer upload() {
            prepareQuadStorage();
            updateVertices();
            if (buffer == null) buffer = new Vertexbuffer(quads);
            else buffer.updateVertices(quads);
            return buffer;
        }
    }

    private static void tilemapMemory(SmartTexture texture) throws Exception {
        Layer layer = new Layer(texture);
        int[] tiles = new int[128 * 128];
        layer.map(tiles, 128);
        check(layer.storage() == null && layer.image(0, 0) != null, "logical map must not allocate quads");
        Vertexbuffer owner = layer.upload();
        FloatBuffer original = layer.storage();
        check(original.isDirect() && original.capacity() * Float.BYTES == 1024 * 1024,
                "one classic layer uses 1 MiB of direct vertex storage");
        check(original.get(16) == 1f && original.get(17) == 0f, "quad geometry parity");
        tiles[0] = -1;
        layer.map(tiles, 128);
        layer.upload();
        check(layer.storage() == original && original.get(0) == 0 && original.get(4) == 0,
                "same-size remap must reuse and clear invisible quad");
        layer.destroy();
        var vertices = Vertexbuffer.class.getDeclaredField("vertices");
        vertices.setAccessible(true);
        check(layer.storage() == null && vertices.get(owner) == null, "destroy releases both buffer owners");
        check(layer.image(0, 0) == null && layer.image(1, 0) != null, "logical custom visuals survive");
        layer.map(tiles, 128);
        check(layer.storage() == null, "FPS remap must not allocate classic geometry");
        Vertexbuffer orphan = layer.upload();
        layer.kill();
        Vertexbuffer.clear();
        check(layer.storage() == null && vertices.get(orphan) == null, "killed layer released at scene switch");
        layer.revive();
        layer.upload();
        check(layer.storage() != null, "classic layer can render again");
        layer.destroy();
        System.out.println("Classic tilemap: 1 MiB per 128x128 layer allocated only on draw; scene handoff and remaps verified");
    }

    private static void campaignAssets(Path root) {
        Path assets = root.resolve("core/src/main/assets");
        SmartTexture[] atlases = new SmartTexture[4];
        String[] names = {"splashes/operators.jpg", "environment/wolf_haven_gallery.png",
                "sprites/watch_items.png", "fps_models/black_Wolf_Dzek.png"};
        for (int i = 0; i < names.length; i++) atlases[i] = TextureCache.get(assets.resolve(names[i]).toString());
        long bytes = TextureCache.residentPixmapBytes();
        check(bytes >= 3L * 1024 * 1024, "campaign atlases were decoded");
        for (SmartTexture atlas : atlases) atlas.bind();
        check(TextureCache.residentPixmapBytes() == 0, "actual campaign asset CPU copies released");
        TextureCache.evictFileTextures();
        for (SmartTexture atlas : atlases) check(atlas.id == -1, "campaign atlas GPU allocation retired");
        System.out.println("Actual campaign atlases: " + bytes + " native pixel bytes released; four GPU textures evicted");
    }

    public static void main(String[] args) throws Exception {
        GdxNativesLoader.load();
        Path path = java.nio.file.Files.createTempFile("wolf-texture-", ".png");
        int[] uploads = {0};
        int[] id = {0};
        int[] deletes = {0};
        Gdx.files = (Files) Proxy.newProxyInstance(Files.class.getClassLoader(),
                new Class<?>[]{Files.class}, (proxy, method, values) -> new FileHandle((String) values[0]));
        Gdx.gl = (GL20) Proxy.newProxyInstance(GL20.class.getClassLoader(),
                new Class<?>[]{GL20.class}, (proxy, method, values) -> {
                    if (method.getName().equals("glGenTexture") || method.getName().equals("glGenBuffer")) return ++id[0];
                    if (method.getName().equals("glDeleteTexture")) deletes[0]++;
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
            int mutableId = mutable.id;
            int deleted = deletes[0];
            TextureCache.evictFileTextures();
            check(asset.id == -1 && mutable.id == mutableId && deletes[0] == deleted + 1,
                    "FPS handoff evicts only reloadable GPU textures");
            check(TextureCache.get(path.toString()) == asset, "cached identity must survive handoff");
            asset.bind();
            check(uploads[0] == before + 3 && asset.bitmap == null, "evicted texture restored on bind");
            tilemapMemory(mutable);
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
            if (args.length > 0) campaignAssets(Path.of(args[0]));
        } finally {
            TextureCache.clear();
            java.nio.file.Files.deleteIfExists(path);
        }
    }
}
