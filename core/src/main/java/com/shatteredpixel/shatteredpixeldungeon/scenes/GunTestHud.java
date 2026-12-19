// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.badlogic.gdx.Gdx;
import com.badlogic.gdx.graphics.GL20;
import com.badlogic.gdx.graphics.g2d.BitmapFont;
import com.badlogic.gdx.graphics.g2d.SpriteBatch;
import com.badlogic.gdx.graphics.glutils.ShapeRenderer;
import com.badlogic.gdx.utils.Align;
import com.shatteredpixel.shatteredpixeldungeon.Assets;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;
import com.watabou.noosa.audio.Sample;

/** Live triage overlay. The packet belongs to the arena, never to Dungeon.hero. */
final class GunTestHud {
    private static final String[] PART = {"HEAD","CHEST","ABDOMEN","L ARM","R ARM","L LEG","R LEG"};
    private static final String[] CARE = {"BANDAGE","SPLINT","RELIEF"};
    private static final String[] VITALS = {"BLOOD","PAIN","SHOCK","BREATH","HELMET","PLATE"};
    private static final int[] INDEX = {23,24,25,26,21,22};
    private static final int MINT=0x80dec6, WHITE=0xe9e8de, AMBER=0xffca6c, RED=0xff6455;
    private static final FpsHudLayout.Rect[] PARTS = new FpsHudLayout.Rect[7];
    private static final FpsHudLayout.Rect[] ACTIONS = new FpsHudLayout.Rect[3];
    private static final FpsHudLayout.Rect CANCEL = new FpsHudLayout.Rect(.39f,.722f,.22f,.081f);
    static {
        for (int i=0;i<7;i++) PARTS[i] = new FpsHudLayout.Rect(.235f,.224f+i*.076f,.254f,.069f);
        for (int i=0;i<3;i++) ACTIONS[i] = new FpsHudLayout.Rect(.506f,.501f+i*.083f,.258f,.075f);
    }
    private int selected=1, reports;
    private boolean open;
    private float w,h;
    private final StringBuilder text = new StringBuilder(72);

    void audio(RustFpsBridge b) {
        float[] d=b.gunTestFrame(), s=b.state();
        if (reports==(int)d[41]) return;
        reports=(int)d[41];
        float dx=d[42]-s[RustFpsBridge.PLAYER_X], dy=d[43]-s[RustFpsBridge.PLAYER_Y];
        float distance=(float)Math.hypot(dx,dy), yaw=s[RustFpsBridge.PLAYER_YAW];
        float side=(dx*(float)Math.cos(yaw)-dy*(float)Math.sin(yaw))/Math.max(.01f,distance);
        float gain=.83f/(1f+.082f*distance);
        Sample.INSTANCE.play(Assets.Sounds.ATK_AK102, gain*(1f-.68f*Math.max(0f,side)),
                gain*(1f+.68f*Math.min(0f,side)), .79f+.045f*d[46]);
    }

    boolean blockFire(float[] d) { return open || d[31]>=0 || d[45]>0; }

    void toggle(float[] d) {
        if (d[37]<=0 || d[45]>0) return;
        open=!open;
        if (open) {
            selected=(int)d[35];
            if (d[36]==0) for (int i=0;i<7;i++) if (d[14+i]>0) { selected=i; break; }
        }
    }

    boolean touch(RustFpsBridge b,FpsHudLayout.Controls pads,float x,float y,float w,float h) {
        float[] d=b.gunTestFrame();
        if (d[37]<=0 || pads.exit.contains(x,y,w,h)) return false;
        if (pads.pack.contains(x,y,w,h)) { toggle(d); return true; }
        if (d[31]>=0 && CANCEL.contains(x,y,w,h)) { b.gunTestCare(-1); return true; }
        if (!open) return false;
        for (int i=0;i<7;i++) if (PARTS[i].contains(x,y,w,h)) selected=i;
        for (int i=0;i<3;i++) if (ACTIONS[i].contains(x,y,w,h)) {
            b.gunTestCare(1+i*7+selected);
            if (d[31]>=0) open=false;
            return true;
        }
        if (x<.22f*w || x>.78f*w || y<.146f*h || y>.77f*h) open=false;
        return true;
    }

    private void rect(ShapeRenderer r,float x,float top,float width,float height,int rgb,float alpha) {
        r.setColor((rgb>>16)/255f,((rgb>>8)&255)/255f,(rgb&255)/255f,alpha);
        r.rect(x*w,(1-top-height)*h,width*w,height*h);
    }
    private void pad(ShapeRenderer r,FpsHudLayout.Rect p,int rgb) {
        rect(r,p.left,p.top,p.width,p.height,rgb,.95f);
    }
    private void label(SpriteBatch b, BitmapFont f,CharSequence s,float x,float y,float span,int rgb) {
        f.setColor((rgb>>16)/255f,((rgb>>8)&255)/255f,(rgb&255)/255f,1f);
        f.draw(b,s,x*w,(1-y)*h+f.getCapHeight()*.5f,0,s.length(),span*w,Align.center,false,"...");
    }
    private void label(SpriteBatch b,BitmapFont f,CharSequence s,FpsHudLayout.Rect p,int rgb) {
        label(b,f,s,p.left,p.top+p.height*.5f,p.width,rgb);
    }
    private StringBuilder line(String s) { text.setLength(0); return text.append(s); }

