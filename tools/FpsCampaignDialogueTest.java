package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Elemental;
import com.shatteredpixel.shatteredpixeldungeon.items.quest.CeremonialCandle;
import com.shatteredpixel.shatteredpixeldungeon.*;
import com.shatteredpixel.shatteredpixeldungeon.actors.Actor;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Bleeding;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Buff;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Cripple;
import com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Paralysis;
import com.shatteredpixel.shatteredpixeldungeon.items.potions.elixirs.ElixirOfFeatherFall;
import com.shatteredpixel.shatteredpixeldungeon.levels.features.Chasm;
import com.shatteredpixel.shatteredpixeldungeon.levels.traps.GrippingTrap;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.Mob;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.npcs.*;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.shatteredpixel.shatteredpixeldungeon.items.*;
import com.shatteredpixel.shatteredpixeldungeon.levels.Level;
import com.shatteredpixel.shatteredpixeldungeon.levels.SurfaceTownLevel;
import com.shatteredpixel.shatteredpixeldungeon.levels.Terrain;
import com.shatteredpixel.shatteredpixeldungeon.ui.Window;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;
import com.shatteredpixel.shatteredpixeldungeon.windows.*;
import com.watabou.noosa.*;
import java.lang.reflect.*;
import java.util.*;
import java.nio.file.Path;
import com.badlogic.gdx.Application;
import com.badlogic.gdx.Files;
import com.badlogic.gdx.Gdx;
import com.badlogic.gdx.backends.headless.HeadlessFiles;
import com.badlogic.gdx.backends.headless.HeadlessPreferences;
import com.badlogic.gdx.backends.headless.mock.graphics.MockGraphics;
import com.badlogic.gdx.backends.headless.mock.input.MockInput;
import com.badlogic.gdx.files.FileHandle;
import com.badlogic.gdx.graphics.GL20;
import com.badlogic.gdx.graphics.g2d.BitmapFont;
import com.badlogic.gdx.graphics.g2d.freetype.FreeTypeFontGenerator;
import com.badlogic.gdx.utils.GdxNativesLoader;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.Hero;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.HeroClass;
import com.watabou.input.InputHandler;
import com.watabou.noosa.audio.Music;
import com.watabou.noosa.audio.Sample;
import com.watabou.utils.FileUtils;
import com.watabou.utils.GameSettings;
import com.watabou.utils.PlatformSupport;

public final class FpsCampaignDialogueTest {
    static ArrayDeque<Runnable> queued=new ArrayDeque<>();
    static int colorClears;
    static void check(boolean b,String why){if(!b)throw new AssertionError(why);}
    static Field field(Class<?> cls,String n)throws Exception{
        Field f=cls.getDeclaredField(n);f.setAccessible(true);return f;
    }
    static Method method(Class<?> cls,String n,Class<?>...params)throws Exception{
        Method m=cls.getDeclaredMethod(n,params);m.setAccessible(true);return m;
    }
    static void drain(){while(!queued.isEmpty())queued.removeFirst().run();}
    static void boot(String data)throws Exception{
        boot(data, false);
    }
    static void boot(String data, boolean publicAlpha)throws Exception{
        Path dir=Path.of(data).toAbsolutePath();
        GdxNativesLoader.load();
        Files files=new HeadlessFiles();
        Gdx.files=(Files)Proxy.newProxyInstance(FpsCampaignDialogueTest.class.getClassLoader(),
                new Class<?>[]{Files.class}, (x,m,a)->m.getName().equals("internal")
                        ? new FileHandle("core/src/main/assets/"+a[0]) : m.invoke(files,a));
        HeadlessPreferences prefs=new HeadlessPreferences(new FileHandle(dir.resolve("prefs").toFile()));
        GameSettings.set(prefs);
        Gdx.app=(Application)Proxy.newProxyInstance(FpsCampaignDialogueTest.class.getClassLoader(),
                new Class<?>[]{Application.class}, (x,m,a)->{
                    switch(m.getName()){
                        case "getType": return Application.ApplicationType.HeadlessDesktop;
                        case "getPreferences": return prefs;
                        case "getFiles": return Gdx.files;
                        case "getVersion": return 0;
                        case "hashCode": return System.identityHashCode(x);
                        case "equals": return x == a[0];
                        case "getJavaHeap": case "getNativeHeap": return 0L;
                        case "postRunnable": queued.add((Runnable)a[0]); return null;
                        case "error": if (a.length>2 && a[2] instanceof Throwable)
                            ((Throwable)a[2]).printStackTrace();
                            return null;
                        default: return null;
                    }
                });
        Game.version="4.0.3-INDEV";
        Game.versionCode=934;
        Sample.INSTANCE.enable(false);
        Music.INSTANCE.enable(false);
        FileUtils.setDefaultFileProperties(Files.FileType.Absolute,dir.toString()+"/");
        Gdx.input=new MockInput();
        Gdx.graphics=new MockGraphics(){
            public int getWidth(){return 960;}
            public int getHeight(){return 540;}
            public int getBackBufferWidth(){return 960;}
            public int getBackBufferHeight(){return 540;}
        };
        Gdx.gl=Gdx.gl20=(GL20)Proxy.newProxyInstance(GL20.class.getClassLoader(),new Class<?>[]{GL20.class},(x,m,a)->{
            if(m.getName().equals("glGetString"))return "";
            if(m.getName().equals("glClear") && (int)a[0] == GL20.GL_COLOR_BUFFER_BIT) colorClears++;
            if(m.getReturnType()==int.class)return 1;
            if(m.getReturnType()==boolean.class)return false;
            if(m.getReturnType()==String.class)return "";
            return null;
        });
        new Game(null,new PlatformSupport(){
            @Override public boolean isWolfPublicAlpha(){ return publicAlpha; }
            BitmapFont font;
            public void updateDisplaySize(){}
            public void updateSystemUI(){}
            public boolean supportsVibration(){return false;}
            public void setupFontGenerators(int pageSize,boolean systemFont){}
            protected FreeTypeFontGenerator getGeneratorForString(String input){return null;}
            public String[] splitforTextBlock(String t,boolean m){return t.split("(?<= )|(?= )");}
            public BitmapFont getFont(int s,String t,boolean flip,boolean border){
                if(font==null)font=new BitmapFont(true);
                font.getData().setScale(Math.max(s,1)/15f);
                return font;
            }
        });
        Game.width=960;Game.height=540;Game.inputHandler=new InputHandler(Gdx.input);
        field(Game.class,"requestedReset").setBoolean(field(Game.class,"instance").get(null),false);
        GamesInProgress.curSlot=1;GamesInProgress.selectedClass=HeroClass.ROGUE;
        InterlevelScene.mode=InterlevelScene.Mode.NONE;
    }
    @SuppressWarnings("unchecked")
    static List<Gizmo> members(Group g) throws Exception {
        return (List<Gizmo>)field(Group.class,"members").get(g);
    }

