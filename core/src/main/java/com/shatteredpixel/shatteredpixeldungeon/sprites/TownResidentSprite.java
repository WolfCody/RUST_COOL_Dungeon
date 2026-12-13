package com.shatteredpixel.shatteredpixeldungeon.sprites;

import com.shatteredpixel.shatteredpixeldungeon.actors.Char;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.npcs.TownResident;
import com.watabou.noosa.TextureFilm;

/** Idle-only resident presentation; no combat or player sprite state. */
public class TownResidentSprite extends MobSprite {
    @Override public void linkVisuals(Char ch) {
        super.linkVisuals(ch);
        if (!(ch instanceof TownResident)) return;
        TownResident.Role role = ((TownResident) ch).role;
        texture(role.texturePath());
        boolean hero = role.heroClass != null;
        TextureFilm film = new TextureFilm(texture, hero ? 12 : 14, hero ? 15 : 14);
        idle = new Animation(2, true);
        idle.frames(film, 0, 0, 1, 0);
        run = idle.clone();
        attack = idle.clone();
        operate = idle.clone();
        zap = idle.clone();
        die = new Animation(1, false);
        die.frames(film, 0);
        idle();
    }
}
