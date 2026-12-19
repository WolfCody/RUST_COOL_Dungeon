package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.badlogic.gdx.graphics.glutils.ShapeRenderer;

/** Filled-batch artwork for the adaptive layout. Hit regions come from Rust. */
final class FpsClawHud {
    private FpsClawHud() {}

    // Reuse one closed loop for the keylines and glyphs. No per-frame paths.
    private static final int STEPS = 32;
    private static final float[] X = new float[STEPS + 1], Y = new float[STEPS + 1];
    static {
        for (int i = 0; i <= STEPS; i++) {
            double angle = i * (Math.PI * 2.0 / STEPS);
            X[i] = (float)Math.cos(angle);
            Y[i] = (float)Math.sin(angle);
        }
    }

    private static void arc(ShapeRenderer r, float x, float y, float rx, float ry,
                            int from, int to, float line) {
        for (int i = from; i < to; i++) {
            // Extend the butt caps to meet at each corner of the polygon.
            float join = line * .06f;
            r.rectLine(x + rx * X[i] + join * Y[i], y + ry * Y[i] - join * X[i],
                    x + rx * X[i + 1] - join * Y[i + 1], y + ry * Y[i + 1] + join * X[i + 1], line);
        }
    }

    /** Center each arm on the camera ray, with a dark edge on pale surfaces. */
    static void reticle(ShapeRenderer r, float width, float height, boolean hit) {
        float x = width * .5f, y = height * .5f;
        float unit = Math.max(1f, height / 360f);
        float gap = 3.6f * unit, arm = 7f * unit;
        for (int pass = 0; pass < 2; pass++) {
            float edge = pass == 0 ? .74f * unit : 0f;
            float half = .78f * unit + edge;
            if (pass == 0) r.setColor(.018f, .022f, .023f, .88f);
            else if (hit) r.setColor(1f, .67f, .29f, 1f);
            else r.setColor(.98f, .97f, .89f, .98f);
            for (int side = -1; side <= 1; side += 2) {
                float start = side < 0 ? -gap - arm : gap;
                r.rect(x + start - edge, y - half, arm + edge * 2, half * 2);
                r.rect(x - half, y + start - edge, half * 2, arm + edge * 2);
            }
        }
        if (hit) hitMarker(r, width, height);
    }

    static void hitMarker(ShapeRenderer r, float width, float height) {
        float x = width * .5f, y = height * .5f;
        float unit = Math.max(1f, height / 360f);
        float gap = 3.6f * unit, arm = 7f * unit;
        r.setColor(1f, .67f, .29f, 1f);
        for (int i = 4; i < STEPS; i += 8) {
            r.rectLine(x + X[i] * arm, y + Y[i] * arm,
                    x + X[i] * (arm + gap), y + Y[i] * (arm + gap), 1.4f * unit);
        }
    }

