package com.shatteredpixel.shatteredpixeldungeon.actors.hero.abilities.wolfoperator;

import com.shatteredpixel.shatteredpixeldungeon.actors.Actor;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Bless;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Buff;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.Hero;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.Talent;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.abilities.ArmorAbility;
import com.shatteredpixel.shatteredpixeldungeon.items.armor.ClassArmor;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Invisibility;
import com.shatteredpixel.shatteredpixeldungeon.ui.HeroIcon;

public class CombatFocus extends ArmorAbility {

    {
        baseChargeUse = 40;
    }

    @Override
    protected void activate(ClassArmor armor, Hero hero, Integer target) {
        Buff.prolong(hero, Bless.class, 6f);
        hero.sprite.operate(hero.pos);
        armor.charge -= chargeUse(hero);
        armor.updateQuickslot();
        Invisibility.dispel();
        hero.spendAndNext(Actor.TICK);
    }

    @Override
    public int icon() {
        return HeroIcon.BLESS;
    }

    @Override
    public Talent[] talents() {
        return new Talent[]{Talent.SHRUG_IT_OFF, Talent.SUSTAINED_RETRIBUTION, Talent.HEROIC_ENERGY};
    }
}
