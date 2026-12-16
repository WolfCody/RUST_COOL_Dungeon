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

package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.Assets;
import com.shatteredpixel.shatteredpixeldungeon.Badges;
import com.shatteredpixel.shatteredpixeldungeon.Chrome;
import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.GamesInProgress;
import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.shatteredpixel.shatteredpixeldungeon.ShatteredPixelDungeon;
import com.shatteredpixel.shatteredpixeldungeon.effects.BannerSprites;
import com.shatteredpixel.shatteredpixeldungeon.effects.Fireball;
import com.shatteredpixel.shatteredpixeldungeon.messages.Languages;
import com.shatteredpixel.shatteredpixeldungeon.messages.Messages;
import com.shatteredpixel.shatteredpixeldungeon.sprites.CharSprite;
import com.shatteredpixel.shatteredpixeldungeon.ui.ExitButton;
import com.shatteredpixel.shatteredpixeldungeon.ui.IconButton;
import com.shatteredpixel.shatteredpixeldungeon.ui.Icons;
import com.shatteredpixel.shatteredpixeldungeon.ui.StyledButton;
import com.shatteredpixel.shatteredpixeldungeon.ui.TitleBackground;
import com.shatteredpixel.shatteredpixeldungeon.ui.RenderedTextBlock;
import com.shatteredpixel.shatteredpixeldungeon.utils.WolfTitleBridge;
import com.shatteredpixel.shatteredpixeldungeon.windows.WndJournal;
import com.shatteredpixel.shatteredpixeldungeon.windows.WndWolfLab;
import com.shatteredpixel.shatteredpixeldungeon.windows.WndSettings;
import com.shatteredpixel.shatteredpixeldungeon.windows.WndVictoryCongrats;
import com.watabou.glwrap.Blending;
import com.watabou.input.PointerEvent;
import com.watabou.noosa.BitmapText;
import com.watabou.noosa.Camera;
import com.watabou.noosa.Game;
import com.watabou.noosa.Image;
import com.watabou.noosa.PointerArea;
import com.watabou.noosa.audio.Music;
import com.watabou.noosa.tweeners.Tweener;
import com.watabou.utils.ColorMath;
import com.watabou.utils.DeviceCompat;
import com.watabou.utils.GameMath;
import com.watabou.utils.RectF;
import com.watabou.utils.PlatformSupport;

public class TitleScene extends PixelScene {

	static final String PROJECT_URL = "https://github.com/WolfCody/RUST_COOL_Dungeon";

	private Image title;
	private Fireball leftFB;
	private Fireball rightFB;
	private Image signs;

	private StyledButton btnPlay;
	private StyledButton btnFpsMode;
	private StyledButton btnLab;
	private StyledButton btnRankings;
	private StyledButton btnJournal;
	private StyledButton btnReleases;
	private StyledButton btnSettings;
	private StyledButton btnAbout;

	private BitmapText version;
	private IconButton btnFade;
	private ExitButton btnExit;
	private WolfTitleArt wolfArt;
	private RenderedTextBlock wolfHeading, wolfSubtitle;
	private StyledButton wolfExit, wolfBadges, wolfNewHero;
	private float[] wolfLayout;