    void draw(ShapeRenderer r,SpriteBatch b,BitmapFont f,FpsHudLayout.Controls pads,float[] d,float width,float height) {
        w=width; h=height;
        float scale=f.getData().scaleX;
        float small=Math.min(h/540f,w/900f);
        f.getData().setScale(small);
        boolean alive=d[37]>0, busy=d[31]>=0;
        if (!alive || d[45]>0) open=false;
        Gdx.gl.glEnable(GL20.GL_BLEND);
        Gdx.gl.glBlendFunc(GL20.GL_SRC_ALPHA, GL20.GL_ONE_MINUS_SRC_ALPHA);
        r.begin(ShapeRenderer.ShapeType.Filled);
        if (alive) {
            float beat=Math.max(0f,1f-d[97]*6f);
            float red=Math.min(.58f,d[34]*.44f+d[25]*.001f+d[98]*(.14f+beat*.19f));
            if (d[98]>.05f) {
                for (int i=0; i<9; i++) {
                    float a=d[98]*(.45f-.042f*i);
                    rect(r,0,i*.021f,1,.021f,0x050607,a);
                    rect(r,0,1-(i+1)*.021f,1,.021f,0x050607,a);
                }
            }
            for(int i=0;i<5;i++){
                float q=i*.011f, a=red*(1f-i*.18f);
                rect(r,q,q,1-2*q,.011f,0x971d20,a); rect(r,q,1-q-.011f,1-2*q,.011f,0x971d20,a);
                rect(r,q,q,.011f,1-2*q,0x971d20,a); rect(r,1-q-.011f,q,.011f,1-2*q,0x971d20,a);
            }
            if (d[45]==0) pad(r,pads.pack,d[36]>0 ? 0x952929 : 0x163d3a);
            if (busy) {
                pad(r,CANCEL,0x14242c);
                rect(r,CANCEL.left,CANCEL.top,CANCEL.width*d[33],.006f,MINT,1f);
            }
        }
        if(open) {
            rect(r,.218f,.146f,.564f,.63f,0x061015,.96f);
            rect(r,.218f,.146f,.564f,.005f,MINT,1f);
            for(int i=0;i<7;i++){
                FpsHudLayout.Rect p=PARTS[i];
                pad(r,p,i==selected ? 0x23504b : 0x172328);
                rect(r,p.left,p.top+p.height-.006f,p.width*d[i],.006f,d[i+7]>0 ? RED : d[i+14]>0 ? AMBER : MINT,1f);
            }
            for(int i=0;i<3;i++) pad(r,ACTIONS[i],0x243137);
        }
        r.end();
        b.begin();
        if (alive) {
            if (d[45]==0) label(b,f,open ? "CLOSE" : "MED",pads.pack,WHITE);
            label(b,f,line("GuNTest   /   ").append((int)d[44]).append(" HOSTILES   /   ").append((int)d[40]).append(" s"),
                    .275f,.839f,.45f,d[45]>0?MINT:WHITE);
            if (!open) {
                if (busy) label(b,f,line(CARE[(int)d[31]]).append("  /  CANCEL"),CANCEL,WHITE);
                else if (d[45]>0) label(b,f,"SECTOR CLEAR   /   MENU TO EXIT",.28f,.32f,.44f,MINT);
                else if (d[36]>0) label(b,f,line("BLEED   ").append(PART[(int)d[35]]).append("    BLOOD ").append(Math.round(d[23])).append("%    [MED]"),.29f,.78f,.42f,RED);
                else if (d[99]>0) label(b,f,"WINDED   /   WALK TO RECOVER",.3f,.78f,.4f,AMBER);
                else if (d[40]<6) label(b,f,"CLEAR THE SECTOR    /    MED = LIVE TRIAGE",.25f,.785f,.50f,MINT);
                else if(d[38]<.91f || d[39]>.45f) label(b,f,"WOUNDED   /   CHECK MED",.3f,.78f,.4f,AMBER);
            }
        } else {
            String reason=d[23]<=22 ? "BLOOD LOSS" : d[0]<=0 ? "HEAD INJURY" : "CHEST INJURY";
            label(b,f,line(reason).append("   /   ").append((int)d[40]).append(" s"),.28f,.33f,.44f,RED);
        }
        if(open) {
            label(b,f,line("LIVE   /   ").append(Math.round(d[96])).append(" BPM"),.229f,.187f,.26f,d[96]>135?AMBER:MINT);
            if (d[36]>0) label(b,f,line("LOSS   ").append(Math.round(d[36]*10)/10).append('.')
                    .append(Math.round(d[36]*10)%10).append("% / s"),.506f,.464f,.258f,RED);
            label(b,f,d[47]==0?"HANDS BUSY":d[27]>0?line("RELIEF   ").append((int)d[27]).append("s"):"WOLF   /   01",.502f,.187f,.26f,WHITE);
            for(int i=0;i<7;i++){
                line(PART[i]).append("  ").append(Math.round(d[i]*100)).append('%');
                if(d[7+i]>0)text.append(" BLEED");
                if(d[14+i]>0)text.append(" BREAK");
                label(b,f,text,PARTS[i],i==selected?WHITE:d[i+7]>0?RED:d[i+14]>0?AMBER:WHITE);
            }
            for(int i=0;i<6;i++) label(b,f,line(VITALS[i]).append(" ").append(Math.round(d[INDEX[i]]*(i>=4?100:1))),
                    .502f+.135f*(i%2),.26f+.08f*(i/2),.133f,i==0&&d[36]>0?RED:WHITE);
            for(int i=0;i<3;i++){
                boolean needed=i==0 ? d[selected+7]>0 : i==1 ? d[selected+14]>0 : d[24]>3 && d[27]<1;
                label(b,f,line(CARE[i]).append("   x").append((int)d[28+i]),ACTIONS[i],
                        needed && d[28+i]>0 && d[47]>0 && !busy ? MINT : 0x8a9599);
            }
        }
        b.end();
        f.getData().setScale(scale);
        f.setColor(1f,1f,1f,1f);
    }
}
