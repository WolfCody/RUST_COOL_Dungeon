package com.shatteredpixel.shatteredpixeldungeon.actors.mobs.npcs;

import com.shatteredpixel.shatteredpixeldungeon.Assets;
import com.shatteredpixel.shatteredpixeldungeon.Dungeon;
import com.shatteredpixel.shatteredpixeldungeon.items.TavernBottle;
import com.shatteredpixel.shatteredpixeldungeon.ShatteredPixelDungeon;
import com.shatteredpixel.shatteredpixeldungeon.actors.Char;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.Hero;
import com.shatteredpixel.shatteredpixeldungeon.actors.hero.HeroClass;
import com.shatteredpixel.shatteredpixeldungeon.scenes.GameScene;
import com.shatteredpixel.shatteredpixeldungeon.sprites.TownResidentSprite;
import com.shatteredpixel.shatteredpixeldungeon.sprites.ItemSpriteSheet;
import com.shatteredpixel.shatteredpixeldungeon.messages.Messages;
import com.shatteredpixel.shatteredpixeldungeon.windows.WndTitledMessage;
import com.shatteredpixel.shatteredpixeldungeon.windows.WndOptions;
import com.shatteredpixel.shatteredpixeldungeon.windows.WndRoseVignette;
import com.shatteredpixel.shatteredpixeldungeon.levels.SurfaceTownLevel;
import com.shatteredpixel.shatteredpixeldungeon.utils.GLog;
import com.shatteredpixel.shatteredpixeldungeon.utils.RoseQuest;
import java.io.IOException;
import java.util.ArrayList;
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
        GROCER(null, "Pyaterochka", "Welcome to checkout five."),
        MEDIC(null, "Medic", "I treat wounds here in town."),
        INNKEEPER(HeroClass.HUNTRESS, "Mara, innkeeper", "Forty-five gold. The room on the left."),
        QUARTERMASTER(null, "Quartermaster", "I keep supplies safe between expeditions."),
        CONTRACT_AGENT(null, "Contract clerk", "Bring news of your expeditions for a reward."),
        BARKEEP(null, "Barkeep", "Welcome to the Howling Wolf.", "Ale and Green Wolf are available at the counter."),
        GUARD_REIN(HeroClass.WARRIOR, "Guard Rein", "Be careful down there, hero.", "We keep the monsters from reaching the town.", "Check your ammo and medicine before descending.", "The merchant is northwest of the fountain; the tavern is southeast."),
        GUARD_BROOK(HeroClass.WARRIOR, "Guard Brook", "As long as we stand here, Wolf Haven is safe.", "Strange sounds come from below at night.", "Return safely, adventurer.", "The archive is northeast of the fountain. Ask the librarian for advice."),
        RETURNED_GHOST(HeroClass.WARRIOR, "The returned traveler", "I had forgotten what morning sounded like."),
        DZEK_FREE(HeroClass.WOLF_OPERATOR, "Dzek, the free knight",
                "You kept your word. Look: the sun rises over Wolf Haven, and for the first time in centuries I feel its warmth.",
                "The Amulet lent me power, but stole my will. My true magic opens roads instead of closing them.",
                "I shall guard this city by choice, not by oath. May your blade rest, my friend."),
        DEALER(null, "Ivory Dice", "Low or high?"),
        MINER(HeroClass.ROGUE, "Old Finn", "The mine is quiet.", "Listen to the dice.", "Time to go home.");

        public final HeroClass heroClass;
        public final String title;
        private final String[] lines;
        Role(HeroClass heroClass, String title, String... lines) {
            this.heroClass = heroClass;
            this.title = title;
            this.lines = lines;
        }
        public boolean isService() {
            return this == MEDIC || this == INNKEEPER || this == QUARTERMASTER
                    || this == CONTRACT_AGENT || this == GROCER || this == DEALER;
        }
        public boolean isGuard() { return this == GUARD_REIN || this == GUARD_BROOK; }
        public int armorTier() { return isGuard() ? 4 : heroClass == null ? 0 : 1; }
        /** Cosmetic only: these are never real inventory items or combat weapons. */
        public int weaponImage() {
            switch (this) {
                case WARRIOR: return ItemSpriteSheet.WORN_SHORTSWORD;
                case MAGE: return ItemSpriteSheet.MAGES_STAFF;
                case ROGUE: return ItemSpriteSheet.DAGGER;
                case HUNTRESS: return ItemSpriteSheet.SPIRIT_BOW;
                case DUELIST: return ItemSpriteSheet.RAPIER;
                case CLERIC: return ItemSpriteSheet.CUDGEL;
                case GUARD_REIN: case GUARD_BROOK: return ItemSpriteSheet.AK102;
                default: return -1;
            }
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
    @Override public String name() {
        String localized = Messages.get(TownResident.class, role.name() + "_name");
        return Messages.NO_TEXT_FOUND.equals(localized) ? role.title : localized;
    }
    @Override public String description() {
        if (role == Role.INNKEEPER) return Messages.get(TownResident.class, "inn_widow_desc");
        return role.isGuard() ? Messages.get(TownResident.class, "guard_desc") : Messages.get(TownResident.class, "resident_desc");
    }
    @Override public boolean reset() { return true; }
    @Override public void damage(int amount, Object source) { /* peaceful hub NPC */ }
    @Override public boolean interact(Char c) {
        if (c == Dungeon.hero && GameScene.isGameSceneActive()) {
            com.watabou.noosa.Game.runOnRenderThread(new com.watabou.utils.Callback() {
                @Override public void call() {
                    if (GameScene.isGameSceneActive()) {
                        if (role == Role.BARKEEP && Dungeon.level instanceof SurfaceTownLevel) {
                            openTavernMenu();
                        } else if (isInnHost()) {
                            openInnMenu(null);
                        } else if (role.isService() && Dungeon.level instanceof SurfaceTownLevel) {
                            openServiceMenu(0, null);
                        } else {
                            GameScene.show(new WndTitledMessage(sprite(), name(), nextDialogue()));
                        }
                    }
                }
            });
        }
        return true;
    }
    /** Same prices and transaction checks for both campaign views. */
    public static int tavernPrice(int strength) {
        return TavernBottle.price(strength);
    }

    public static boolean purchaseTavernDrink(int strength) {
        return TavernBottle.purchase(strength);
    }

    private void openTavernMenu() {
        GameScene.show(new WndOptions(sprite(), name(),
                Messages.get(TownResident.class, "tavern_menu", Dungeon.gold,
                        TavernBottle.stored(1), TavernBottle.stored(2)),
                Messages.get(TownResident.class, "tavern_ale", tavernPrice(1)),
                Messages.get(TownResident.class, "tavern_wolf", tavernPrice(2)),
                Messages.get(TownResident.class, "tavern_leave")) {
            @Override protected boolean enabled(int index) {
                return index == 2 || (Dungeon.hero != null && Dungeon.hero.isAlive()
                        && Dungeon.gold >= tavernPrice(index + 1));
            }
            @Override protected void onSelect(int index) {
                if (index < 0 || index > 1 || !GameScene.isGameSceneActive()
                        || !(Dungeon.level instanceof SurfaceTownLevel)
                        || ((SurfaceTownLevel)Dungeon.level).residentAt(TownResident.this.pos) != TownResident.this) return;
                if (purchaseTavernDrink(index + 1)) {
                    GLog.i(Messages.get(TownResident.class, "tavern_purchased"));
                } else {
                    GLog.w(Messages.get(TownResident.class, "tavern_unavailable"));
                }
                openTavernMenu();
            }
        });
    }

    private SurfaceTownLevel activeInn() {
        if (!(Dungeon.level instanceof SurfaceTownLevel)) return null;
        SurfaceTownLevel town = (SurfaceTownLevel)Dungeon.level;
        if (town.isInnHost(this)) return town;
        // A nonstandard saved town can keep its old map if expansion is unsafe.
        // The original innkeeper still offers a normal finish after a valid return.
        return role == Role.INNKEEPER && town.residentAt(pos) == this
                && RoseQuest.canFinishRun(Dungeon.hero) ? town : null;
    }

    private SurfaceTownLevel contactedInn() {
        SurfaceTownLevel town = activeInn();
        Hero hero = Dungeon.hero;
        return town != null && hero != null && hero.isAlive()
                && town.distance(hero.pos, pos) <= 1 ? town : null;
    }

    public boolean isInnHost() { return activeInn() != null; }

    public static String innText(String key, Object... args) {
        return Messages.get(TownResident.class, "inn_" + key, args);
    }

    public boolean innCanOfferRose() {
        SurfaceTownLevel town = contactedInn();
        return town != null && town.canHostReunion(Dungeon.hero.pos)
                && RoseQuest.canReunite(Dungeon.hero);
    }

    public boolean innCanDiscussRose() {
        return contactedInn() != null && RoseQuest.canDiscuss(Dungeon.hero);
    }

    public boolean innCanReplayReunion() {
        return contactedInn() != null && RoseQuest.isReunited(Dungeon.hero);
    }

    public String innStoryStatus() {
        SurfaceTownLevel town = contactedInn();
        if (town == null) return innText("room_busy");
        if (RoseQuest.canReunite(Dungeon.hero) && !town.canHostReunion(Dungeon.hero.pos)) {
            return innText("rose_room_busy");
        }
        return innText(RoseQuest.discussionHint(Dungeon.hero));
    }

    public boolean innCanFinish() {
        return contactedInn() != null && RoseQuest.canFinishRun(Dungeon.hero);
    }

    public String rentInnRoom(TownServices.Heal heal) {
        SurfaceTownLevel town = contactedInn();
        Hero hero = Dungeon.hero;
        if (town == null) return innText("room_busy");
        if (!town.isInnHost(this)) return TownServices.perform(Role.INNKEEPER, 1, 0, heal);
        if (!town.innGuestBedAvailable(hero)) return innText("room_busy");
        int before = Dungeon.gold;
        String result = TownServices.perform(Role.INNKEEPER, 1, 0, heal);
        if (Dungeon.gold < before && town.enterInnGuestRoom(hero)) {
            return innText("morning") + "\n" + result;
        }
        return result;
    }

    public boolean offerInnRose() {
        SurfaceTownLevel town = contactedInn();
        if (town == null || !innCanOfferRose() || !RoseQuest.reunite(Dungeon.hero)) return false;
        town.ensureReturnedGhost(Dungeon.hero.pos, true);
        try {
            Dungeon.saveAll();
        } catch (IOException error) {
            ShatteredPixelDungeon.reportException(error);
        }
        return true;
    }

    public boolean finishInnStory() {
        return innCanFinish() && RoseQuest.finishRun(Dungeon.hero);
    }

    private void openInnMenu(String feedback) {
        if (contactedInn() == null) return;
        String description = innText("quiet", TownServices.INN_REST_PRICE);
        if (feedback != null) description = feedback + "\n\n" + description;
        ArrayList<String> choices = new ArrayList<>();
        choices.add(innText("rent", TownServices.INN_REST_PRICE));
        int rose = innCanOfferRose() ? choices.size() : -1;
        if (rose >= 0) choices.add(innText("offer"));
        int finish = innCanFinish() ? choices.size() : -1;
        if (finish >= 0) choices.add(innText("finish"));
        choices.add(Messages.get(TownResident.class, "tavern_leave"));
        GameScene.show(new WndOptions(sprite(), name(), description, choices.toArray(new String[0])) {
            @Override protected void onSelect(int index) {
                if (index == 0) {
                    String result = rentInnRoom(amount -> {
                        if (Dungeon.hero == null || !Dungeon.hero.isAlive()) return 0;
                        int healed = Math.min(amount, Math.max(0, Dungeon.hero.HT - Dungeon.hero.HP));
                        Dungeon.hero.HP += healed;
                        return healed;
                    });
                    if (contactedInn() == null) {
                        GameScene.show(new WndTitledMessage(sprite(), name(), result));
                    } else {
                        openInnMenu(result);
                    }
                } else if (index >= 0 && index == rose) {
                    if (offerInnRose()) {
                        com.watabou.noosa.Scene scene = com.watabou.noosa.Game.scene();
                        GameScene.show(new WndRoseVignette(() -> {
                            if (scene == com.watabou.noosa.Game.scene() && GameScene.isGameSceneActive()) {
                                GameScene.show(new WndTitledMessage(sprite(), innText("ending_title"), innText("reunion")));
                            }
                        }));
                    } else {
                        openInnMenu(innText("rose_unavailable"));
                    }
                } else if (index >= 0 && index == finish) {
                    GameScene.show(new WndOptions(sprite(), name(), innText("finish_confirm"),
                            innText("finish"), innText("stay")) {
                        @Override protected void onSelect(int choice) {
                            if (choice == 0) finishInnStory();
                        }
                    });
                }
            }
        });
    }

    private void openServiceMenu(final int cursor, String feedback) {
        String message = TownServices.status(role, cursor);
        if (feedback != null) message = feedback + "\n\n" + message;
        GameScene.show(new WndOptions(sprite(), name(), message,
                TownServices.option(role, 0), TownServices.option(role, 1),
                Messages.get(TownResident.class, "tavern_leave")) {
            @Override protected void onSelect(int index) {
                if (index < 0 || index > 1 || !GameScene.isGameSceneActive()
                        || !(Dungeon.level instanceof SurfaceTownLevel)) return;
                int next = cursor;
                String result = null;
                if (role == Role.QUARTERMASTER && index == 0) next++;
                else {
                    result = TownServices.perform(role, index, cursor, amount -> {
                        if (Dungeon.hero == null || !Dungeon.hero.isAlive()) return 0;
                        int healed = Math.min(amount, Math.max(0, Dungeon.hero.HT - Dungeon.hero.HP));
                        Dungeon.hero.HP += healed;
                        return healed;
                    });
                    if (role == Role.QUARTERMASTER) next = 0;
                }
                openServiceMenu(next, result);
            }
        });
    }

    public String nextDialogue() {
        boolean winter = Dungeon.level instanceof com.shatteredpixel.shatteredpixeldungeon.levels.SurfaceTownLevel
                && ((com.shatteredpixel.shatteredpixeldungeon.levels.SurfaceTownLevel) Dungeon.level).holiday();
        String key = role.name() + "_line" + nextLine;
        String line = winter && role.isGuard() ? Messages.get(TownResident.class, key + "_winter") : Messages.NO_TEXT_FOUND;
        if (Messages.NO_TEXT_FOUND.equals(line)) line = Messages.get(TownResident.class, key);
        if (Messages.NO_TEXT_FOUND.equals(line)) line = role.lines[nextLine];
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
