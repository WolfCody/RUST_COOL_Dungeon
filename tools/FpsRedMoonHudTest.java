// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.messages.Languages;
import com.shatteredpixel.shatteredpixeldungeon.messages.Messages;
import com.shatteredpixel.shatteredpixeldungeon.ui.RenderedTextBlock;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustLibrary;
import com.watabou.noosa.Camera;
import com.watabou.noosa.ColorBlock;
import com.watabou.noosa.RenderedText;

import static com.shatteredpixel.shatteredpixeldungeon.scenes.FpsCampaignDialogueTest.*;

/** Exercise the live Noosa labels, both HUD layouts and the native firearm control packet. */
public final class FpsRedMoonHudTest {
    private static void localized(RenderedTextBlock label, Languages language) {
        String text = label.text();
        check(label.visible && text != null && !text.isBlank() && !text.equals(Messages.NO_TEXT_FOUND),
                "missing encounter text");
        check(text.codePoints().anyMatch(c -> c >= 'А' && c <= 'я') == (language == Languages.RUSSIAN),
                "unexpected locale fallback for " + text);
    }

    private static void exercise(int w, boolean lab, boolean blade, Languages language) throws Exception {
        Camera.main = new Camera(0, 0, w, 180, 3f);
        FpsHudLayout.Controls controls = blade ? FpsHudLayout.onFoot(true)
                : FpsHudLayout.nativeOnFoot(false, RustFpsBridge.clawLayout(w*3, 540, 12, 0, 0, 12, 1f, 1f));
        check(blade || controls.readouts != null, "adaptive layout missing");
        // Shared field controls must fit the same phone widths as the encounter.
        var pack = new FpsHudLayout.PackLayout(w*3, 540, controls);
        var label = PixelScene.renderTextBlock("", 5);
        label.align(RenderedTextBlock.CENTER_ALIGN);
        var fit = method(RustFpsScene.class, "fitHudLabel", RenderedTextBlock.class,
                String.class, FpsHudLayout.Rect.class, int.class, int.class);
        String[] actions = {"use", "gear", "drop", "slot", "close", "open", "back", "remove"};
        for (int i = 0; i < actions.length; i++) {
            var box = pack.actionBounds(i == 7 ? 1 : Math.min(i, 4), w*3, 540);
            fit.invoke(null, label, Messages.get(RustFpsScene.class, "pack_" + actions[i]), box, w, 180);
            localized(label, language);
            check(label.width() <= box.w(w) + 1 && label.height() <= box.h(180) + 1, "pack caption overflow");
        }
        label.destroy();
        RedMoonHud hud = new RedMoonHud();
        RenderedTextBlock title = (RenderedTextBlock)field(RedMoonHud.class, "title").get(hud);
        RenderedTextBlock line = (RenderedTextBlock)field(RedMoonHud.class, "line").get(hud);
        RenderedTextBlock cue = (RenderedTextBlock)field(RedMoonHud.class, "cue").get(hud);
        RenderedText health = (RenderedText)field(RedMoonHud.class, "health").get(hud);
        ColorBlock blood = (ColorBlock)field(RedMoonHud.class, "blood").get(hud);
        ColorBlock track = (ColorBlock)field(RedMoonHud.class, "track").get(hud);
        for (int id = 1; id <= 22 || id == 34; id = id == 22 ? 34 : id+1) {
            int action = id >= 10 && id <= 12 ? id + 10 : 1;
            hud.present(100_000, 1, action, .8f, id, lab, controls, true);
            localized(line, language);
            check(line.top() >= 180 * .52f, "dialogue covered crosshair");
            if (action >= 20) {
                check(!health.visible && !track.visible && !title.visible, "health leaked into ritual");
                check(line.top() >= 180 * .76f && line.bottom() <= 180 * .89f, "subtitle outside safe band");
            } else {
                localized(title, language);
                check(health.visible && health.text().equals("100000"), "HP display truncated or hidden");
            }
            for (int j = 1; j <= 2; j++) {
                FpsHudLayout.Rect box = (FpsHudLayout.Rect)field(RedMoonHud.class,
                        j == 1 ? "leftBox" : "rightBox").get(hud);
                float x = (box.left + box.width*.5f)*w, y = (box.top + box.height*.5f)*180;
                check(hud.choiceAt(x, y, w, 180) == (id <= 3 || id == 34 ? j : 0), "choice routing");
                check(!controls.exit.contains(x, y, w, 180) && !controls.jump.contains(x, y, w, 180),
                        "choice blocked another control");
                if (id <= 3 || id == 34) localized((RenderedTextBlock)field(RedMoonHud.class,
                        j == 1 ? "first" : "second").get(hud), language);
            }
            check(hud.choiceAt(w * .5f, 90, w, 180) == 0, "reticle accepted a reply");
        }
        for (int id = 20; id <= 35; id++) {
            hud.present(50_000, 2, id, .25f, 0, lab, controls, true);
            localized(cue, language);
            check(!line.visible, "stale subtitle");
            if (id > 22 && id != 31) {
                check(blood.visible && Math.abs(blood.width() * 2 - track.width()) < .01f, "HP scale");
                check(cue.bottom() < .4f * 180, "combat cue covered center");
            }
        }
        // The same crescent gains a distinctly localized guard-break warning
        // in phases III/IV, never in phase II. Check the cache on a phase change.
        hud.present(50_000, 2, 34, .25f, 0, lab, controls, true);
        check(!(boolean)field(RedMoonHud.class, "lastBreaker").get(hud), "phase II unexpectedly breaks guard");
        for (int phase : new int[]{3,4}) {
            for (int id : new int[]{10,11,34,35,45,46,55,56}) {
                hud.present(phase == 3 ? 25_000 : 10_000, phase, id, .25f, 0, lab, controls, true);
                check((boolean)field(RedMoonHud.class, "lastBreaker").get(hud) && cue.visible,
                        "phase III/IV breaker warning missing");
                localized(cue, language);
                check(cue.bottom() < .4f * 180, "guard breaker warning covered center");
            }
        }
        hud.present(0, 3, 17, 1f, 0, lab, controls, true);
        localized(line, language);
        check(!blood.visible && !cue.visible, "stale warning after victory");
        for (boolean available : new boolean[]{false, true}) {
            hud.present(0, 3, 37, .5f, 23, lab, controls, available);
            check(hud.choiceAt(w*.38f, 180*.82f, w, 180)==0, "premature ending choice");
            hud.present(0, 3, 37, 1f, 23, lab, controls, available);
            localized(line, language);
            check(!health.visible && line.bottom()<180*.765f, "ending overlap");
            check(hud.choiceAt(w*.38f, 180*.82f, w, 180)==1, "accept gift unavailable");
            check(hud.choiceAt(w*.62f, 180*.82f, w, 180)==(available ? 2:0), "scroll gate");
            localized((RenderedTextBlock)field(RedMoonHud.class, "second").get(hud), language);
        }
        for (boolean crown : new boolean[]{false,true}) {
            hud.present(100000,1,1,0,1,lab,controls,false,crown);
            check(hud.choiceAt(w*.5f,180*.45f,w,180)==(crown?3:0),"crown gate");
            if (crown) localized((RenderedTextBlock)field(RedMoonHud.class,"tribute").get(hud),language);
        }
        for (int id = 43; id<=49; id++) {
            hud.present(id>=47?0:20000,3,id,.4f,id>=47?id-16:0,lab,controls,false,false);
            localized(cue,language);
            if (id>=47) localized(line,language);
            check(health.visible==(id<47),"mercy letterbox");
        }
        for (int id : new int[]{31,57,58}) {
            hud.present(id==58?15000:24000,id==31?2:id==57?3:4,id,.4f,id==31?5:id==57?6:35,lab,controls,false,false);
            localized(cue,language);
            localized(line,language);
            check(!health.visible && !track.visible && cue.visible && line.visible,"phase letterbox");
        }
        for (int id : new int[]{50,51,52,53,54,55,56}) {
            hud.present(24000,3,id,.4f,0,lab,controls,false,false);
            localized(cue,language);
            check(health.visible && cue.visible,"Attack must preserve combat HUD");
        }
        hud.destroy();
    }

    public static void main(String[] args) throws Exception {
        boot(args[0]);
        RustLibrary.ensureLoaded();
        PixelScene.defaultZoom = 3;
        for (Languages language : new Languages[]{Languages.RUSSIAN, Languages.ENGLISH}) {
            Messages.setup(language);
            for (int w : new int[]{240, 320, 400}) {
                exercise(w, true, true, language);
                exercise(w, false, true, language);
                exercise(w, false, false, language);
            }
        }
        System.out.println("PASS Red Moon EN/RU dialogue, cinematic bands, HP, warnings and touch routing");
    }
}