	@Override
	public void create() {
		
		super.create();

		Music.INSTANCE.playTracks(
				new String[]{Assets.Music.THEME_1, Assets.Music.THEME_2},
				new float[]{1, 1},
				false);

		uiCamera.visible = false;
		
		int w = Camera.main.width;
		int h = Camera.main.height;

		RectF insets = getCommonInsets();

		RectF safe = Game.platform.getSafeInsets(PlatformSupport.INSET_ALL).scale(1f/defaultZoom);
		wolfLayout = WolfTitleBridge.layout(w, h, safe.left, safe.top, safe.right, safe.bottom);
		if (wolfLayout != null) {
			try {
				wolfArt = new WolfTitleArt(w, h);
				add(wolfArt);
			} catch (LinkageError | RuntimeException unavailable) {
				wolfLayout = null;
			}
		}
		if (wolfLayout == null) add(new TitleBackground(w, h));

		w -= insets.left + insets.right;
		h -= insets.top + insets.bottom;

		boolean wide = landscape();
		float topRegion = 0f;
		if (wolfLayout != null) {
			wolfHeading = renderTextBlock("WOLF // RUST DUNGEON", 16);
			wolfHeading.hardlight(0xE5D8BE);
			wolfHeading.maxWidth((int)wolfLayout[46]);
			wolfHeading.setPos(wolfLayout[44], wolfLayout[45]);
			add(wolfHeading);
			wolfSubtitle = renderTextBlock("BODYCAM / FIELD TERMINAL", 8);
			wolfSubtitle.hardlight(0x85A9A2);
			wolfSubtitle.maxWidth((int)wolfLayout[46]);
			wolfSubtitle.setPos(wolfLayout[44], wolfHeading.bottom() + 3);
			add(wolfSubtitle);
		} else {
		title = BannerSprites.get( landscape() ? BannerSprites.Type.TITLE_LAND : BannerSprites.Type.TITLE_PORT);
		add( title );

		topRegion = TitleMenuLayout.bannerRegion(h, title.height(), wide);

		title.x = insets.left + (w - title.width()) / 2f;
		title.y = insets.top + 2 + (topRegion - title.height()) / 2f;

		align(title);

		if (landscape()){
			leftFB = placeTorch(title.x + 30, title.y + 35);
			rightFB = placeTorch(title.x + title.width - 30, title.y + 35);
		} else {
			leftFB = placeTorch(title.x + 16, title.y + 70);
			rightFB = placeTorch(title.x + title.width - 16, title.y + 70);
		}

		signs = new Image(BannerSprites.get( landscape() ? BannerSprites.Type.TITLE_GLOW_LAND : BannerSprites.Type.TITLE_GLOW_PORT)){
			private float time = 0;
			@Override
			public void update() {
				super.update();
				am = Math.max(0f, (float)Math.sin( time += Game.elapsed ));
				am = Math.min(am, title.am);
				if (time >= 1.5f*Math.PI) time = 0;
			}
			@Override
			public void draw() {
				Blending.setLightMode();
				super.draw();
				Blending.setNormalMode();
			}
		};
		signs.x = title.x + (title.width() - signs.width())/2f;
		signs.y = title.y;
		add( signs );
		}

		final Chrome.Type GREY_TR = Chrome.Type.GREY_BUTTON_TR;
		
		btnPlay = new WolfButton(GREY_TR, Messages.get(this,
				wolfLayout != null && !GamesInProgress.checkAll().isEmpty() ? "continue_run" : "enter")){
			@Override
			protected void activate() {
				if (GamesInProgress.checkAll().size() == 0){
					GamesInProgress.selectedClass = null;
					GamesInProgress.curSlot = 1;
					ShatteredPixelDungeon.switchScene(HeroSelectScene.class);
				} else {
					ShatteredPixelDungeon.switchNoFade( StartScene.class );
				}
			}
			
			@Override
			protected boolean onLongClick() {
				//making it easier to start runs quickly while debugging
				if (DeviceCompat.isDebug()) {
					GamesInProgress.selectedClass = null;
					GamesInProgress.curSlot = 1;
					ShatteredPixelDungeon.switchScene(HeroSelectScene.class);
					return true;
				}
				return super.onLongClick();
			}
		};
		if (wolfLayout != null) ((WolfButton)btnPlay).primary = true;
		btnPlay.icon(Icons.get(Icons.ENTER));
		add(btnPlay);

		btnFpsMode = new WolfButton(GREY_TR, "FPS MODE"){
			@Override
			protected void activate() {
				RustFpsScene.startNewRunFromTitle();
			}
		};
		add(btnFpsMode);

		btnLab = new WolfButton(GREY_TR, "LAB", 8) {
			@Override
			protected void activate() {
				TitleScene.this.add(new WndWolfLab());
			}
		};
		add(btnLab);
		btnRankings = new WolfButton(GREY_TR,Messages.get(this, "rankings")){
			@Override
			protected void activate() {
				ShatteredPixelDungeon.switchNoFade( RankingsScene.class );
			}
		};
		btnRankings.icon(Icons.get(Icons.RANKINGS));
		add(btnRankings);
		Dungeon.daily = Dungeon.dailyReplay = false;

		btnJournal = new WolfButton(GREY_TR, Messages.get(this, "journal")){
			@Override
			protected void activate() {
				ShatteredPixelDungeon.switchNoFade( JournalScene.class );
			}
		};
		btnJournal.icon(Icons.get(Icons.JOURNAL));
		add(btnJournal);

		btnReleases = new WolfButton(GREY_TR, Messages.get(this, "releases"), 8){
			@Override
			protected void activate() {
				ShatteredPixelDungeon.platform.openURI(PROJECT_URL + "/releases");
			}
		};
		btnReleases.icon(Icons.get(Icons.CHANGES));
		add(btnReleases);

		btnSettings = new SettingsButton(GREY_TR, Messages.get(this, "settings"));
		add(btnSettings);

		btnAbout = new WolfButton(GREY_TR, Messages.get(this, "about")){
			@Override
			protected void activate() {
				ShatteredPixelDungeon.switchScene( AboutScene.class );
			}
		};
		btnAbout.icon(Icons.get(Icons.INFO));
		add(btnAbout);
		
		float buttonAreaWidth = Math.min(w, wide ? PixelScene.MIN_WIDTH_L - 6 : PixelScene.MIN_WIDTH_P - 2);
		float btnAreaLeft = insets.left + (w - buttonAreaWidth) / 2f;
		StyledButton[] buttons = {btnPlay, btnFpsMode, btnRankings, btnJournal,
				btnSettings, btnReleases, btnAbout, btnLab};
		if (wolfLayout != null) {
			for (int i = 0; i < buttons.length; i++) {
				((WolfButton)buttons[i]).action = i;
				place(buttons[i], i);
			}
			wolfBadges = new WolfButton(GREY_TR, Messages.get(WndJournal.BadgesTab.class, "title")) {
				@Override protected void activate() {
					JournalScene.openBadges();
				}
			};
			((WolfButton)wolfBadges).action = 10;
			place(wolfBadges, 10);
			add(wolfBadges);
			wolfExit = new WolfButton(GREY_TR, Messages.get(this, "exit_run_menu")) {
				@Override protected void activate() { Game.instance.finish(); }
				@Override public com.watabou.input.GameAction keyAction() {
					return com.watabou.input.GameAction.BACK;
				}
			};
			((WolfButton)wolfExit).action = 8;
			place(wolfExit, 8);
			add(wolfExit);
			wolfNewHero = new WolfButton(GREY_TR, Messages.get(HeroSelectScene.class, "title")) {
				@Override protected void activate() {
					int slot = GamesInProgress.firstEmpty();
					if (slot < 1) {
						ShatteredPixelDungeon.switchNoFade(StartScene.class);
						return;
					}
					GamesInProgress.selectedClass = null;
					GamesInProgress.curSlot = slot;
					ShatteredPixelDungeon.switchScene(HeroSelectScene.class);
				}
			};
			((WolfButton)wolfNewHero).action = 13;
			place(wolfNewHero, 13);
			add(wolfNewHero);
		} else {
		TitleMenuLayout.Box[] boxes = TitleMenuLayout.buttons(btnAreaLeft, insets.top,
				buttonAreaWidth, h, topRegion, wide);
		for (int i = 0; i < buttons.length; i++) {
			TitleMenuLayout.Box box = boxes[i];
			buttons[i].setRect(box.x, box.y, box.width, box.height);
		}
		}
		version = new BitmapText( "v" + Game.version, pixelFont);
		version.measure();
		version.hardlight( 0x888888 );
		version.x = insets.left + w - version.width() - (DeviceCompat.isDesktop() ? 4 : 8);
		version.y = insets.top + h - version.height() - (DeviceCompat.isDesktop() ? 2 : 4);
		if (wolfLayout != null) {
			version.x = wolfLayout[48];
			version.y = wolfLayout[49];
		}
		add( version );

		btnFade = new IconButton(Icons.CHEVRON.get()){
			@Override
			protected void onClick() {
				enable(false);
				parent.add(new Tweener(parent, 0.5f) {
					@Override
					protected void updateValues(float progress) {
						if (!btnFade.active) {
							uiAlpha = 1 - progress;
							updateFade();
						}
					}
				});
			}
		};
		btnFade.icon().originToCenter();
		btnFade.icon().angle = 180f;
		btnFade.setRect(btnAreaLeft + (buttonAreaWidth-16)/2, camera.main.height - 16 - insets.bottom, 16, 16);
		if (wolfLayout != null) btnFade.setRect(wolfLayout[36], wolfLayout[37], wolfLayout[38], wolfLayout[39]);
		add(btnFade);

		PointerArea fadeResetter = new PointerArea(0, 0, Camera.main.width, Camera.main.height){
			@Override
			public boolean onSignal(PointerEvent event) {
				if (event != null && event.type == PointerEvent.Type.UP && !btnPlay.active){
					parent.add(new Tweener(parent, 0.5f) {
						@Override
						protected void updateValues(float progress) {
							uiAlpha = progress;
							updateFade();
							if (progress >= 1){
								btnFade.enable(true);
							}
						}
					});
				}
				return false;
			}
		};
		add(fadeResetter);

		if (DeviceCompat.isDesktop() && wolfLayout == null) {
			btnExit = new ExitButton();
			btnExit.setPos( w - btnExit.width(), 0 );
			add( btnExit );
		}

		Badges.loadGlobal();
		if (Badges.isUnlocked(Badges.Badge.VICTORY) && !SPDSettings.victoryNagged()) {
			SPDSettings.victoryNagged(true);
			add(new WndVictoryCongrats());
		}

		fadeIn();
	}

