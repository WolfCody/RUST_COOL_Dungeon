// SPDX-License-Identifier: GPL-3.0-or-later

package com.shatteredpixel.shatteredpixeldungeon.windows;

import com.watabou.input.PointerEvent;
import com.shatteredpixel.shatteredpixeldungeon.Assets;
import com.shatteredpixel.shatteredpixeldungeon.scenes.PixelScene;
import com.shatteredpixel.shatteredpixeldungeon.sprites.ItemSpriteSheet;
import com.shatteredpixel.shatteredpixeldungeon.ui.Window;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustRoseQuest;
import com.watabou.noosa.Camera;
import com.watabou.noosa.ColorBlock;
import com.watabou.noosa.Game;
import com.watabou.noosa.Image;
import com.watabou.noosa.PointerArea;

/** A short held shot, shared by the 2D and FPS campaign views. */
public final class WndRoseVignette extends Window {
    private static final float SKIP_DELAY = 0.32f;
    private static final int MOTE_COUNT = 8;

    private final float[] cue = new float[RustRoseQuest.REUNION_CUE_CHANNELS];
    private final Image dry;
    private final Image bloom;
    private final ColorBlock halo;
    private final ColorBlock[] motes = new ColorBlock[MOTE_COUNT];
    private final Camera screen;
    private Runnable completion;
    private float age;
    private boolean closed;

    public WndRoseVignette(Runnable completion) {
        super(1, 1);
        this.completion = completion;
        chrome.visible = false;
        shadow.visible = false;
        blocker.active = false;
        screen = PixelScene.uiCamera;

        // The opaque matte also hides the ordinary HUD in the 2D view.
        addPlate(new ColorBlock(screen.width, screen.height, 0xFF141118), 0, 0);
        addPlate(new ColorBlock(screen.width, screen.height * 0.76f, 0xFF221820),
                0, screen.height * 0.12f);
        addPlate(new ColorBlock(screen.width, screen.height * 0.50f, 0xFF291B25),
                0, screen.height * 0.25f);
        halo = new ColorBlock(1f, 1f, 0xFF8B493D);
        addPlate(halo, 0, 0);
        for (int i = 0; i < MOTE_COUNT; i++) {
            motes[i] = new ColorBlock(1f, 1f, (i & 1) == 0 ? 0xFFC27A56 : 0xFFD39A6A);
            addPlate(motes[i], 0, 0);
        }
        dry = rose(ItemSpriteSheet.ARTIFACT_ROSE1);
        bloom = rose(ItemSpriteSheet.ARTIFACT_ROSE3);
        PointerArea skip = new PointerArea(0, 0, screen.width, screen.height) {
            @Override protected void onClick(PointerEvent event) {
                skip();
            }
        };
        skip.camera = screen;
        add(skip);
        paint();
    }

    private void addPlate(ColorBlock plate, float x, float y) {
        plate.camera = screen;
        plate.x = x;
        plate.y = y;
        add(plate);
    }

    private Image rose(int index) {
        Image rose = new Image(Assets.Sprites.ITEMS);
        rose.frame(ItemSpriteSheet.film.get(index));
        rose.origin.set(rose.width / 2f, rose.height / 2f);
        rose.camera = screen;
        add(rose);
        return rose;
    }

    private void placeRose(Image image, float x, float y, float scale, float alpha) {
        image.x = x - image.origin.x;
        image.y = y - image.origin.y;
        image.scale.set(scale);
        image.alpha(alpha);
    }

    private void paint() {
        float unit = Math.min(screen.width, screen.height);
        float centerX = screen.width * 0.5f;
        float centerY = screen.height * (0.53f - 0.065f * cue[4]);
        float size = unit * (0.32f + 0.045f * cue[5]);
        placeRose(dry, centerX, centerY, size / dry.width, cue[0]);
        placeRose(bloom, centerX, centerY, size / bloom.width, cue[1]);
        float glow = unit * (0.33f + 0.18f * cue[4]);
        halo.size(glow, glow);
        halo.x = centerX - glow / 2f;
        halo.y = centerY - glow / 2f;
        halo.alpha(0.24f * cue[2]);

        float spread = unit * (0.14f + 0.18f * cue[4]);
        for (int i = 0; i < MOTE_COUNT; i++) {
            double angle = (i + 0.4f) * (2 * Math.PI / MOTE_COUNT) + cue[4] * 0.42f;
            float r = spread * ((i & 1) == 0 ? 0.75f : 1f);
            ColorBlock mote = motes[i];
            float edge = Math.max(1f, unit * ((i & 1) == 0 ? 0.009f : 0.013f));
            mote.size(edge, edge);
            mote.x = centerX + (float)Math.sin(angle) * r - edge / 2f;
            mote.y = centerY + (float)Math.cos(angle) * r * 0.75f - edge / 2f;
            mote.alpha(cue[3] * ((i & 1) == 0 ? 0.46f : 0.74f));
        }
    }

    @Override public void update() {
        super.update();
        if (closed) return;
        age += Math.max(0f, Game.elapsed);
        if (RustRoseQuest.sampleReunionCue(age, cue)) hide();
        else paint();
    }

    public void skip() {
        if (age >= SKIP_DELAY) hide();
    }

    @Override public void hide() {
        if (closed) return;
        closed = true;
        Runnable after = completion;
        completion = null;
        super.hide();
        if (after != null) after.run();
    }

    @Override public void destroy() {
        closed = true;
        completion = null;
        super.destroy();
    }
}
