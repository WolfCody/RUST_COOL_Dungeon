// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.actors.hero.Hero;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.HeroClass;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.Talent;
import com.watabou.utils.Random;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Collections;
import java.util.stream.Collectors;

/** Campaign-owned talent choices and save mutation, independent of 2D UI and turns. */
final class FpsMetamorphosis {
    private FpsMetamorphosis() {}

    static final class Choice {
        private final HeroClass heroClass;
        final int tier;
        final Talent from;
        final Talent to;
        final int points;

        private Choice(HeroClass heroClass, int tier, Talent from, Talent to, int points) {
            this.heroClass = heroClass;
            this.tier = tier;
            this.from = from;
            this.to = to;
            this.points = points;
        }

        boolean current(Hero hero) {
            if (hero == null || !hero.isAlive() || hero.heroClass != heroClass
                    || tier >= hero.talents.size()) return false;
            var row = hero.talents.get(tier);
            return row.getOrDefault(from, -1) == points && !row.containsKey(to);
        }

        boolean apply(Hero hero) {
            if (!current(hero)) return false;
            var row = hero.talents.get(tier);
            var updated = new LinkedHashMap<Talent, Integer>();
            for (var entry : row.entrySet()) {
                updated.put(entry.getKey() == from ? to : entry.getKey(), entry.getValue());
            }
            // Saves store original -> current (not a chain). A -> B -> A cancels.
            Talent original = from;
            for (var entry : hero.metamorphedTalents.entrySet()) {
                if (entry.getValue() == from) {
                    original = entry.getKey();
                    break;
                }
            }
            if (original == to) hero.metamorphedTalents.remove(original);
            else hero.metamorphedTalents.put(original, to);
            hero.talents.set(tier, updated);
            if (points > 0) Talent.onTalentUpgradedForFps(hero, to);
            return true;
        }
    }

    static List<Talent> sources(Hero hero, int tier) {
        if (tier < 0 || tier >= Talent.MAX_TALENT_TIERS || tier >= hero.talents.size()) {
            return Collections.emptyList();
        }
        var classTalents = new ArrayList<LinkedHashMap<Talent, Integer>>();
        Talent.initClassTalents(hero.heroClass, classTalents, hero.metamorphedTalents);
        return classTalents.get(tier).keySet().stream().filter(hero.talents.get(tier)::containsKey).collect(Collectors.toList());
    }

    private static List<List<Talent>> candidates(Hero hero, int tier, Talent from) {
        var options = new ArrayList<List<Talent>>();
        for (HeroClass cls : HeroClass.values()) {
            var classTalents = new ArrayList<LinkedHashMap<Talent, Integer>>();
            Talent.initClassTalents(cls, classTalents);
            var row = classTalents.get(tier);
            if (row.containsKey(from)) continue;
            var unowned = row.keySet().stream().filter(t -> !hero.talents.get(tier).containsKey(t)).collect(Collectors.toList());
            if (!unowned.isEmpty()) options.add(unowned);
        }
        return options;
    }

    static List<Choice> choices(Hero hero, int tier, Talent from) {
        if (!sources(hero, tier).contains(from)) return Collections.emptyList();
        var choices = new LinkedHashMap<Talent, Choice>();
        for (var group : candidates(hero, tier, from)) {
            Talent to = Random.element(group);
            choices.putIfAbsent(to, new Choice(hero.heroClass, tier, from, to, hero.talents.get(tier).get(from)));
        }
        return new ArrayList<>(choices.values());
    }
}
