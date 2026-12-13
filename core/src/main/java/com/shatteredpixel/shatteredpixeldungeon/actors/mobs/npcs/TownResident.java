package com.shatteredpixel.shatteredpixeldungeon.actors.mobs.npcs;

import com.shatteredpixel.shatteredpixeldungeon.Assets;
import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.actors.Char;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.HeroClass;
import com.shatteredpixel.shatteredpixeldungeon.scenes.GameScene;
import com.shatteredpixel.shatteredpixeldungeon.sprites.TownResidentSprite;
import com.shatteredpixel.shatteredpixeldungeon.windows.WndTitledMessage;
import com.watabou.utils.Bundle;

/** A non-combat resident; persisted with the original campaign level. */
public class TownResident extends NPC {
    public enum Role {
        WARRIOR(HeroClass.WARRIOR, "Warrior", "Keep a medkit ready before a boss.", "Armor matters. Do not rush a crowded room."),
        MAGE(HeroClass.MAGE, "Mage", "Identify unfamiliar items before relying on them.", "Save your best scrolls for hard encounters."),
        ROGUE(HeroClass.ROGUE, "Rogue", "Check corners and retreat when surrounded.", "A closed door can buy you time."),
        HUNTRESS(HeroClass.HUNTRESS, "Huntress", "Keep moving and leave yourself an escape route.", "Take time to aim when the path is clear."),
        DUELIST(HeroClass.DUELIST, "Duelist", "Learn your weapon before challenging a boss.", "Reload behind cover, not in the open."),
        CLERIC(HeroClass.CLERIC, "Cleric", "Do not wait until your last HP to heal.", "Even brave adventurers need a rest."),
        LIBRARIAN(null, "Librarian", "Different keys open different locks.", "Tengu has two phases. Victory opens the exit.", "Return to Wolf Haven to resupply.", "The Amulet is needed to finish the campaign."),
        BARKEEP(null, "Barkeep", "Welcome to the Howling Wolf.", "Ale and Green Jager are experimental stock.");

        public final HeroClass heroClass;
        public final String title;
        private final String[] lines;
        Role(HeroClass heroClass, String title, String... lines) {
            this.heroClass = heroClass;
            this.title = title;
            this.lines = lines;
        }
        public String texturePath() {
            return heroClass == null ? Assets.Sprites.KEEPER : heroClass.spritesheet();
        }
    }

    public Role role = Role.LIBRARIAN;
    private int nextLine;

    {
        spriteClass = TownResidentSprite.class;
        properties.add(Property.IMMOVABLE);
    }

    public TownResident() {}
    public TownResident(Role role, int cell) {
        this.role = role;
        pos = cell;
    }
    @Override public String name() { return role.title; }
    @Override public String description() { return "A peaceful resident of Wolf Haven."; }
    @Override public boolean reset() { return true; }
    @Override public void damage(int amount, Object source) { /* peaceful hub NPC */ }
    @Override public boolean interact(Char c) {
        if (c == Dungeon.hero && GameScene.isGameSceneActive()) {
            com.watabou.noosa.Game.runOnRenderThread(new com.watabou.utils.Callback() {
                @Override public void call() {
                    if (GameScene.isGameSceneActive()) {
                        GameScene.show(new WndTitledMessage(sprite(), name(), nextDialogue()));
                    }
                }
            });
        }
        return true;
    }
    public String nextDialogue() {
        String line = role.lines[nextLine];
        nextLine = (nextLine + 1) % role.lines.length;
        return line;
    }

    @Override public void storeInBundle(Bundle bundle) {
        super.storeInBundle(bundle);
        bundle.put("town_role", role.name());
        bundle.put("town_line", nextLine);
    }
    @Override public void restoreFromBundle(Bundle bundle) {
        super.restoreFromBundle(bundle);
        if (bundle.contains("town_role")) {
            try { role = Role.valueOf(bundle.getString("town_role")); }
            catch (IllegalArgumentException ignored) { role = Role.LIBRARIAN; }
        }
        nextLine = Math.max(0, bundle.getInt("town_line")) % role.lines.length;
    }

    @Override public TownResidentSprite sprite() {
        TownResidentSprite result = new TownResidentSprite();
        result.linkVisuals(this);
        return result;
    }
}
