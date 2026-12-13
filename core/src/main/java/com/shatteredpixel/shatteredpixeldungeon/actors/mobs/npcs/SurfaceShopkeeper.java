package com.shatteredpixel.shatteredpixeldungeon.actors.mobs.npcs;

import com.shatteredpixel.shatteredpixeldungeon.messages.Messages;

/** The surface merchant has independent lore while retaining normal trade behavior. */
public class SurfaceShopkeeper extends Shopkeeper {
    @Override
    public String chatText() {
        return Messages.get(SurfaceShopkeeper.class, "town_chat");
    }
}
