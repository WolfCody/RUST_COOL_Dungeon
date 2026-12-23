// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.Statistics;
import com.shatteredpixel.shatteredpixeldungeon.items.Amulet;
import com.shatteredpixel.shatteredpixeldungeon.items.scrolls.ScrollOfRemoveCurse;
import com.shatteredpixel.shatteredpixeldungeon.items.F1;
import com.shatteredpixel.shatteredpixeldungeon.items.weapon.missiles.ThrowingKnife;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.PotionOfHealing;
import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.shatteredpixel.shatteredpixeldungeon.levels.LastLevel;
import com.shatteredpixel.shatteredpixeldungeon.levels.RedMoonLevel;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;

import java.util.Arrays;
import com.watabou.utils.Bundle;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.npcs.TownResident;
import com.shatteredpixel.shatteredpixeldungeon.levels.SurfaceTownLevel;
import com.shatteredpixel.shatteredpixeldungeon.GamesInProgress;
import static com.shatteredpixel.shatteredpixeldungeon.scenes.FpsCampaignDialogueTest.*;
import static com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge.*;

public final class FpsRedMoonTest {
    private static final float[] NO_ENEMIES = new float[0];

    private static void tick(RustFpsBridge b) {
        b.step(1f/60f,0,0,0,0,0,false,false,false,false,false,5,1f,NO_ENEMIES);
    }

