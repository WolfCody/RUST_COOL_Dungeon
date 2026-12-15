import com.shatteredpixel.shatteredpixeldungeon.actors.hero.Hero;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.Talent;
import com.shatteredpixel.shatteredpixeldungeon.items.F1;
import com.shatteredpixel.shatteredpixeldungeon.items.Item;
import com.shatteredpixel.shatteredpixeldungeon.items.bombs.Bomb;
import com.watabou.utils.Bundle;

/** Round-trip a real campaign hero without an Android activity. */
public final class ThrowStackTest {
    private static Hero reload(Hero current) {
        Bundle save = new Bundle();
        current.storeInBundle(save);
        Hero loaded = new Hero();
        loaded.restoreFromBundle(save);
        return loaded;
    }

    public static void main(String[] args) {
        Hero hero = new Hero();
        Talent.initClassTalents(hero);
        if (reload(hero).hasThrowPack()) throw new AssertionError("legacy save");
        F1 stack = new F1();
        stack.quantity(2);
        hero.belongings.backpack.items.add(stack);
        hero.receivedThrowPack();
        if (stack.isSimilar(new Bomb())) throw new AssertionError("merged legacy stack");
        Item first = stack.detach(hero.belongings.backpack);
        if (!(first instanceof F1) || first.quantity() != 1 || stack.quantity() != 1)
            throw new AssertionError("first debit");
        Hero loaded = reload(hero);
        F1 restored = loaded.belongings.getItem(F1.class);
        if (restored == null || restored.quantity() != 1 || !restored.stackable || !loaded.hasThrowPack())
            throw new AssertionError("restore");
        if (restored.detach(loaded.belongings.backpack) != restored || loaded.belongings.contains(restored))
            throw new AssertionError("last debit");
        Hero spent = reload(loaded);
        if (!spent.hasThrowPack() || spent.belongings.getItem(F1.class) != null)
            throw new AssertionError("empty stack reissued");
        System.out.println("F-1 campaign stack, hero save/load, last debit and Bomb separation OK");
    }
}
