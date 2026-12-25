package com.shatteredpixel.shatteredpixeldungeon.utils;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.ShatteredPixelDungeon;
import com.shatteredpixel.shatteredpixeldungeon.Statistics;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.AscensionChallenge;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.Hero;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.npcs.Ghost;
import com.shatteredpixel.shatteredpixeldungeon.items.Amulet;
import com.shatteredpixel.shatteredpixeldungeon.items.Generator;
import com.shatteredpixel.shatteredpixeldungeon.items.Heap;
import com.shatteredpixel.shatteredpixeldungeon.items.Item;
import com.shatteredpixel.shatteredpixeldungeon.items.artifacts.DriedRose;
import com.shatteredpixel.shatteredpixeldungeon.levels.SewerLevel;
import com.shatteredpixel.shatteredpixeldungeon.levels.SurfaceTownLevel;
import com.shatteredpixel.shatteredpixeldungeon.levels.features.LevelTransition;
import com.watabou.noosa.Game;

import java.io.IOException;

/** Campaign adapter for the Rust-owned optional rose route. */
public final class RoseQuest {
    private RoseQuest() {}

    private static boolean currentHero(Hero hero) {
        return hero != null && Dungeon.hero == hero && hero.isAlive();
    }

    private static DriedRose restoredRose(Hero hero) {
        if (!currentHero(hero)) return null;
        DriedRose rose = hero.belongings.getItem(DriedRose.class);
        return rose != null && RustRoseQuest.isRestoredRose(rose.level(), rose.cursed) ? rose : null;
    }

    public static DriedRose findTransferableRose(Hero hero) {
        return restoredRose(hero);
    }

    private static boolean atOriginalSurfaceGate(Hero hero, LevelTransition transition) {
        return currentHero(hero) && Dungeon.level instanceof SewerLevel && !Dungeon.level.locked
                && Dungeon.depth == 1 && Dungeon.branch == 0 && transition != null
                && transition.type == LevelTransition.Type.SURFACE && transition.destDepth == 0
                && transition.destBranch == 0 && Dungeon.level.getTransition(hero.pos) == transition;
    }

    private static boolean completedOriginalAscent(Hero hero) {
        // Yog's original death callback records the final boss score in the run save.
        // The original ascent buff plus the highest floor reached are separate checks.
        return Statistics.bossScores != null && Statistics.bossScores.length > 4
                && Statistics.bossScores[4] > 0 && Statistics.amuletObtained
                && hero.belongings.getItem(Amulet.class) != null
                && hero.buff(AscensionChallenge.class) != null && Statistics.highestAscent == 1;
    }

    /** Returns a valid saved route for this gate, or NOT_STARTED for ordinary victory. */
    public static int surfaceArrivalPhase(Hero hero, LevelTransition transition) {
        if (!atOriginalSurfaceGate(hero, transition) || !completedOriginalAscent(hero)
                || !Ghost.Quest.completed()) return RustRoseQuest.NOT_STARTED;
        int phase = hero.roseQuestPhase();
        // The original ascent saves the source floor before loading town. A
        // pending route must still work from that save, including if the hero
        // later walks back from town after declining or offering the rose.
        if (phase == RustRoseQuest.ASCENDED_WITH_ROSE || phase == RustRoseQuest.REUNITED) return phase;
        return RustRoseQuest.onSurfaceArrival(phase, true, true, restoredRose(hero) != null);
    }

    /** Side-effect-free preview used by the FPS transition adapter. */
    public static boolean shouldVisitWidow(Hero hero, LevelTransition transition) {
        return surfaceArrivalPhase(hero, transition) != RustRoseQuest.NOT_STARTED;
    }

    public static boolean inReturnTown(Hero hero) {
        return currentHero(hero) && Dungeon.depth == 0 && Dungeon.branch == 0
                && Dungeon.level instanceof SurfaceTownLevel
                && (hero.roseQuestPhase() == RustRoseQuest.ASCENDED_WITH_ROSE || isReunited(hero));
    }