    static Object game() throws Exception { return field(Game.class, "instance").get(null); }
    static void scene(Scene scene) throws Exception { field(Game.class, "scene").set(game(), scene); }
    static void initFloor(int depth, long seed) {
        Actor.clear();
        Dungeon.seed=seed;
        Dungeon.init();
        Dungeon.depth=depth;
        Dungeon.level=Dungeon.newLevel();
        Dungeon.hero.pos=Dungeon.level.entrance();
        Actor.init();
        Dungeon.observe();
    }
    static <T extends Mob> T mob(Class<T> cl) {
        for(Mob m:Dungeon.level.mobs) if(cl.isInstance(m)) return cl.cast(m);
        return null;
    }
    static void adjacent(Mob mob) {
        Level level=Dungeon.level;
        for(int pos:new int[]{mob.pos-level.width(),mob.pos-1,mob.pos+1,mob.pos+level.width()}) {
            if(level.insideMap(pos)&&!level.solid[pos]&&!level.pit[pos]&&level.findMob(pos)==null&&level.adjacent(pos,mob.pos)){
                Dungeon.hero.pos=pos;
                Dungeon.observe();
                return;
            }
        }
        throw new AssertionError("no adjacent position");
    }
    static <T extends Window> T window(RustFpsScene fps,Class<T> type) throws Exception {
        for(Gizmo g: members(fps)) if(type.isInstance(g)) return type.cast(g);
        throw new AssertionError("no "+type.getSimpleName());
    }
    static void close(RustFpsScene fps,Window win) throws Exception {
        win.hide(); drain();
        Method update=method(RustFpsScene.class,"updateCampaignDialogue");
        update.invoke(fps); update.invoke(fps);
        check(!RustFpsScene.isCampaignDialogueOpen(),"dialogue did not resume FPS");
    }
    static RustFpsScene attachFps(FpsLevelSnapshot snapshot,RustFpsBridge bridge) throws Exception {
        GameScene preview=new GameScene();
        scene(preview);
        preview.create();
        preview.destroy();
        // Keep UI cameras as initialized by PixelScene, but no legacy world sprites or scene.
        RustFpsScene fps=new RustFpsScene();
        scene(fps);
        field(RustFpsScene.class,"activeLevelSnapshot").set(fps,snapshot);
        field(RustFpsScene.class,"activeCampaignScene").set(null,fps);
        field(RustFpsScene.class,"bridge").set(fps,bridge);
        return fps;
    }
    static void open(RustFpsScene fps,RustFpsBridge bridge,int cell) throws Exception {
        check(bridge.facingCell()==cell||Dungeon.hero.pos==cell,"Rust facing wrong tile");
        Object target=method(RustFpsScene.class,"currentInteractionTarget",float[].class).invoke(fps,bridge.state());
        check(target!=null,"FPS target missing");
        check((boolean)method(RustFpsScene.class,"performFpsInteraction",target.getClass()).invoke(fps,target),"FPS action failed");
        drain();
        check(Game.scene()==fps&&!Game.switchingScene()&&RustFpsScene.isCampaignDialogueOpen(),"dialogue left FPS");
    }
    static void turn(RustFpsBridge b,FpsLevelSnapshot s,int cell) {
        for(int i=0; i<100 && b.facingCell()!=cell;i++){
            b.step(0.017f,0,0,30f,0,0,false,false,false,false,false,
                    10,1f,s.captureCurrentEnemyAttackRollMultipliers());
        }
    }
    static void fieldBomb() throws Exception {
        initFloor(2, 317);
        var pack = Dungeon.hero.belongings.backpack;
        var bomb = new com.shatteredpixel.shatteredpixeldungeon.items.bombs.Firebomb();
        bomb.quantity(2);
        pack.items.add(bomb);
        var grenade = new F1();
        pack.items.add(grenade);
        var snapshot = FpsLevelSnapshot.captureCurrentFloor();
        try (var bridge = new RustFpsBridge(snapshot)) {
            var fps = attachFps(snapshot, bridge);
            var cls = RustFpsScene.class;
            method(cls, "setInventoryOpen", boolean.class).invoke(fps, true);
            field(cls, "selectedBackpackReference").set(fps, bomb);
            method(cls, "useSelectedBackpackItem").invoke(fps);
            check(field(cls, "pendingFieldThrow").get(fps) == bomb, "pack lost selected bomb");
            var launch = method(cls, "requestThrow", Item.class);
            launch.invoke(fps, bomb);
            check(bridge.throwVisible() && bomb.quantity() == 1 && bomb.fuse == null, "failed bomb debit");
            launch.invoke(fps, grenade);
            check(pack.contains(grenade) && grenade.quantity() == 1, "busy flight spent F-1");
            pack.items.remove(grenade);
            check(method(cls, "defaultFieldThrow", Dungeon.hero.getClass()).invoke(null, Dungeon.hero) == bomb,
                    "missing fallback to bomb");
            System.out.println("PASS pack bomb selection, exact debit, busy refusal and field fallback");
        } finally {
            field(RustFpsScene.class,"activeCampaignScene").set(null,null);
        }
    }

    static void ghost() throws Exception {
        Ghost ghost=null;
        for(long seed=1;seed<200&&ghost==null;seed++){initFloor(2,seed);ghost=mob(Ghost.class);}
        check(ghost!=null,"ghost fixture");
        adjacent(ghost);
        FpsLevelSnapshot snapshot=FpsLevelSnapshot.captureCurrentFloor();
        Mob boss=snapshot.reservedGhostBoss;
        check(boss!=null&&snapshot.captureCurrentEnemyData()[FpsLevelSnapshot.ENEMY_RECORDS_START + 2]==0,"boss active before quest");
        try(RustFpsBridge b=new RustFpsBridge(snapshot)){
            RustFpsScene fps=attachFps(snapshot,b);
            check(ghost.sprite==null,"legacy sprite survived");
            turn(b,snapshot,ghost.pos);
            open(fps,b,ghost.pos);
            WndQuest intro=window(fps,WndQuest.class);
            check(Ghost.Quest.active()&&Dungeon.level.mobs.contains(boss),"quest did not start with reserved actor");
            close(fps,intro);
            check(snapshot.captureCurrentEnemyData()[FpsLevelSnapshot.ENEMY_RECORDS_START + 2]>0,"boss unavailable in FPS roster");
            boss.HP=0;
            boss.die(Dungeon.hero);
            drain();
            open(fps,b,ghost.pos);
            WndSadGhost reward=window(fps,WndSadGhost.class);
            Method select=method(WndSadGhost.class,"selectReward",Item.class);
            select.invoke(reward,Ghost.Quest.weapon);
            drain();
            method(RustFpsScene.class,"updateCampaignDialogue").invoke(fps);
            method(RustFpsScene.class,"updateCampaignDialogue").invoke(fps);
            check(Ghost.Quest.completed(),"reward did not finish quest");
            check(Game.scene()==fps&&!Game.switchingScene()&&!RustFpsScene.isCampaignDialogueOpen(),"reward did not close in 3D");
            System.out.println("PASS ghost intro, stable Rust roster, original reward, 3D throughout");
        }
    }
    private static void openTownShop(RustFpsScene fps, RustFpsBridge bridge, Shopkeeper keeper) throws Exception {
        check(bridge.facingCell()==keeper.pos, "merchant outside DDA target");
        Object target=method(RustFpsScene.class,"currentInteractionTarget",float[].class).invoke(fps,bridge.state());
        check(target!=null && (boolean)method(RustFpsScene.class,"performFpsInteraction",target.getClass()).invoke(fps,target),
                "merchant action missing");
        check(field(RustFpsScene.class,"surfaceShopOpen").getBoolean(fps),"missing town supplies");
        var ctor=field(RustFpsScene.class,"touchInput").getType().getDeclaredConstructor(RustFpsScene.class);
        ctor.setAccessible(true);
        var input=(com.badlogic.gdx.InputProcessor)ctor.newInstance(fps);
        input.touchDown(390,400,0,0);
        input.touchUp(390,400,0,0);
        drain();
        check(RustFpsScene.isCampaignDialogueOpen(),"town sale failed to pause FPS");
    }

