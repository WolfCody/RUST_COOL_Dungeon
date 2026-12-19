package com.shatteredpixel.shatteredpixeldungeon.items.weapon;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.Hero;
import com.shatteredpixel.shatteredpixeldungeon.items.RedMoonInventory;
import com.shatteredpixel.shatteredpixeldungeon.items.rings.RingOfSharpshooting;
import com.shatteredpixel.shatteredpixeldungeon.messages.Messages;
import com.shatteredpixel.shatteredpixeldungeon.sprites.ItemSpriteSheet;

/**
 * WF516 Dzek. Keep the historical class name and sprite index for existing saves.
 *
 * It intentionally reuses the game's target-selection and projectile pipeline:
 * each use consumes a turn, fires one accurate ranged shot, and does not consume
 * a physical arrow stack. The real-time FPS mode has its own magazine/reload model.
 */
public class AK102 extends SpiritBow {

    {
        image = ItemSpriteSheet.AK102;
        unique = true;
        bones = false;
        defaultAction = AC_SHOOT;
        usesTargeting = true;
    }

    @Override
    public void execute(Hero hero, String action) {
        if (hero == Dungeon.hero && RedMoonInventory.blocked(this)) return;
        super.execute(hero, action);
    }

    @Override
    public int min(int lvl) {
        return Math.max(1, 3 + Dungeon.hero.lvl / 6
                + RingOfSharpshooting.levelDamageBonus(Dungeon.hero));
    }

    @Override
    public int max(int lvl) {
        return Math.max(min(lvl) + 2, 8 + Dungeon.hero.lvl / 2
                + RingOfSharpshooting.levelDamageBonus(Dungeon.hero));
    }

    @Override
    public int STRReq(int lvl) {
        return 10;
    }

    @Override
    public String info() {
        String info = super.info();
        String oldStats = Messages.get(SpiritBow.class, "stats",
                Math.round(augment.damageFactor(min())),
                Math.round(augment.damageFactor(max())),
                STRReq());
        String rifleStats = Messages.get(AK102.class, "stats",
                Math.round(augment.damageFactor(min())),
                Math.round(augment.damageFactor(max())),
                STRReq());
        return info.replace(oldStats, rifleStats);
    }
}
