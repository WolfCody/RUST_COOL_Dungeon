// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.actors.hero.Hero;
import com.shatteredpixel.shatteredpixeldungeon.messages.Messages;
import com.shatteredpixel.shatteredpixeldungeon.ui.*;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;
import com.watabou.noosa.ColorBlock;
import com.watabou.noosa.Image;
import com.watabou.noosa.Game;

/** Campaign overlay. Node order, prices, links, ranks and effects all come from Rust. */
final class OperatorTreeWindow extends Window {
    private static final Icons[] ICONS = {Icons.TALENT, Icons.CONTROLLER, Icons.CHALLENGE_COLOR,
        Icons.TARGET, Icons.SKULL, Icons.SNAKE, Icons.SACRIFICE_ALTAR, Icons.COMPASS,
        Icons.MAGNIFY, Icons.ARROW, Icons.REPEAT, Icons.SLEEP, Icons.ALERT, Icons.ENERGY_SML, Icons.GRASS};
    private final Node[] nodes = new Node[ICONS.length];
    private final ColorBlock[] links = new ColorBlock[nodes.length];
    private final RenderedTextBlock title = PixelScene.renderTextBlock(8);
    private final RenderedTextBlock detail = PixelScene.renderTextBlock(7);
    private final RenderedTextBlock hint = PixelScene.renderTextBlock(6);
    private final RedButton buy, refund;
    private final RustFpsBridge bridge;
    private final Hero hero;
    private int[] data;
    private int selected;

    private int get(int i, int column) { return data[2 + 7*i + column]; }
    private int cx(int i) { return width/2 + (get(i,1)-4)*(width-36)/8; }
    private int cy(int i) { return 27 + get(i,2)*(height-87)/4; }
    private String label(String key, Object... args) { return Messages.get(OperatorTreeWindow.class, key, args); }

    OperatorTreeWindow(RustFpsBridge bridge, Hero owner, int[] initial) {
        super(Math.min(358, Game.width/PixelScene.defaultZoom-30), Math.min(215, Game.height/PixelScene.defaultZoom-24));
        this.bridge = bridge;
        hero = owner;
        data = initial;
        add(new ColorBlock(width, height, 0xff090e10));
        title.hardlight(0xffda98);
        add(title);
        detail.hardlight(0xffefcc);
        add(detail);
        add(hint);
        hint.hardlight(0x83e6cd);
        heading("fire", width/4);
        heading("melee", 3*width/4);
        for (int i=1; i<nodes.length; i++) {
            int p=get(i,0);
            ColorBlock line = links[i] = new ColorBlock(1+Math.abs(cx(p)-cx(i)), 1+Math.abs(cy(p)-cy(i)), 0xffffffff);
            line.x = Math.min(cx(p),cx(i));
            line.y = Math.min(cy(p),cy(i));
            add(line);
        }
        int size = Math.min(26, Math.max(13,(height-87)/4-1));
        for (int i=0; i<nodes.length; i++) {
            Node n = nodes[i] = new Node(i, size);
            add(n);
            n.setRect(cx(i)-size/2, cy(i)-size/2, size, size);
        }
        buy = new RedButton("", 7) {
            @Override protected void onClick() {
                if (get(selected,4)!=0) changeRank(selected);
                else if (lockedBy() >= 0) { selected=lockedBy(); refresh(); }
            }
        };
        refund = new RedButton("", 7) {
            @Override protected void onClick() {
                if (canRefund()) changeRank(-2-selected);
            }
        };
        RedButton close = new RedButton(label("back"), 7) {
            @Override protected void onClick() { hide(); }
        };
        add(buy);
        add(refund);
        add(close);
        int third=(width-8)/3;
        refund.setRect(2,height-21,third,19);
        buy.setRect(4+third,height-21,third,19);
        close.setRect(width-2-third,height-21,third,19);
        refresh();
    }