    static void ritual() throws Exception {
        for (int seed=1; seed<=40; seed++) {
            initFloor(9, seed);
            if (CeremonialCandle.hasRitualSite()) break;
        }
        check(CeremonialCandle.hasRitualSite(), "missing wandmaker ritual");
        int center=CeremonialCandle.ritualPos, w=Dungeon.level.width();
        var candles = new CeremonialCandle();
        candles.quantity(4);
        Dungeon.hero.belongings.backpack.items.add(candles);
        var floor=FpsLevelSnapshot.captureCurrentFloor();
        try (var bridge=new RustFpsBridge(floor)) {
            var fps=attachFps(floor,bridge);
            sampleInnPlayer(floor,bridge);
            method(RustFpsScene.class,"setInventoryOpen",boolean.class).invoke(fps,true);
            var selected=field(RustFpsScene.class,"selectedBackpackReference");
            var drop=method(RustFpsScene.class,"dropSelectedBackpackItem");
            for (int cell : new int[]{center-w,center+1,center+w,center-1}) {
                Dungeon.hero.pos=cell;
                if (cell==center-1) {
                    var action=method(RustFpsScene.class,"currentInteractionTarget",float[].class).invoke(fps,bridge.state());
                    var use=method(RustFpsScene.class,"performFpsInteraction",action.getClass());
                    check((boolean)use.invoke(fps,action),"light candle action");
                    check(!(boolean)use.invoke(fps,action),"replayed stale action");
                    method(RustFpsScene.class,"syncCampaignWorldAfterInventoryMutation").invoke(fps);
                    continue;
                }
                selected.set(fps,candles);
                drop.invoke(fps);
                if (cell==center-w) {
                    check(candles.quantity()==3 && CeremonialCandle.occupied(cell),"stack loss");
                    selected.set(fps,candles);
                    Dungeon.hero.pos=cell;
                    drop.invoke(fps);
                    check(candles.quantity()==3,"duplicate candle debit");
                }
            }
            var fire=mob(Elemental.NewbornFireElemental.class);
            check(fire!=null && java.util.Arrays.asList(floor.enemyRefs).contains(fire),"elemental missing from FPS");
            check(!Dungeon.hero.belongings.contains(candles) && !CeremonialCandle.occupied(center-w),"ritual cleanup");
        }
        System.out.println("PASS Wandmaker candle stack, duplicate placement and FPS summon");
    }

    static void townTrade() throws Exception {
        initFloor(0,4960123L);
        SurfaceShopkeeper keeper=mob(SurfaceShopkeeper.class);
        check(keeper!=null,"missing town merchant");
        adjacent(keeper);
        Item stack=new com.shatteredpixel.shatteredpixeldungeon.items.food.Food().quantity(3);
        Dungeon.hero.belongings.backpack.items.add(stack);
        FpsLevelSnapshot snapshot=FpsLevelSnapshot.captureCurrentFloor();
        var neutral=new ArrayList<NPC>();
        snapshot.collectFrameNpcs(neutral,new ArrayList<>());
        check(neutral.contains(keeper),"merchant invisible");
        try(RustFpsBridge b=new RustFpsBridge(snapshot)){
            RustFpsScene fps=attachFps(snapshot,b);
            sampleInnPlayer(snapshot,b);
            turn(b,snapshot,keeper.pos);
            int before=Dungeon.gold;
            openTownShop(fps,b,keeper);
            WndBag pack=window(fps,WndBag.class);
            var selector=pack.getSelector();
            check(selector.itemSelectable(stack) && !selector.itemSelectable(new OperatorRadio()),"sale filters");
            pack.hide();
            selector.onSelect(stack);
            WndTradeItem confirmation=window(fps,WndTradeItem.class);
            check(Dungeon.gold==before && stack.quantity()==3,"selection sold without confirmation");
            var button=windowButton(confirmation);
            method(button.getClass(),"onClick").invoke(button);
            drain();
            check(stack.quantity()==2 && Dungeon.gold==before+10 && keeper.buybackItems.size()==1,"single sale");
            WndTradeItem.sell(stack,keeper);
            WndTradeItem.sell(stack,keeper);
            check(!Dungeon.hero.belongings.contains(stack) && Dungeon.gold==before+30
                    && keeper.buybackItems.size()==2,"whole stack or stale sale");
            close(fps,window(fps,WndBag.class));
            var feedback=field(RustFpsScene.class,"fpsHudFeedback");
            check(((String)feedback.get(fps)).contains("+30") && ((String)feedback.get(fps)).endsWith(""+Dungeon.gold),"sale receipt");
            openTownShop(fps,b,keeper);
            WndOptions options=window(fps,WndOptions.class);
            method(options.getClass(),"onSelect",int.class).invoke(options,2);
            check(keeper.buybackItems.size()==1 && Dungeon.gold==before+20,"buyback");
            close(fps,options);
            check(((String)feedback.get(fps)).contains("−10") && ((String)feedback.get(fps)).endsWith(""+Dungeon.gold),"buyback receipt");
        }
        var save = new com.watabou.utils.Bundle();
        Dungeon.level.storeInBundle(save);
        var restored = new SurfaceTownLevel();
        restored.restoreFromBundle(save);
        check(restored.mobs.stream().filter(m -> m instanceof Shopkeeper).count()==1
                && ((Shopkeeper)restored.findMob(restored.merchantCell())).buybackItems.size()==1,
                "merchant history lost or duplicated");
        Dungeon.level.mobs.remove(keeper);
        var legacy = new com.watabou.utils.Bundle();
        Dungeon.level.storeInBundle(legacy);
        var repaired = new SurfaceTownLevel();
        repaired.restoreFromBundle(legacy);
        check(repaired.merchantCell()>=0 && repaired.merchantCell()!=Dungeon.hero.pos
                && repaired.heaps.valueList().size()==Dungeon.level.heaps.valueList().size(),"missing keeper or restocked shop");
        System.out.println("PASS Wolf Haven save repair, merchant, touch, confirmation, single/stack sale, stale selection and buyback");
    }

