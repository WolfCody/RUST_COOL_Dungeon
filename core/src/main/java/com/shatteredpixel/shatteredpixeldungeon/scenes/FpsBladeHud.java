package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.badlogic.gdx.graphics.glutils.ShapeRenderer;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;

/** Draws in the existing filled HUD batch. No textures, timers or per-frame objects. */
final class FpsBladeHud {
    private FpsBladeHud() {}

    private static final int GUARD = 0x70DCEB;
    private static final int HEAVY = 0xFFBA56;
    private static final int SWEEP = 0xFF715D;

    static void draw(ShapeRenderer r, FpsHudLayout.Controls pads, float width, float height,
                     int state, float progress, boolean held, boolean klyki) {
        boolean sweep = state == RustFpsBridge.BLADE_SWEEP;
        boolean heavy = state == RustFpsBridge.BLADE_HEAVY;
        boolean guarding = state >= 1 && state <= 4;
        pad(r, pads.parry, width, height, GUARD, guarding, state == 0 || guarding || (klyki && held), klyki, held);
        pad(r, pads.secondary, width, height, HEAVY, heavy, state == 0 || heavy || (klyki && held), klyki, held);
        pad(r, pads.primary, width, height, SWEEP, sweep || (held && state == 0), state == 0 || sweep, klyki, held);

        if (state == 0) return;
        // Still visible when an index finger obscures the active pad.
        int accent = sweep ? SWEEP : heavy ? HEAVY : GUARD;
        float span = height * .145f, x = (width - span) * .5f, y = height * .423f;
        float unit = Math.max(1f, height / 360f);
        r.setColor(.018f, .022f, .026f, .92f);
        r.rect(x - unit, y - unit, span + 2 * unit, 4 * unit);
        r.setColor(.26f, .27f, .28f, .95f);
        r.rect(x, y, span, 2 * unit);
        tint(r, accent, 1f);
        r.rect(x, y, span * progress, 2 * unit);
        if (state == 2) {
            // Active guard window, distinct from raising and recovery.
            float cx = width * .5f, cy = height * .5f;
            r.rectLine(cx - span * .28f, cy - span * .21f, cx, cy - span * .32f, unit * 2);
            r.rectLine(cx + span * .28f, cy - span * .21f, cx, cy - span * .32f, unit * 2);
        }
    }

    private static void tint(ShapeRenderer r, int rgb, float alpha) {
        r.setColor((rgb >> 16) / 255f, ((rgb >> 8) & 255) / 255f, (rgb & 255) / 255f, alpha);
    }

    private static void sickle(ShapeRenderer r,float x,float y,float u,float side) {
        // Crescent silhouette, handle and point; mirrored for the twin pair.
        r.rectLine(x,y-3.5f*u,x,y+0.5f*u,.95f*u);
        r.rectLine(x-1.4f*u,y+.35f*u,x+1.4f*u,y+.35f*u,.65f*u);
        r.rectLine(x,y+.5f*u,x+side*2.2f*u,y+1.6f*u,1.15f*u);
        r.rectLine(x+side*2.2f*u,y+1.6f*u,x+side*3.0f*u,y+3.3f*u,1.05f*u);
        r.rectLine(x+side*3.0f*u,y+3.3f*u,x+side*1.8f*u,y+4.6f*u,.8f*u);
        r.triangle(x+side*2.3f*u,y+4.2f*u,x+side*1.4f*u,y+5.0f*u,
                x+side*.1f*u,y+4.65f*u);
    }

