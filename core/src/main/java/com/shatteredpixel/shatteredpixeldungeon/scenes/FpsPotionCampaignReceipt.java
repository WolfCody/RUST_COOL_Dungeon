package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.Badges;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.Hero;
import com.shatteredpixel.shatteredpixeldungeon.actors.blobs.Blob;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.BlobImmunity;
import com.shatteredpixel.shatteredpixeldungeon.levels.Level;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.PotionOfExperience;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.elixirs.ElixirOfMight;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;

/** Apply the durable progression result, without invoking legacy potion UI. */
final class FpsPotionCampaignReceipt {
    private FpsPotionCampaignReceipt() {}

    static void clearBlobs(Level level, int[] cells, int count) {
        if (level == null || count <= 0) return;
        for (Class<?> type : new BlobImmunity().immunities()) {
            Blob blob = level.blobs.get(type);
            if (blob == null || blob.volume <= 0) continue;
            for (int i = 0; i < count; i++) blob.clear(cells[i]);
        }
    }

    static boolean applyMight(Hero hero, RustFpsBridge bridge) {
        if (hero == null || !hero.isAlive() || bridge.state()[RustFpsBridge.PLAYER_HP] < 1f) return false;
        // Use the current Rust HP, not the possibly stale HP from the last campaign sync.
        hero.HP = Math.min(hero.HT, (int)bridge.state()[RustFpsBridge.PLAYER_HP]);
        ElixirOfMight.applyProgression(hero);
        bridge.syncPotionVitals(hero.HP, hero.HT);
        return true;
    }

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
