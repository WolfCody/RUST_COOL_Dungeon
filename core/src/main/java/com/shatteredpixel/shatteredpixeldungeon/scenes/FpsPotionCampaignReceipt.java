package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.Badges;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.Hero;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.PotionOfExperience;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;

/** Apply the durable progression result, without invoking legacy potion UI. */
final class FpsPotionCampaignReceipt {
    private FpsPotionCampaignReceipt() {}

    static void apply(int receiptIdentity, Hero hero, RustFpsBridge bridge) {
        if (hero == null || !hero.isAlive()) return;
        if (receiptIdentity == 1) {
            hero.STR++;
            Badges.validateStrengthAttained();
            Badges.validateDuelistUnlock();
        } else if (receiptIdentity == 12) {
            hero.HP = Math.min(hero.HT, Math.max(1, (int)bridge.state()[RustFpsBridge.PLAYER_HP]));
            hero.earnExp(hero.maxExp(), PotionOfExperience.class);
            bridge.syncPotionVitals(hero.HP, hero.HT);
        }
    }
}
