package com.shatteredpixel.shatteredpixeldungeon.scenes;

/** Retains a platform press until at least one Rust fixed tick can observe it. */
final class FpsFireInput {
    private boolean touchHeld;
    private boolean pressPending;

    void touchDown() {
        touchHeld = true;
        queuePress();
    }

    void touchUp(boolean cancelled) {
        touchHeld = false;
        if (cancelled) {
            pressPending = false;
        }
    }

    void queuePress() {
        pressPending = true;
    }

    boolean active(boolean keyHeld) {
        return touchHeld || keyHeld || pressPending;
    }

    boolean touchHeld() {
        return touchHeld;
    }

    void afterFrame(int fixedSteps) {
        if (fixedSteps > 0) {
            pressPending = false;
        }
    }

    void clear() {
        touchHeld = false;
        pressPending = false;
    }
}
