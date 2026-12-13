package com.shatteredpixel.shatteredpixeldungeon.sprites;

import com.shatteredpixel.shatteredpixeldungeon.actors.Char;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.npcs.TownResident;
import com.watabou.noosa.TextureFilm;

/** Idle-only resident presentation; no combat or player sprite state. */
public class TownResidentSprite extends MobSprite {
    private ItemSprite displayedWeapon;
    private int displayedWeaponId = -1;
    @Override public void linkVisuals(Char ch) {
        super.linkVisuals(ch);
        if (!(ch instanceof TownResident)) return;
        TownResident.Role role = ((TownResident) ch).role;
        texture(role.texturePath());
        boolean hero = role.heroClass != null;
        TextureFilm film = new TextureFilm(texture, hero ? 12 : 14, hero ? 15 : 14);
        // The original hero atlas has one armor tier per 15-pixel row.
        int first = hero ? (texture.width / 12) * Math.min(role.armorTier(), Math.max(0, texture.height / 15 - 1)) : 0;
        idle = new Animation(2, true);
        idle.frames(film, first, first, first + 1, first);
        if (displayedWeaponId != role.weaponImage()) {
            if (displayedWeapon != null) displayedWeapon.destroy();
            displayedWeaponId = role.weaponImage();
            displayedWeapon = displayedWeaponId < 0 ? null : new ItemSprite(displayedWeaponId);
            if (displayedWeaponId == ItemSpriteSheet.AK102) {
                displayedWeapon.texture(com.shatteredpixel.shatteredpixeldungeon.Assets.Sprites.AK102_ITEM);
                displayedWeapon.frame(0, 0, 16, 16);
            }
        }
        run = idle.clone();
        attack = idle.clone();
        operate = idle.clone();
        zap = idle.clone();
        die = new Animation(1, false);
        die.frames(film, first);
        idle();
    }

    @Override public void draw() {
        super.draw();
        if (displayedWeapon == null || !visible || !alive) return;
        displayedWeapon.camera = camera();
        displayedWeapon.scale.set(0.65f, 0.65f);
        displayedWeapon.flipHorizontal = flipHorizontal;
        displayedWeapon.x = x + (flipHorizontal ? -3f : width() - 4f);
        displayedWeapon.y = y + height() * 0.42f;
        displayedWeapon.draw();
    }

    @Override public void destroy() {
        if (displayedWeapon != null) {
            displayedWeapon.destroy();
            displayedWeapon = null;
        }
        super.destroy();
    }
}
