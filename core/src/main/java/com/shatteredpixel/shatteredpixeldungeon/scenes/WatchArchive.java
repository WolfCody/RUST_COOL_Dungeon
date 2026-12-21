// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.messages.Messages;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;

/** Localized field-radio pages. Native progression is sampled only on arrival or tuning. */
final class WatchArchive {
    private int unlocked, page, gold, operator;
    private boolean freed;
    private String channel, title;
    boolean reading;
    String notice, entry, toggle, close, previous, next;

    static String text(String key, Object... args) {
        return Messages.get(WatchArchive.class, key, args);
    }

    static boolean signalAt(int depth) {
        return depth == 1 || RustFpsBridge.watchArchive(depth, false)
                > RustFpsBridge.watchArchive(depth - 1, false);
    }

    void tune(int deepest, boolean amulet, boolean liberated, int operatorId) {
        unlocked = RustFpsBridge.watchArchive(deepest, amulet);
        operator = operatorId;
        freed = liberated;
        reading = false;
        channel = null;
        close = text("close");
        previous = text("prev");
        next = text("next");
        notice = text("notice", text("title_" + unlocked));
        select(unlocked);
    }

    private void select(int index) {
        page = index;
        title = text("page", page, unlocked, text("title_" + page));
        toggle = reading ? text("supply") : text("archive", unlocked);
        entry = text(page == 1 ? "call_" + operator : page == 8 && freed ? "freed" : "log_" + page);
        if (page == 8) entry += " " + text("home_" + operator);
    }

    String heading(int balance) {
        if (reading) return title;
        if (channel == null || gold != balance) {
            gold = balance;
            channel = text("channel", gold);
        }
        return channel;
    }

    boolean hasPrevious() { return page > 1; }
    boolean hasNext() { return page < unlocked; }

    boolean touch(float x, float y, float width, float height) {
        if (FpsHudLayout.RADIO_ARCHIVE.contains(x, y, width, height)) {
            reading = !reading;
            select(page);
            return true;
        }
        if (!reading) return false;
        if (hasPrevious() && FpsHudLayout.RADIO_PREV.contains(x, y, width, height)) select(page - 1);
        else if (hasNext() && FpsHudLayout.RADIO_NEXT.contains(x, y, width, height)) select(page + 1);
        return true;
    }
}