    static Gizmo windowButton(Window window) throws Exception {
        for (Gizmo child : members(window)) if (child instanceof com.shatteredpixel.shatteredpixeldungeon.ui.RedButton) return child;
        throw new AssertionError("missing trade confirmation");
    }

    static void shop() throws Exception {
        initFloor(6,59);
        Shopkeeper keeper=mob(Shopkeeper.class);
        check(keeper!=null,"no shop");
        adjacent(keeper);
        FpsLevelSnapshot snapshot=FpsLevelSnapshot.captureCurrentFloor();
        try(RustFpsBridge b=new RustFpsBridge(snapshot)){
            RustFpsScene fps=attachFps(snapshot,b);
            turn(b,snapshot,keeper.pos);
            open(fps,b,keeper.pos);
            WndOptions menu=window(fps,WndOptions.class);
            method(menu.getClass(),"onSelect",int.class).invoke(menu,0);
            check(window(fps,WndBag.class).getSelector()!=null,"shop sell picker not in FPS");
            window(fps,WndBag.class).hide();
            close(fps,menu);
        }
        Heap sale=null;
        for(Heap h:Dungeon.level.heaps.valueList()) if(h.type==Heap.Type.FOR_SALE&&!h.hidden&&h.size()==1&&h.peek().value()>0){sale=h;break;}
        check(sale!=null,"no stock fixture");
        Dungeon.hero.pos=sale.pos;
        Dungeon.observe();
        snapshot=FpsLevelSnapshot.captureCurrentFloor();
        try(RustFpsBridge b=new RustFpsBridge(snapshot)){
            RustFpsScene fps=attachFps(snapshot,b);
            Dungeon.gold=5000;
            sale.sprite=new Heap.NoopItemSprite(sale);
            open(fps,b,sale.pos);
            WndTradeItem trade=window(fps,WndTradeItem.class);
            int price=Shopkeeper.sellPrice(sale.peek());
            method(WndTradeItem.class,"buy",Heap.class).invoke(trade,sale);
            check(Dungeon.gold==5000-price&&Dungeon.level.heaps.get(sale.pos)==null,"stock/gold did not reconcile");
            close(fps,trade);
            System.out.println("PASS shop menu, sell picker and inventory/currency update from a purchase");
        }
    }
    static <T extends Mob> void npc(Class<T> cl,int depth) throws Exception {
        T npc=null;
        for(long seed=1;seed<24&&npc==null;seed++){initFloor(depth,seed);npc=mob(cl);}
        check(npc!=null,"no generated "+cl.getSimpleName());
        adjacent(npc);
        FpsLevelSnapshot snapshot=FpsLevelSnapshot.captureCurrentFloor();
        try(RustFpsBridge b=new RustFpsBridge(snapshot)){
            RustFpsScene fps=attachFps(snapshot,b);
            turn(b,snapshot,npc.pos);
            open(fps,b,npc.pos);
            WndQuest first=window(fps,WndQuest.class);
            if(cl==Wandmaker.class||cl==Blacksmith.class||cl==Imp.class){
                first.hide();
                drain();
                WndQuest next=window(fps,WndQuest.class);
                check(next!=first,"follow-up did not open for "+cl.getSimpleName());
                close(fps,next);
            }else close(fps,first);
            System.out.println("PASS "+cl.getSimpleName()+" dialogue in 3D");
        }
    }
    static void quickReturn() throws Exception {
        initFloor(2,19);
        GameScene current=new GameScene(); scene(current); current.create();
        current.update(); // Starts the actual campaign actor thread.
        long limit=System.nanoTime()+2_000_000_000L;
        while(!Actor.pausedBetweenTurns()&&System.nanoTime()<limit) Thread.sleep(1);
        check(Actor.pausedBetweenTurns()&&Actor.processing(),"fixture must retain the current actor at its turn wait");
        Set<Gizmo> prior=new HashSet<>(members(current));
        current.showFpsReturnButton();
        Gizmo button=null;
        for (Gizmo member:members(current)) if(member!=null&&!prior.contains(member)) button=member;
        check(button!=null,"no return button");
        Dungeon.hero.ready=false;
        method(button.getClass(),"onClick").invoke(button);
        current.update();
        check(Game.switchingScene()&&field(Game.class,"sceneClass").get(game())==RustFpsScene.class,"return never requested FPS");
        field(Game.class,"requestedReset").setBoolean(game(),false);
        current.destroy();
        System.out.println("PASS return to 3D when hero.ready was false");
    }
    static void drinkFeatherFall(RustFpsScene fps, RustFpsBridge bridge) throws Exception {
        var hero = Dungeon.hero;
        var elixir = new ElixirOfFeatherFall();
        elixir.quantity(2);
        check(elixir.collect(hero.belongings.backpack), "missing actual crafted elixir");
        field(RustFpsScene.class, "live").setBoolean(fps, true);
        var use = method(RustFpsScene.class, "useTacticalItem", Item.class);
        var finish = method(RustFpsScene.class, "finishTacticalScroll");
        check((boolean)use.invoke(fps, elixir), "3D elixir entry not handled");
        var token = field(RustFpsScene.class, "tacticalScrollToken");
        check(token.getLong(fps) > 0, "Feather Fall reservation rejected");
        for (int n = 0; n < 28; n++) {
            bridge.step(0.025f, 0, 0, 0, 0, 0, false, false, false, false, false,
                    10, 1f, new float[0]);
            finish.invoke(fps);
            if (n == 8) check(elixir.quantity() == 2
                    && hero.buff(ElixirOfFeatherFall.FeatherBuff.class) == null, "effect before bottle contact");
        }
        var protection = hero.buff(ElixirOfFeatherFall.FeatherBuff.class);
        check(token.getLong(fps) == 0 && elixir.quantity() == 1 && protection != null
                && Math.abs(protection.cooldown() - 50f) < 0.01f, "wrong potion debit or duration");
        var advance = method(RustFpsScene.class, "advanceFeatherFall", int.class);
        advance.invoke(fps, 120);
        check(Math.abs(protection.cooldown() - 49f) < 0.01f, "3D protection did not age");
        var saved = new com.watabou.utils.Bundle();
        protection.storeInBundle(saved);
        var restored = new ElixirOfFeatherFall.FeatherBuff();
        restored.restoreFromBundle(saved);
        check(Math.abs(restored.cooldown() - 49f) < 0.01f, "protection is not persisted by campaign buff");
    }

