// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.shatteredpixel.shatteredpixeldungeon.levels.LastLevel;
import com.shatteredpixel.shatteredpixeldungeon.levels.RedMoonLevel;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;

import java.util.Arrays;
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
        int vertices;
        try (RustFpsBridge b = new RustFpsBridge(floor)) {
            vertices = b.worldMeshVertexCount();
            float[] pose = b.moonBossPalette();
            check(pose != null && pose[MOON_HP]==10000 && pose[MOON_LINE]==1, "court intro");
            float[] model = b.moonBossVertices();
            check(model != null && model.length>360 && model.length%36==0, "boss triangles");
            for (float v : model) check(Float.isFinite(v),"nonfinite vertex");
            b.chooseMoonReply(1);
            tick(b);
            check(pose==b.moonBossFrame() && pose[MOON_LINE]==2,"first response and palette reuse");
            for (float v : pose) check(Float.isFinite(v),"nonfinite pose");
        }
        int[] saved = court.bossState().clone();
        int hp = Dungeon.hero.HP;
        SPDSettings.wolfLive(false);
        try (RustFpsBridge lab = new RustFpsBridge(null,true)) {
            check(lab.worldMeshVertexCount()==vertices,"LAB must use same court mesh");
            check(lab.moonBossFrame()[MOON_LINE]==1,"LAB loads fresh fight");
            lab.chooseMoonReply(2);
            check(lab.moonBossFrame()[MOON_LINE]==3,"second response");
            lab.chooseMoonReply(2);
            boolean dodged=false;
            for (int i=0;i<60*40 && (i==0 || lab.state()[PLAYER_ALIVE]>0);i++) {
                tick(lab);
                int action = (int)lab.moonBossFrame()[MOON_ACTION];
                dodged |= action==6 || action==7;
            }
            check(dodged,"crosshair did not trigger a sidestep");
            check(lab.state()[PLAYER_HP]<100,"idle player never took damage");
        }
        check(Arrays.equals(saved,court.bossState()) && Dungeon.hero.HP==hp && court.locked,
                "LAB changed the current campaign");
        SPDSettings.wolfLive(true);
        try (RustFpsBridge resumed = new RustFpsBridge(floor)) {
            check(resumed.moonBossFrame()[MOON_LINE]==2,"dialogue checkpoint lost");
        }
        court.syncBossState(saved,true);
        try (RustFpsBridge cleared = new RustFpsBridge(floor)) {
            tick(cleared);
            check(!court.locked && cleared.moonBossPalette()==null
                    && cleared.moonBossFrame()[MOON_DEFEATED]==1,"cleared court respawned");
        }
        initFloor(27,4960123L);
        check(Dungeon.level instanceof LastLevel,"Amulet floor missing");
        try (RustFpsBridge last = new RustFpsBridge(FpsLevelSnapshot.captureCurrentFloor())) {
            check(last.moonBossFrame()==null,"boss leaked onto Amulet floor");
        }
        System.out.println("PASS Red Moon campaign, LAB, aim dodge, damage, save isolation and Amulet");
    }
}
