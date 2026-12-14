package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.badlogic.gdx.graphics.g2d.BitmapFont;
import com.badlogic.gdx.graphics.g2d.SpriteBatch;
import com.badlogic.gdx.graphics.glutils.ShapeRenderer;
import com.badlogic.gdx.utils.Align;
import com.shatteredpixel.shatteredpixeldungeon.messages.Messages;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustLibrary;

/** Howling Wolf HUD. Rust supplies both timing and the board used for scoring. */
final class TavernDarts {
    static { RustLibrary.ensureLoaded(); }
    static native boolean nativeAtBoard(int width, int height, int playerCell, int wallCell);
    private static native void nativeAdvance(float[] round, float seconds, boolean press);

    static final FpsHudLayout.Rect TITLE = new FpsHudLayout.Rect(.559f, .120f, .335f, .090f);
    static final FpsHudLayout.Rect SCORE = new FpsHudLayout.Rect(.559f, .230f, .335f, .115f);
    static final FpsHudLayout.Rect RULES = new FpsHudLayout.Rect(.559f, .350f, .335f, .185f);
    static final FpsHudLayout.Rect ACTION = new FpsHudLayout.Rect(.559f, .565f, .335f, .140f);
    static final FpsHudLayout.Rect CLOSE = new FpsHudLayout.Rect(.559f, .755f, .335f, .110f);

    private final float[] round = new float[39];
    private final String[] numbers = new String[20];
    private final float[] dx = new float[81], dy = new float[81];
    private boolean pending;

    TavernDarts() {
        nativeAdvance(round, 0f, false);
        for (int i = 0; i < numbers.length; i++) numbers[i] = Integer.toString((int)round[13 + i]);
        for (int i = 0; i < dx.length; i++) {
            double a = Math.PI * (i - 2) / 40;
            dx[i] = (float)Math.sin(a);
            dy[i] = (float)Math.cos(a);
        }
    }

    void press() { pending = true; }

    void update(float seconds, boolean keyboard) {
        nativeAdvance(round, seconds, pending || keyboard);
        pending = false;
    }

    String status() {
        return Messages.get(RustFpsScene.class, "town_darts_score",
                (int)round[1], (int)round[2], (int)round[3]);
    }

    String action() {
        String key = round[0] == 2f ? "again" : round[0] == 1f ? "throw" : "lock";
        return Messages.get(RustFpsScene.class, "town_darts_" + key);
    }

    private static void box(ShapeRenderer s, FpsHudLayout.Rect r, float w, float h) {
        s.rect(r.x(w), r.bottom(h), r.w(w), r.h(h));
    }

    void draw(ShapeRenderer s, SpriteBatch batch, BitmapFont font, float w, float h) {
        float cx = w * .30f, cy = h * .50f, r = Math.min(h * .33f, w * .185f);
        float line = Math.max(1f, r * .012f);
        s.begin(ShapeRenderer.ShapeType.Filled);
        s.setColor(.02f,.016f,.016f,.83f);
        s.rect(0, 0, w, h);
        s.setColor(.16f,.11f,.075f,1f);
        s.rect(w*.535f,h*.09f,w*.38f,h*.825f);
        s.setColor(.4f,.21f,.095f,1f);
        box(s, ACTION, w, h);
        s.setColor(.085f,.063f,.054f,1f);
        box(s, CLOSE, w, h);
        s.setColor(.37f,.24f,.12f,1f);
        s.circle(cx, cy, r*1.24f, 80);
        s.setColor(.064f,.055f,.052f,1f);
        s.circle(cx, cy, r*1.19f, 80);

        for (int ring = 5; ring >= 2; ring--) {
            float radius = r * round[33 + ring];
            for (int sector = 0; sector < 20; sector++) {
                boolean dark = (sector & 1) == 0;
                if (ring == 5 || ring == 3) {
                    if (dark) s.setColor(.77f,.14f,.10f,1f);
                    else s.setColor(.05f,.43f,.26f,1f);
                } else if (dark) s.setColor(.115f,.10f,.081f,1f);
                else s.setColor(.83f,.74f,.55f,1f);
                for (int k = sector*4; k < sector*4+4; k++) {
                    s.triangle(cx,cy,cx+dx[k]*radius,cy+dy[k]*radius,
                            cx+dx[k+1]*radius,cy+dy[k+1]*radius);
                }
            }
        }
        s.setColor(.05f,.43f,.26f,1f);
        s.circle(cx,cy,r*round[34],40);
        s.setColor(.77f,.14f,.10f,1f);
        s.circle(cx,cy,r*round[33],24);
        for (int i = 0; i < (int)round[1]; i++) {
            float x = cx+r*round[6 + 2*i], y = cy+r*round[7 + 2*i];
            s.setColor(.05f,.05f,.05f,1f);
            s.circle(x,y,r*.042f,12);
            s.setColor(.98f,.75f,.23f,1f);
            s.circle(x,y,r*.028f,12);
        }
        if (round[0] != 2f) {
            float x = cx+r*round[4], y = cy+r*round[5];
            s.setColor(.40f,1f,.96f,.96f);
            s.rect(x-line*.5f,cy-r*1.1f,line,2.2f*r);
            if (round[0] == 1f) {
                s.rect(cx-r*1.1f,y-line*.5f,2.2f*r,line);
                s.circle(x,y,line*2.5f,12);
            }
        }
        s.end();

        font.getData().setScale(Math.max(.65f, r / 145f));
        font.setColor(.94f,.85f,.69f,1f);
        batch.begin();
        for (int i = 0; i < numbers.length; i++) {
            int middle = i*4+2;
            font.draw(batch, numbers[i], cx+dx[middle]*r*1.09f-r*.13f,
                    cy+dy[middle]*r*1.09f+font.getCapHeight()*.5f, r*.26f, Align.center, false);
        }
        batch.end();
    }
}
