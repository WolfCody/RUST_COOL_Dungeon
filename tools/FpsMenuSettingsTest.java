// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.badlogic.gdx.Gdx;
import com.badlogic.gdx.audio.Sound;
import com.watabou.noosa.audio.Sample;
import com.shatteredpixel.shatteredpixeldungeon.Chrome;
import com.shatteredpixel.shatteredpixeldungeon.windows.WndHeroInfo;
import com.shatteredpixel.shatteredpixeldungeon.windows.WndGameInProgress;
import com.shatteredpixel.shatteredpixeldungeon.windows.WndOptions;
import com.shatteredpixel.shatteredpixeldungeon.ui.RedButton;
import com.shatteredpixel.shatteredpixeldungeon.windows.WndChallenges;
import com.shatteredpixel.shatteredpixeldungeon.sprites.ItemSpriteSheet;
import com.shatteredpixel.shatteredpixeldungeon.sprites.WatchIcons;
import com.shatteredpixel.shatteredpixeldungeon.items.F1;
import com.shatteredpixel.shatteredpixeldungeon.GamesInProgress;
import com.watabou.utils.FileUtils;
import com.watabou.utils.Bundle;
import com.shatteredpixel.shatteredpixeldungeon.Badges;
import com.shatteredpixel.shatteredpixeldungeon.Badges.Badge;
import com.shatteredpixel.shatteredpixeldungeon.effects.BadgeBanner;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.HeroClass;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.shatteredpixel.shatteredpixeldungeon.ui.OperatorPortrait;
import com.shatteredpixel.shatteredpixeldungeon.ui.TitleBackground;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;
import com.shatteredpixel.shatteredpixeldungeon.messages.Messages;
import com.shatteredpixel.shatteredpixeldungeon.messages.Languages;
import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.watabou.noosa.Group;
import com.badlogic.gdx.graphics.GL20;
import com.badlogic.gdx.graphics.g2d.BitmapFont;
import com.badlogic.gdx.graphics.g2d.freetype.FreeTypeFontGenerator;
import com.shatteredpixel.shatteredpixeldungeon.windows.WndSettings;
import com.watabou.glwrap.Texture;
import com.watabou.gltextures.TextureCache;
import com.badlogic.gdx.graphics.Pixmap;
import com.watabou.noosa.Game;
import com.watabou.noosa.RenderedText;
import com.watabou.utils.PlatformSupport;
import java.lang.reflect.Proxy;

import static com.shatteredpixel.shatteredpixeldungeon.scenes.FpsCampaignDialogueTest.*;

public final class FpsMenuSettingsTest {
    private static void dismissalKeepsScene(PixelScene menu) throws Exception {
        scene(menu);
        field(Game.class, "sceneClass").set(null, menu.getClass());
        menu.create();
        TitleScene.openSettings();
        WndSettings settings = members(menu).stream().filter(WndSettings.class::isInstance)
                .map(WndSettings.class::cast).findFirst().orElseThrow();
        Group console = (Group)members(settings).stream().filter(g -> g.getClass().getSimpleName().equals("WolfSettings"))
                .findFirst().orElseThrow();
        check(console.visible && console.active, "Operator panel must open first");
        Group about = (Group)members(console).stream().filter(g -> g.getClass().getSimpleName().equals("Row"))
                .reduce((left,right) -> right).orElseThrow();
        var click = about.getClass().getDeclaredMethod("onClick");
        click.setAccessible(true);
        click.invoke(about);
        var info = (com.shatteredpixel.shatteredpixeldungeon.ui.Window)members(menu).stream()
                .filter(g -> g.getClass().getSimpleName().equals("About")).findFirst().orElseThrow();
        info.onBackPressed();
        settings.onBackPressed();
        check(Game.scene() == menu && !Game.switchingScene() && !members(menu).contains(settings),
                "Closing front-menu settings must remove only the overlay");
        menu.destroy();
    }

