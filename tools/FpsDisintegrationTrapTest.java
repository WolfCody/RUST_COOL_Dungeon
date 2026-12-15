import java.lang.reflect.Method;
import java.util.Arrays;
import java.util.HashSet;
import java.util.HashMap;
import com.watabou.noosa.Game;
import com.watabou.utils.SparseArray;

import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.actors.Actor;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.Hero;
import com.shatteredpixel.shatteredpixeldungeon.levels.Level;
import com.shatteredpixel.shatteredpixeldungeon.levels.Terrain;
import com.shatteredpixel.shatteredpixeldungeon.levels.traps.DisintegrationTrap;
import com.shatteredpixel.shatteredpixeldungeon.scenes.RustFpsScene;

public final class FpsDisintegrationTrapTest {
    private static final int START = 11, TRAP = 12;

    private static final class Floor extends Level {
        Floor() {
            setSize(9, 9);
            mobs = new HashSet<>();
            heaps = new SparseArray<>();
            blobs = new HashMap<>();
            plants = new SparseArray<>();
            traps = new SparseArray<>();
            Arrays.fill(map, Terrain.EMPTY);
            map[TRAP] = Terrain.TRAP;
            heroFOV[TRAP] = true;
        }

        @Override protected boolean build() { return true; }
        @Override protected void createMobs() {}
        @Override protected void createItems() {}
    }

    private static final class SpriteFreeHero extends Hero {
        int trapDamage;
        @Override public void damage(int amount, Object source) {
            if (!(source instanceof DisintegrationTrap)) throw new AssertionError(source);
            trapDamage += amount;
            HP -= amount;
        }
    }

    public static void main(String[] args) throws Exception {
        new Game(null, null);
        Game.version = "4.0.3-INDEV";
        Actor.clear();
        Floor level = new Floor();
        SpriteFreeHero hero = new SpriteFreeHero();
        Dungeon.level = level;
        Dungeon.hero = hero;
        Dungeon.depth = 18;
        hero.pos = START;
        hero.HP = hero.HT = 100;
        Actor.add(hero);

        DisintegrationTrap trap = new DisintegrationTrap();
        trap.set(TRAP);
        level.setTrap(trap, TRAP);
        RustFpsScene scene = new RustFpsScene();
        Method enter = RustFpsScene.class.getDeclaredMethod("applyCampaignCellEntry", Level.class, Hero.class, int.class);
        enter.setAccessible(true);
        enter.invoke(scene, level, hero, TRAP);
        if (hero.sprite != null || hero.pos != TRAP || trap.active || level.map[TRAP] != Terrain.INACTIVE_TRAP) {
            throw new AssertionError("visible trap did not trigger and disarm without a 2D sprite");
        }
        int damage = hero.trapDamage;
        if (damage < 48 || damage > 68 || hero.HP != 100 - damage) {
            throw new AssertionError("trap failed to apply its original scaled damage: " + damage);
        }
        enter.invoke(scene, level, hero, START);
        enter.invoke(scene, level, hero, TRAP);
        if (hero.trapDamage != damage) throw new AssertionError("disarmed trap struck twice");
        System.out.println("PASS 3D campaign cell entry applies disintegration damage once without a 2D sprite");
    }
}
