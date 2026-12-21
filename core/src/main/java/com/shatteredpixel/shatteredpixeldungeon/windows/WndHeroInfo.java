/*
 * Pixel Dungeon
 * Copyright (C) 2012-2015 Oleg Dolya
 *
 * Shattered Pixel Dungeon
 * Copyright (C) 2014-2026 Evan Debenham
 *
 * This program is free software: you can redistribute it and/or modify
 * it under the terms of the GNU General Public License as published by
 * the Free Software Foundation, either version 3 of the License, or
 * (at your option) any later version.
 *
 * This program is distributed in the hope that it will be useful,
 * but WITHOUT ANY WARRANTY; without even the implied warranty of
 * MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
 * GNU General Public License for more details.
 *
 * You should have received a copy of the GNU General Public License
 * along with this program.  If not, see <http://www.gnu.org/licenses/>
 */

package com.shatteredpixel.shatteredpixeldungeon.windows;

import com.shatteredpixel.shatteredpixeldungeon.actors.hero.HeroClass;
import com.shatteredpixel.shatteredpixeldungeon.messages.Messages;
import com.shatteredpixel.shatteredpixeldungeon.scenes.PixelScene;
import com.shatteredpixel.shatteredpixeldungeon.ui.ScrollPane;
import com.shatteredpixel.shatteredpixeldungeon.ui.Icons;
import com.shatteredpixel.shatteredpixeldungeon.ui.OperatorPortrait;
import com.shatteredpixel.shatteredpixeldungeon.ui.OperatorTraining;
import com.shatteredpixel.shatteredpixeldungeon.ui.RenderedTextBlock;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;
import com.watabou.noosa.ColorBlock;
import com.watabou.noosa.Image;
import com.watabou.noosa.ui.Component;

/** The roster describes the real-time field unit and its Rust training tree. */
public class WndHeroInfo extends WndTabbed {
    private static final int WIDTH = 120, MIN_HEIGHT = 125, MARGIN = 3;

    private static String label(String key, Object... args) {
        return Messages.get(WndHeroInfo.class, key, args);
    }

    private final ScrollPane profilePane, trainingPane;

    public WndHeroInfo(HeroClass hero) {
        HeroInfoTab profile = new HeroInfoTab(hero);
        TrainingInfoTab training = new TrainingInfoTab(hero);
        profile.setSize(WIDTH-2, MIN_HEIGHT);
        training.setSize(WIDTH-2, MIN_HEIGHT);
        profilePane = new ScrollPane(profile);
        trainingPane = new ScrollPane(training) {
            @Override public void onClick(float x, float y) {
                training.chooseAt(x, y);
            }
        };
        add(profilePane);
        add(trainingPane);
        add(new LabeledTab(label("profile")) {
            @Override protected void select(boolean value) {
                super.select(value);
                profilePane.visible = profilePane.active = value;
            }
        });
        add(new LabeledTab(label("training")) {
            @Override protected void select(boolean value) {
                super.select(value);
                trainingPane.visible = trainingPane.active = value;
            }
        });
        int available = PixelScene.uiCamera.height-tabHeight()-chrome.marginTop()-6;
        int contentHeight = (int)Math.ceil(Math.max(profile.height(), training.height()));
        resize(WIDTH, Math.max(32, Math.min(contentHeight, available)));
        profilePane.setRect(0,0,WIDTH-2,height);
        trainingPane.setRect(0,0,WIDTH-2,height);
        layoutTabs();
        select(0);
    }

    @Override public void offset(int xOffset, int yOffset) {
        super.offset(xOffset, yOffset);
        profilePane.setPos(0,0);
        trainingPane.setPos(0,0);
    }

    private static class HeroInfoTab extends Component {
        private final RenderedTextBlock title;
        private final RenderedTextBlock[] info;
        private final Image[] icons;

        HeroInfoTab(HeroClass hero) {
            title = PixelScene.renderTextBlock(Messages.titleCase(hero.title()), 9);
            title.hardlight(OperatorPortrait.accent(hero));
            add(title);
            String[] entries = hero.desc().split("\n\n");
            info = new RenderedTextBlock[entries.length];
            icons = new Image[entries.length];
            for (int i=0; i<entries.length; i++) {
                info[i] = PixelScene.renderTextBlock(entries[i], 6);
                icons[i] = i == 0 ? OperatorPortrait.badge(hero)
                        : Icons.get(i == 1 ? Icons.TARGET : Icons.INFO);
                add(icons[i]);
                add(info[i]);
            }
        }

        @Override protected void layout() {
            title.setPos((width-title.width())/2, MARGIN);
            float top = title.bottom()+2*MARGIN;
            for (int i=0; i<info.length; i++) {
                info[i].maxWidth((int)width-22);
                info[i].setPos(20, top);
                icons[i].x = (20-icons[i].width())/2;
                icons[i].y = top+(info[i].height()-icons[i].height())/2;
                PixelScene.align(icons[i]);
                top = info[i].bottom()+2*MARGIN;
            }
            height = Math.max(height, top);
        }
    }

