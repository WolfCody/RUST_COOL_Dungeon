// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.windows;

import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.shatteredpixel.shatteredpixeldungeon.messages.Messages;
import com.shatteredpixel.shatteredpixeldungeon.scenes.PixelScene;
import com.shatteredpixel.shatteredpixeldungeon.scenes.RustFpsScene;
import com.shatteredpixel.shatteredpixeldungeon.ui.RedButton;
import com.shatteredpixel.shatteredpixeldungeon.ui.RenderedTextBlock;
import com.shatteredpixel.shatteredpixeldungeon.ui.Window;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustLibrary;
import com.watabou.noosa.ColorBlock;
import com.watabou.noosa.Game;

/** A title-screen sandbox. Rust owns the clock, transitions and physics. */
public final class WndWolfLab extends Window {
    private static final int W = 210;
    private static final int MINT = 0x60E4B8, GOLD = 0xFFCB62, SLATE = 0x53657A;
    private static final String[] TABS = {"lift", "shop", "timing"};
    private static final String[][] ACTIONS = {
            {"board", "lower", "upper"}, {"prev", "hit", "next"}, {"start", "parry", "counter"}
    };
    private final int[] frame = new int[11];
    private final ColorBlock[] parts = new ColorBlock[24];
    private final RedButton[] actions = new RedButton[3];
    private final RenderedTextBlock status = PixelScene.renderTextBlock(7);
    private int tab, used, lastStatus = -1, lastSelection = -1, lastDirection = -1;
    private boolean running;
    private final RedButton profileButton;
    private final RedButton liveButton;
    private final RedButton devButton;
    private final RedButton leanButton;

    private static native boolean nativeFrame(int command, float seconds, int[] output);

    private static String msg(String key, Object... args) {
        return Messages.get(WndWolfLab.class, key, args);
    }

    private RedButton button(String label, int column, int y, final Runnable action) {
        RedButton b = new RedButton(label, 7) {
            @Override protected void onClick() { action.run(); }
        };
        if (y == 114) b.setRect(column * 53, y, 51, 20);
        else b.setRect(column * 71, y, 68, 20);
        add(b);
        return b;
    }

    public WndWolfLab() {
        super(W, 158);
        if (!SPDSettings.wolfDeveloperTools()) {
            throw new IllegalStateException("LAB is unavailable in the public build");
        }
        RedButton redMoon = new RedButton(msg("red_moon"), 7) {
            @Override protected void onClick() {
                hide();
                RustFpsScene.enterRedMoonFromLab();
            }
        };
        redMoon.setRect(0, 138, 68, 20);
        RedButton gunTest = new RedButton("GuNTest", 7) {
            @Override protected void onClick() {
                hide();
                RustFpsScene.enterGunTestFromLab();
            }
        };
        gunTest.setRect(70, 138, 50, 20);
        add(gunTest);
        add(redMoon);
        devButton = new RedButton(msg(SPDSettings.wolfDevConsole() ? "dev_on" : "dev_off"), 7) {
            @Override protected void onClick() { toggleDev(); }
        };
        devButton.setRect(122, 138, 44, 20);
        add(devButton);
        leanButton = new RedButton(msg(SPDSettings.wolfTouchLean() ? "lean_on" : "lean_off"), 7) {
            @Override protected void onClick() { toggleLean(); }
        };
        leanButton.setRect(168, 138, 42, 20);
        add(leanButton);
        for (int i = 0; i < 3; i++) {
            final int index = i;
            button(msg(TABS[i]), i, 0, () -> select(index));
            actions[i] = button("", i, 90, () -> send(index + 1, 0));
        }
        button(msg("reset"), 0, 114, () -> select(tab));
        profileButton = button(msg(SPDSettings.wolfProfiler() ? "on" : "off"), 1, 114, this::toggleProfile);
        liveButton = button(msg(SPDSettings.wolfLive() ? "live_on" : "live_off"), 2, 114, this::toggleLive);
        button(msg("close"), 3, 114, this::hide);
        for (int i = 0; i < parts.length; i++) {
            parts[i] = new ColorBlock(1, 1, 0xFFFFFFFF);
            parts[i].visible = false;
            add(parts[i]);
        }
        status.align(RenderedTextBlock.CENTER_ALIGN);
        status.hardlight(0xF4E7C6);
        add(status);
        try {
            RustLibrary.ensureLoaded();
            running = true;
            select(0);
        } catch (LinkageError unavailable) {
            fail();
        }
    }

