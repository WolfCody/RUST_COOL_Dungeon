package com.shatteredpixel.shatteredpixeldungeon.scenes;

/** Retains short presses across zero-tick frames and routes touch to the camera. */
final class FpsFireInput {
    private int attack = -1, look = -1;
    private boolean dragToLook;
    private boolean pressPending;

    boolean touchDown(int pointer, boolean canAim) {
        if (attack != -1) return false;
        attack = pointer;
        dragToLook = canAim;
        if (look == -1 && canAim) look = pointer;
        queuePress();
        return true;
    }

    boolean startLook(int pointer) {
        if (look != -1 && look != attack) return false;
        look = pointer;
        return true;
    }

    boolean touchUp(int pointer, boolean cancelled) {
        if (pointer < 0) return false;
        if (pointer == attack) {
            cancelAttack(cancelled);
            return true;
        }
        if (pointer != look) return false;
        // Only a firearm can resume aiming after the look thumb lifts.
        look = dragToLook ? attack : -1;
        return true;
    }

    private void cancelAttack(boolean cancelTap) {
        if (look == attack) look = -1;
        attack = -1;
        dragToLook = false;
        if (cancelTap) pressPending = false;
    }

    /** Drop an old pad's contact without interrupting a dedicated camera drag. */
    int changeLayout() {
        int old = attack;
        cancelAttack(true);
        return old;
    }

    int attackPointer() { return attack; }
    int lookPointer() { return look; }

    void queuePress() {
        pressPending = true;
    }

    boolean active(boolean keyHeld) {
        return touchHeld() || keyHeld || pressPending;
    }

    boolean touchHeld() {
        return attack != -1;
    }

    void afterFrame(int fixedSteps) {
        if (fixedSteps > 0) pressPending = false;
    }

    void clear() {
        cancelAttack(true);
        look = -1;
    }
}