    static void pitLanding(boolean featherFall, boolean fatal, boolean paralyzed) throws Exception {
        initFloor(2, 214);
        int pit = -1;
        for (int c = 0; c < Dungeon.level.length(); c++) {
            if (Dungeon.level.insideMap(c) && Dungeon.level.passable[c] && c != Dungeon.hero.pos) {
                pit = c;
                break;
            }
        }
        check(pit >= 0, "no valid pit tile");
        Level.set(pit, Terrain.CHASM);
        SPDSettings.wolfLive(true);
        var snapshot = FpsLevelSnapshot.captureCurrentFloor();
        try (var bridge = new RustFpsBridge(snapshot)) {
            var fps = attachFps(snapshot, bridge);
            var hero = Dungeon.hero;
            if (featherFall) drinkFeatherFall(fps, bridge);
            if (fatal) {
                hero.HP = 1;
                hero.HT = 400;
                check(new Ankh().collect(hero.belongings.backpack), "fixture needs a resurrection item");
            }
            if (paralyzed) {
                hero.HP = 8;
                hero.HT = 16;
                check(Buff.prolong(hero, Paralysis.class, Paralysis.DURATION).target == hero,
                        "fixture needs active paralysis before falling");
                // Model resistance accumulated from earlier damage, so the seeded landing breaks paralysis.
                var resist = Buff.affect(hero, Paralysis.ParalysisResist.class);
                field(Paralysis.ParalysisResist.class, "damage").setInt(resist, 100);
            }
            int hp = hero.HP;
            check((boolean)method(RustFpsScene.class, "handoffChasmCell", int.class).invoke(fps, pit),
                    "production chasm transition rejected the pit");
            check(Game.switchingScene() && InterlevelScene.mode == InterlevelScene.Mode.FALL,
                    "FPS fall did not use the original transition");
            field(Game.class, "requestedReset").setBoolean(game(), false);
            method(InterlevelScene.class, "fall").invoke(new InterlevelScene());
            check(Dungeon.depth == 3 && hero == Dungeon.hero, "wrong destination or hero");
            check(!RustFpsScene.consumePendingNewRun(), "landing requires the recovery tool");
            FpsRecoveryScene landing = new FpsRecoveryScene();
            scene(landing);
            landing.create();
            try {
                check(!GameScene.isGameSceneActive() && GameScene.scene == null,
                        "recovery created a classic world");
                int clears = colorClears;
                landing.draw();
                check(colorClears == clears + 1, "landing did not remain black");
                var protection = hero.buff(ElixirOfFeatherFall.FeatherBuff.class);
                float beforeLanding = protection == null ? 0f : protection.cooldown();
                check(hero.buff(Chasm.Falling.class) != null, "original landing buff missing");
                if (paralyzed) {
                    check(hero.sprite == null && Dungeon.level.heroFOV[hero.pos]
                                    && hero.buff(Paralysis.class) != null && hero.paralysed > 0,
                            "fixture must land paralyzed and visible without a sprite");
                }
                com.watabou.utils.Random.pushGenerator(19L);
                try {
                    landing.update();
                } finally {
                    com.watabou.utils.Random.popGenerator();
                }
                check(hero.buff(Chasm.Falling.class) == null, "original landing not resolved once");
                if (paralyzed) {
                    var resist = hero.buff(Paralysis.ParalysisResist.class);
                    check(hero.buff(Paralysis.class) == null && hero.paralysed == 0
                                    && resist != null && resist.immunities().contains(Paralysis.class),
                            "landing damage must break paralysis and grant the original immunity");
                    System.out.println("PASS 3D pit landing breaks paralysis without a 2D sprite");
                }
                if (fatal) {
                    check(hero.HP == 0, "fixture must die from the landing");
                    drain();
                    check(!Game.switchingScene() && WndResurrect.instance instanceof WndResurrect,
                            "fatal landing hid the resurrection dialog or resumed FPS");
                    check(members(landing).stream().anyMatch(w -> w instanceof WndResurrect),
                            "Ankh window not attached to recovery");
                    WndBag.ItemSelector selector = (WndBag.ItemSelector) field(WndResurrect.class, "itemSelector")
                            .get(WndResurrect.instance);
                    check(GameScene.selectItem(selector) != null, "recovery item picker unavailable");
                    check(!GameScene.isGameSceneActive(), "resurrection opened 2D");
                    WndResurrect.instance = null;
                    System.out.println("PASS fatal 3D pit landing shows Ankh UI without a classic world");
                    return;
                }
                check(featherFall ? hero.HP == hp && hero.buff(Bleeding.class) == null
                                  : hero.HP < hp && hero.HP > 0 && hero.buff(Bleeding.class) != null,
                        "original landing effect changed");
                check(featherFall == (hero.buff(Cripple.class) == null),
                        "normal chasm injury or Feather Fall exemption changed");
                if (featherFall) check(protection != null
                        && hero.buff(ElixirOfFeatherFall.FeatherBuff.class) == protection
                        && Math.abs(protection.cooldown() - (beforeLanding - 10f)) < 0.01f,
                        "landing did not spend ten turns of saved protection");
                int landedHP = hero.HP;
                landing.update();
                check(hero.HP == landedHP, "landing applied twice");
                drain();
                check(Game.switchingScene() && field(Game.class, "sceneClass").get(game()) == RustFpsScene.class,
                        "survivor did not immediately queue FPS");
                landing.draw();
                check(colorClears == clears + 2, "classic world flashed while switching to FPS");
            } finally {
                field(Game.class, "requestedReset").setBoolean(game(), false);
                landing.destroy();
            }
        }
        System.out.println("PASS seamless 3D pit landing, Feather Fall: " + featherFall);
    }

    static void divination() throws Exception {
        initFloor(2, 970);
        SPDSettings.wolfLive(true);
        var divination = new com.shatteredpixel.shatteredpixeldungeon.items.scrolls.exotic.ScrollOfDivination();
        divination.quantity(2);
        check(divination.collect(Dungeon.hero.belongings.backpack), "unable to collect Divination");
        var snapshot = FpsLevelSnapshot.captureCurrentFloor();
        try (RustFpsBridge bridge = new RustFpsBridge(snapshot)) {
            var fps = attachFps(snapshot, bridge);
            field(RustFpsScene.class, "live").setBoolean(fps, true);
            var use = method(RustFpsScene.class, "useTacticalItem", Item.class);
            var finish = method(RustFpsScene.class, "finishTacticalScroll");
            var tokenField = field(RustFpsScene.class, "tacticalScrollToken");
            int[] potionMapping = com.shatteredpixel.shatteredpixeldungeon.items.potions.Potion.fpsMapping();
            int[] scrollMapping = com.shatteredpixel.shatteredpixeldungeon.items.scrolls.Scroll.fpsMapping();
            int before = unknownDivinationTypes();
            check((boolean)use.invoke(fps, divination), "Divination action unavailable");
            long token = tokenField.getLong(fps);
            check(token > 0 && bridge.tacticalScroll(token, 0) == 0, "Divination was not reserved");
            check(bridge.tacticalScroll(token, 4) == -1, "exotic became a base scroll");
            for (int step = 0; step < 53; step++) {
                bridge.step(1f/120f, 0, 0, 0, 0, 0, false, false, false, false, false,
                        10, 1f, snapshot.captureCurrentEnemyAttackRollMultipliers());
                finish.invoke(fps);
                check(divination.quantity() == 2 && unknownDivinationTypes() == before,
                        "Divination spent or identified before its marker");
            }
            bridge.step(1f/120f, 0, 0, 0, 0, 0, false, false, false, false, false,
                    10, 1f, snapshot.captureCurrentEnemyAttackRollMultipliers());
            check(bridge.tacticalScroll(token, 7) == 1 && bridge.tacticalScroll(token, 4) == -1,
                    "Divination did not commit a distinct exotic receipt");
            finish.invoke(fps);
            finish.invoke(fps);
            int revealed = before - unknownDivinationTypes();
            check(divination.quantity() == 1 && revealed >= 4 && revealed <= 5,
                    "Divination must spend one and reveal 4 classes (+ own class if distinct)");
            check(divination.isKnown() && bridge.tacticalScroll(token, 0) == -1 && Game.scene() == fps,
                    "Divination did not stay in scene or acknowledge once");
            check(sameLabels(potionMapping, com.shatteredpixel.shatteredpixeldungeon.items.potions.Potion.fpsMapping())
                    && sameLabels(scrollMapping, com.shatteredpixel.shatteredpixeldungeon.items.scrolls.Scroll.fpsMapping()),
                    "Divination rerolled a campaign label");
        }
        System.out.println("PASS typed 3D Divination receipt, 450 ms commit and unchanged randomized labels");
    }