    private static void atlasUploadInvalidatesCachedBinding() {
        GL20 previous = Gdx.gl20;
        int[] actual = {0};
        Gdx.gl20 = Gdx.gl = (GL20) Proxy.newProxyInstance(GL20.class.getClassLoader(),
                new Class<?>[] {GL20.class}, (proxy, method, args) -> {
                    if (method.getName().equals("glBindTexture")) actual[0] = (int) args[1];
                    return method.invoke(previous, args);
                });
        PlatformSupport platform = Game.platform;
        try {
            Game.platform = new PlatformSupport() {
                public void updateDisplaySize() {}
                public void updateSystemUI() {}
                public boolean supportsVibration() { return false; }
                public void setupFontGenerators(int pageSize, boolean systemFont) {}
                protected FreeTypeFontGenerator getGeneratorForString(String input) { return null; }
                public String[] splitforTextBlock(String text, boolean multiline) { return new String[] {text}; }
                public BitmapFont getFont(int size, String text, boolean flipped, boolean border) {
                    // LibGDX bypasses Noosa's cache during incremental glyph texture uploads.
                    Gdx.gl.glBindTexture(GL20.GL_TEXTURE_2D, 87);
                    return platform.getFont(size, text, flipped, border);
                }
            };
            Texture background = new Texture();
            background.id = 42;
            Texture.clear();
            background.bind();
            check(actual[0] == 42, "Initial background bind");
            new RenderedText("Settings", 8);
            check(actual[0] != 42, "Font path must simulate a foreign bind");
            background.bind();
            check(actual[0] == 42, "Background must not sample the glyph atlas");
        } finally {
            Game.platform = platform;
            Gdx.gl = Gdx.gl20 = previous;
            Texture.clear();
        }
    }

    private static void watchArchive() {
        WatchArchive log = new WatchArchive();
        for (Languages lang : new Languages[]{Languages.RUSSIAN, Languages.ENGLISH}) {
            Messages.setup(lang);
            var calls = new java.util.HashSet<String>();
            var endings = new java.util.HashSet<String>();
            for (HeroClass role : HeroClass.values()) {
                log.tune(1, false, false, role.operatorId);
                check(log.entry.length() > 60 && calls.add(log.entry), "operator recording");
                check(!log.hasNext() && !log.hasPrevious() && !log.reading, "future entry leaked");
                for (boolean freed : new boolean[]{false, true}) {
                    log.tune(26, true, freed, role.operatorId);
                    check(endings.add(log.entry) && !log.entry.contains(Messages.NO_TEXT_FOUND), "personal ending");
                }
            }
            check(WatchArchive.signalAt(1) && WatchArchive.signalAt(11) && !WatchArchive.signalAt(10), "signal");
            log.tune(26, false, false, 7);
            check(log.toggle.contains("7/8") && log.heading(33).contains("33"), "court page");
            check(!log.touch(500, 460, 1000, 1000), "supply blocked");
            check(log.touch(620, 220, 1000, 1000) && log.reading && !log.hasNext(), "channel switch");
            check(log.touch(500, 460, 1000, 1000) && log.touch(500, 580, 1000, 1000), "accidental purchase");
            for (int page = 7; page >= 1; page--) {
                check(log.heading(33).contains(page + "/7") && log.entry.length() > 60
                        && !log.heading(33).contains(Messages.NO_TEXT_FOUND), "page " + page);
                check((lang == Languages.RUSSIAN) == log.entry.matches(".*[А-Яа-я].*"), "translation");
                log.touch(360, 595, 1000, 1000);
            }
            log.touch(600, 595, 1000, 1000);
            check(log.heading(33).contains("2/7"), "next");
            check(log.touch(620, 220, 1000, 1000) && !log.reading && log.heading(15).contains("15"), "resupply");
            log.tune(26, true, false, 7);
            String ash = log.entry;
            log.tune(26, true, true, 7);
            check(!log.entry.equals(ash) && log.entry.length() > 60 && ash.length() > 60, "epilogue");
        }
    }

