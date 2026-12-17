package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.badlogic.gdx.Gdx;
import com.badlogic.gdx.graphics.GL20;
import com.badlogic.gdx.graphics.PerspectiveCamera;
import com.badlogic.gdx.graphics.g2d.BitmapFont;
import com.badlogic.gdx.graphics.g2d.SpriteBatch;
import com.badlogic.gdx.graphics.glutils.ShapeRenderer;
import com.badlogic.gdx.math.Matrix4;
import com.badlogic.gdx.math.Vector3;
import com.badlogic.gdx.utils.Align;
import com.shatteredpixel.shatteredpixeldungeon.messages.Messages;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustLibrary;

/** Howling Wolf 3D presentation. Rust owns the aim, impact, flight and gold receipt. */
final class TavernDarts {
    static { RustLibrary.ensureLoaded(); }
    static native boolean nativeAtBoard(int width, int height, int playerCell, int wallCell);
    private static native void nativeAdvance(float[] round, float seconds, boolean press);

    static final FpsHudLayout.Rect TITLE = new FpsHudLayout.Rect(.559f, .120f, .335f, .090f);
    static final FpsHudLayout.Rect SCORE = new FpsHudLayout.Rect(.559f, .230f, .335f, .115f);
    static final FpsHudLayout.Rect RULES = new FpsHudLayout.Rect(.559f, .350f, .335f, .185f);
    static final FpsHudLayout.Rect ACTION = new FpsHudLayout.Rect(.559f, .565f, .335f, .140f);
    static final FpsHudLayout.Rect CLOSE = new FpsHudLayout.Rect(.559f, .755f, .335f, .110f);

    private final float[] round = new float[41];
    private final String[] numbers = new String[20];
    private final float[] dx = new float[81], dy = new float[81];
    private final PerspectiveCamera camera = new PerspectiveCamera(41f, 1f, 1f);
    private final Matrix4 screen = new Matrix4(), savedTransform = new Matrix4();
    private final Matrix4 perspective = new Matrix4(), model = new Matrix4();
    private final Vector3 numberPosition = new Vector3();
    private boolean pending;

    TavernDarts() {
        nativeAdvance(round, 0f, false);
        for (int i = 0; i < numbers.length; i++) numbers[i] = Integer.toString((int)round[14 + i]);
        for (int i = 0; i < dx.length; i++) {
            double a = Math.PI * (i - 2) / 40;
            dx[i] = (float)Math.sin(a);
            dy[i] = (float)Math.cos(a);
        }
    }

    void press() { pending = true; }

    int update(float seconds, boolean keyboard) {
        nativeAdvance(round, seconds, pending || keyboard);
        pending = false;
        return (int)round[13];
    }

    String status() {
        return Messages.get(RustFpsScene.class, "town_darts_score",
                (int)round[1], (int)round[2], (int)round[3]);
    }

    String action() {
        String key;
        switch ((int)round[0]) {
            case 1: key = "throw"; break;
            case 2: key = "flight"; break;
            case 3: key = "again"; break;
            case 4: key = "complete"; break;
            default: key = "lock"; break;
        }
        return Messages.get(RustFpsScene.class, "town_darts_" + key);
    }

    private static void box(ShapeRenderer s, FpsHudLayout.Rect r, float w, float h) {
        s.rect(r.x(w), r.bottom(h), r.w(w), r.h(h));
    }