    private void toggleLive() {
        SPDSettings.wolfLive(!SPDSettings.wolfLive());
        liveButton.text(msg(SPDSettings.wolfLive() ? "live_on" : "live_off"));
        caption(msg(SPDSettings.wolfLive() ? "enabled" : "disabled"));
    }

    private void toggleDev() {
        SPDSettings.wolfDevConsole(!SPDSettings.wolfDevConsole());
        devButton.text(msg(SPDSettings.wolfDevConsole() ? "dev_on" : "dev_off"));
    }

    private void toggleLean() {
        SPDSettings.wolfTouchLean(!SPDSettings.wolfTouchLean());
        leanButton.text(msg(SPDSettings.wolfTouchLean() ? "lean_on" : "lean_off"));
    }

    private void toggleProfile() {
        SPDSettings.wolfProfiler(!SPDSettings.wolfProfiler());
        profileButton.text(msg(SPDSettings.wolfProfiler() ? "on" : "off"));
    }

    private void select(int index) {
        if (!running) return;
        tab = index;
        lastStatus = lastSelection = lastDirection = -1;
        for (int i = 0; i < actions.length; i++) actions[i].text(msg(ACTIONS[tab][i]));
        send(10 + tab, 0);
    }

    private void caption(String text) {
        status.text(text, W - 2);
        status.setPos((W - status.width()) / 2, 78 - status.height() / 2);
        PixelScene.align(status);
    }

    private void fail() {
        running = false;
        for (RedButton b : actions) b.enable(false);
        caption(msg("unavailable"));
    }

    @Override public void update() {
        super.update();
        if (running) send(0, Game.elapsed);
    }

    @Override public void destroy() {
        if (running) {
            running = false;
            nativeFrame(-1, 0, frame);
        }
        super.destroy();
    }

    private void send(int command, float seconds) {
        if (!running) return;
        if (!nativeFrame(command, seconds, frame)) {
            fail();
            return;
        }
        int selection = tab == 1 ? frame[1] : 0;
        if (frame[0] != lastStatus || selection != lastSelection) {
            lastStatus = frame[0];
            lastSelection = selection;
            String key = TABS[tab] + lastStatus;
            caption(tab == 1 ? msg(key, selection + 1) : msg(key));
        }
        if (tab == 0 && frame[5] != lastDirection) {
            lastDirection = frame[5];
            actions[0].text(msg(lastDirection == 0 ? "board" : "leave"));
        }
        used = 0;
        block(0, 24, W, 42, 0x101A24);
        block(tab * 71, 21, 68, 1, GOLD);
        if (tab == 0) lift();
        else if (tab == 1) shop();
        else timing();
        for (int i = used; i < parts.length; i++) parts[i].visible = false;
    }

    private void block(float x, float y, float w, float h, int tint) {
        ColorBlock b = parts[used++];
        b.visible = w > 0 && h > 0;
        b.x = x;
        b.y = y;
        b.size(w, h);
        b.hardlight(tint);
    }

    private void lift() {
        float deck = 62 - frame[1] / 150f;
        float feet = 62 - frame[2] / 150f;
        float x = 105 + frame[3] * 0.045f;
        block(14, 38, 91, 2, SLATE);
        block(14, 62, 91, 2, SLATE);
        block(193, 25, 2, 39, SLATE);
        block(105, deck, 88, 2, MINT);
        block(105, deck-12, 88, 1, MINT);
        block(105, deck-12, 2, 12 - frame[4]/3f, GOLD);
        block(x-2, feet-10, 4, 3, GOLD);
        block(x-3, feet-6, 6, 6, GOLD);
    }

    private void shop() {
        for (int i = 0; i < 8; i++) {
            int state = frame[3+i];
            int x = 10 + i * 24;
            if (frame[1] == i) block(x-1, 56, 20, 2, GOLD);
            block(x, 52, 18, 2, SLATE);
            if (state == 0 || state == 1) {
                block(x, state == 0 ? 31 : 41, 18, state == 0 ? 20 : 10,
                        state == 0 ? MINT : 0xED7850);
            }
        }
        block(10, 61, frame[2] * 190f / 64, 2, GOLD);
    }

    private void timing() {
        float scale = 188f / frame[2];
        block(11, 37, 188, 12, SLATE);
        block(11 + scale * frame[3], 37, scale * (frame[4]-frame[3]), 12, MINT);
        block(11 + scale * frame[4], 37, scale * (frame[2]-frame[4]), 12, GOLD);
        block(10 + scale * frame[1], 32, 2, 22, 0xFFFFFF);
        block(11, 57, 1.88f * frame[5], 3, MINT);
    }
}