    private static void insignia() {
        var legacy = new java.util.HashSet<Badge>();
        legacy.add(Badge.BOSS_SLAIN_3_GLADIATOR);
        legacy.add(Badge.VICTORY_ALL_CLASSES);
        Bundle save = new Bundle();
        Badges.store(save, legacy);
        var restored = Badges.restore(save);
        check(restored.containsAll(legacy) && restored.contains(Badge.THIRD_BORE)
                && !restored.contains(Badge.THIRD_WOLF), "legacy roster credit");
        Badges.loadGlobal();
        for (Languages lang : new Languages[]{Languages.RUSSIAN, Languages.ENGLISH}) {
            Messages.setup(lang);
            var ids = new java.util.HashSet<Integer>();
            for (Badge badge : Badge.values()) {
                if (badge.type == Badges.BadgeType.HIDDEN) continue;
                check(!badge.title().contains(Messages.NO_TEXT_FOUND)
                        && !badge.desc().contains(Messages.NO_TEXT_FOUND), "badge strings " + badge);
                var icon = BadgeBanner.image(badge.image);
                check(ids.add(badge.image) && icon.width() == 16 && icon.height() == 16
                        && icon.texture.width == 256 && icon.texture.height == 128, "atlas " + badge);
                check(icon.texture.getPixel((badge.image % 16) * 16 + 5,
                        (badge.image / 16) * 16 + 1) == 0xff081417, "native frame " + badge);
                icon.destroy();
            }
            check(Badges.archiveCount().endsWith("/99"), "hidden flags counted");
            check(ids.size() == 99, "visible campaign badge count " + ids.size());
            for (Badge b : new Badge[]{Badge.BOSS_SLAIN_1_ALL_CLASSES, Badge.BOSS_SLAIN_3_ALL_SUBCLASSES,
                    Badge.VICTORY_ALL_CLASSES}) {
                if (!Badges.isUnlocked(b)) check(Badges.showCompletionProgress(b).contains("/ 7"), "roster " + b);
            }
        }
        System.out.println("PASS 99 field insignia, localization and legacy progress");
    }

    private static void operators() {
        String[] russian = {"Бур","Искра","Шорох","Полярка","Срез","Иней","волк-оператор"};
        String[] english = {"Bore","Spark","Rustle","Polar","Shear","Rime","wolf operator"};
        for (Languages lang : Languages.values()) {
            Messages.setup(lang);
            for (HeroClass role : HeroClass.values()) {
                String expected = (lang == Languages.RUSSIAN ? russian : english)[role.ordinal()];
                check(expected.equals(role.title()), "legacy class title in " + lang + " " + role);
                check(role.desc().split("\n\n").length == 3 && !role.shortDesc().isEmpty(),
                        "translated roster " + lang + " " + role);
                for (int i=0; i<15; i++) {
                    String node = com.shatteredpixel.shatteredpixeldungeon.ui.OperatorTraining.name(role,i);
                    check(!node.contains(Messages.NO_TEXT_FOUND), "missing training node " + lang);
                }
                check(!Messages.get(WndHeroInfo.class,"training").contains(Messages.NO_TEXT_FOUND),
                        "missing profile tab " + lang);
                if (role.ordinal() >= 1 && role.ordinal() <= 5) {
                    var badge = com.shatteredpixel.shatteredpixeldungeon.Badges.Badge.valueOf("UNLOCK_"+role.name());
                    check(badge.title().contains(Messages.titleCase(role.title()))
                            && badge.desc().equals(role.unlockRequirement().replace("_","")),
                            "legacy unlock announcement " + lang + " " + role);
                }
            }
        }
        Messages.setup(Languages.ENGLISH);
        var colors = new java.util.HashSet<Integer>();
        for (int mode : new int[]{8,9,11,17}) {
            float[] packet = com.shatteredpixel.shatteredpixeldungeon.utils.RustTitleBridge.layout(
                    new float[]{320,180,4,2,4,2,mode});
            check(packet != null && packet[2] > 0, "roster JNI layout");
        }
        int[] weapons = {1, 3, 2, 4, 7, 5, 0};
        for (HeroClass role : HeroClass.values()) {
            GamesInProgress.selectedClass = role;
            initFloor(1, 1024);
            for (Languages lang : new Languages[]{Languages.RUSSIAN, Languages.ENGLISH}) {
                Messages.setup(lang);
                check(role.desc().split("\n\n").length == 3 && !role.shortDesc().isEmpty(), "operator profile " + role);
            }
            var portrait = OperatorPortrait.badge(role);
            check(colors.add(OperatorPortrait.accent(role)), "repeated accent");
            check(portrait.texture.width == 1536 && Math.abs(portrait.width - 380) < .1f, "atlas dimensions");
            check(portrait.width() <= 16.1f && portrait.height() <= 16.1f, "oversized badge");
            OperatorPortrait.show(portrait, role);
            check(portrait.frame().right <= 1 && portrait.frame().bottom <= 1, "portrait outside atlas");
            try (RustFpsBridge bridge = new RustFpsBridge(FpsLevelSnapshot.captureCurrentFloor())) {
                bridge.bindOperator(role.operatorId, null);
                var owner = com.shatteredpixel.shatteredpixeldungeon.Dungeon.hero;
                owner.lvl=1;
                int[] preview = RustFpsBridge.previewFieldTree(role.operatorId);
                check(java.util.Arrays.equals(preview, bridge.fieldTree(owner,-1)), "preview mismatch");
                check(preview[0]==0 && preview[1]==1 && owner.fpsTraining==0, "fresh training preview");
                int focus=0;
                for (int i=0;i<15;i++) focus+=preview[2+7*i+6];
                check(focus==2, "two specialties per operator");
                check(bridge.fieldTree(owner,3)[0]==0,"locked node");
                check(bridge.fieldTree(owner,0)[0]==1,"first point");
                check(bridge.fieldTree(owner,0)[1]==0 && owner.fpsTraining==1,"budget");
                owner.lvl=2;
                var panel=bridge.fieldTree(owner,1);
                check(panel[0]==5,"branch");
                check(panel.length == 109 && panel[108] == 2, "refund permission");
                check(bridge.fieldTree(owner,-2)[0]==5, "parent with child");
                check(bridge.fieldTree(owner,-3)[1]==1 && owner.fpsTraining==1,"refund branch");
                panel=bridge.fieldTree(owner,1);
                new OperatorTreeWindow(bridge,owner,panel).destroy();
                int[] saved = bridge.campaignLoadout();
                check(saved[1] == weapons[role.ordinal()], "wrong weapon for " + role);
                saved[1] = 6;
                saved[2] = 7;
                bridge.bindOperator(role.operatorId, saved);
                if (role.operatorId == 5) saved[1] = 7; // Migrate an old sword slot to the katana.
                check(java.util.Arrays.equals(bridge.campaignLoadout(), saved), "lost saved ammo or selected weapon");
            }
        }
    }

