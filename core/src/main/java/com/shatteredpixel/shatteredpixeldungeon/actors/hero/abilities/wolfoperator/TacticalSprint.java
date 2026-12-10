package com.shatteredpixel.shatteredpixeldungeon.actors.hero.abilities.wolfoperator;

import com.shatteredpixel.shatteredpixeldungeon.actors.Actor;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Buff;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Haste;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.Hero;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.Talent;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.abilities.ArmorAbility;
import com.shatteredpixel.shatteredpixeldungeon.items.armor.ClassArmor;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Invisibility;
import com.shatteredpixel.shatteredpixeldungeon.ui.HeroIcon;

public class TacticalSprint extends ArmorAbility {

    {
        baseChargeUse = 45;
    }

    @Override
    protected void activate(ClassArmor armor, Hero hero, Integer target) {
        Buff.prolong(hero, Haste.class, 5f);
        hero.sprite.operate(hero.pos);
        armor.charge -= chargeUse(hero);
        armor.updateQuickslot();
        Invisibility.dispel();
        hero.spendAndNext(Actor.TICK);
    }

    @Override
    public int icon() {
        return HeroIcon.HEROIC_LEAP;
    }

    @Override
    public Talent[] talents() {
        return new Talent[]{Talent.STRONGMAN, Talent.SHRUG_IT_OFF, Talent.HEROIC_ENERGY};
    }
}
