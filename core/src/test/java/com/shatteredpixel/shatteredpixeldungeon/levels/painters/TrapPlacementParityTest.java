// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.levels.painters;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.levels.Level;
import com.shatteredpixel.shatteredpixeldungeon.levels.PrisonLevel;
import com.shatteredpixel.shatteredpixeldungeon.levels.Terrain;
import com.shatteredpixel.shatteredpixeldungeon.levels.rooms.Room;
import com.shatteredpixel.shatteredpixeldungeon.levels.rooms.standard.CaveRoom;
import com.shatteredpixel.shatteredpixeldungeon.levels.traps.*;
import com.watabou.noosa.Game;
import com.watabou.utils.Point;
import com.watabou.utils.Random;
import com.watabou.utils.SparseArray;
import java.lang.reflect.Field;
import java.util.ArrayList;
import java.util.Arrays;

public final class TrapPlacementParityTest {
    private static final Class<?>[] TYPES = {AlarmTrap.class, GrippingTrap.class, WornDartTrap.class, GrimTrap.class, BurningTrap.class};
    private static final float[] WEIGHTS = {2, 3, 4, 0, 1};
    private static final class Painter extends RegularPainter {
        @Override protected void decorate(Level l, ArrayList<Room> rooms) { }
        void run(Level l, ArrayList<Room> rooms) { paintTraps(l, rooms); }
    }
    private static void check(boolean ok, String reason, int fixture) {
        if (!ok) throw new AssertionError(reason+" at "+fixture);
    }
    private static String[] traps(Level l) {
        String[] cells = new String[l.length()];
        for (int k : l.traps.keyArray()) {
            Trap t = l.traps.get(k);
            cells[k] = t.getClass().getName()+":"+t.pos+":"+t.visible+":"+t.active;
        }
        return cells;
    }
    public static void main(String[] args) throws Exception {
        Game.version = "test";
        Dungeon.hero = null;
        Field available = TrapPainter.class.getDeclaredField("available");
        available.setAccessible(true);
        Field nTraps = RegularPainter.class.getDeclaredField("nTraps");
        nTraps.setAccessible(true);
        java.util.Random input = new java.util.Random(0x4398);
        int mixed = 0;
        for (int f=0; f<640; f++) {
            int w=8+input.nextInt(27), h=8+input.nextInt(27);
            Level l = new PrisonLevel();
            l.setSize(w,h);
            l.feeling = f%2==0 ? Level.Feeling.TRAPS : Level.Feeling.NONE;
            for (int y=1;y<h-1;y++) for(int x=1;x<w-1;x++)
                l.map[x+y*w] = input.nextInt(5)==0 ? Terrain.WALL : Terrain.EMPTY;
            l.traps = new SparseArray<>();
            ArrayList<Room> rooms = new ArrayList<>();
            int[] hooks = {0};
            if (f%4!=0) {
                Room a=new CaveRoom();
                a.set(1,1,w-2,h-2);
                rooms.add(a);
                Room b = f%4==1 ? new CaveRoom() {
                    @Override public boolean canPlaceTrap(Point p) {
                        hooks[0]++;
                        return Random.Float()<.65f;
                    }
                } : new CaveRoom();
                if (f%4==1) mixed++;
                b.set(2,2,w/2,h/2);
                rooms.add(b);
            }
            int[] initial = l.map.clone();
            int requested = input.nextInt(w*h/3);
            long seed=input.nextLong();
            Painter p = new Painter();
            p.setTraps(requested,TYPES,WEIGHTS);
            available.setBoolean(null,false);
            Random.pushGenerator(seed);
            p.run(l,rooms);
            long tail=Random.Long();
            Random.popGenerator();
            int[] expected=l.map.clone();
            boolean[] passable=l.passable.clone();
            String[] expectedTraps=traps(l);
            int cap=nTraps.getInt(p), hookCount=hooks[0];

            l.map=initial.clone();
            l.traps=new SparseArray<>();
            Arrays.fill(l.passable,false);
            hooks[0]=0;
            p.setTraps(requested,TYPES,WEIGHTS);
            available.setBoolean(null,true);
            Random.pushGenerator(seed);
            p.run(l,rooms);
            check(Random.Long()==tail,"RNG",f);
            Random.popGenerator();
            check(Arrays.equals(expected,l.map),"terrain",f);
            check(Arrays.equals(passable,l.passable),"passable",f);
            check(Arrays.equals(expectedTraps,traps(l)),"factory, visibility, position",f);
            check(cap==nTraps.getInt(p) && hookCount==hooks[0],"cap or hook order",f);
            check(available.getBoolean(null),"native symbol",f);
        }

        // Prove this path actually calls Rust and observes fractional reveal
        // credit independently of whether a trinket is equipped.
        Level l=new PrisonLevel();
        l.setSize(10,10);
        for(int y=1;y<9;y++) for(int x=1;x<9;x++) l.map[x+y*10]=Terrain.EMPTY;
        l.feeling=Level.Feeling.NONE;
        int[] calls={0,0,0};
        TrapPainter.Bridge bridge=new TrapPainter.Bridge() {
            @Override public boolean started(){return calls[0]>0;}
            @Override public float begin(int cap){check(cap==12,"cap",640);calls[0]++;return .25f;}
            @Override public float unit(){return .1f;}
            @Override public int select(int kind,int all,int open){check(kind==0,"weighted type",640);return 0;}
            @Override public void place(int pos,boolean visible){calls[1]++;if(visible)calls[2]++;}
        };
        check(TrapPainter.tryRooms(l,new ArrayList<Room>(),50,TYPES,WEIGHTS,bridge),"native ran",640);
        check(Arrays.equals(calls,new int[]{1,12,3}),"reveal credit",640);
        // A bad border candidate rejects before changing either the mask or callbacks.
        l.map[0]=Terrain.EMPTY;
        boolean[] before=l.passable.clone();
        check(!TrapPainter.tryRooms(l,new ArrayList<Room>(),50,TYPES,WEIGHTS,bridge),"invalid input",641);
        check(Arrays.equals(before,l.passable)&&Arrays.equals(calls,new int[]{1,12,3}),"atomic rejection",641);
        System.out.println("Trap placement: 640 seeded painter cases ("+mixed+" custom room hooks), exact RNG, passable, trap state and reveal credit");
    }
}
