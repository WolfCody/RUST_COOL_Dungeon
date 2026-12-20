// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.GamesInProgress;
import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.HeroClass;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.Talent;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.shatteredpixel.shatteredpixeldungeon.items.Item;
import com.shatteredpixel.shatteredpixeldungeon.items.BrokenSeal.WarriorShield;
import com.shatteredpixel.shatteredpixeldungeon.items.armor.ClothArmor;
import com.shatteredpixel.shatteredpixeldungeon.items.armor.LeatherArmor;
import com.shatteredpixel.shatteredpixeldungeon.items.armor.glyphs.Obfuscation;
import com.shatteredpixel.shatteredpixeldungeon.items.armor.glyphs.Potential;
import com.shatteredpixel.shatteredpixeldungeon.windows.WndOptions;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;
import com.watabou.noosa.Game;
import java.lang.reflect.Method;

import static com.shatteredpixel.shatteredpixeldungeon.scenes.FpsCampaignDialogueTest.*;

public final class FpsArmorEquipmentTest {
    private static Method sceneMethod(String name, Class<?>... types) throws Exception {
        return method(RustFpsScene.class, name, types);
    }

    private static void equipTap(RustFpsScene scene, Item item) throws Exception {
        float w = Game.width, h = Game.height;
        var pad = (FpsHudLayout.Controls) sceneMethod("controls").invoke(scene);
        var pack = new FpsHudLayout.PackLayout(w, h, pad);
        field(RustFpsScene.class, "selectedBackpackReference").set(scene, item);
        int px = Math.round(pack.actionX(1) + pack.actionWidth() * .5f);
        int py = Math.round(h - pack.actionY - pack.actionHeight * .5f);
        check((boolean) sceneMethod("handleBackpackTap", int.class, int.class, float.class, float.class)
                .invoke(scene, px, py, w, h), "EQUIP/UNEQUIP touch was not handled");
    }

    private static void packGestures(RustFpsScene fps, Item starter) throws Exception {
        var touch = field(RustFpsScene.class, "touchInput");
        var ctor = touch.getType().getDeclaredConstructor(RustFpsScene.class);
        ctor.setAccessible(true);
        var input = (com.badlogic.gdx.InputProcessor)ctor.newInstance(fps);
        touch.set(fps, input);
        var pack = new FpsHudLayout.PackLayout(960, 540, (FpsHudLayout.Controls)sceneMethod("controls").invoke(fps));
        var selected = field(RustFpsScene.class, "selectedBackpackReference");
        selected.set(fps, starter);
        int y = Math.round(540 - pack.actionY - pack.actionHeight / 2);
        int gear = Math.round(pack.actionX(1) + pack.actionWidth() / 2);
        int drop = Math.round(pack.actionX(2));
        input.touchDown(drop - 2, y, 0, 0);
        input.touchUp(drop + 1, y, 0, 0);
        check(Dungeon.hero.belongings.armor == starter, "gap triggered drop");
        input.touchDown(gear, y, 0, 0);
        input.touchCancelled(gear, y, 0, 0);
        input.touchDown(gear, y, 0, 0);
        input.touchDragged(gear + 35, y, 0);
        input.touchUp(gear, y, 0, 0);
        check(Dungeon.hero.belongings.armor == starter, "cancel or drag triggered unequip");
        input.touchDown(gear, y, 0, 0);
        selected.set(fps, null);
        input.touchUp(gear, y, 0, 0);
        check(Dungeon.hero.belongings.armor == starter, "stale gear tap");
        int row = Math.round(540 - pack.firstRowY);
        input.touchDown(480, row, 0, 0);
        input.touchUp(480, row, 0, 0);
        check(selected.get(fps) != null, "row tap ignored");
        var bag = Dungeon.hero.belongings.backpack;
        int original = bag.items.size();
        for (int i = 0; i < pack.rows + 2; i++) bag.items.add(new LeatherArmor());
        var offset = field(RustFpsScene.class, "backpackScrollOffset");
        int step = (int)Math.ceil(pack.rowHeight);
        input.touchDown(480, row, 0, 0);
        input.touchUp(480, row - step, 0, 0);
        check(offset.getInt(fps) == 1, "release-only swipe lost");
        input.touchDown(480, row, 0, 0);
        input.touchDragged(480, row + step, 0);
        input.touchUp(480, row + step, 0, 0);
        check(offset.getInt(fps) == 0, "reverse swipe failed");
        while (bag.items.size() > original) bag.items.remove(bag.items.size() - 1);
        selected.set(fps, starter);
        input.touchDown(gear, y, 0, 0);
        input.touchDown(drop + 20, y, 1, 0);
        input.touchUp(drop + 20, y, 1, 0);
        check(Dungeon.hero.belongings.armor == starter, "second finger triggered drop");
        input.touchUp(gear + 2, y, 0, 0);
        check(Dungeon.hero.belongings.armor == null, "valid gear tap ignored");
        System.out.println("PASS pack gap, cancel, drag, stale selection, row and multi-touch");
    }

    private static void openPack(RustFpsScene scene) throws Exception {
        sceneMethod("setInventoryOpen", boolean.class).invoke(scene, true);
    }

