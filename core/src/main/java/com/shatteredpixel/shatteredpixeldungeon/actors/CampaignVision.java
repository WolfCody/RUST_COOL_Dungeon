// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.actors;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.actors.blobs.Blob;
import com.shatteredpixel.shatteredpixeldungeon.actors.blobs.SmokeScreen;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.*;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.Hero;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.HeroClass;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.HeroSubClass;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.Talent;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.abilities.cleric.PowerOfMany;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.abilities.huntress.SpiritHawk;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.spells.DivineSense;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.GnollGeomancer;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Mimic;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Mob;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.YogFist;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.npcs.Blacksmith;
import com.shatteredpixel.shatteredpixeldungeon.items.Heap;
import com.shatteredpixel.shatteredpixeldungeon.items.artifacts.TalismanOfForesight;
import com.shatteredpixel.shatteredpixeldungeon.items.trinkets.EyeOfNewt;
import com.shatteredpixel.shatteredpixeldungeon.items.wands.WandOfRegrowth;
import com.shatteredpixel.shatteredpixeldungeon.items.wands.WandOfWarding;
import com.shatteredpixel.shatteredpixeldungeon.levels.Level;
import com.shatteredpixel.shatteredpixeldungeon.levels.MiningLevel;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustLibrary;

import java.util.ArrayList;
import java.util.Arrays;

/** Snapshot live campaign objects once. Rust returns indices into this exact iteration order. */
public final class CampaignVision {
    private static final int OTHER = 0, WARDEN = 1, FIST = 2, GEOMANCER = 3, HAWK = 4;
    private static final int MIMIC = 1, OBJECT = 2, SHARED = 4;
    private static final int MIND = 1, CHARACTER = 2, HEAP = 3, AREA = 4;
    private static final int HEADER = 21;

    // Computing an uninitialized ward/lotus/hawk FOV can re-enter while capturing the hero.
    private static final ThreadLocal<CampaignVision> HERO = new ThreadLocal<>();
    private static final ThreadLocal<CampaignVision> OTHER_ACTOR = new ThreadLocal<>();
    private static volatile boolean available = true;

    private int[] data = new int[64];
    private boolean[][] shared = new boolean[16][];
    private final ArrayList<Mob> mobs = new ArrayList<>();
    private final ArrayList<Heap> heaps = new ArrayList<>();
    private final ArrayList<Buff> effects = new ArrayList<>();
    private int used;
    private boolean busy;

    private CampaignVision() {}

    public static boolean update(Level level, Char viewer, boolean[] output) {
        if (!available || level != Dungeon.level || (viewer instanceof Hero && viewer != Dungeon.hero)) {
            return false;
        }
        ThreadLocal<CampaignVision> slot = viewer == Dungeon.hero ? HERO : OTHER_ACTOR;
        CampaignVision frame = slot.get();
        if (frame == null) {
            frame = new CampaignVision();
            slot.set(frame);
        }
        if (frame.busy) return false;
        frame.busy = true;
        try {
            RustLibrary.ensureLoaded();
            return frame.capture(level, viewer, output);
        } catch (UnsatisfiedLinkError | NoClassDefFoundError missingBridge) {
            available = false;
            return false;
        } finally {
            Arrays.fill(frame.shared, 0, Math.min(frame.mobs.size(), frame.shared.length), null);
            frame.mobs.clear();
            frame.heaps.clear();
            frame.effects.clear();
            frame.busy = false;
        }
    }

    private void put(int value) {
        if (used == data.length) data = Arrays.copyOf(data, used * 2);
        data[used++] = value;
    }

    private void effect(int tag, int a, int b, int c) {
        put(tag);
        put(a);
        put(b);
        put(c);
    }

