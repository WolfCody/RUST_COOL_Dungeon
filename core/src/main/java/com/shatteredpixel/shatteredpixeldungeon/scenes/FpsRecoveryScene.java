package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.GamesInProgress;
import com.shatteredpixel.shatteredpixeldungeon.ShatteredPixelDungeon;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.Hero;
import com.shatteredpixel.shatteredpixeldungeon.items.Ankh;
import com.shatteredpixel.shatteredpixeldungeon.levels.Level;
import com.shatteredpixel.shatteredpixeldungeon.levels.features.Chasm;
import com.shatteredpixel.shatteredpixeldungeon.ui.Window;
import com.shatteredpixel.shatteredpixeldungeon.windows.WndError;
import com.shatteredpixel.shatteredpixeldungeon.windows.WndResurrect;
import com.watabou.noosa.Game;

/** Transient black screen hosting only the original landing math or Ankh UI.
 * Never creates a tilemap, sprite graph, world camera or classic actor thread. */
public final class FpsRecoveryScene extends PixelScene {
    private Level level;
    private Hero hero;
    private Chasm.Falling falling;
    private boolean landingPending;

    @Override public void create() {
        super.create();
        level = Dungeon.level;
        hero = Dungeon.hero;
        if (hero == null || level == null) {
            ShatteredPixelDungeon.switchNoFade(TitleScene.class);
            return;
        }
        falling = hero.buff(Chasm.Falling.class);
        landingPending = falling != null;
        if (landingPending) {
            CampaignFloorArrival.prepareForFps();
        } else if (hero.HP <= 0) {
            showResurrectionOrTitle();
        } else {
            resumeFps();
        }
    }

    @Override public synchronized void update() {
        super.update();
        if (falling != null && !Game.switchingScene()) {
            Chasm.Falling once = falling;
            falling = null;
            // One synchronous legacy buff; no actor scheduler is started.
            if (Dungeon.level == level && Dungeon.hero == hero) once.act();
        }
    }

    @Override public synchronized void draw() {
        com.badlogic.gdx.Gdx.gl.glClearColor(0f, 0f, 0f, 1f);
        com.badlogic.gdx.Gdx.gl.glClear(com.badlogic.gdx.graphics.GL20.GL_COLOR_BUFFER_BIT);
        if (!landingPending && !Game.switchingScene()) super.draw();
    }

    @Override public synchronized void onPause() {
        if (!landingPending && Dungeon.level == level && Dungeon.hero == hero) saveRecovery();
        super.onPause();
    }

    private void saveRecovery() {
        try {
            Dungeon.saveAll();
            com.shatteredpixel.shatteredpixeldungeon.Badges.saveGlobal();
            com.shatteredpixel.shatteredpixeldungeon.journal.Journal.saveGlobal();
        } catch (java.io.IOException error) {
            ShatteredPixelDungeon.reportException(error);
        }
    }

    void finishLanding(Level landed, Hero owner) {
        if (landed != level || owner != hero || Dungeon.level != level
                || Dungeon.hero != hero || Game.switchingScene()) return;
        landingPending = false;
        saveRecovery();
        if (hero.HP > 0) resumeFps();
        else if (WndResurrect.instance == null) showResurrectionOrTitle();
        // The original death callback already queues an Ankh window if needed.
    }

    private void resumeFps() {
        if (!RustFpsScene.enterFromCurrentLevel()) {
            addToFront(new WndError("Unable to resume the 3D floor. Your save has been retained.") {
                @Override public void hide() {
                    super.hide();
                    ShatteredPixelDungeon.switchNoFade(TitleScene.class);
                }
            });
        }
    }

    private void showResurrectionOrTitle() {
        if (hero != null && GamesInProgress.gameExists(GamesInProgress.curSlot)) {
            for (Ankh ankh : hero.belongings.getAllItems(Ankh.class)) {
                if (!ankh.isBlessed()) {
                    addToFront(new WndResurrect(ankh));
                    return;
                }
            }
        }
        ShatteredPixelDungeon.switchNoFade(TitleScene.class);
    }

    static boolean showWindow(Window window) {
        if (!(Game.scene() instanceof FpsRecoveryScene)) return false;
        FpsRecoveryScene scene = (FpsRecoveryScene) Game.scene();
        if (Game.switchingScene()) window.destroy();
        else scene.addToFront(window);
        return true;
    }

    @Override protected void onBackPressed() {
        // A landing or Ankh choice must finish before leaving the campaign.
        if (!landingPending && hero != null && hero.HP > 0) resumeFps();
    }
}
