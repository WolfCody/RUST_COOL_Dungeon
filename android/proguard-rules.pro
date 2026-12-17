# retain these to support class references for the bundling and translation systems
-keepnames class com.shatteredpixel.** { *; }
-keepnames class com.watabou.** { *; }

# keep classes that are instantiated via reflection
-keep class * extends com.watabou.noosa.Gizmo { *; }
-keep class * extends com.watabou.glscripts.Script { *; }
-keep class * implements com.watabou.utils.Bundlable { *; }

# retained to support meaningful stack traces
# note that the mapping file must be referenced in order to make sense of line numbers
# mapping file can be found in core/build/outputs/mapping after running a release build
-keepattributes SourceFile,LineNumberTable

# libGDX stuff
-dontwarn android.support.**
-dontwarn com.badlogic.gdx.backends.android.AndroidFragmentApplication
-dontwarn com.badlogic.gdx.utils.GdxBuild
-dontwarn com.badlogic.gdx.physics.box2d.utils.Box2DBuild
-dontwarn com.badlogic.gdx.jnigen.BuildTarget*

# needed for libGDX skin reflection used in text fields. Perhaps just don't use skin?
-keep class com.badlogic.gdx.graphics.Color { *; }
-keep class com.badlogic.gdx.scenes.scene2d.ui.TextField$TextFieldStyle { *; }
-keepnames class com.badlogic.gdx.scenes.scene2d.ui.TextField { *; }

# needed for libGDX controllers
-keep class com.badlogic.gdx.controllers.android.AndroidControllers { *; }

-keepclassmembers class com.badlogic.gdx.backends.android.AndroidInput* {
    <init>(com.badlogic.gdx.Application, android.content.Context, java.lang.Object, com.badlogic.gdx.backends.android.AndroidApplicationConfiguration);
}
# JNI symbol names are resolved by the Rust library at runtime.
-keep class com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge {
    native <methods>;
}
-keep class com.shatteredpixel.shatteredpixeldungeon.utils.RustGameModeBridge {
    native <methods>;
}
-keep class com.shatteredpixel.shatteredpixeldungeon.fps.RustGameModeBridge {
    native <methods>;
}
-keep class com.shatteredpixel.shatteredpixeldungeon.utils.DungeonSeed {
    native <methods>;
}
-keep class com.shatteredpixel.shatteredpixeldungeon.actors.blobs.ConfusionGas {
    native <methods>;
}
-keep class com.shatteredpixel.shatteredpixeldungeon.actors.blobs.StenchGas {
    native <methods>;
}
-keep class com.shatteredpixel.shatteredpixeldungeon.actors.blobs.Freezing {
    native <methods>;
}
-keep class com.shatteredpixel.shatteredpixeldungeon.actors.blobs.Blob {
    native <methods>;
}
-keep class com.shatteredpixel.shatteredpixeldungeon.actors.blobs.Fire {
    native <methods>;
}
-keep class com.shatteredpixel.shatteredpixeldungeon.actors.blobs.ToxicGas {
    native <methods>;
}
-keep class com.shatteredpixel.shatteredpixeldungeon.actors.blobs.ParalyticGas {
    native <methods>;
}
-keep class com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Poison {
    native <methods>;
}
-keep class com.shatteredpixel.shatteredpixeldungeon.actors.buffs.Burning {
    native <methods>;
}

# Hero.attackSkill is invoked through the Rust gameplay JNI bridge.
-keep class com.shatteredpixel.shatteredpixeldungeon.actors.hero.Hero {
    native <methods>;
}

# JNI entry points for Rust-owned FPS simulation and GPU viewmodel mesh data.
-keep class com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge {
    native <methods>;
}
-keep class com.shatteredpixel.shatteredpixeldungeon.utils.RustGameModeBridge {
    native <methods>;
}

-keep class com.shatteredpixel.shatteredpixeldungeon.levels.Patch {
    native <methods>;
}
# called from Rust through JNI
-keep class com.watabou.utils.Random {
    public static float Float();
    public static int Int(int, int);
}
-keep class com.shatteredpixel.shatteredpixeldungeon.actors.CampaignVision {
    native <methods>;
}
-keep class com.shatteredpixel.shatteredpixeldungeon.levels.TerrainMasks {
    native <methods>;
}
-keep class com.shatteredpixel.shatteredpixeldungeon.levels.features.Maze {
    native <methods>;
}
-keep class com.shatteredpixel.shatteredpixeldungeon.levels.rooms.standard.PatchRoom {
    native <methods>;
}
-keep class com.shatteredpixel.shatteredpixeldungeon.actors.mobs.MobNavigation {
    native <methods>;
}
-keepclassmembers class com.shatteredpixel.shatteredpixeldungeon.actors.Char {
    public boolean[] modifyPassable(boolean[]);
}

# Ordered room graph JNI entry points.
-keep class com.watabou.utils.Graph {
    native <methods>;
}

-keep class com.shatteredpixel.shatteredpixeldungeon.levels.painters.GrassPainter {
    native <methods>;
}

-keep class com.shatteredpixel.shatteredpixeldungeon.levels.painters.WaterPainter {
    native <methods>;
}

-keep class com.shatteredpixel.shatteredpixeldungeon.levels.painters.TrapPainter {
    native <methods>;
}
-keepclassmembers class * implements com.shatteredpixel.shatteredpixeldungeon.levels.painters.TrapPainter$Bridge {
    public *;
}

-keep class com.shatteredpixel.shatteredpixeldungeon.items.LootDeck {
    native <methods>;
}

-keep class com.shatteredpixel.shatteredpixeldungeon.actors.mobs.MobRotation {
    native <methods>;
}

-keep class com.shatteredpixel.shatteredpixeldungeon.levels.painters.BiomePainter {
    native <methods>;
}

-keep class com.shatteredpixel.shatteredpixeldungeon.levels.painters.MineGold {
    native <methods>;
}

-keep class com.shatteredpixel.shatteredpixeldungeon.levels.painters.CaveTerrain {
    native <methods>;
}
