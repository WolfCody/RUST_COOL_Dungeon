// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.messages.Messages;
import com.shatteredpixel.shatteredpixeldungeon.ui.RenderedTextBlock;
import com.watabou.noosa.Camera;
import com.watabou.noosa.ColorBlock;
import com.watabou.noosa.Group;
import com.watabou.noosa.RenderedText;
import com.watabou.utils.DeviceCompat;

/** Noosa projection of the Rust encounter. The simulation owns all line and attack clocks. */
final class RedMoonHud extends Group {
    private static final int MAX_HP = 100_000;
    private static final int[] STAGE_TINT = {0, 0xE3B271, 0xF66950, 0xE5325F, 0xD92B38};
    // Same top-origin rectangles for drawing and touch. Leave the stick, wheel and attack pads clear.
    private FpsHudLayout.Rect leftBox, rightBox;
    private final FpsHudLayout.Rect crownBox = new FpsHudLayout.Rect(.368f, .382f, .264f, .106f);
    private final ColorBlock crown = block(0x492D14,.97f);
    private final RenderedTextBlock tribute = label(7,0xFFD179);
    private final String crownLabel = msg("crown");
    private boolean lastCrown;
    private final ColorBlock plate = block(0x100B11, .91f);
    private final ColorBlock track = block(0x5B252D, 1f);
    private final ColorBlock blood = block(0xFF5453, 1f);
    private final ColorBlock cuePlate = block(0x170F11, .90f);
    private final ColorBlock cueBar = block(0xFFB855, 1f);
    private final ColorBlock speech = block(0x100C12, .93f);
    private final ColorBlock stripe = block(0xD04B48, 1f);
    private final ColorBlock left = block(0x16363B, .97f);
    private final ColorBlock right = block(0x451F25, .97f);
    private final RenderedTextBlock title = label(7, 0xFFE4C6);
    // A single numeric glyph run avoids rebuilding a word layout on every regeneration tick.
    private final RenderedText health = new RenderedText(7 * Math.max(1,
            Math.round(PixelScene.defaultZoom * DeviceCompat.getRealPixelScaleX())));
    private final RenderedTextBlock cue = label(7, 0xFFD179);
    private final RenderedTextBlock line = label(7, 0xFFF2DC);
    private final RenderedTextBlock first = label(7, 0x95F8ED);
    private final RenderedTextBlock second = label(7, 0xFFB5AC);
    private final String[] phases = new String[5], shortPhases = new String[5];
    private final String[] lines = new String[36], cues = new String[59], replies = new String[10];
    private final String stepHint = msg("step");
    private final String breakerWind = msg("breaker_wind"), breakerImpact = msg("breaker_impact"), breakerFall = msg("breaker_fall"), dualCrescent = msg("dual_crescent");
    private boolean lastBreaker;
    private final String returnHint = msg("lab"), descendHint = msg("descend"), withAmulet = msg("return_amulet"), noScroll = msg("no_scroll");
    private int width, height, lastHp = -1, lastLine = -1, lastPhase = -1, lastCue = -1;
    private FpsHudLayout.Controls lastControls;
    private boolean lastRitual, lastOffer, lastCleanse;

    RedMoonHud() {
        camera = Camera.main;
        visible = false;
        health.hardlight(0xFFE4C6);
        add(health);
        for (int i = 1; i < phases.length; i++) {
            phases[i] = msg("phase" + i);
            shortPhases[i] = msg("compact" + i);
        }
        for (int i = 1; i < lines.length; i++) lines[i] = msg("line" + i);
        for (int i = 0; i < replies.length; i++) replies[i] = msg("reply" + i);
        for (int id : new int[]{5, 8, 10, 12, 14, 15, 18, 19, 20, 21, 22, 23, 24,
                25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 58}) cues[id] = msg("cue" + id);
    }

    private static String msg(String key) {
        return Messages.get(RedMoonHud.class, key);
    }

    private ColorBlock block(int color, float alpha) {
        ColorBlock b = new ColorBlock(1, 1, 0xFFFFFFFF);
        b.hardlight(color);
        b.alpha(alpha);
        add(b);
        return b;
    }

    private RenderedTextBlock label(int size, int tint) {
        RenderedTextBlock t = PixelScene.renderTextBlock(size);
        t.hardlight(tint);
        t.align(RenderedTextBlock.CENTER_ALIGN);
        add(t);
        return t;
    }