    static void foresight() throws Exception {
        initFloor(2, 970);
        SPDSettings.wolfLive(true);
        var scroll = new com.shatteredpixel.shatteredpixeldungeon.items.scrolls.exotic.ScrollOfForesight();
        scroll.quantity(2);
        check(scroll.collect(Dungeon.hero.belongings.backpack), "unable to collect Foresight");
        Level level = Dungeon.level;
        int width = level.width(), x = width / 2, y = level.height() / 2;
        check(x > 8 && x + 10 < width, "Foresight fixture is too narrow");
        int origin = y * width + x;
        int door = origin + 3, farDoor = origin + 10, nextCell = origin + 2, trapCell = origin + width * 3;
        int wall = origin + 1;
        Level.set(origin, Terrain.EMPTY, level);
        Level.set(wall, Terrain.WALL, level);
        Level.set(nextCell, Terrain.EMPTY, level);
        Level.set(door, Terrain.SECRET_DOOR, level);
        Level.set(farDoor, Terrain.SECRET_DOOR, level);
        var trap = new com.shatteredpixel.shatteredpixeldungeon.levels.traps.PoisonDartTrap();
        trap.canBeSearched = false;
        level.setTrap(trap.hide(), trapCell);
        Level.set(trapCell, Terrain.SECRET_TRAP, level);
        Dungeon.hero.pos = origin;
        Dungeon.observe();
        var snapshot = FpsLevelSnapshot.captureCurrentFloor();
        try (RustFpsBridge bridge = new RustFpsBridge(snapshot)) {
            var fps = attachFps(snapshot, bridge);
            field(RustFpsScene.class, "live").setBoolean(fps, true);
            var use = method(RustFpsScene.class, "useTacticalItem", Item.class);
            var finish = method(RustFpsScene.class, "finishTacticalScroll");
            var tokenField = field(RustFpsScene.class, "tacticalScrollToken");
            check((boolean)use.invoke(fps, scroll), "Foresight action unavailable");
            long token = tokenField.getLong(fps);
            check(token > 0, "Foresight not reserved");
            for (int step = 0; step < 53; step++) {
                bridge.step(1f/120f, 0, 0, 0, 0, 0, false, false, false, false, false,
                        10, 1f, snapshot.captureCurrentEnemyAttackRollMultipliers());
                finish.invoke(fps);
            }
            check(level.secret[door] && level.secret[trapCell] && scroll.quantity() == 2,
                    "Foresight took effect before its cast marker");
            bridge.step(1f/120f, 0, 0, 0, 0, 0, false, false, false, false, false,
                    10, 1f, snapshot.captureCurrentEnemyAttackRollMultipliers());
            check(bridge.tacticalScroll(token, 7) == 2 && bridge.tacticalScroll(token, 4) == -1,
                    "Foresight did not use an independent exotic receipt");
            finish.invoke(fps);
            var buff = Dungeon.hero.buff(com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Foresight.class);
            check(buff != null && buff.cooldown() > 399 && scroll.quantity() == 1 && scroll.isKnown(),
                    "Foresight original persistent buff or debit missing");
            check(!level.secret[door] && !level.secret[trapCell] && trap.visible
                    && level.mapped[door] && level.mapped[trapCell] && level.secret[farDoor],
                    "Foresight did not find nearby true terrain without mapping the whole floor");
            var revision = field(RustFpsBridge.class, "worldMeshRevision");
            long beforeSync = revision.getLong(bridge);
            method(RustFpsScene.class, "syncCampaignChangesToRust", float.class, float.class)
                    .invoke(fps, x + 0.5f, y + 0.5f);
            check(snapshot.tileTypes[door] == Terrain.DOOR && revision.getLong(bridge) != beforeSync,
                    "discovery did not reach the Rust geometry");
            method(RustFpsScene.class, "applyCampaignCellEntry", Level.class,
                    com.shatteredpixel.shatteredpixeldungeon.actors.hero.Hero.class, int.class)
                    .invoke(fps, level, Dungeon.hero, nextCell);
            check(!level.secret[farDoor] && level.mapped[farDoor], "moving did not discover the new radius");
            var bundle = new com.watabou.utils.Bundle();
            buff.storeInBundle(bundle);
            var restored = new com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Foresight();
            restored.restoreFromBundle(bundle);
            check(Math.abs(restored.cooldown() - buff.cooldown()) < 0.01f, "duration did not round-trip");
            method(RustFpsScene.class, "advanceForesight", int.class).invoke(fps, 120);
            check(buff.cooldown() > 398 && buff.cooldown() < 400, "fixed steps did not advance original buff");
            method(RustFpsScene.class, "advanceForesight", int.class).invoke(fps, 48000);
            check(Dungeon.hero.buff(com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Foresight.class) == null,
                    "Foresight did not expire in 3D");
        }
        System.out.println("PASS Foresight receipt, original hidden trap/door discovery, traversal, and expiry");
    }

    static int unknownDivinationTypes() {
        return com.shatteredpixel.shatteredpixeldungeon.items.potions.Potion.getUnknown().size()
                + com.shatteredpixel.shatteredpixeldungeon.items.scrolls.Scroll.getUnknown().size()
                + com.shatteredpixel.shatteredpixeldungeon.items.rings.Ring.getUnknown().size();
    }

    static boolean sameLabels(int[] original, int[] current) {
        return original.length == current.length && Arrays.equals(
                Arrays.copyOf(original, original.length - 1), Arrays.copyOf(current, current.length - 1));
    }