    void draw(ShapeRenderer s, SpriteBatch batch, BitmapFont font, float w, float h) {
        s.begin(ShapeRenderer.ShapeType.Filled);
        s.setColor(.02f,.016f,.016f,.87f);
        s.rect(0, 0, w, h);
        s.setColor(.16f,.11f,.075f,1f);
        s.rect(w*.535f,h*.09f,w*.38f,h*.825f);
        s.setColor(.4f,.21f,.095f,1f);
        box(s, ACTION, w, h);
        s.setColor(.085f,.063f,.054f,1f);
        box(s, CLOSE, w, h);
        s.end();

        // A separate 3D close-up inside the modal. Preserve the main FPS camera
        // and the HUD projection. The board and dart use the same depth buffer.
        screen.set(s.getProjectionMatrix());
        savedTransform.set(s.getTransformMatrix());
        camera.viewportWidth = Math.max(1f, w);
        camera.viewportHeight = Math.max(1f, h);
        camera.near = .1f;
        camera.far = 16f;
        camera.position.set(-.46f, .19f, Math.max(4.4f, 5.8f * h / w));
        camera.up.set(Vector3.Y);
        camera.lookAt(0f, 0f, 0f);
        camera.update();
        camera.combined.set(perspective.setToTranslation(-.43f, 0f, 0f).mul(camera.combined));
        Gdx.gl.glDepthMask(true);
        Gdx.gl.glClear(GL20.GL_DEPTH_BUFFER_BIT);
        Gdx.gl.glEnable(GL20.GL_DEPTH_TEST);
        Gdx.gl.glDisable(GL20.GL_CULL_FACE);
        s.setProjectionMatrix(camera.combined);
        try {
            s.setTransformMatrix(model.idt());
            s.begin(ShapeRenderer.ShapeType.Filled);
            s.setColor(.29f,.155f,.075f,1f);
            s.box(-1.34f,-1.32f,-.083f,2.68f,2.64f,.22f);
            s.setColor(.064f,.055f,.052f,1f);
            s.setTransformMatrix(model.setToTranslation(0f,0f,-.025f));
            s.circle(0f,0f,1.2f,80);

            for (int ring = 5; ring >= 2; ring--) {
                s.setTransformMatrix(model.setToTranslation(0f,0f,(5-ring)*.001f));
                float radius = round[34 + ring];
                for (int sector = 0; sector < 20; sector++) {
                    boolean dark = (sector & 1) == 0;
                    if (ring == 5 || ring == 3) {
                        if (dark) s.setColor(.77f,.14f,.10f,1f);
                        else s.setColor(.05f,.43f,.26f,1f);
                    } else if (dark) s.setColor(.115f,.10f,.081f,1f);
                    else s.setColor(.83f,.74f,.55f,1f);
                    for (int k = sector*4; k < sector*4+4; k++) {
                        s.triangle(0f,0f,dx[k]*radius,dy[k]*radius,dx[k+1]*radius,dy[k+1]*radius);
                    }
                }
            }
            s.setTransformMatrix(model.setToTranslation(0f,0f,.005f));
            s.setColor(.05f,.43f,.26f,1f);
            s.circle(0f,0f,round[35],40);
            s.setTransformMatrix(model.setToTranslation(0f,0f,.007f));
            s.setColor(.77f,.14f,.10f,1f);
            s.circle(0f,0f,round[34],24);
            s.setTransformMatrix(model.setToTranslation(0f,0f,.009f));
            s.setColor(1f,.70f,.37f,1f);
            s.circle(0f,0f,round[40],20);

            int phase = (int)round[0];
            if (phase < 2) {
                s.setTransformMatrix(model.setToTranslation(0f,0f,.021f));
                s.setColor(.40f,1f,.96f,.88f);
                s.rect(round[4]-.0065f,-1.18f,.013f,2.36f);
                if (phase == 1) {
                    s.rect(-1.18f,round[5]-.0065f,2.36f,.013f);
                    s.circle(round[4],round[5],.024f,16);
                }
            } else {
                // Solid metal shaft, two intersecting colored fins and a
                // rolling 3D flight. The leading point reaches board z first.
                model.setToTranslation(round[9],round[10],round[11])
                        .rotate(Vector3.Z,round[12]).rotate(Vector3.Y,7f);
                s.setTransformMatrix(model);
                s.setColor(.82f,.83f,.78f,1f);
                s.box(-.012f,-.012f,.36f,.024f,.024f,.36f);
                s.setColor(.97f,.34f,.10f,1f);
                s.box(-.072f,-.007f,.38f,.144f,.014f,.14f);
                s.setColor(.99f,.62f,.14f,1f);
                s.box(-.007f,-.072f,.38f,.014f,.144f,.14f);
            }
            s.end();
        } finally {
            Gdx.gl.glDisable(GL20.GL_DEPTH_TEST);
            s.setProjectionMatrix(screen);
            s.setTransformMatrix(savedTransform);
        }

        font.getData().setScale(Math.max(.60f, h / 470f));
        font.setColor(.94f,.85f,.69f,1f);
        batch.begin();
        for (int i = 0; i < numbers.length; i++) {
            int middle = i*4+2;
            camera.project(numberPosition.set(dx[middle]*1.09f,dy[middle]*1.09f,0f),0f,0f,w,h);
            font.draw(batch,numbers[i],numberPosition.x-18f,
                    numberPosition.y+font.getCapHeight()*.5f,36f,Align.center,false);
        }
        batch.end();
    }
}
