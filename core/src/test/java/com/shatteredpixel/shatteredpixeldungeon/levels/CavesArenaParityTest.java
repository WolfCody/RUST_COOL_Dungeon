// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.levels;

import com.shatteredpixel.shatteredpixeldungeon.Challenges;
import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.levels.features.LevelTransition;
import com.shatteredpixel.shatteredpixeldungeon.tiles.CustomTilemap;
import com.shatteredpixel.shatteredpixeldungeon.tiles.DungeonTileSheet;
import com.watabou.noosa.Game;
import com.watabou.utils.Bundle;
import com.watabou.utils.PathFinder;
import com.watabou.utils.Random;
import com.watabou.utils.Rect;
import com.watabou.utils.SparseArray;
import java.lang.reflect.Field;
import java.util.ArrayList;
import java.util.Arrays;

public final class CavesArenaParityTest {
    private static void check(boolean valid, String why) {
        if (!valid) throw new AssertionError(why);
    }
    private static class Custom extends CavesBossLevel {}
    private static class Result {
        CavesBossLevel level;
        boolean valid;
        long rng;
        int[] distances;
    }

    private static Result run(Field available, Field caveDecoration, boolean nativeMode,
                              long seed, boolean custom, boolean chasm, int skip) throws Exception {
        available.setBoolean(null,nativeMode);
        // Independent original Java decorator in the reference path.
        caveDecoration.setBoolean(null,false);
        Result result=new Result();
        CavesBossLevel level=result.level=custom?new Custom():new CavesBossLevel();
        level.feeling=chasm?Level.Feeling.CHASM:Level.Feeling.NONE;
        level.transitions=new ArrayList<>();
        level.customTiles=new ArrayList<>();
        level.customTerrain=new ArrayList<>();
        level.customWalls=new ArrayList<>();
        level.traps=new SparseArray<>();
        Dungeon.level=level;
        Random.pushGenerator(seed);
        try {
            for(int i=0;i<skip;i++) Random.Int();
            result.valid=level.build();
            result.rng=Random.Long();
            result.distances=PathFinder.distance.clone();
        } finally {Random.popGenerator();}
        return result;
    }

    private static void visuals(ArrayList<CustomTilemap> a, ArrayList<CustomTilemap> b, String label) {
        check(a.size()==b.size(),label+" visual count");
        for(int i=0;i<a.size();i++){
            CustomTilemap x=a.get(i),y=b.get(i);
            check(x.getClass()==y.getClass()&&x.tileX==y.tileX&&x.tileY==y.tileY
                    &&x.tileW==y.tileW&&x.tileH==y.tileH,label+" visual geometry");
        }
    }

    private static void same(Result a, Result b, String label) {
        check(a.valid==b.valid,label+" path acceptance");
        check(a.rng==b.rng,label+" RNG");
        check(Arrays.equals(a.level.map,b.level.map),label+" map");
        check(Arrays.equals(a.level.passable,b.level.passable),label+" flag buffers");
        check(Arrays.equals(a.distances,b.distances),label+" pylon distance map");
        check(a.level.transitions.size()==2&&b.level.transitions.size()==2,label+" transition count");
        for(int i=0;i<2;i++){
            LevelTransition x=a.level.transitions.get(i),y=b.level.transitions.get(i);
            Bundle bundle=new Bundle();
            y.storeInBundle(bundle);
            LevelTransition restored=new LevelTransition();
            restored.restoreFromBundle(bundle);
            for(LevelTransition other:new LevelTransition[]{y,restored}){
                check(x.centerCell==other.centerCell&&x.left==other.left&&x.right==other.right
                        &&x.top==other.top&&x.bottom==other.bottom&&x.type==other.type
                        &&x.destDepth==other.destDepth&&x.destBranch==other.destBranch&&x.destType==other.destType,
                        label+" transition/save");
            }
        }
        visuals(a.level.customTiles,b.level.customTiles,label);
        visuals(a.level.customTerrain,b.level.customTerrain,label);
        visuals(a.level.customWalls,b.level.customWalls,label);
    }

    public static void main(String[] args)throws Exception {
        Game.version="test";
        Dungeon.depth=15;
        Field available=CavesBossLevel.class.getDeclaredField("rustArenaAvailable");
        available.setAccessible(true);
        Field caveDecoration=Class.forName("com.shatteredpixel.shatteredpixeldungeon.levels.painters.CaveTerrain")
                .getDeclaredField("available");
        caveDecoration.setAccessible(true);
        Rect originalArena=CavesBossLevel.mainArena;
        Rect originalGate=CavesBossLevel.gate;
        int[] originalPylons=CavesBossLevel.pylonPositions;
        int originalVisual=DungeonTileSheet.directVisuals.get(Terrain.EMPTY,0);
        int accepted=0,rejected=0;
        java.util.Random seeds=new java.util.Random(141529);
        try{
            for(int i=0;i<640;i++){
                long seed=seeds.nextLong();
                Dungeon.branch=i%3;
                Dungeon.challenges=i%2==0?Challenges.STRONGER_BOSSES:0;
                boolean chasm=i%4<2;
                boolean custom=i%16==0;
                CavesBossLevel.mainArena=i%17==0?new Rect(6,14,28,37):originalArena;
                CavesBossLevel.gate=i%19==0?new Rect(15,13,19,14):originalGate;
                CavesBossLevel.pylonPositions=i%23==0?new int[]{0}:originalPylons;
                if(i%9==0)DungeonTileSheet.directVisuals.remove(Terrain.EMPTY);
                else DungeonTileSheet.directVisuals.put(Terrain.EMPTY,originalVisual);
                Result java=run(available,caveDecoration,false,seed,custom,chasm,i%17);
                Result rust=run(available,caveDecoration,true,seed,custom,chasm,i%17);
                same(java,rust,"fixture "+i);
                if(rust.valid)accepted++;else rejected++;
            }
        } finally {
            CavesBossLevel.mainArena=originalArena;
            CavesBossLevel.gate=originalGate;
            CavesBossLevel.pylonPositions=originalPylons;
            DungeonTileSheet.directVisuals.put(Terrain.EMPTY,originalVisual);
            caveDecoration.setBoolean(null,true);
        }
        int[] map=new int[33*42];
        boolean[] pass=new boolean[map.length];
        Arrays.fill(map,91);
        Arrays.fill(pass,true);
        check(CavesBossLevel.nativeBuildArena(0,0,false,false,map,pass,new int[20],0)==-1,
                "invalid flags accepted");
        check(map[0]==91&&map[map.length-1]==91&&pass[0]&&pass[pass.length-1],"rejection mutated output");
        check(CavesBossLevel.nativeBuildArena(0,0,false,false,map,pass,Terrain.flags,0)>=0,
                "direct native build failed");
        check(map[16+25*33]==Terrain.ENTRANCE&&map[16+2*33]==Terrain.EXIT,"native anchors");
        check(accepted>0&&rejected>0,"missing acceptance or retry coverage");
        System.out.println("Caves arena: 640 maps, "+accepted+" accepted, "+rejected
                +" retries, challenges, nested RNG, mutable terrain visuals, pylon distance maps, saved transitions and custom fallback OK");
    }
}