    private void place(ColorBlock b, float x, float y, float w, float h) {
        b.x = x * width;
        b.y = y * height;
        b.size(w * width, h * height);
    }

    // Fit translations only when state or viewport changes. Use the system font for Cyrillic.
    private void caption(RenderedTextBlock t, String text, float x, float y, float w, float h) {
        float zoom = 1f / Math.max(1, Math.round(PixelScene.defaultZoom * DeviceCompat.getRealPixelScaleX()));
        t.zoom(zoom);
        t.text(text, Math.max(1, (int)(w * width * .96f)));
        float fit = Math.min(w * width * .96f / Math.max(1f, t.width()),
                h * height * .90f / Math.max(1f, t.height()));
        if (fit < 1f) t.zoom(zoom * fit);
        t.setPos((x + w * .5f) * width - t.width() * .5f, (y + h * .5f) * height - t.height() * .5f);
    }

    private void reply(ColorBlock b, RenderedTextBlock t, FpsHudLayout.Rect box, String text) {
        place(b, box.left, box.top, box.width, box.height);
        caption(t, text, box.left, box.top, box.width, box.height);
    }

    int choiceAt(float x, float y, float screenWidth, float screenHeight) {
        if (!visible || !left.visible || leftBox == null) return 0;
        if (crown.visible && crownBox.contains(x,y,screenWidth,screenHeight)) return 3;
        if (leftBox.contains(x, y, screenWidth, screenHeight)) return 1;
        if (rightBox.contains(x, y, screenWidth, screenHeight)) {
            if (lastLine == 30) return lastCrown ? 3 : 0;
            return lastOffer && !lastCleanse ? 0 : 2;
        }
        return 0;
    }

    void present(float hp, int phase, int action, float progress, int dialogue, boolean lab,
                 FpsHudLayout.Controls controls, boolean canCleanse) {
        present(hp, phase, action, progress, dialogue, lab, controls, canCleanse, false);
    }

