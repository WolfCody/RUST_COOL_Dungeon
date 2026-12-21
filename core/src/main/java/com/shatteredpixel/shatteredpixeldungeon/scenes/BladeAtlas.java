// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.badlogic.gdx.graphics.Pixmap;
import com.badlogic.gdx.graphics.TextureData;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustLibrary;
import java.nio.ByteBuffer;

/** Managed GLES texture. Regenerate after context loss, release CPU pixels after upload. */
final class BladeAtlas implements TextureData {
    private boolean prepared;

    private static native boolean nativePaint(ByteBuffer pixels);

    @Override public TextureDataType getType() { return TextureDataType.Pixmap; }
    @Override public boolean isManaged() { return true; }
    @Override public boolean isPrepared() { return prepared; }
    @Override public void prepare() { prepared = true; }
    @Override public int getWidth() { return 640; }
    @Override public int getHeight() { return 512; }
    @Override public Pixmap.Format getFormat() { return Pixmap.Format.RGB888; }
    @Override public boolean useMipMaps() { return false; }
    @Override public boolean disposePixmap() { return true; }

    @Override public Pixmap consumePixmap() {
        if (!prepared) throw new IllegalStateException("Blade atlas used before prepare");
        prepared = false;
        RustLibrary.ensureLoaded();
        Pixmap image = new Pixmap(getWidth(), getHeight(), getFormat());
        boolean ready = false;
        try {
            ready = nativePaint(image.getPixels());
            if (!ready) throw new IllegalStateException("Invalid blade atlas layout");
            return image;
        } finally {
            if (!ready) image.dispose();
        }
    }

    @Override public void consumeCustomData(int target) {
        throw new UnsupportedOperationException("Blade atlas requires a Pixmap upload");
    }
}