	private float uiAlpha;

	public void updateFade() {
		float alpha = GameMath.gate(0f, uiAlpha, 1f);

		if (wolfHeading != null) {
			wolfHeading.alpha(alpha);
			wolfSubtitle.alpha(alpha);
			wolfExit.enable(alpha != 0);
			wolfExit.alpha(alpha);
			wolfBadges.enable(alpha != 0);
			wolfBadges.alpha(alpha);
			wolfNewHero.enable(alpha != 0);
			wolfNewHero.alpha(alpha);
		} else {
			title.am = alpha;
			leftFB.am = alpha;
			rightFB.am = alpha;
		}
		//signs.am = alpha; handles this itself

		btnPlay.enable(alpha != 0);
		btnFpsMode.enable(alpha != 0);
		btnLab.enable(alpha != 0);
		btnRankings.enable(alpha != 0);
		btnJournal.enable(alpha != 0);
		btnReleases.enable(alpha != 0);
		btnSettings.enable(alpha != 0);
		btnAbout.enable(alpha != 0);

		btnPlay.alpha(alpha);
		btnFpsMode.alpha(alpha);
		btnLab.alpha(alpha);
		btnRankings.alpha(alpha);
		btnJournal.alpha(alpha);
		btnReleases.alpha(alpha);
		btnSettings.alpha(alpha);
		btnAbout.alpha(alpha);

		version.alpha(alpha);
		btnFade.icon().alpha(alpha);
		if (btnExit != null){
			btnExit.enable(alpha != 0);
			btnExit.icon().alpha(alpha);
		}

	}