    @SuppressWarnings("unchecked")
    private static void sampleLifecycle() throws Exception {
        Sample bank = Sample.INSTANCE;
        float elapsed = Game.elapsed;
        boolean enabled = bank.isEnabled();
        int[] counts = new int[2];
        Sound sound = (Sound) Proxy.newProxyInstance(Sound.class.getClassLoader(), new Class<?>[]{Sound.class},
                (proxy, call, args) -> {
                    if (call.getName().equals("play")) return (long) ++counts[0];
                    if (call.getName().equals("dispose")) counts[1]++;
                    return null;
                });
        try {
            bank.enable(true);
            Game.elapsed = 0.125f;
            var ids = (java.util.Map<Object, Sound>)field(Sample.class, "ids").get(bank);
            ids.put("tone", sound);
            bank.playDelayed("tone", 0.25f);
            bank.playDelayed("tone", 0.25f);
            bank.update();
            check(counts[0] == 0, "early delayed sound");
            bank.update();
            check(counts[0] == 2, "simultaneous sounds");
            bank.load(new String[]{"pending", "pending"});
            bank.playDelayed("tone", 0.1f);
            bank.reset();
            check(counts[1] == 1 && ((java.util.Collection<?>)field(Sample.class, "loadingQueue").get(bank)).isEmpty(),
                    "stale sounds after reset");
            ids.put("tone", sound);
            bank.update();
            check(counts[0] == 2, "old delayed sound replayed after reset");
        } finally {
            bank.reset();
            bank.enable(enabled);
            Game.elapsed = elapsed;
        }
    }

    private static void cachedArt() throws Exception {
        for (boolean night : new boolean[]{false, true}) {
            var factory = night ? method(TitleBackground.class, "texture") : method(Chrome.class, "windowSkin");
            Pixmap first = (Pixmap)factory.invoke(null);
            check(first != null && factory.invoke(null) == first, "art not reused");
            TextureCache.remove(first);
            check(first.isDisposed(), "evicted pixels leaked");
            Pixmap next = (Pixmap)factory.invoke(null);
            check(next != first && !next.isDisposed() && TextureCache.contains(next), "art not restored");
        }
    }