    static void roundPad(ShapeRenderer r, FpsHudLayout.Controls pads, FpsHudLayout.Rect pad,
                         float width, float height, boolean emphasis, boolean down) {
        float w = pad.w(width), h = pad.h(height);
        float x = pad.x(width) + w * .5f, y = pad.bottom(height) + h * .5f;
        float u = Math.min(w, h) / 32f;
        float line = Math.max(1f, height / 370f);
        boolean primary = pad == pads.primary, jump = pad == pads.jump;
        float[] theme = pads.theme;
        int fill = down ? 8 : emphasis ? 4 : 0;
        r.setColor(theme[fill], theme[fill+1], theme[fill+2], theme[fill+3]);
        r.ellipse(x - w * .5f, y - h * .5f, w, h, STEPS);
        float alpha = down ? 1f : theme[15];
        r.setColor(theme[12], theme[13], theme[14], alpha * .70f);
        arc(r, x, y, w * .5f, h * .5f, 0, STEPS, line);

        // Long gold and mint strokes distinguish the index pads at a glance.
        if (primary || jump) {
            if (primary) r.setColor(1f, .77f, .43f, alpha);
            else r.setColor(.49f, .92f, .80f, alpha);
            arc(r, x, y, w * .482f, h * .482f, 4, 12, line * 2);
            if (down) arc(r, x, y, w * .482f, h * .482f, 20, 28, line * 2);
            y += h * .093f; // room for caption
        }

        if (down) r.setColor(1f, 1f, .95f, 1f);
        else if (primary || (emphasis && pad == pads.secondary)) r.setColor(1f, .83f, .55f, 1f);
        else if (jump) r.setColor(.63f, .98f, .87f, 1f);
        else r.setColor(.91f, .94f, .88f, .95f);

        if (primary) {
            arc(r, x, y, 5f*u, 5f*u, 0, STEPS, u);
            r.circle(x, y, 1.35f*u, 12);
            for (int i = 0; i < STEPS; i += 8) {
                r.rectLine(x + X[i]*3.4f*u, y + Y[i]*3.4f*u,
                        x + X[i]*7.2f*u, y + Y[i]*7.2f*u, u);
            }
        } else if (jump) {
            for (int i = 0; i < 2; i++) {
                float top = y + (5.5f - 4.6f*i)*u;
                r.rectLine(x - 6*u, top - 4*u, x + .4f*u, top, 1.65f*u);
                r.rectLine(x + 6*u, top - 4*u, x - .4f*u, top, 1.65f*u);
            }
            r.rect(x - 6*u, y - 6.7f*u, 12*u, 1.1f*u);
        } else if (pad == pads.leanLeft || pad == pads.leanRight) {
            // Mirrored head, tilted torso and a short vertical cover line.
            float dx = pad == pads.leanLeft ? -u : u;
            r.rectLine(x - 4*dx, y + 6*u, x - 4*dx, y - 7*u, 1.3f*u);
            r.circle(x + 3.6f*dx, y + 4.5f*u, 2.7f*u, 14);
            r.rectLine(x + 2.4f*dx, y + u, x - .4f*dx, y - 6.5f*u, 3.7f*u);
            r.rectLine(x + 2.6f*dx, y + u, x + 6*dx, y - 3*u, 1.6f*u);
        } else if (pad == pads.swap) {
            for (int side = -1; side <= 1; side += 2) {
                float dx = side * u, row = y + 3f*dx;
                r.rectLine(x - 7*dx, row, x + 6*dx, row, 1.55f*u);
                r.triangle(x + 4*dx, row + 3*u, x + 4*dx, row - 3*u, x + 9*dx, row);
            }
        } else if (pad == pads.secondary) {
            // Magazine silhouette and insertion arrow, distinct from SWAP.
            // Keep the glyph visible during a held reload press.
            r.rect(x - 7*u, y + 5*u, 8*u, 1.5f*u);
            r.triangle(x - 6*u, y + 5*u, x, y + 5*u, x + 3*u, y - 6*u);
            r.triangle(x - 6*u, y + 5*u, x + 3*u, y - 6*u, x - 3*u, y - 6*u);
            r.rectLine(x - 4*u, y - 7*u, x + 4*u, y - 7*u, 1.6f*u);
            r.rectLine(x + 7*u, y - 5*u, x + 7*u, y + 4*u, 1.5f*u);
            r.triangle(x + 4*u, y + 2*u, x + 10*u, y + 2*u, x + 7*u, y + 7*u);
        }
    }

    static void stick(ShapeRenderer r, float x, float y, float radius,
                      float dx, float dy, boolean dragging, boolean sprint) {
        r.setColor(.034f, .062f, .068f, dragging ? .32f : .16f);
        r.circle(x, y, radius, STEPS);
        r.setColor(.73f, .87f, .83f, dragging ? .62f : .32f);
        arc(r, x, y, radius, radius, 0, STEPS, Math.max(1f, radius * .019f));
        if (sprint) r.setColor(1f, .78f, .38f, .93f);
        arc(r, x, y, radius * .92f, radius * .92f, 6, 10, radius * .045f);
        r.circle(x + dx * radius * .68f, y + dy * radius * .68f, radius * .31f, 20);
    }
}