    static void crippleStairHandoff(boolean expires) throws Exception {
        initFloor(2, 641);
        var level = Dungeon.level;
        var hero = Dungeon.hero;
        int stairs = level.exit();
        hero.pos = stairs;
        for (Mob mob : new ArrayList<>(level.mobs)) Actor.remove(mob);
        level.mobs.clear();
        Dungeon.observe();
        Buff.prolong(hero, Cripple.class, expires ? 0.25f : 8f);
        SPDSettings.wolfLive(true);
        var snapshot = FpsLevelSnapshot.captureCurrentFloor();
        try (var bridge = new RustFpsBridge(snapshot)) {
            var fps = attachFps(snapshot, bridge);
            GameScene.endActorThread();
            var sync = method(RustFpsScene.class, "syncRustActorsToCampaign", float[].class);
            for (int frame = 0; frame < 20; frame++) {
                bridge.step(0.1f, 0, 0, 0, 0, 0, false,
                        false, false, false, false, 0, 1f, new float[0]);
                sync.invoke(fps, (Object) bridge.state());
            }
            float remaining = bridge.state()[RustFpsBridge.STATUS_CRIPPLE_SECONDS];
            check(expires ? remaining == 0f : remaining > 0f && remaining < 7.5f,
                    "unexpected native Cripple timer before stairs: " + remaining);
            check((boolean) method(RustFpsScene.class, "activateCampaignTransition", int.class)
                            .invoke(fps, stairs), "ordinary exit stairs were not activated");
            check(Game.switchingScene() && InterlevelScene.mode == InterlevelScene.Mode.DESCEND,
                    "ordinary stairs must not enter the fall path");
            field(Game.class, "requestedReset").setBoolean(game(), false);
            method(InterlevelScene.class, "descend").invoke(new InterlevelScene());
            check(Dungeon.depth == 3 && hero.buff(Chasm.Falling.class) == null,
                    "ordinary stairs did not reach the expected floor");
            check(RustFpsScene.consumePendingNewRun(), "ordinary stairs did not queue 3D");
            var arrival = (FpsLevelSnapshot) field(RustFpsScene.class, "pendingLevelSnapshot").get(null);
            try (var next = new RustFpsBridge(arrival)) {
                next.step(0f, 0, 0, 0, 0, 0, false, false, false,
                        false, false, 0, 1f, new float[0]);
                float restored = next.state()[RustFpsBridge.STATUS_CRIPPLE_SECONDS];
                check(Math.abs(restored - remaining) < 0.02f,
                        "stairs recreated stale Cripple: " + remaining + " -> " + restored);
            }
            check((hero.buff(Cripple.class) == null) == expires, "campaign buff disagrees with destination");
        } finally {
            field(RustFpsScene.class, "pendingLevelSnapshot").set(null, null);
            field(RustFpsScene.class, "activeCampaignScene").set(null, null);
            field(Game.class, "requestedReset").setBoolean(game(), false);
        }
    }

    static void crippleFromLegacyTrap() throws Exception {
        initFloor(2, 641);
        var hero = Dungeon.hero;
        var level = Dungeon.level;
        int trapCell = -1;
        for (int offset : com.watabou.utils.PathFinder.NEIGHBOURS8) {
            int cell = hero.pos + offset;
            if (level.passable[cell] && !level.pit[cell] && level.findMob(cell) == null) {
                trapCell = cell;
                break;
            }
        }
        check(trapCell >= 0, "fixture lacks a trap cell next to the player");
        level.setTrap(new GrippingTrap(), trapCell);
        Level.set(trapCell, Terrain.TRAP);
        var snapshot = FpsLevelSnapshot.captureCurrentFloor();
        try (var bridge = new RustFpsBridge(snapshot)) {
            var fps = attachFps(snapshot, bridge);
            GameScene.endActorThread();
            var sync = method(RustFpsScene.class, "syncRustActorsToCampaign", float[].class);
            var syncWorld = method(RustFpsScene.class, "syncCampaignChangesToRust", float.class, float.class);
            bridge.step(0f, 0, 0, 0, 0, 0, false, false, false,
                    false, false, 0, 1f, new float[0]);
            sync.invoke(fps, (Object) bridge.state());
            method(RustFpsScene.class, "applyCampaignCellEntry", Level.class, Hero.class, int.class)
                    .invoke(fps, level, hero, trapCell);
            var cripple = hero.buff(Cripple.class);
            check(cripple != null && cripple.cooldown() > 0f, "legacy Gripping Trap did not trigger");
            float x = trapCell % level.width() + 0.5f, y = trapCell / level.width() + 0.5f;
            syncWorld.invoke(fps, x, y);
            check(Math.abs(bridge.state()[RustFpsBridge.STATUS_CRIPPLE_SECONDS] - cripple.cooldown()) < 0.01f,
                    "trap effect was not imported into Rust");
            bridge.step(0.1f, 0, 0, 0, 0, 0, false, false, false,
                    false, false, 0, 1f, new float[0]);
            sync.invoke(fps, (Object) bridge.state());
            check(cripple.cooldown() < Cripple.DURATION && cripple.cooldown() > 0f,
                    "trap effect did not age in FPS");
            Buff.detach(hero, Cripple.class);
            syncWorld.invoke(fps, x, y);
            check(bridge.state()[RustFpsBridge.STATUS_CRIPPLE_SECONDS] == 0f,
                    "legacy cure did not remove Rust Cripple");
        } finally {
            field(RustFpsScene.class, "activeCampaignScene").set(null, null);
        }
        System.out.println("PASS native Cripple countdown, normal stairs, legacy trap/cure and chasm rules");
    }

    static void ordinaryCampaignEntry() throws Exception {
        initFloor(2, 1024);
        RustFpsScene.cancelPendingNewRun();
        var hero = Dungeon.hero;
        var level = Dungeon.level;
        var item = new Ankh();
        Dungeon.droppedItems.put(Dungeon.depth, new ArrayList<>(java.util.List.of(item)));
        InterlevelScene.mode = InterlevelScene.Mode.DESCEND;
        check(RustFpsScene.consumePendingNewRun(), "ordinary save must enter 3D without a launch flag");
        check(Game.switchingScene() && field(Game.class, "sceneClass").get(game()) == RustFpsScene.class,
                "ordinary campaign selected classic scene");
        check(Dungeon.hero == hero && Dungeon.level == level, "campaign ownership changed");
        check(Dungeon.droppedItems.get(Dungeon.depth) == null
                && level.heaps.valueList().stream().anyMatch(h -> h.items.contains(item)),
                "headless arrival lost a fallen item");
        check(InterlevelScene.mode == InterlevelScene.Mode.NONE, "arrival bookkeeping not cleared");
        field(Game.class, "requestedReset").setBoolean(game(), false);
        field(RustFpsScene.class, "pendingLevelSnapshot").set(null, null);
        System.out.println("PASS ordinary campaign enters 3D without a special launch flag");
    }

    static void minimalLoadingScene() throws Exception {
        initFloor(2, 1234);
        Dungeon.saveAll();
        RustFpsScene.cancelPendingNewRun();
        String version = Game.version;
        Game.version = "4.0.3"; // exercise the production fade rather than debug bypass
        InterlevelScene.mode = InterlevelScene.Mode.CONTINUE;
        InterlevelScene loading = new InterlevelScene();
        scene(loading);
        loading.create();
        try {
            check(loading.background instanceof ColorBlock, "loading allocated an illustration");
            Thread worker = (Thread) field(InterlevelScene.class, "thread").get(null);
            worker.join(10000);
            check(!worker.isAlive() && field(InterlevelScene.class, "error").get(null) == null,
                    "async save restore failed");
            Game.elapsed = .20f;
            for (int i = 0; i < 5 && !Game.switchingScene(); i++) loading.update();
            check(Game.switchingScene() && field(Game.class, "sceneClass").get(game()) == RustFpsScene.class,
                    "lightweight loading failed to enter FPS after restoring the save");
            check(!GameScene.isGameSceneActive(), "loading created a classic scene");
            System.out.println("PASS static loading screen restores save directly into FPS");
        } finally {
            Game.version = version;
            field(Game.class, "requestedReset").setBoolean(game(), false);
            field(RustFpsScene.class, "pendingLevelSnapshot").set(null, null);
            loading.destroy();
        }
    }