    private static void saveSafety() throws Exception {
        String nested = "recovery/depth/test.dat";
        Bundle old = new Bundle();
        old.put("version", 1);
        FileUtils.bundleToFile(nested + ".spdtmp", old);
        check(FileUtils.cleanTempFiles("recovery"), "nested recovery missed");
        check(FileUtils.bundleFromFile(nested).getInt("version") == 1, "first save lost");
        old.put("version", 2);
        FileUtils.bundleToFile(nested, old);
        FileUtils.overwriteFile(nested + ".spdtmp", 4);
        FileUtils.cleanTempFiles("recovery");
        check(FileUtils.bundleFromFile(nested).getInt("version") == 2, "bad temp replaced save");

        FileUtils.bundleToFile(GamesInProgress.gameFile(2), old);
        FileUtils.overwriteFile(GamesInProgress.gameFile(3), 4);
        FileUtils.overwriteFile(GamesInProgress.gameFile(4) + ".spdtmp", 4);
        FileUtils.overwriteFile(GamesInProgress.gameFile(5), 1);
        for (int i = 2; i <= 5; i++) GamesInProgress.setUnknown(i);
        var list = GamesInProgress.catalog();
        check(list.firstEmpty == 5 && list.unavailable == 28, "overwriting unavailable saves");
        for (int i = 5; i <= GamesInProgress.MAX_SLOTS; i++) GamesInProgress.set(i);
        check(GamesInProgress.firstEmpty() == -1, "full list accepted new game");
        for (int i = 2; i <= GamesInProgress.MAX_SLOTS; i++) {
            FileUtils.deleteFile(GamesInProgress.gameFile(i));
            GamesInProgress.setUnknown(i);
        }
        FileUtils.deleteFile(GamesInProgress.gameFile(4) + ".spdtmp");
    }