	private Fireball placeTorch(float x, float y ) {
		Fireball fb = new Fireball();
		fb.x = x - fb.width()/2f;
		fb.y = y - fb.height();

		align(fb);
		add( fb );
		return fb;
	}

	private void place(StyledButton button, int index) {
		int p = index * 4;
		button.setRect(wolfLayout[p], wolfLayout[p+1], wolfLayout[p+2], wolfLayout[p+3]);
	}

	private class WolfButton extends StyledButton {
		private Image skin;
		private boolean primary, down, hovered;
		private int action = -1, pressedAction = -1;
		WolfButton(Chrome.Type type, String label) { this(type, label, 9); }
		WolfButton(Chrome.Type type, String label, int size) {
			super(type, label, size);
			if (wolfArt != null) {
				skin = wolfArt.skin();
				addToBack(skin);
				bg.visible = false;
				textColor(0xDDDAD0);
			}
		}
		@Override protected void layout() {
			if (skin != null) multiline = width > 12f;
			super.layout();
			if (skin != null) {
				int row = WolfTitleBridge.nativeSkinRow(primary, down, hovered);
				skin.frame(skin.texture.uvRect(0, row * 32, 96, row * 32 + 32));
				skin.x = x;
				skin.y = y;
				skin.scale.set(width / 96f, height / 32f);
			}
		}
		@Override public void update() {
			super.update();
			if (skin != null && DeviceCompat.isDesktop() && com.badlogic.gdx.Gdx.input != null) {
				boolean next = active && hotArea.target.overlapsScreenPoint(
						com.badlogic.gdx.Gdx.input.getX(), com.badlogic.gdx.Gdx.input.getY());
				if (next != hovered) {
					hovered = next;
					layout();
				}
			}
		}
		@Override protected void onPointerDown() {
			super.onPointerDown();
			if (skin != null) {
				pressedAction = action;
				down = true;
				wolfArt.tap();
				layout();
			}
		}
		@Override protected void onPointerUp() {
			super.onPointerUp();
			if (skin != null) {
				down = false;
				layout();
			}
		}
		@Override protected final void onClick() {
			if (skin == null || WolfTitleBridge.nativeRelease(pressedAction, action)) activate();
			pressedAction = -1;
		}
		protected void activate() {}
		@Override public void alpha(float value) {
			super.alpha(value);
			if (skin != null) skin.alpha(value);
		}
	}

	private class SettingsButton extends WolfButton {

		public SettingsButton( Chrome.Type type, String label ){
			super(type, label);
			if (Messages.lang().status() == Languages.Status.X_UNFINISH){
				icon(Icons.get(Icons.LANGS));
				icon.hardlight(1.5f, 0, 0);
			} else {
				icon(Icons.get(Icons.PREFS));
			}
		}

		@Override
		public void update() {
			super.update();

			if (Messages.lang().status() == Languages.Status.X_UNFINISH){
				textColor(ColorMath.interpolate( 0xFFFFFF, CharSprite.NEGATIVE, 0.5f + (float)Math.sin(Game.timeTotal*5)/2f));
			}
		}

		@Override
		protected void activate() {
			if (Messages.lang().status() == Languages.Status.X_UNFINISH){
				WndSettings.last_index = 5;
			}
			ShatteredPixelDungeon.scene().add(new WndSettings());
		}
	}

}
