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
    private final RedButton buy;
    private final Hero hero;
    private int[] data;
    private int selected;

    private int get(int i, int column) { return data[2 + 7*i + column]; }
    private int cx(int i) { return width/2 + (get(i,1)-4)*(width-36)/8; }
    private int cy(int i) { return 28 + get(i,2)*(height-84)/4; }
    private String label(String key, Object... args) { return Messages.get(OperatorTreeWindow.class, key, args); }

    OperatorTreeWindow(RustFpsBridge bridge, Hero owner, int[] initial) {
        super(Math.min(358, Game.width/PixelScene.defaultZoom-30), Math.min(215, Game.height/PixelScene.defaultZoom-24));
        hero = owner;
        data = initial;
        add(new ColorBlock(width, height, 0xff090e10));
        title.hardlight(0xffda98);
        add(title);
        detail.hardlight(0xffefcc);
        add(detail);
        for (int i=1; i<nodes.length; i++) {
            int p=get(i,0);
            ColorBlock line = links[i] = new ColorBlock(1+Math.abs(cx(p)-cx(i)), 1+Math.abs(cy(p)-cy(i)), 0xffffffff);
            line.x = Math.min(cx(p),cx(i));
            line.y = Math.min(cy(p),cy(i));
            add(line);
        }
        int size = Math.min(26, (height-84)/4);
        for (int i=0; i<nodes.length; i++) {
            Node n = nodes[i] = new Node(i, size);
            add(n);
            n.setRect(cx(i)-size/2, cy(i)-size/2, size, size);
        }
        buy = new RedButton("", 8) {
            @Override protected void onClick() {
                if (get(selected,4)==0) return;
                int[] updated = bridge.fieldTree(hero, selected);
                if (updated != null) {
                    data = updated;
                    refresh();
                }
            }
        };
        add(buy);
        buy.setRect(width/2-42, height-21, 84, 20);
        RedButton close = new RedButton(label("back"), 8) {
            @Override protected void onClick() { hide(); }
        };
        add(close);
        close.setRect(width-56, height-21, 54, 20);
        refresh();
    }

    private void refresh() {
        title.text(hero.heroClass.title()+"   /   "+label("points",data[1]));
        title.setPos((width-title.width())/2, 2);
        int rank=get(selected,3), parent=get(selected,0);
        String key=selected==0 ? "role"+hero.heroClass.operatorId : "node"+selected;
        String unit=selected==9 ? label("cm") : "%";
        detail.text(label(key)+"  ·  "+get(selected,5)+unit+" "+label("each")+"   ["+rank+"/2]",width-6);
        detail.setPos((width-detail.width())/2, height-42);
        buy.text(label(rank==2 ? "max" : parent>=0 && get(parent,3)==0 ? "locked" : data[1]==0 ? "empty" : "buy"));
        buy.enable(get(selected,4)!=0);
        for (int i=0; i<nodes.length; i++) {
            boolean learned = get(i,3)>0;
            boolean ready = get(i,4)!=0;
            if (i!=0) links[i].hardlight(learned ? 0xffce73 : ready ? 0xb89b6b : 0x5b5142);
            Node n = nodes[i];
            n.rim.hardlight(selected==i ? 0xffffff : learned ? 0xf7be63 : get(i,6)==1 ? 0x78efd6 : ready ? 0xc5a779 : 0x574f48);
            n.fill.hardlight(selected==i ? 0x28564f : learned ? 0x483623 : 0x13191d);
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