    private static class TrainingInfoTab extends Component {
        private static final int NODES = OperatorTraining.COUNT;
        private static final int SIDE = 16, ROW = 18;
        private static final int TEAL = 0x71ECD3, BORDER = 0x3D5C62;
        private final HeroClass hero;
        private final int[] data;
        private final RenderedTextBlock title, intro, detail;
        private final ColorBlock[] links = new ColorBlock[NODES];
        private final ColorBlock[] rims = new ColorBlock[NODES];
        private final ColorBlock[] fills = new ColorBlock[NODES];
        private final Image[] icons = new Image[NODES];
        private int selected;

        TrainingInfoTab(HeroClass hero) {
            this.hero = hero;
            data = RustFpsBridge.previewFieldTree(hero.operatorId);
            title = PixelScene.renderTextBlock(label("training_title"), 9);
            title.hardlight(OperatorPortrait.accent(hero));
            intro = PixelScene.renderTextBlock(label("training_intro"), 6);
            detail = PixelScene.renderTextBlock(6);
            add(title);
            add(intro);
            for (int i=1; i<NODES; i++) {
                links[i] = new ColorBlock(1, 1, 0xFFFFFFFF);
                add(links[i]);
            }
            for (int i=0; i<NODES; i++) {
                rims[i] = new ColorBlock(SIDE, SIDE, 0xFFFFFFFF);
                fills[i] = new ColorBlock(SIDE-2, SIDE-2, 0xFFFFFFFF);
                add(rims[i]);
                add(fills[i]);
                icons[i] = OperatorTraining.icon(hero, i);
                icons[i].scale.set((SIDE-4f)/Math.max(icons[i].width, icons[i].height));
                add(icons[i]);
            }
            add(detail);
        }

        private int get(int node, int column) { return data[2+7*node+column]; }
        private float cx(int node) { return SIDE/2f+MARGIN+get(node,1)*(width-SIDE-2*MARGIN)/8f; }
        private float cy(int node) { return intro.bottom()+MARGIN+SIDE/2f+get(node,2)*ROW; }

        private String description(int node) {
            String unit = OperatorTraining.unit(node);
            int step = get(node,5);
            String result = OperatorTraining.name(hero,node)+"\n"+label("training_ranks",step+unit,2*step+unit);
            int parent = get(node,0);
            if (parent >= 0) result += "\n"+label("training_requires",OperatorTraining.name(hero,parent));
            if (get(node,6) != 0) result += "\n"+label("training_focus");
            return result;
        }

        void chooseAt(float x, float y) {
            for (int i=0; i<NODES; i++) {
                if (x>=rims[i].x && x<rims[i].x+SIDE && y>=rims[i].y && y<rims[i].y+SIDE) {
                    selected=i;
                    refresh();
                    return;
                }
            }
        }

        private void refresh() {
            int path = 0;
            for (int i=selected; i>=0; i=get(i,0)) path |= 1<<i;
            for (int i=0; i<NODES; i++) {
                if (i!=0) links[i].hardlight((path & (1<<i))!=0 ? TEAL : BORDER);
                rims[i].hardlight(i==selected ? 0xFFFFFF : get(i,6)!=0 ? TEAL : BORDER);
                fills[i].hardlight(i==selected ? 0x28564F : 0x14282C);
            }
            detail.text(description(selected),(int)width-2*MARGIN);
            detail.setPos(MARGIN,cy(14)+SIDE/2f+2*MARGIN);
        }

        @Override protected void layout() {
            title.setPos((width-title.width())/2,MARGIN);
            intro.maxWidth((int)width-2*MARGIN);
            intro.setPos(MARGIN,title.bottom()+MARGIN);
            for (int i=1; i<NODES; i++) {
                int parent=get(i,0);
                float x=cx(i), y=cy(i), px=cx(parent), py=cy(parent);
                links[i].size(1+Math.abs(x-px),1+Math.abs(y-py));
                links[i].x=Math.min(x,px);
                links[i].y=Math.min(y,py);
            }
            for (int i=0; i<NODES; i++) {
                rims[i].x=cx(i)-SIDE/2f;
                rims[i].y=cy(i)-SIDE/2f;
                fills[i].x=rims[i].x+1;
                fills[i].y=rims[i].y+1;
                icons[i].x=cx(i)-icons[i].width()/2f;
                icons[i].y=cy(i)-icons[i].height()/2f;
                PixelScene.align(icons[i]);
            }
            float max = 0;
            for (int i=0; i<NODES; i++) {
                detail.text(description(i),(int)width-2*MARGIN);
                max=Math.max(max,detail.height());
            }
            refresh();
            height=Math.max(height,detail.top()+max+MARGIN);
        }
    }
}