    static void recoverAlchemyWithoutSession() throws Exception {
        initFloor(2, 4242);
        var hero = Dungeon.hero;
        var level = Dungeon.level;
        var alchemy = new AlchemyScene();
        scene(alchemy);
        field(Game.class, "requestedReset").setBoolean(game(), false);
        com.watabou.gltextures.TextureCache.remove(level.waterTex());
        alchemy.create();
        try {
            check(!com.watabou.gltextures.TextureCache.contains(level.waterTex())
                    && members(alchemy).stream().noneMatch(com.watabou.noosa.particles.Emitter.class::isInstance),
                    "alchemy loaded a water texture or decorative particle layer");
            alchemy.onBackPressed();
            check(field(Game.class, "sceneClass").get(game()) == FpsRecoveryScene.class,
                    "unparked alchemy opened a classic world");
        } finally {
            alchemy.destroy();
        }
        field(Game.class, "requestedReset").setBoolean(game(), false);
        FpsRecoveryScene resume = new FpsRecoveryScene();
        scene(resume);
        resume.create();
        try {
            check(Game.switchingScene() && field(Game.class, "sceneClass").get(game()) == RustFpsScene.class
                    && Dungeon.level == level && Dungeon.hero == hero && !GameScene.isGameSceneActive(),
                    "alchemy recovery did not resume the current 3D campaign");
            System.out.println("PASS alchemy without a parked session resumes 3D without water or particles");
        } finally {
            field(Game.class, "requestedReset").setBoolean(game(), false);
            field(RustFpsScene.class, "pendingLevelSnapshot").set(null, null);
            resume.destroy();
        }
    }

    private static int elevatedInnDoors(RustFpsBridge bridge) {
        int count = 0;
        float[] panels = bridge.doorPanelData();
        for (int i = 0; i < panels.length; i += RustFpsBridge.DOOR_PANEL_FLOAT_STRIDE) {
            if (panels[i + 2] > 2.8f) count++;
        }
        return count;
    }

    private static void sampleInnPlayer(FpsLevelSnapshot snapshot, RustFpsBridge bridge) {
        float[] attacks = new float[snapshot.enemyRefs.length];
        Arrays.fill(attacks, 1f);
        bridge.step(0f, 0, 0, 0, 0, 0, false, false, false, false, false, 5, 1, attacks);
    }

    private static void surfaceInnVisibility() throws Exception {
        initFloor(0, 4960123L);
        SPDSettings.wolfLive(true);
        check(Dungeon.level instanceof SurfaceTownLevel, "expected Wolf Haven");
        var town = (SurfaceTownLevel)Dungeon.level;
        check(town.hasInn(), "town fixture is missing linked stairs");
        var hero = Dungeon.hero;
        hero.pos = town.innGroundStair();
        FpsLevelSnapshot ground = FpsLevelSnapshot.captureCurrentFloor();
        var innkeeper = town.residentWithRole(TownResident.Role.INNKEEPER);
        check(innkeeper != null, "town fixture is missing the innkeeper");
        var npcs = new ArrayList<NPC>();
        var residents = new ArrayList<TownResident>();
        ground.collectFrameNpcs(npcs, residents);
        check(!residents.contains(innkeeper), "street rendered the upper innkeeper");
        var activate = method(RustFpsScene.class, "activateCampaignTransition", int.class);
        var pending = field(RustFpsScene.class, "pendingLevelSnapshot");
        try (RustFpsBridge street = new RustFpsBridge(ground)) {
            var fps = attachFps(ground, street);
            field(RustFpsScene.class, "live").setBoolean(fps, true);
            sampleInnPlayer(ground, street);
            check(elevatedInnDoors(street) == 0, "upstairs doors leaked into street renderer");
            check((Boolean)activate.invoke(fps, town.innGroundStair()), "real stairs stopped working");
        }
        try {
            var upper = (FpsLevelSnapshot)pending.get(null);
            check(upper != null && upper.isCurrentFloor() && Dungeon.hero == hero,
                    "stairs left Wolf Haven or lost campaign ownership");
            check(upper.floorHeights[hero.pos] > 2.8f, "stair failed to move to upper landing");
            upper.collectFrameNpcs(npcs, residents);
            check(residents.contains(innkeeper), "innkeeper vanished upstairs");
            try (RustFpsBridge rooms = new RustFpsBridge(upper)) {
                check(elevatedInnDoors(rooms) == 2, "one of the upstairs doors vanished inside");
                field(Game.class, "requestedReset").setBoolean(game(), false);
                pending.set(null, null);
                hero.pos = town.innUpperStair();
                upper = FpsLevelSnapshot.captureCurrentFloor();
            }
            try (RustFpsBridge rooms = new RustFpsBridge(upper)) {
                var fps = attachFps(upper, rooms);
                field(RustFpsScene.class, "live").setBoolean(fps, true);
                sampleInnPlayer(upper, rooms);
                check((Boolean)activate.invoke(fps, town.innUpperStair()), "downstairs exit stopped working");
                var returned = (FpsLevelSnapshot)pending.get(null);
                check(returned != null && returned.floorHeights[hero.pos] < 0.5f,
                        "return downstairs did not start a ground session");
                try (RustFpsBridge street = new RustFpsBridge(returned)) {
                    check(elevatedInnDoors(street) == 0, "upper doors leaked back after descending");
                }
            }
        } finally {
            pending.set(null, null);
            field(RustFpsScene.class, "activeCampaignScene").set(null, null);
            field(Game.class, "requestedReset").setBoolean(game(), false);
        }
        System.out.println("PASS Wolf Haven keeps both hotel doors indoors across the real stair round trip");
    }

    public static void main(String[] args)throws Exception {
        boot(args[0]);
        try {
            ritual();
            townTrade();
            surfaceInnVisibility();
            crippleStairHandoff(true);
            crippleStairHandoff(false);
            crippleFromLegacyTrap();
            fieldBomb();
            ghost();
            shop();
            npc(Wandmaker.class,8);
            npc(Blacksmith.class,13);
            npc(Imp.class,19);
            npc(RatKing.class,5);
            divination();
            foresight();
            quickReturn();
            ordinaryCampaignEntry();
            pitLanding(false, false, false);
            pitLanding(false, false, true);
            pitLanding(true, false, false);
            pitLanding(false, true, false);
            minimalLoadingScene();
            recoverAlchemyWithoutSession();
        } finally {
            GameScene.endActorThread();
        }
    }
}
