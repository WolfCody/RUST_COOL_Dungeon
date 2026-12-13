// SPDX-License-Identifier: GPL-3.0-or-later

package com.shatteredpixel.shatteredpixeldungeon.utils;

/** Rust eligibility and save-phase transitions for the Sad Ghost's rose. */
public final class RustRoseQuest {

    // Stable save values; keep aligned with dungeon_core::rose_quest::RoseQuestPhase.
    public static final int NOT_STARTED = 0;
    public static final int ASCENDED_WITH_ROSE = 1;
    public static final int REUNITED = 2;
    public static final int REUNION_CUE_CHANNELS = 6;

    private RustRoseQuest() {
    }

    public static boolean isRestoredRose(int roseLevel, boolean cursed) {
        RustLibrary.ensureLoaded();
        return nativeIsRestoredRose(roseLevel, cursed);
    }

    public static int onSurfaceArrival(int phase, boolean completedAscension,
                                       boolean ghostQuestCompleted, boolean hasRestoredUncursedRose) {
        RustLibrary.ensureLoaded();
        return nativeOnSurfaceArrival(phase, completedAscension, ghostQuestCompleted, hasRestoredUncursedRose);
    }

    public static boolean canReunite(int phase, boolean onSurface,
                                     boolean interactingWithWidow, boolean hasRestoredUncursedRose) {
        RustLibrary.ensureLoaded();
        return nativeCanReunite(phase, onSurface, interactingWithWidow, hasRestoredUncursedRose);
    }

    /** Computes the next phase; do not persist it until the rose has been handed over. */
    public static int reunite(int phase, boolean onSurface,
                              boolean interactingWithWidow, boolean hasRestoredUncursedRose) {
        RustLibrary.ensureLoaded();
        return nativeReunite(phase, onSurface, interactingWithWidow, hasRestoredUncursedRose);
    }

    /** Samples the visual cue without changing the saved quest. */
    public static boolean sampleReunionCue(float elapsed, float[] channels) {
        if (channels == null || channels.length < REUNION_CUE_CHANNELS) return true;
        RustLibrary.ensureLoaded();
        return nativeSampleReunionCue(elapsed, channels);
    }

    private static native boolean nativeSampleReunionCue(float elapsed, float[] channels);

    private static native boolean nativeIsRestoredRose(int roseLevel, boolean cursed);
    private static native int nativeOnSurfaceArrival(int phase, boolean completedAscension,
                                                     boolean ghostQuestCompleted, boolean hasRestoredUncursedRose);
    private static native boolean nativeCanReunite(int phase, boolean onSurface,
                                                   boolean interactingWithWidow, boolean hasRestoredUncursedRose);
    private static native int nativeReunite(int phase, boolean onSurface,
                                            boolean interactingWithWidow, boolean hasRestoredUncursedRose);
}
