// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.shatteredpixel.shatteredpixeldungeon.items.Item;
import com.shatteredpixel.shatteredpixeldungeon.items.armor.LeatherArmor;
import com.shatteredpixel.shatteredpixeldungeon.items.scrolls.exotic.ScrollOfEnchantment;
import com.shatteredpixel.shatteredpixeldungeon.items.weapon.melee.Dagger;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;
import com.shatteredpixel.shatteredpixeldungeon.windows.WndBag;
import com.shatteredpixel.shatteredpixeldungeon.windows.WndOptions;
import com.watabou.noosa.Game;
import static com.shatteredpixel.shatteredpixeldungeon.scenes.FpsCampaignDialogueTest.*;

public final class FpsEnchantmentScrollTest {
    private static WndOptions offer(RustFpsScene fps, ScrollOfEnchantment scroll, Item target) throws Exception {
        method(RustFpsScene.class, "useTacticalItem", Item.class).invoke(fps, scroll);
        var bag = members(fps).stream().filter(WndBag.class::isInstance)
                .map(WndBag.class::cast).findFirst().orElseThrow();
        var selector = bag.getSelector();
        check(selector.itemSelectable(target) && !selector.itemSelectable(scroll), "wrong gear eligibility");
        bag.hide();
        selector.onSelect(target);
        return members(fps).stream().filter(WndOptions.class::isInstance)
                .map(WndOptions.class::cast).findFirst().orElseThrow();
    }

    private static void select(RustFpsScene fps, WndOptions window, int option) throws Exception {
        window.hide();
        method(WndOptions.class, "onSelect", int.class).invoke(window, option);
        method(RustFpsScene.class, "updateCampaignDialogue").invoke(fps);
        method(RustFpsScene.class, "updateCampaignDialogue").invoke(fps);
    }

    public static void main(String[] args) throws Exception {
        boot(args[0]);
        initFloor(2, 641);
        SPDSettings.wolfLive(true);
        var hero = Dungeon.hero;
        var pack = hero.belongings.backpack;
        var scroll = new ScrollOfEnchantment();
        scroll.quantity(3);
        var weapon = new Dagger();
        var armor = new LeatherArmor();
        check(scroll.collect(pack) && weapon.collect(pack) && armor.collect(pack), "gear fixture incomplete");
        var floor = FpsLevelSnapshot.captureCurrentFloor();
        try (var bridge = new RustFpsBridge(floor)) {
            var fps = attachFps(floor, bridge);
            field(RustFpsScene.class, "live").setBoolean(fps, true);
            GameScene.endActorThread();
            var finish = method(RustFpsScene.class, "finishTacticalScroll");
            var token = field(RustFpsScene.class, "tacticalScrollToken");
            select(fps, offer(fps, scroll, weapon), 3);
            check(token.getLong(fps) == 0 && scroll.quantity() == 3 && !scroll.isKnown()
                    && weapon.enchantment == null, "canceled choice changed the item or source");
            select(fps, offer(fps, scroll, weapon), 0);
            check(token.getLong(fps) > 0 && weapon.enchantment == null && scroll.quantity() == 3,
                    "inscribed before the reading animation");
            for (int i = 0; i < 8; i++) {
                step(bridge, floor);
                finish.invoke(fps);
            }
            check(weapon.enchantment == null && scroll.quantity() == 3, "inscribed before cast marker");
            for (int i = 0; i < 7; i++) {
                step(bridge, floor);
                finish.invoke(fps);
            }
            check(weapon.enchantment != null && scroll.quantity() == 2 && scroll.isKnown(),
                    "weapon choice did not commit");
            for (int i = 0; i < 18; i++) step(bridge, floor);
            select(fps, offer(fps, scroll, armor), 1);
            check(token.getLong(fps) > 0 && armor.glyph == null, "armor choice did not start");
            armor.detachAll(pack);
            for (int i = 0; i < 15; i++) step(bridge, floor);
            finish.invoke(fps);
            check(armor.glyph == null && scroll.quantity() == 2, "stale target applied or spent scroll");
            check(armor.collect(pack), "could not return armor to pack");
            for (int i = 0; i < 18; i++) step(bridge, floor);
            select(fps, offer(fps, scroll, armor), 1);
            check(token.getLong(fps) > 0, "valid armor did not reserve after stale target");
            for (int i = 0; i < 15; i++) {
                step(bridge, floor);
                finish.invoke(fps);
            }
            check(armor.glyph != null && scroll.quantity() == 1, "valid armor choice did not commit");
            check(Game.scene() == fps && !Game.switchingScene(), "enchantment opened the classic world");
        }
        System.out.println("PASS Enchantment scroll: original picker, cancel, timed commit, stale armor target and 3D scene");
    }

    private static void step(RustFpsBridge bridge, FpsLevelSnapshot floor) {
        bridge.step(0.05f, 0, 0, 0, 0, 0, false, false, false, false, false, 0, 1f,
                floor.captureCurrentEnemyAttackRollMultipliers());
    }
}