    void present(float hp, int phase, int action, float progress, int dialogue, boolean lab,
                 FpsHudLayout.Controls controls, boolean canCleanse, boolean hasCrown) {
        if (Camera.main == null) return;
        visible = true;
        FpsHudLayout.Readouts lanes = controls.readouts;
        boolean ending = (action >= 36 && action <= 39 && !(action >= 38 && progress >= 1f))
                || (action >= 47 && action <= 49 && !(action == 49 && progress >= 1f));
        boolean offer = action == 37 && progress >= 1f;
        boolean ritual = (action >= 20 && action <= 22) || action == 31 || action == 57 || action == 58 || ending;
        boolean resized = width != Camera.main.width || height != Camera.main.height
                || lastControls != controls || ritual != lastRitual || offer != lastOffer || canCleanse != lastCleanse || hasCrown != lastCrown;
        lastCrown = hasCrown;
        lastRitual = ritual;
        lastOffer = offer;
        lastCleanse = canCleanse;
        width = Camera.main.width;
        height = Camera.main.height;
        lastControls = controls;
        // Use the vacant contact lines on the adaptive firearm HUD.
        float x = lanes == null ? .316f : lanes.contacts.left;
        float y = lanes == null ? .073f : lanes.contacts.top;
        float w = lanes == null ? .388f : lanes.contacts.width;
        float h = lanes == null ? .092f : lanes.nearest.top + lanes.nearest.height - y;
        int current = Math.max(0, Math.min(MAX_HP, (int)Math.ceil(hp)));
        int stage = Math.max(1, Math.min(4, phase));
        if (resized) {
            // Blade campaign reserves the lower right for its tactical slot.
            // The adaptive firearm HUD keeps two effect lines below the choices.
            float padX = offer ? .268f : controls.blade && !lab ? .236f : .268f;
            float padW = offer ? .224f : controls.blade && !lab ? .178f : .224f;
            float padY = offer ? .765f : lanes != null ? lanes.debuffs.top - .118f : .735f;
            leftBox = new FpsHudLayout.Rect(padX, padY, padW, .110f);
            rightBox = new FpsHudLayout.Rect(padX + padW + .014f, padY, padW, .110f);
            place(plate, x, y, w, h);
            place(track, x, y + h * .81f, w, h * .19f);
            // The cinematic uses the lower safe area for a small ritual caption
            // and a single subtitle. Keep the sword, the moon and Dzek's face clear.
            place(cuePlate, .338f, ritual ? .728f : .318f, .324f, .060f);
            title.visible = plate.visible = track.visible = health.visible = !ritual;
        }
        if (resized || stage != lastPhase) {
            lastPhase = stage;
            blood.hardlight(STAGE_TINT[stage]);
            caption(title, lanes == null ? phases[stage] : shortPhases[stage], x, y, w * .64f, h * .81f);
        }
        if (resized || current != lastHp) {
            lastHp = current;
            health.text(Integer.toString(current));
            health.scale.set(Math.min(w * width * .33f / Math.max(1f, health.width),
                    h * height * .48f / Math.max(1f, health.height)));
            health.x = (x + w * .82f) * width - health.width() * .5f;
            health.y = (y + h * .405f) * height - health.height() * .5f;
            PixelScene.align(health);
            blood.visible = !ritual && current > 0;
            place(blood, x, y + h * .81f, w * current / MAX_HP, h * .19f);
        }
        boolean guardBreaker = stage >= 3 && (action == 10 || action == 11 || action == 34 || action == 35 || action == 45 || action == 46 || action == 55 || action == 56);
        int signal = !offer && (ending || action < 36 || (action >= 43 && action <= 46) || (action >= 50 && action <= 58)) && action >= 0 && action < cues.length && (cues[action] != null || guardBreaker) ? action : 0;
        if (resized || signal != lastCue || guardBreaker != lastBreaker) {
            lastCue = signal;
            lastBreaker = guardBreaker;
            cue.visible = cuePlate.visible = signal > 0;
            cueBar.visible = signal > 0 && !ritual;
            if (signal > 0) {
                // Mint denotes openings, red warns of a counter to a committed swing.
                int color = guardBreaker ? 0xFF514F : signal == 15 ? 0x86EFE2
                        : signal == 27 || signal == 28 || signal == 33 || signal == 35 || signal == 53 || signal == 54 || signal == 57 ? 0xFF726B : 0xFFD179;
                cue.hardlight(color);
                cueBar.hardlight(color);
                String text = guardBreaker ? (signal == 45 ? breakerFall : signal == 34 ? dualCrescent : (signal == 10 || signal == 55) ? breakerWind : breakerImpact) : cues[signal];
                caption(cue, text, .338f, ritual ? .730f : .318f, .324f, .050f);
            }
        }
        if (cueBar.visible) place(cueBar, .338f, .368f, .324f * Math.max(0f, Math.min(1f, progress)), .010f);

        int id = dialogue >= 1 && dialogue < lines.length ? dialogue : current == 0 ? -2 : 0;
        if (resized || id != lastLine) {
            lastLine = id;
            boolean choices = offer || (!ritual && ((id >= 1 && id <= 3) || id == 30 || id == 34));
            crown.visible = tribute.visible = id == 1 && hasCrown;
            if (crown.visible) reply(crown, tribute, crownBox, crownLabel);
            left.visible = right.visible = first.visible = second.visible = choices;
            speech.visible = stripe.visible = line.visible = id != 0;
            if (line.visible) {
                float top = offer ? .615f : ritual ? .788f : choices ? Math.max(.526f, leftBox.top - .154f) : .605f;
                float panelHeight = offer ? .125f : ritual ? .088f : choices ? leftBox.top - top - .008f : .107f;
                place(speech, .268f, top, .464f, panelHeight);
                place(stripe, .268f, top, .003f, panelHeight);
                caption(line, lab && id == 1 ? lines[id] + "  " + stepHint : id > 0 ? lines[id] : lab ? returnHint : com.shatteredpixel.shatteredpixeldungeon.Statistics.amuletObtained ? withAmulet : descendHint,
                        .276f, top, .448f, panelHeight);
            }
            if (choices) {
                int pair = id == 34 ? 8 : id == 30 ? 6 : offer ? 4 : id == 1 ? 0 : 2;
                right.hardlight(id == 30 ? (hasCrown ? 0x573813 : 0x29232B) : offer && !canCleanse ? 0x29232B : 0x451F25);
                reply(left, first, leftBox, replies[pair]);
                reply(right, second, rightBox, offer && !canCleanse ? noScroll : replies[pair+1]);
            }
        }
        // Rebuilding RenderedText can turn visibility back on; enforce the
        // cinematic composition after updating strings and glyph metrics.
        title.visible = plate.visible = track.visible = health.visible = !ritual;
        blood.visible = !ritual && current > 0;
    }
}