    /** A hint can be shown to the actual rose owner before the final gate.
     * It never opens the ending or advances the saved phase. */
    public static boolean canDiscuss(Hero hero) {
        return currentHero(hero) && (inReturnTown(hero)
                || hero.belongings.getItem(DriedRose.class) != null);
    }

    /** Only the existing campaign conditions can unlock the reunion. */
    public static String discussionHint(Hero hero) {
        if (isReunited(hero)) return "reunion_short";
        DriedRose rose = currentHero(hero) ? hero.belongings.getItem(DriedRose.class) : null;
        if (rose == null) return "rose_missing";
        if (rose.cursed) return "rose_cursed";
        if (!RustRoseQuest.isRestoredRose(rose.level(), false)) return "rose_petals";
        if (!Ghost.Quest.completed()) return "rose_ghost";
        if (!inReturnTown(hero) || hero.belongings.getItem(Amulet.class) == null) return "rose_ascent";
        return "story_prompt";
    }

    public static boolean isReunited(Hero hero) {
        return hero != null && hero.roseQuestPhase() == RustRoseQuest.REUNITED;
    }

    public static boolean canReunite(Hero hero) {
        return inReturnTown(hero) && hero.roseQuestPhase() == RustRoseQuest.ASCENDED_WITH_ROSE
                && hero.belongings.getItem(Amulet.class) != null
                && RustRoseQuest.canReunite(hero.roseQuestPhase(), true, true,
                        findTransferableRose(hero) != null);
    }

    /** Called only after the actual widow's dialog confirms this explicit offer. */
    public static boolean reunite(Hero hero) {
        if (!canReunite(hero)) return false;
        DriedRose rose = findTransferableRose(hero);
        if (rose == null) return false;
        int next = RustRoseQuest.reunite(hero.roseQuestPhase(), true, true, true);
        if (next != RustRoseQuest.REUNITED || !rose.handOverToWidow(hero)) return false;
        hero.roseQuestPhase(next);
        try {
            Dungeon.saveAll();
        } catch (IOException e) {
            ShatteredPixelDungeon.reportException(e);
        }
        return true;
    }

    public static boolean canFinishRun(Hero hero) {
        return inReturnTown(hero) && !Game.switchingScene() && hero.belongings.getItem(Amulet.class) != null;
    }

    public static boolean finishRun(Hero hero) {
        if (!canFinishRun(hero)) return false;
        SewerLevel.finishSurfaceVictory();
        return true;
    }

    public static boolean canAskGhost(Ghost ghost, Hero hero) {
        return currentHero(hero) && Dungeon.level instanceof SewerLevel
                && Dungeon.branch == 0 && Dungeon.depth >= 2 && Dungeon.depth <= 4
                && ghost != null && ghost.isAlive() && Dungeon.level.mobs.contains(ghost)
                && ghost.canInteract(hero) && Ghost.Quest.processed() && !Ghost.Quest.completed();
    }

    private static boolean knownRose(Hero hero) {
        // The run's original artifact deck guards previously generated items
        // on other floors; also cover live inventory and world objects directly.
        for (Item item : hero.belongings) {
            if (item instanceof DriedRose) return true;
        }
        for (Heap heap : Dungeon.level.heaps.valueList()) {
            for (Item item : heap.items) {
                if (item instanceof DriedRose) return true;
            }
        }
        if (Dungeon.droppedItems != null) {
            for (Iterable<Item> items : Dungeon.droppedItems.valueList()) {
                for (Item item : items) {
                    if (item instanceof DriedRose) return true;
                }
            }
        }
        return false;
    }

    /** Optional request, separate from the original weapon/armor reward. */
    public static boolean requestRoseFromGhost(Ghost ghost, Hero hero) {
        if (!canAskGhost(ghost, hero) || knownRose(hero) || !Generator.removeArtifact(DriedRose.class)) {
            return false;
        }
        // Supply the existing artifact at +0, identified and uncursed. The
        // unchanged campaign petal generator now has a reliable starting point.
        DriedRose rose = new DriedRose();
        rose.identify();
        if (!rose.collect(hero.belongings.backpack)) Dungeon.level.drop(rose, hero.pos);
        return true;
    }
}