    private void heading(String key, int x) {
        RenderedTextBlock block = PixelScene.renderTextBlock(6);
        block.text(label(key));
        block.hardlight(0xadc0cc);
        block.setPos(x-block.width()/2, 12);
        add(block);
    }

    private void changeRank(int request) {
        int[] next = bridge.fieldTree(hero,request);
        if (next != null) {
            data=next;
            refresh();
        }
    }

    private boolean canRefund() { return (data[108] & (1 << selected)) != 0; }

    private int lockedBy() {
        int next=-1;
        for (int i=get(selected,0); i>=0 && get(i,3)==0; i=get(i,0)) next=i;
        return next;
    }

    private String name(int i) {
        return label(i==0 ? "role"+hero.heroClass.operatorId : "node"+i);
    }

    private void refresh() {
        title.text(hero.heroClass.title()+"   /   "+label("points",data[1]));
        title.setPos((width-title.width())/2, 2);
        int rank=get(selected,3), gate=lockedBy(), step=get(selected,5);
        String unit=selected==9 ? label("cm") : "%";
        String delta=rank*step+unit+(rank==2 ? "" : " > "+((rank+1)*step)+unit);
        detail.text(name(selected)+"   "+delta+"   ["+rank+"/2]",width-4);
        detail.setPos((width-detail.width())/2, height-43);
        hint.text(gate>=0 ? label("need",name(gate)) : label("master",data[107]),width-4);
        hint.setPos((width-hint.width())/2, height-32);
        buy.text(label(rank==2 ? "max" : gate>=0 ? "locked" : data[1]==0 ? "empty" : "buy"));
        buy.enable(get(selected,4)!=0 || gate>=0);
        refund.text(label(rank>0 && !canRefund() ? "deps" : "refund"));
        refund.enable(canRefund());
        int path=0;
        for (int i=selected;i>=0;i=get(i,0)) path |= 1<<i;
        for (int i=0; i<nodes.length; i++) {
            boolean learned = get(i,3)>0;
            boolean ready = get(i,4)!=0;
            if (i!=0) links[i].hardlight((path & (1<<i))!=0 ? 0x74e4d2 : learned ? 0xffce73 : ready ? 0xb89b6b : 0x5b5142);
            Node n = nodes[i];
            n.rim.hardlight(selected==i ? 0xffffff : learned ? 0xf7be63 : get(i,6)==1 ? 0x78efd6 : ready ? 0xc5a779 : 0x574f48);
            n.fill.hardlight(selected==i ? 0x28564f : (path & (1<<i))!=0 ? 0x193d40 : learned ? 0x483623 : 0x13191d);
            n.icon.alpha(ready || learned || selected==i ? 1 : .52f);
            for (int k=0;k<2;k++) n.pips[k].hardlight(k<get(i,3) ? 0xffcf76 : 0x534942);
        }
    }

    private final class Node extends Button {
        private final ColorBlock rim, fill;
        private final ColorBlock[] pips=new ColorBlock[2];
        private final Image icon;
        private final int index;

        Node(int i,int size) {
            index=i;
            int x=cx(i)-size/2, y=cy(i)-size/2;
            rim=block(x,y,size,size);
            fill=block(x+1,y+1,size-2,size-2);
            if (get(i,6)==1) block(x+2,y+1,size-4,2).hardlight(0x73ffe0);
            icon=i==0 ? OperatorPortrait.badge(hero.heroClass) : Icons.get(ICONS[i]);
            icon.scale.set(Math.min((size-5)/icon.width, (size-5)/icon.height));
            icon.x=cx(i)-icon.width()/2;
            icon.y=cy(i)-icon.height()/2-1;
            add(icon);
            for (int k=0;k<2;k++) pips[k]=block(cx(i)-5+k*6,y+size-3,4,2);
        }

        private ColorBlock block(int x,int y,int w,int h) {
            ColorBlock b=new ColorBlock(w,h,0xffffffff);
            b.x=x; b.y=y;
            add(b);
            return b;
        }

        @Override protected void onClick() { selected=index; refresh(); }
    }
}
