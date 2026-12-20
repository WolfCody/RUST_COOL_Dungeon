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

import com.shatteredpixel.shatteredpixeldungeon.Chrome;
import com.shatteredpixel.shatteredpixeldungeon.messages.Messages;
import com.shatteredpixel.shatteredpixeldungeon.scenes.PixelScene;
import com.shatteredpixel.shatteredpixeldungeon.scenes.RustFpsScene;
import com.shatteredpixel.shatteredpixeldungeon.ui.ScrollPane;
import com.shatteredpixel.shatteredpixeldungeon.ui.StyledButton;
import com.shatteredpixel.shatteredpixeldungeon.ui.RenderedTextBlock;
import com.shatteredpixel.shatteredpixeldungeon.ui.Window;
import com.watabou.noosa.Image;
import com.watabou.noosa.ui.Component;

public class WndTitledMessage extends Window {

	protected static final int WIDTH_MIN    = 120;
	protected static final int WIDTH_MAX    = 220;
	protected static final int GAP	= 2;

	public WndTitledMessage( Image icon, String title, String message ) {
		
		this( new IconTitle( icon, title ), message );

	}
	
	public WndTitledMessage( Component titlebar, String message ) {

		super();

		if (RustFpsScene.isCampaignDialogueOpen()) {
			layoutFpsDialogue(titlebar, message);
			return;
		}

		int width = WIDTH_MIN;

		titlebar.setRect( 0, 0, width, 0 );
		add(titlebar);

		RenderedTextBlock text = PixelScene.renderTextBlock( 6 );
		if (!useHighlighting()) text.setHightlighting(false);
		text.text( message, width );
		text.setPos( titlebar.left(), titlebar.bottom() + 2*GAP );
		add( text );

		while (PixelScene.landscape()
				&& text.bottom() > targetHeight()
				&& width < WIDTH_MAX){
			width += 20;
			titlebar.setRect(0, 0, width, 0);
			text.setPos( titlebar.left(), titlebar.bottom() + 2*GAP );
			text.maxWidth(width);
		}

		bringToFront(titlebar);

		resize( width, (int)text.bottom() + 2 );
	}

	private void layoutFpsDialogue(Component titlebar, String message) {
		int width = Math.min(WIDTH_MAX, Math.max(88, PixelScene.uiCamera.width - 28));
		int maxHeight = Math.max(64, PixelScene.uiCamera.height - 32);
		int margin = 7;
		int innerWidth = width - 2 * margin;
		titlebar.setRect(margin, margin, innerWidth, 0);
		if (titlebar instanceof IconTitle) ((IconTitle)titlebar).color(TITLE_COLOR);
		add(titlebar);

		RenderedTextBlock body = PixelScene.renderTextBlock(7);
		if (!useHighlighting()) body.setHightlighting(false);
		body.text(message, innerWidth - 3);
		body.hardlight(0xE1EAE4);
		Component content = new Component();
		content.add(body);
		content.setSize(innerWidth, body.height() + 1);
		ScrollPane scroll = new ScrollPane(content);
		add(scroll);
		float top = titlebar.bottom() + 6;
		float height = Math.min(content.height(), Math.max(12, maxHeight - top - 30));

		StyledButton close = new StyledButton(Chrome.Type.GREY_BUTTON_TR,
				Messages.get(RustFpsScene.class, "dungeon_close"), 7) {
			@Override protected void onClick() { WndTitledMessage.this.hide(); }
		};
		close.textColor(TITLE_COLOR);
		close.setRect(margin, top + height + 5, innerWidth, 19);
		add(close);
		resize(width, (int)Math.ceil(close.bottom() + margin));
		scroll.setRect(margin, top, innerWidth, height);
	}

	protected boolean useHighlighting(){
		return true;
	}

	protected float targetHeight() {
		return PixelScene.MIN_HEIGHT_L - 10;
	}
}