    private boolean capture(Level level, Char viewer, boolean[] output) {
        Hero hero = viewer == Dungeon.hero ? Dungeon.hero : null;
        boolean alive = viewer.isAlive();
        boolean active = hero != null && alive;
        int kind = hero != null && hero.subClass == HeroSubClass.WARDEN ? WARDEN
                : viewer instanceof YogFist.SoiledFist ? FIST
                : viewer instanceof GnollGeomancer ? GEOMANCER
                : viewer instanceof SpiritHawk.HawkAlly ? HAWK : OTHER;
        Blob smoke = level.blobs.get(SmokeScreen.class);
        Char ally = active ? PowerOfMany.getPoweredAlly() : null;
        used = 0;
        put(kind);
        put(viewer.alignment == Char.Alignment.ALLY ? 1 : 0);
        put(alive ? 1 : 0);
        put(viewer.buff(Blindness.class) != null ? 1 : 0);
        put(viewer.buff(Shadows.class) != null ? 1 : 0);
        put(hero != null ? 1 : 0);
        put(level instanceof MiningLevel && Blacksmith.Quest.Type() == Blacksmith.Quest.FUNGI ? 1 : 0);
        put(kind == HAWK ? Dungeon.hero.pointsInTalent(Talent.EAGLE_EYE) : 0);
        put(active ? hero.pointsInTalent(Talent.FARSIGHT) : 0);
        put(active ? hero.pointsInTalent(Talent.HEIGHTENED_SENSES) : 0);
        put(active ? hero.pointsInTalent(Talent.DIVINE_SENSE) : 0);
        put(active && hero.buff(DivineSense.DivineSenseTracker.class) != null ? 1 : 0);
        put(active && hero.heroClass == HeroClass.CLERIC ? 1 : 0);
        put(active && hero.buff(Awareness.class) != null ? 1 : 0);
        put(active && hero.buff(MagicalSight.class) != null ? MagicalSight.DISTANCE : 0);
        put(active ? EyeOfNewt.mindVisionRange() : 0);
        put(ally != null && ally.buff(DivineSense.DivineSenseTracker.class) != null ? ally.pos : -1);
        put(Dungeon.depth);
        put(Dungeon.branch);
        put(0);
        put(0);

        if (active || kind == HAWK) {
            if (shared.length < level.mobs.size()) shared = new boolean[level.mobs.size() * 2][];
            for (Mob mob : level.mobs) {
                int flags = 0;
                if (active) {
                    if (mob instanceof Mimic && mob.alignment == Char.Alignment.NEUTRAL
                            && ((Mimic) mob).stealthy()) flags |= MIMIC;
                    // OBJECT is stored directly. Dynamic properties only add size or elements.
                    if (mob.properties.contains(Char.Property.OBJECT)) flags |= OBJECT;
                    if (mob instanceof WandOfWarding.Ward || mob instanceof WandOfRegrowth.Lotus
                            || mob instanceof SpiritHawk.HawkAlly || mob.buff(PowerOfMany.PowerBuff.class) != null) {
                        if (mob.fieldOfView == null || mob.fieldOfView.length != level.length()) {
                            mob.fieldOfView = new boolean[level.length()];
                            level.updateFieldOfView(mob, mob.fieldOfView);
                        }
                        shared[mobs.size()] = mob.fieldOfView;
                        flags |= SHARED;
                    }
                }
                mobs.add(mob);
                put(mob.pos);
                put(flags);
            }
        }
        if (hero != null) {
            synchronized (level.heaps) {
                for (Heap heap : level.heaps.values()) {
                    heaps.add(heap);
                    put(heap.pos);
                    put(heap.seen ? 1 : 0);
                }
            }
        }
        data[HEADER - 2] = mobs.size();
        data[HEADER - 1] = heaps.size();
        if (active) {
            viewer.copyVisionBuffs(effects);
            for (int i = 0; i < effects.size(); i++) {
                Buff buff = effects.get(i);
                if (buff instanceof MindVision) {
                    if (buff.getClass() != MindVision.class) return false;
                    effect(MIND, ((MindVision) buff).distance, 0, 0);
                } else if (buff instanceof TalismanOfForesight.CharAwareness) {
                    Actor actor = Actor.findById(((TalismanOfForesight.CharAwareness) buff).charID);
                    if (actor instanceof Char) {
                        Char target = (Char) actor;
                        effect(CHARACTER, target.pos, target.isAlive() ? 1 : 0,
                                target.properties.contains(Char.Property.OBJECT) ? 1 : 0);
                    }
                } else if (buff instanceof TalismanOfForesight.HeapAwareness) {
                    TalismanOfForesight.HeapAwareness h = (TalismanOfForesight.HeapAwareness) buff;
                    effect(HEAP, h.pos, h.depth, h.branch);
                } else if (buff instanceof RevealedArea) {
                    RevealedArea a = (RevealedArea) buff;
                    effect(AREA, a.pos, a.depth, a.branch);
                }
            }
        }
        if (!nativeUpdate(level.width(), viewer.pos, viewer.viewDistance,
                active ? EyeOfNewt.visionRangeMultiplier() : 1f, data, used,
                level.map, level.losBlocking, smoke != null && smoke.volume > 0 ? smoke.cur : null,
                level.discoverable, shared, output)) return false;

        // The reply occupies the same storage: counts followed by mob and heap indices.
        if (active) {
            hero.mindVisionEnemies.clear();
            for (int i = 0; i < data[0]; i++) hero.mindVisionEnemies.add(mobs.get(data[2 + i]));
        }
        for (int i = 0; i < data[1]; i++) heaps.get(data[2 + data[0] + i]).seen = true;
        return true;
    }

    private static native boolean nativeUpdate(int width, int pos, int view, float multiplier,
            int[] data, int used, int[] map, boolean[] blocking, int[] smoke,
            boolean[] discoverable, boolean[][] shared, boolean[] output);
}
