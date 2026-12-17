package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.badlogic.gdx.Gdx;
import com.badlogic.gdx.files.FileHandle;
import com.badlogic.gdx.graphics.TextureData;
import com.badlogic.gdx.utils.GdxRuntimeException;

/** Decode the optional Wolf Operator atlas before allocating a GL texture. */
final class DzekAtlas {
    static final String PATH = "fps_models/black_Wolf_Dzek.png";

    private DzekAtlas() {}

    static TextureData decode(FileHandle file) {
        try {
            return TextureData.Factory.loadFromFile(file, false);
        } catch (GdxRuntimeException error) {
            if (Gdx.app != null) {
                Gdx.app.error("FpsGpuRenderer", "Could not decode " + file.path()
                        + "; using dark paw material", error);
            }
            return null;
        }
    }
}