    public static void main(String[] args) throws Exception {
        boot(args[0]);
        SPDSettings.wolfLive(true);
        initFloor(26, 4960123L);
        RedMoonLevel court = (RedMoonLevel)Dungeon.level;
        check(court.locked && !court.defeated(), "first visit must seal the stairs");
        FpsLevelSnapshot floor = FpsLevelSnapshot.captureCurrentFloor();
        int[] opening;
        for (int id : new int[]{5,7}) {
            try (RustFpsBridge intro = new RustFpsBridge(floor)) {
                opening = court.bossState();
                intro.bindOperator(id, null);
                check(intro.moonBossFrame()[MOON_LINE] == (id == 5 ? 1 : 34), "spare sword audience");
                check(intro.bladeProfile() == id, "personal steel");
                if (id == 7) {
                    intro.chooseMoonReply(1);
                    check(intro.bladeProfile() == 0 && intro.moonBossFrame()[MOON_LINE] == 1, "loan not equipped");
                }
            }
            court.syncBossState(opening, false);
        }
        // The Wolf may refuse the loan and bring the personal twin sickles
        // into the campaign encounter, without enabling any LAB-only mode.
        try (RustFpsBridge personal = new RustFpsBridge(floor)) {
            opening = court.bossState();
            personal.bindOperator(7, null);
            check(personal.moonBossFrame()[MOON_LINE] == 34 && personal.bladeProfile() == 7, "Wolf personal blade audience");
            personal.chooseMoonReply(2);
            check(personal.bladeProfile() == 7 && personal.moonBossFrame()[MOON_LINE] == 1, "Klyki should remain equipped");
        }
        court.syncBossState(opening, false);
        int vertices;
        try (RustFpsBridge b = new RustFpsBridge(floor)) {
            vertices = b.worldMeshVertexCount();
            float[] pose = b.moonBossPalette();
            check(b.score()==32 && pose[MOON_STEP]==0, "campaign must not have LAB dash");
            check(pose != null && pose[MOON_HP]==100000 && pose[MOON_LINE]==1, "court intro");
            float[] model = b.moonBossVertices();
            check(model != null && model.length>360 && model.length%36==0, "boss triangles");
            for (float v : model) check(Float.isFinite(v),"nonfinite vertex");
            check(pose.length == MOON_SCABBARD_MATRIX + 16, "extended boss weapons frame");
            float[] blade = nativeMoonWeaponVertices(0), sheath = nativeMoonWeaponVertices(1);
            check(blade != null && blade.length == 1728 * 3 * 12, "authored katana triangles");
            check(sheath != null && sheath.length > 0 && sheath.length % 36 == 0, "scabbard triangles");
            check(nativeMoonWeaponVertices(2) == null, "invalid weapon index");
            check(Arrays.equals(Arrays.copyOfRange(pose, MOON_KATANA_MATRIX, MOON_KATANA_MATRIX + 16),
                    Arrays.copyOfRange(pose, MOON_SCABBARD_MATRIX, MOON_SCABBARD_MATRIX + 16)),
                    "katana must start in the scabbard");

            float[] cape = nativeMoonCapeVertices();
            check(cape != null && cape.length == 208 * 3 * 12, "authored cape triangles");
            float[] capePose = new float[160], repeatedCape = new float[160];
            check(nativeMoonCapePose(pose, (int)pose[MOON_ACTION], pose[MOON_PROGRESS],
                    pose[MOON_TIME], capePose), "campaign cape bind frame");
            check(Arrays.equals(Arrays.copyOf(capePose, 16), Arrays.copyOfRange(pose, 128, 144)),
                    "cape mantle detached from the boss torso");
            check(nativeMoonCapePose(pose, (int)pose[MOON_ACTION], pose[MOON_PROGRESS],
                    pose[MOON_TIME], repeatedCape) && Arrays.equals(capePose, repeatedCape),
                    "cape replay must be deterministic");
            check(nativeMoonCapePose(pose, (int)pose[MOON_ACTION], pose[MOON_PROGRESS],
                    pose[MOON_TIME] + .5f, repeatedCape) && !Arrays.equals(capePose, repeatedCape),
                    "cloth froze");
            check(!nativeMoonCapePose(pose, 0, 0, 0, new float[159]), "invalid cape buffer accepted");
            b.chooseMoonReply(1);
            tick(b);
            check(pose==b.moonBossFrame() && pose[MOON_LINE]==2,"first response and palette reuse");
            for (float v : pose) check(Float.isFinite(v),"nonfinite pose");
        }
        int[] saved = court.bossState().clone();
        int hp = Dungeon.hero.HP;
        int gold = Dungeon.gold;
        try (RustFpsBridge lab = new RustFpsBridge(null,true)) {
            check(lab.moonBossFrame()[MOON_STEP]==1, "LAB sidestep not ready");
            check(lab.hasMoonCrown(), "LAB crown preview unavailable");
            lab.chooseMoonReply(3);
            lab.chooseMoonReply(3);
            for (int i=0;i<550;i++) tick(lab);
            check(!lab.moonSealed() && gold == Dungeon.gold && !Statistics.amuletObtained
                    && !court.defeated(), "LAB changed campaign rewards");
        }
        SPDSettings.wolfLive(false);
        try (RustFpsBridge lab = new RustFpsBridge(null,true)) {
            check(lab.worldMeshVertexCount()==vertices,"LAB must use same court mesh");
            check(lab.moonBossFrame()[MOON_LINE]==1,"LAB loads fresh fight");
            lab.chooseMoonReply(2);
            check(lab.moonBossFrame()[MOON_LINE]==3,"second response");
            lab.chooseMoonReply(2);
            boolean dodged=false;
            boolean[] ritual = new boolean[3];
            boolean bars = false, particles = false;
            float[] fx = new float[MOON_FX_FLOATS];
            float x = Float.NaN, y = Float.NaN;
            for (int i=0;i<60*40 && (i==0 || lab.state()[PLAYER_ALIVE]>0);i++) {
                // Try to switch, shoot, jump, throw and move during the cutscene.
                boolean inCut = lab.moonCinematic();
                if (inCut && !Float.isNaN(x)) {
                    lab.step(1f/60f,1,1,.5f,.5f,1,true,true,true,false,true,
                            true,false,true,false,false,5,1f,NO_ENEMIES);
                    check(!lab.moonCinematic() || (Math.abs(lab.state()[PLAYER_X]-x)<.0001f && Math.abs(lab.state()[PLAYER_Y]-y)<.0001f),
                            "ritual drove the simulation player");
                } else tick(lab);
                float[] frame = lab.moonBossFrame(), state = lab.state();
                x = state[PLAYER_X]; y = state[PLAYER_Y];
                int action = (int)frame[MOON_ACTION];
                check(lab.score()==(state[PLAYER_ALIVE]>0 ? 2 : 0), "duel score");
                check(state[SCORE_CUE] == lab.score() && state[SCORE_GAIN] == (lab.score()==2 ? .4f : 0f),
                        "duel music in step packet");
                check(state[ACTIVE_WEAPON]==BERSERK && lab.moonSealed(), "gun selection escaped seal");
                check(lab.reserveThrow(4)==0, "grenade reserve escaped seal");
                if (action>=20 && action<=22) {
                    ritual[action-20] = true;
                    bars |= lab.moonLetterbox()>.9f;
                    check(lab.moonCinematic() && frame[MOON_HP]==100000, "ritual vulnerability");
                    check(Float.isFinite(state[RENDER_CAMERA_POSITION_X])
                            && Float.isFinite(state[RENDER_CAMERA_YAW]), "camera invalid");
                    int n = lab.moonFx(state[RENDER_CAMERA_POSITION_X], state[RENDER_CAMERA_POSITION_Y],
                            state[RENDER_CAMERA_POSITION_Z],fx);
                    if (n>0) particles=true;
                    check(n>=0 && n<=fx.length && n%21==0, "invalid effect packet");
                    for(int p=0;p<n;p++) check(Float.isFinite(fx[p]), "nonfinite particle");
                }
                dodged |= action==6 || action==7;
            }
            check(ritual[0] && ritual[1] && ritual[2] && bars && particles, "ritual cinematic/FX incomplete");
            check(dodged,"crosshair did not trigger a sidestep");
            check(lab.state()[PLAYER_HP]<100,"idle player never took damage");
        }
        check(Arrays.equals(saved,court.bossState()) && Dungeon.hero.HP==hp && court.locked,
                "LAB changed the current campaign");
        SPDSettings.wolfLive(true);
        try (RustFpsBridge resumed = new RustFpsBridge(floor)) {
            check(resumed.moonBossFrame()[MOON_LINE]==2,"dialogue checkpoint lost");
            F1 grenade = new F1();
            ThrowingKnife knife = new ThrowingKnife();
            PotionOfHealing potion = new PotionOfHealing();
            Dungeon.hero.belongings.backpack.items.add(grenade);
            Dungeon.hero.belongings.backpack.items.add(knife);
            Dungeon.hero.belongings.backpack.items.add(potion);
            Dungeon.quickslot.setSlot(0, grenade);
            check(resumed.throwAllowance(false)==0 && resumed.reserveThrow(1)==0, "free grenade bypass");
            int[] loadout = resumed.campaignLoadout();
            loadout[1] = 0;
            resumed.restoreCampaignLoadout(loadout);
            resumed.chooseMoonReply(2);
            for (int i=0;i<180;i++) tick(resumed);
            check(resumed.state()[ACTIVE_WEAPON]==BERSERK && RedMoonLevel.ritualActive(),
                    "restored rifle or missing disarm event");
            check(!Dungeon.hero.belongings.backpack.contains(grenade) &&
                    !Dungeon.hero.belongings.backpack.contains(knife) &&
                    Dungeon.hero.belongings.backpack.contains(potion) &&
                    Dungeon.quickslot.getItem(0)==null, "ritual inventory event failed");
            check(resumed.takeMoonInventoryChange() && !resumed.takeMoonInventoryChange(), "one wheel refresh on disarm");
        }
        try (RustFpsBridge resumed = new RustFpsBridge(floor)) {
            check(resumed.moonCinematic() && resumed.moonSealed(), "ritual checkpoint lost");
        }
        // Restore each new pose through the production native handle, not a mock.
        int[] checkpoint = court.bossState();
        // Resume just before a Fang reaches a stationary player. The actual
        // JNI packet should advance the cut while the boss pose is stopped.
        try (RustFpsBridge seed = new RustFpsBridge(floor)) {
            tick(seed);
            float x = seed.state()[PLAYER_X], y = seed.state()[PLAYER_Y];
            int[] hit = checkpoint.clone();
            hit[1] = 20000;
            hit[2] = Float.floatToIntBits(x - 2);
            hit[3] = Float.floatToIntBits(y);
            hit[4] = 0;
            hit[5] = 51;
            hit[6] = Float.floatToIntBits(.56f * .47f);
            hit[7] = Float.floatToIntBits(.56f);
            hit[13] = 3;
            hit[14] = 0;
            hit[21] = 50;
            court.syncBossState(hit, false);
            try (RustFpsBridge impact = new RustFpsBridge(floor)) {
                impact.syncPotionVitals(100,100);
                tick(impact);
                float[] pose = impact.moonBossFrame();
                check(pose[MOON_CUT] == 1, "missed heavy contact");
                float progress = pose[MOON_PROGRESS];
                float[] matrix = {0,0,-1.01f,-1, .54f,0,0,0, 0,1.2f,0,0, -.54f*y,-1.8f,1.01f*x-.1f,x};
                float[] packet = new float[16], fx = new float[MOON_FX_FLOATS];
                float strength = 2;
                for (int frame = 0; frame < 3; ++frame) {
                    int n = impact.moonFx(x,y,1.5f,matrix,2.22f,packet,fx);
                    check(n >= 252 && n % 21 == 0 && packet[12] > 0 && packet[12] < strength, "slash mesh or decay");
                    check((packet[15] > 0) == (frame < 2), "critical flash length");
                    check(pose[MOON_PROGRESS] == progress, "boss moved in hitstop");
                    strength = packet[12];
                    tick(impact);
                }
                tick(impact);
                check(pose[MOON_PROGRESS] > progress, "hitstop failed to end");
            }
            court.syncBossState(checkpoint, false);
        }
        // In phase two the large sword is planted at the altar. The two
        // outer vertices of the first light strip straddle the katana tip.
        int[] slash = checkpoint.clone();
        slash[1] = 50000;
        slash[5] = 9;
        slash[6] = Float.floatToIntBits(.12f);
        slash[7] = Float.floatToIntBits(.32f);
        slash[13] = 2;
        slash[14] = 0;
        slash[21] = 8;
        court.syncBossState(slash, false);
        try (RustFpsBridge katana = new RustFpsBridge(floor)) {
            float[] pose = katana.moonBossPalette();
            float[] fx = new float[MOON_FX_FLOATS];
            check(katana.moonFx(15.5f, 14.5f, 1.5f, fx) >= 42, "missing basic cut trail");
            for (int i = 0; i < 3; i++) {
                float tip = pose[MOON_KATANA_MATRIX + 12 + i]
                        + 1.60449f * pose[MOON_KATANA_MATRIX + 4 + i];
                check(Math.abs((fx[7 + i] + fx[14 + i]) * .5f - tip) < .001f,
                        "trail followed the planted sword");
            }
        }
        float[] durations = {.92f, .58f, .62f, .54f};
        for (int action : new int[]{32,33,34,35,41,42}) {
            float duration = action >= 41 ? .85f : durations[action-32];
            int[] words = checkpoint.clone();
            words[1] = action < 34 ? 50_000 : 20_000;
            words[5] = action;
            words[6] = Float.floatToIntBits(duration*.45f);
            words[7] = Float.floatToIntBits(duration);
            words[13] = action < 34 ? 2 : 3;
            words[14] = action >= 41 ? action-15 : action < 34 ? 21 : 22;
            words[21] = action < 34 ? 32 : 34;
            words[25] = Float.floatToIntBits(1f);
            court.syncBossState(words,false);
            try (RustFpsBridge resumed = new RustFpsBridge(floor)) {
                float[] frame = resumed.moonBossPalette();
                check(resumed.score()==3,"Saiga Requiem must resume from phase two");
                check(frame != null && frame[MOON_ACTION]==action && !resumed.moonCinematic(),
                        "late-phase pose failed to restore: "+action);
                float[] fx = new float[MOON_FX_FLOATS];
                int n = resumed.moonFx(15.5f,14.5f,1.5f,fx);
                check(n>0 && n<=fx.length && n%21==0,"late-phase effects missing: "+action);
                for(int i=0;i<n;i++) check(Float.isFinite(fx[i]), "nonfinite late-phase particle");
                for(float f:frame) check(Float.isFinite(f),"nonfinite late-phase palette");
            }
            check(court.bossState()[5]==action,"late-phase checkpoint lost");
        }
        int[] latePoseSave = court.bossState();
        int[] finalBell = checkpoint.clone();
        finalBell[1] = 15_001;
        finalBell[5] = 8;
        finalBell[6] = Float.floatToIntBits(0f);
        finalBell[7] = Float.floatToIntBits(.45f);
        finalBell[13] = 3;
        finalBell[14] = 0;
        court.syncBossState(finalBell, false);
        try (RustFpsBridge beforeLastBell = new RustFpsBridge(floor)) {
            check(beforeLastBell.moonBossFrame()[MOON_PHASE] == 3, "fourth phase came early");
        }
        finalBell[1] = 15_000;
        court.syncBossState(finalBell, false);
        try (RustFpsBridge lastBell = new RustFpsBridge(floor)) {
            tick(lastBell);
            float[] frame = lastBell.moonBossFrame();
            check(frame[MOON_PHASE] == 4 && frame[MOON_ACTION] == 58
                    && frame[MOON_HP] == 15_000 && lastBell.moonCinematic(), "fourth bell threshold");
            for (int i = 0; i < 45; ++i) tick(lastBell);
            float[] fx = new float[MOON_FX_FLOATS];
            check(lastBell.moonFx(15.5f,14.5f,1.5f,fx) > 0, "fourth bell effects");
        }
        try (RustFpsBridge restoredBell = new RustFpsBridge(floor)) {
            check(restoredBell.moonBossFrame()[MOON_ACTION] == 58
                    && restoredBell.moonBossFrame()[MOON_PHASE] == 4, "fourth bell restore");
            for (int i = 0; i < 160; ++i) tick(restoredBell);
            check(restoredBell.moonBossFrame()[MOON_PHASE] == 4
                    && restoredBell.moonBossFrame()[MOON_HP] == 15_000
                    && !restoredBell.moonCinematic(), "fourth phase action/regen");
        }
        court.syncBossState(latePoseSave, false);
        int[] wounded = court.bossState();
        wounded[5]=2;
        wounded[6]=0;
        wounded[14]=0;
        court.syncBossState(wounded,false);
        try (RustFpsBridge duel = new RustFpsBridge(floor)) {
            check(RustFpsBridge.devGrant(true,true,0,1,1)==0, "DEV grant bypass");
            duel.syncPotionVitals(1, Dungeon.hero.HT);
            check(duel.useMedkit(1)==1 && duel.moonBossFrame()[MOON_HP]==wounded[1], "grant and first aid must not refill Dzek");
            check(duel.useMedkit(1)==1 && court.bossState()[30] >>> 16 == 2, "safe kit allowance");
            boolean caught=false;
            for (int i=0;i<20 && !caught;i++) {
                duel.syncPotionVitals(1, Dungeon.hero.HT);
                caught = duel.useMedkit(1)==-2;
            }
            check(caught && duel.state()[PLAYER_HP]==1 && court.bossState()[5]==42, "kit interception");
            check(duel.moonBossFrame()[MOON_HP]==wounded[1]+300, "stolen kit cap");
            check(duel.useMedkit(1)==1,"next heal protected");
        }
        // Save directly at the choice, and prove the release has an atomic
        // one-scroll debit, survives scene recreation, and grants the real Amulet.
        int[] offer = court.bossState();
        offer[1]=0; offer[5]=37; offer[6]=offer[7]=Float.floatToIntBits(1.5f);
        offer[14]=23; offer[25]=0;
        court.syncBossState(offer,false);
        try (RustFpsBridge ending = new RustFpsBridge(floor)) {
            check(ending.moonCinematic() && ending.moonSealed() && ending.moonBossFrame()[MOON_ACTION]==37,
                    "offer not restored");
            check(!ending.hasMoonCleanse(),"unexpected free curse scroll");
            ending.chooseMoonReply(2);
            check(ending.moonBossFrame()[MOON_ACTION]==37, "cleanse without scroll");
            ScrollOfRemoveCurse scroll = new ScrollOfRemoveCurse();
            scroll.quantity(2);
            Dungeon.hero.belongings.backpack.items.add(scroll);
            check(ending.hasMoonCleanse(),"real scroll missing");
            ending.chooseMoonReply(2);
            ending.chooseMoonReply(2);
            check(scroll.quantity()==1 && ending.moonBossFrame()[MOON_ACTION]==38,
                    "cleanse did not debit exactly one");
            check(ending.takeMoonInventoryChange() && !ending.takeMoonInventoryChange(), "one wheel refresh after choice");
            for (int i=0;i<30;i++) tick(ending);
            check(!court.defeated() && !Statistics.amuletObtained && !Statistics.dzekFreed, "early victory/reward");
        }
        try (RustFpsBridge ending = new RustFpsBridge(floor)) {
            check(ending.moonBossFrame()[MOON_ACTION]==38,"release checkpoint lost");
            for (int i=0;i<240;i++) tick(ending);
            check(court.defeated() && Statistics.dzekFreed && Statistics.amuletObtained
                    && Dungeon.hero.belongings.getItem(Amulet.class)!=null, "real Amulet was not bestowed");
            check(Dungeon.hero.belongings.getItem(ScrollOfRemoveCurse.class).quantity()==1,"duplicate scroll debit");
        }
        check(court.defeated() && !court.locked,"ending did not unlock floor");
        // No duplicate Amulet on a newly generated old final floor.
        Dungeon.depth=27;
        LastLevel emptyLast = new LastLevel();
        emptyLast.create();
        check(emptyLast.heaps.get(LastLevel.AMULET_POS)==null,"duplicate Amulet floor reward");
        Dungeon.depth=26;
        court.syncBossState(saved,true);
        try (RustFpsBridge cleared = new RustFpsBridge(floor)) {
            tick(cleared);
            check(!court.locked && cleared.moonBossPalette()==null
                    && cleared.moonBossFrame()[MOON_DEFEATED]==1,"cleared court respawned");
        }
        // The campaign's real ending survives a run bundle and spawns exactly
        // one peaceful knight on the surface, including after disk reload.
        Bundle run = new Bundle();
        Statistics.storeInBundle(run);
        Statistics.reset();
        check(!Statistics.dzekFreed, "new game leaked epilogue");
        Statistics.restoreFromBundle(run);
        check(Statistics.dzekFreed, "freedom lost on restore");
        Dungeon.depth = 0;
        Dungeon.level = Dungeon.newLevel();
        check(Dungeon.level instanceof SurfaceTownLevel, "surface missing");
        for (int pass=0; pass<2; pass++) {
            SurfaceTownLevel town = (SurfaceTownLevel)Dungeon.level;
            TownResident dealer = town.residentWithRole(TownResident.Role.DEALER);
            check(dealer != null && town.passable[dealer.pos] && town.diceRounds == pass, "dealer or dice save");
            TownResident guest = town.residentWithRole(TownResident.Role.MINER);
            check(guest != null && !guest.nextDialogue().isEmpty(), "missing guest");
            Dungeon.hero.pos = dealer.pos + 1;
            Dungeon.gold = 4;
            com.shatteredpixel.shatteredpixeldungeon.actors.mobs.npcs.TownServices.perform(dealer.role, 0, 0, null);
            check(Dungeon.gold==4 && town.diceRounds==pass, "unfunded wager");
            Dungeon.gold = 5;
            com.shatteredpixel.shatteredpixeldungeon.actors.mobs.npcs.TownServices.perform(dealer.role, pass, 0, null);
            check((Dungeon.gold==0 || Dungeon.gold==10) && town.diceRounds==pass+1, "dice payout");
            int count=0;
            for (com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Mob mob : Dungeon.level.mobs) {
                if (mob instanceof TownResident && ((TownResident)mob).role == TownResident.Role.DZEK_FREE) {
                    count++;
                    check(Dungeon.level.passable[mob.pos] && !Dungeon.level.solid[mob.pos], "knight in wall");
                    float[] palette = new float[160];
                    check(nativeFreeDzekPose(mob.pos % Dungeon.level.width()+.5f,
                            mob.pos / Dungeon.level.width()+.5f, 0f, 1f, palette), "free knight pose");
                    for (float v:palette) check(Float.isFinite(v), "nonfinite town pose");
                    check(!((TownResident)mob).nextDialogue().isEmpty(), "missing epilogue dialogue");
                }
            }
            check(count==1, "freed knight missing or duplicated");
            Dungeon.saveLevel(GamesInProgress.curSlot);
            Dungeon.level = Dungeon.loadLevel(GamesInProgress.curSlot);
        }
        initFloor(0,4960123L);
        for (com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Mob mob : Dungeon.level.mobs) {
            check(!(mob instanceof TownResident) || ((TownResident)mob).role != TownResident.Role.DZEK_FREE,
                    "knight leaked into new campaign");
        }
        initFloor(26,4960123L);
        floor = FpsLevelSnapshot.captureCurrentFloor();
        court = (RedMoonLevel)Dungeon.level;
        int beforeGold = Dungeon.gold;
        F1 preserved = new F1();
        Dungeon.hero.belongings.backpack.items.add(preserved);
        try (RustFpsBridge ending = new RustFpsBridge(floor)) {
            ending.chooseMoonReply(3);
            check(!ending.hasMoonCrown() && ending.moonBossFrame()[MOON_LINE]==1, "free crown");
            com.shatteredpixel.shatteredpixeldungeon.items.KingsCrown crown =
                    new com.shatteredpixel.shatteredpixeldungeon.items.KingsCrown();
            Dungeon.hero.belongings.backpack.items.add(crown);
            Dungeon.quickslot.setSlot(0,crown);
            ending.chooseMoonReply(3);
            ending.chooseMoonReply(1);
            check(ending.hasMoonCrown() && ending.moonBossFrame()[MOON_LINE]==1,"cancel lost crown");
            ending.chooseMoonReply(3);
            ending.chooseMoonReply(3);
            ending.chooseMoonReply(3);
            check(ending.moonCinematic() && !Dungeon.hero.belongings.backpack.contains(crown)
                    && Dungeon.quickslot.getItem(0)==null,"crown debit");
            check(ending.takeMoonInventoryChange() && !ending.takeMoonInventoryChange(), "one wheel refresh after choice");
            for(int i=0;i<200;i++) tick(ending);
            check(!court.defeated() && Dungeon.gold==beforeGold && !RedMoonLevel.ritualActive(),"early reward");
            check(!ending.takeMoonInventoryChange(), "unchanged cinematic invalidated inventory");
        }
        try (RustFpsBridge ending = new RustFpsBridge(floor)) {
            check(ending.score()==32 && ending.moonBossFrame()[MOON_ACTION]==48,"lost pardon");
            for(int i=0;i<430;i++) tick(ending);
            check(court.defeated() && !court.locked && Statistics.amuletObtained && Dungeon.gold==beforeGold+1_000_000
                    && Dungeon.hero.belongings.backpack.contains(preserved),"mercy settlement");
        }
        try (RustFpsBridge cleared = new RustFpsBridge(floor)) {
            tick(cleared);
            check(Dungeon.gold==beforeGold+1_000_000 && !cleared.moonSealed(),"repeated mercy");
        }
        initFloor(27,4960123L);
        check(Dungeon.level instanceof LastLevel,"Amulet floor missing");
        try (RustFpsBridge last = new RustFpsBridge(FpsLevelSnapshot.captureCurrentFloor())) {
            check(last.moonBossFrame()==null,"boss leaked onto Amulet floor");
        }
        System.out.println("PASS Red Moon campaign, LAB, aim dodge, damage, save isolation and Amulet");
    }
}
