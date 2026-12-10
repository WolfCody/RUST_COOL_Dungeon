package com.shatteredpixel.shatteredpixeldungeon.actors.hero.abilities.wolfoperator;

import com.shatteredpixel.shatteredpixeldungeon.actors.Actor;
import com.shatteredpixel.shatteredpixeldungeon.sprites.CharSprite;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.Hero;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.Talent;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.abilities.ArmorAbility;
import com.shatteredpixel.shatteredpixeldungeon.items.armor.ClassArmor;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Invisibility;
import com.shatteredpixel.shatteredpixeldungeon.ui.HeroIcon;
import com.shatteredpixel.shatteredpixeldungeon.utils.GLog;
import com.shatteredpixel.shatteredpixeldungeon.messages.Messages;

public class FieldDressing extends ArmorAbility {

    {
        baseChargeUse = 60;
    }

    @Override
    protected void activate(ClassArmor armor, Hero hero, Integer target) {
        if (hero.HP >= hero.HT) {
            GLog.w(Messages.get(this, "full_hp"));
            return;
        }

        int healed = Math.min(hero.HT - hero.HP, Math.max(1, hero.HT / 3));
        hero.HP += healed;
        hero.sprite.operate(hero.pos);
        hero.sprite.showStatus(CharSprite.POSITIVE, "+" + healed);
        armor.charge -= chargeUse(hero);
        armor.updateQuickslot();
        Invisibility.dispel();
        hero.spendAndNext(Actor.TICK);
    }

    @Override
    public int icon() {
        return HeroIcon.LAY_ON_HANDS;
    }

    @Override
    public Talent[] talents() {
        return new Talent[]{Talent.SHRUG_IT_OFF, Talent.STRONGMAN, Talent.HEROIC_ENERGY};
    }
}