    private static void choose(WndOptions prompt, int index) throws Exception {
        // WndOptions buttons first call hide(), then onSelect().
        prompt.hide();
        method(prompt.getClass(), "onSelect", int.class).invoke(prompt, index);
    }

    private static void resume(RustFpsScene scene) throws Exception {
        var update = sceneMethod("updateCampaignDialogue");
        update.invoke(scene);
        update.invoke(scene);
        check(Game.scene() == scene && !Game.switchingScene() && !RustFpsScene.isCampaignDialogueOpen(),
                "armor choice must return to the same 3D scene");
    }

    public static void main(String[] args) throws Exception {
        boot(args[0]);
        SPDSettings.wolfLive(true);
        GamesInProgress.selectedClass = HeroClass.WARRIOR;
        initFloor(1, 65L);
        var hero = Dungeon.hero;
        var starter = hero.belongings.armor;
        check(starter != null && starter.checkSeal() != null, "Warrior must start with sealed armor");
        FpsLevelSnapshot floor = FpsLevelSnapshot.captureCurrentFloor();
        try (var bridge = new RustFpsBridge(floor)) {
            var fps = attachFps(floor, bridge);
            hero.sprite = null;
            check(Dungeon.hero.sprite == null, "FPS fixture has a classic sprite");
            var pack = hero.belongings.backpack;
            var seal = starter.checkSeal();
            hero.ready = true;
            float time = hero.cooldown();
            Dungeon.quickslot.setSlot(3, starter);
            openPack(fps);
            bridge.step(0f, 0, 0, 0, 0, 0, false, false, false, false, false, 5, 1, floor.captureCurrentEnemyAttackRollMultipliers());
            packGestures(fps, starter);
            check(hero.belongings.armor == null && pack.contains(starter),
                    "unequipped starter armor did not return to the backpack");
            check(Dungeon.quickslot.getSlot(starter) == 3 && hero.ready && hero.cooldown() == time,
                    "removal changed quickslots or advanced the legacy turn");

            equipTap(fps, starter);
            var shield = hero.buff(WarriorShield.class);
            var shieldArmor = field(WarriorShield.class, "armor");
            check(hero.belongings.armor == starter && !pack.contains(starter)
                    && shield != null && shieldArmor.get(shield) == starter, "starter did not equip and restore shield");
            starter.cursed = true;
            equipTap(fps, starter);
            check(hero.belongings.armor == starter && !pack.contains(starter), "curse did not block removal");

            var leather = new LeatherArmor();
            check(leather.collect(pack), "cannot carry test armor");
            equipTap(fps, leather);
            check(hero.belongings.armor == starter && pack.contains(leather)
                    && !RustFpsScene.isCampaignDialogueOpen(), "cursed swap lost an item or left dialog lock");
            starter.cursed = false;
            equipTap(fps, leather);
            check(RustFpsScene.isCampaignDialogueOpen() && hero.belongings.armor == leather
                    && pack.contains(starter) && !pack.contains(leather), "swap did not open in-place seal choice");
            var prompt = window(fps, WndOptions.class);
            choose(prompt, 1);
            resume(fps);
            check(starter.checkSeal() == seal && leather.checkSeal() == null
                    && shieldArmor.get(shield) == null, "declined seal moved anyway");

            openPack(fps);
            equipTap(fps, starter);
            check(hero.belongings.armor == starter && shieldArmor.get(shield) == starter, "sealed armor re-equip");
            var sigil = new Potential();
            starter.inscribe(sigil);
            seal.setGlyph(sigil);
            for (var tier : hero.talents) {
                if (tier.containsKey(Talent.RUNIC_TRANSFERENCE)) tier.put(Talent.RUNIC_TRANSFERENCE, 2);
            }
            check(seal.canTransferGlyph(), "Warrior glyph transfer fixture");
            leather.inscribe(new Obfuscation());
            equipTap(fps, leather);
            choose(window(fps, WndOptions.class), 0);
            check(RustFpsScene.isCampaignDialogueOpen(), "nested glyph choice resumed gameplay");
            choose(window(fps, WndOptions.class), 1);
            resume(fps);
            check(starter.checkSeal() == null && leather.checkSeal() == seal && leather.glyph == sigil
                    && shieldArmor.get(shield) == leather, "seal or glyph did not follow the chosen armor");
            check(hero.ready && hero.cooldown() == time, "equipment/choices advanced the legacy turn");

            while (pack.items.size() < pack.capacity()) pack.items.add(new ClothArmor());
            Dungeon.quickslot.setSlot(4, leather);
            openPack(fps);
            equipTap(fps, leather);
            check(hero.belongings.armor == null && !pack.contains(leather) && shieldArmor.get(shield) == null
                    && Dungeon.quickslot.getSlot(leather) < 0, "full pack left worn armor or a stale shortcut");
            check(Dungeon.level.heaps.get(hero.pos).items.contains(leather),
                    "full pack should drop the removed armor once");
        }
        System.out.println("PASS 3D armor: real backpack tap, remove/replace, curse, full pack, nested Warrior seal choice, no turn");
    }
}