    private static void pad(ShapeRenderer r, FpsHudLayout.Rect box, float width, float height,
                            int accent, boolean pressed, boolean enabled, boolean klyki, boolean held) {
        float x = box.x(width), y = box.bottom(height), w = box.w(width), h = box.h(height);
        float size = Math.min(w, h), cut = size * .115f, line = Math.max(1f, size * .017f);
        float right = x + w, top = y + h;
        // Two cut corners and a short coloured rail keep the centre translucent.
        r.setColor(.037f, .040f, .053f, pressed ? .94f : .76f);
        r.rect(x, y + cut, w, h - cut * 2);
        r.rect(x, y, w - cut, cut);
        r.triangle(right - cut, y, right, y + cut, right - cut, y + cut);
        r.rect(x + cut, top - cut, w - cut, cut);
        r.triangle(x, top - cut, x + cut, top - cut, x + cut, top);
        tint(r, accent, pressed ? 1f : enabled ? .72f : .27f);
        r.rect(x, y, w - cut, line);
        r.rect(x, y, line, h - cut);
        r.rect(right - line, y + cut, line, h - cut);
        r.rect(x + cut, top - line, w - cut, line);
        r.rectLine(x + line * .5f, top - cut, x + cut, top - line * .5f, line);
        r.rectLine(right - cut, y + line * .5f, right - line * .5f, y + cut, line);
        float cx = x + w * .5f, cy = y + h * .63f;
        if (pressed) {
            tint(r, accent, .22f);
            r.rect(x + line, y + cut, w - 2 * line, h - cut * 2);
        }
        tint(r, accent, enabled ? 1f : .45f);
        float rail = w * (pressed ? .68f : .32f);
        r.rect(cx - rail / 2, top - line * 2.4f, rail, line * 2.4f);
        float u = size / 24f;
        if (klyki) {
            if (accent == GUARD || (accent == HEAVY && held)) {
                sickle(r,cx-2.4f*u,cy,u*.78f,1f);
                sickle(r,cx+2.4f*u,cy,u*.78f,-1f);
                r.rectLine(cx-2.4f*u,cy-3.2f*u,cx,cy-4.5f*u,.65f*u);
                r.rectLine(cx,cy-4.5f*u,cx+2.4f*u,cy-3.2f*u,.65f*u);
                if (accent == GUARD && !held) {
                    r.rectLine(cx-3.4f*u,cy-1.6f*u,cx+3.4f*u,cy+3.2f*u,.7f*u);
                    r.rectLine(cx+3.4f*u,cy-1.6f*u,cx-3.4f*u,cy+3.2f*u,.7f*u);
                }
            } else {
                sickle(r,cx+1.1f*u,cy,u,1f);
                int links=accent==HEAVY?4:2;
                for(int i=0;i<links;i++){
                    float lx=cx+(1.1f-1.45f*i)*u, ly=cy-4.2f*u;
                    r.rectLine(lx,ly,lx-1.1f*u,ly+.55f*u,.55f*u);
                }
            }
        } else if (accent == GUARD) {
            // Shield with an inset chevron.
            r.rectLine(cx - 4*u, cy + 3*u, cx, cy + 4.4f*u, .95f*u);
            r.rectLine(cx + 4*u, cy + 3*u, cx, cy + 4.4f*u, .95f*u);
            for (int side = -1; side <= 1; side += 2) {
                float edge = cx + side * 3.8f*u;
                r.rectLine(edge, cy + 3.4f*u, edge, cy - 1.2f*u, u);
                r.rectLine(edge, cy - .9f*u, cx, cy - 4.5f*u, u);
                r.rectLine(cx + side * 2*u, cy + .8f*u, cx, cy - u, .85f*u);
            }
        } else if (accent == HEAVY) {
            r.rect(cx - .55f*u, cy + 2.4f*u, 1.1f*u, 2.5f*u);
            r.rect(cx - 2.8f*u, cy + 1.6f*u, 5.6f*u, .95f*u);
            r.rect(cx - 1.2f*u, cy - 2.8f*u, 2.4f*u, 3.9f*u);
            r.triangle(cx - 1.2f*u, cy - 2.8f*u, cx, cy - 4.9f*u, cx + 1.2f*u, cy - 2.8f*u);
            for (int side = -1; side <= 1; side += 2) {
                float edge = cx + side * 4*u;
                r.rectLine(edge - 1.4f*u, cy - .5f*u, edge, cy - 2*u, .7f*u);
                r.rectLine(edge + 1.4f*u, cy - .5f*u, edge, cy - 2*u, .7f*u);
            }
        } else {
            // Broad diagonal blade and a tapered sweep trail.
            r.rectLine(cx - 4.8f*u, cy - 4.8f*u, cx - 2.5f*u, cy - 2.5f*u, 1.1f*u);
            r.rectLine(cx - 4.1f*u, cy - .6f*u, cx - .6f*u, cy - 4.1f*u, 1.1f*u);
            r.rectLine(cx - 1.6f*u, cy - 1.6f*u, cx + 3.6f*u, cy + 3.6f*u, 2.1f*u);
            r.triangle(cx + 2.8f*u, cy + 4.3f*u, cx + 4.3f*u, cy + 2.8f*u, cx + 5*u, cy + 5*u);
            r.triangle(cx - 6*u, cy + .4f*u, cx - 4*u, cy + 3.8f*u, cx, cy + 5*u);
            r.triangle(cx - 6*u, cy + .4f*u, cx, cy + 5*u, cx - 3*u, cy + 2*u);
        }
    }
}