    public static void main(String[] args) throws Exception {
        boot(args[0]);
        insignia();
        BladeAtlas steel = new BladeAtlas();
        check(steel.isManaged() && steel.disposePixmap(), "weapon texture lifecycle");
        for (int upload = 0; upload < 2; upload++) {
            steel.prepare();
            Pixmap pixels = steel.consumePixmap();
            check(pixels.getPixels().capacity() == 983040 && pixels.getPixel(32,32) == 0x3a3a42ff
                    && !steel.isPrepared(), "weapon atlas upload or context restore");
            pixels.dispose();
        }
        sampleLifecycle();
        cachedArt();
        for (int expected : new int[]{720,960,1280,480}) {
            check(SPDSettings.wolfWorldWidth()==expected, "3D resolution preset");
            check(LabPhotoSize.height(expected,2048,921)==Math.round(expected*921f/2048f),
                    "ultrawide aspect");
            SPDSettings.cycleWolfResolution();
        }
        dismissalKeepsScene(new TitleScene());
        dismissalKeepsScene(new WelcomeScene());
        atlasUploadInvalidatesCachedBinding();
        operators();
        GamesInProgress.selectedClass = HeroClass.WOLF_OPERATOR;
        initFloor(1, 1024);
        GamesInProgress.set(1);
        saveSafety();
        HeroSelectScene roster = new HeroSelectScene();
        scene(roster);
        field(Game.class, "sceneClass").set(null, roster.getClass());
        roster.create();
        int seen = 0;
        for (var child : members(roster)) {
            if (child instanceof com.shatteredpixel.shatteredpixeldungeon.ui.StyledButton
                    && child.getClass().getSimpleName().equals("HeroBtn")) {
                var button = (com.shatteredpixel.shatteredpixeldungeon.ui.StyledButton)child;
                check(Math.abs(button.icon().width() - button.width() + 2) < .1f
                        && Math.abs(button.icon().height() - button.height() + 2) < .1f, "portrait inset");
                seen++;
            }
        }
        check(seen == 7, "missing portraits");
        var landscape = new TitleBackground(420, 180);
        var portrait = new TitleBackground(180, 420);
        var sky = (com.watabou.noosa.Image)members(landscape).get(0);
        var tall = (com.watabou.noosa.Image)members(portrait).get(0);
        check(sky.texture.width == 192 && sky.texture == tall.texture, "shared skyline");
        check(sky.width() >= 420 && tall.height() >= 420, "skyline must cover both screens");
        landscape.destroy();
        portrait.destroy();
        var panel = Chrome.get(Chrome.Type.WINDOW);
        check(panel.texture.width == 64 && panel.texture.height == 74, "missing Rust skin");
        check(panel.marginHor() == 12 && panel.marginVer() == 12, "dialog margins");
        for (var type : Chrome.Type.values()) {
            check(Chrome.get(type).texture == panel.texture, "unshared skin " + type);
        }
        check(panel.texture.getPixel(12,22) == 0xffff8278, "erase warning edge");
        for (var hero : HeroClass.values()) {
            var record = new com.shatteredpixel.shatteredpixeldungeon.Rankings.Record();
            record.heroClass = hero;
            record.herolevel = 12;
            record.customSeed = "";
            var row = new RankingsScene.Record(0, false, record);
            row.setRect(0, 0, 160, 18);
            var badge = (com.watabou.noosa.Image)field(row.getClass(), "classIcon").get(row);
            check(Math.abs(badge.width()-16) < .1f && badge.x < 160, "ranking avatar overflow");
            row.destroy();
            for (Languages lang : new Languages[]{Languages.RUSSIAN, Languages.ENGLISH}) {
                Messages.setup(lang);
                var info = new WndHeroInfo(hero);
                roster.add(info);
                info.select(1);
                var pane = (com.shatteredpixel.shatteredpixeldungeon.ui.ScrollPane)
                        field(info.getClass(), "trainingPane").get(info);
                var content = pane.content();
                var rims = (com.watabou.noosa.ColorBlock[])field(content.getClass(),"rims").get(content);
                var detail = (com.shatteredpixel.shatteredpixeldungeon.ui.RenderedTextBlock)
                        field(content.getClass(),"detail").get(content);
                check(pane.visible && pane.active && rims.length==15, "field tree tab");
                for (int i=0;i<rims.length;i++) {
                    pane.onClick(rims[i].x+4,rims[i].y+4);
                    String name=com.shatteredpixel.shatteredpixeldungeon.ui.OperatorTraining.name(hero,i);
                    check(detail.text().startsWith(name), "preview selection " + hero + " " + i);
                    check(detail.bottom()<=content.height(), "skill description clipped");
                }
                info.select(0);
                check(!pane.visible && !pane.active, "hidden training tab");
                info.onBackPressed();
            }
        }
        var challenges = new WndChallenges(0, false);
        roster.add(challenges);
        challenges.onBackPressed();
        System.out.println("PASS shared Rust skin, all operator profiles, field tree preview and challenges");
        var saved = GamesInProgress.check(1);
        var details = new WndGameInProgress(1);
        roster.add(details);
        var erase = members(details).stream().filter(RedButton.class::isInstance)
                .reduce((a,b) -> b).orElseThrow();
        method(erase.getClass(), "onClick").invoke(erase);
        var prompt = members(roster).stream().filter(WndOptions.class::isInstance)
                .map(WndOptions.class::cast).findFirst().orElseThrow();
        check((boolean)method(prompt.getClass(), "destructive", int.class).invoke(prompt, 0),
                "erase confirmation must be marked");
        var cancel = members(prompt).stream().filter(RedButton.class::isInstance)
                .reduce((a,b) -> b).orElseThrow();
        method(cancel.getClass(), "onClick").invoke(cancel);
        check(GamesInProgress.check(1) == saved && !members(roster).contains(prompt), "cancel lost save");
        details.onBackPressed();
        GamesInProgress.setUnknown(1);
        System.out.println("PASS save details and erase cancellation");
        roster.destroy();
        System.out.println("PASS seven full-tile roster portraits");
        watchArchive();
        boolean[] used = new boolean[32];
        for (int image=0; image<512; image++) {
            int id = WatchIcons.index(null, image);
            if (id < 0) continue;
            check(!used[id] && WatchIcons.x(id) <= 192 && WatchIcons.y(id) <= 448, "inventory UV");
            used[id] = true;
        }
        for (boolean cell : used) check(cell, "unused inventory cell");
        for (int image : new int[]{ItemSpriteSheet.WATERSKIN, ItemSpriteSheet.AK102,
                ItemSpriteSheet.RUST_RADIO, ItemSpriteSheet.RUST_MEDKIT, ItemSpriteSheet.RUST_ALE,
                ItemSpriteSheet.RUST_GREEN_WOLF, ItemSpriteSheet.EXOTIC_CRIMSON}) {
            check(WatchIcons.index(null, image) == -1, "protected appearance changed");
        }
        check(WatchIcons.index(new F1(), ItemSpriteSheet.BOMB) == -1, "F1 must retain its icon");
        for (int p = 0; p < 12; p++) {
            check(WatchIcons.index(null, ItemSpriteSheet.POTION_CRIMSON+p) == p+16,"potion appearance");
        }
        System.out.println("PASS menu Settings dismissal and post-atlas background texture binding");
    }
}
