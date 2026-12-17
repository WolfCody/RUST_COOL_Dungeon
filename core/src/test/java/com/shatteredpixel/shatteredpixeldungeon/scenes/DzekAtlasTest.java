package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.badlogic.gdx.files.FileHandle;
import com.badlogic.gdx.graphics.Pixmap;
import com.badlogic.gdx.graphics.TextureData;
import com.badlogic.gdx.utils.GdxNativesLoader;

import java.io.File;
import java.nio.file.Files;
import java.nio.file.Path;

/** Exercise the production native LibGDX decoder without allocating a GL texture. */
public final class DzekAtlasTest {
    private static void verify(File file) {
        TextureData data = DzekAtlas.decode(new FileHandle(file));
        if (data == null) {
            throw new AssertionError("LibGDX failed to decode " + file);
        }
        if (!data.isPrepared()) {
            data.prepare();
        }
        Pixmap pixmap = data.consumePixmap();
        try {
            if (pixmap.getWidth() != 1536 || pixmap.getHeight() != 1536) {
                throw new AssertionError("Unexpected black_Wolf_Dzek atlas size: " + file);
            }
            if (!data.isManaged()) {
                throw new AssertionError("Atlas must survive GL context restoration");
            }
        } finally {
            pixmap.dispose();
        }
    }

    public static void main(String[] args) throws Exception {
        GdxNativesLoader.load();
        File root = new File(args[0]);
        verify(new File(root, "core/src/main/assets/" + DzekAtlas.PATH));
        verify(new File(root, "rust/crates/dungeon-render/assets/models/black_Wolf_Dzek/texture_camo.png"));

        Path invalid = Files.createTempFile("dzek-invalid-", ".png");
        try {
            Files.write(invalid, new byte[]{'R', 'I', 'F', 'F', 0, 0, 0, 0, 'W', 'E', 'B', 'P'});
            if (DzekAtlas.decode(new FileHandle(invalid.toFile())) != null) {
                throw new AssertionError("Invalid atlas did not select fallback");
            }
        } finally {
            Files.deleteIfExists(invalid);
        }
        if (DzekAtlas.decode(new FileHandle(invalid.toFile())) != null) {
            throw new AssertionError("Missing atlas did not select fallback");
        }
        System.out.println("Both black_Wolf_Dzek atlases decoded by LibGDX; corrupt/missing assets use fallback");
    }
}
