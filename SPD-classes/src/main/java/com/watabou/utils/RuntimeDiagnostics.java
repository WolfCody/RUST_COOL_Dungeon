/*
 * Pixel Dungeon
 * Copyright (C) 2012-2015 Oleg Dolya
 *
 * Shattered Pixel Dungeon
 * Copyright (C) 2014-2026 Evan Debenham
 *
 * This program is free software: you can redistribute it and/or modify
 * it under the terms of the GNU General Public License as published by
 * the Free Software Foundation, either version 3 of the License, or
 * (at your option) any later version.
 */

package com.watabou.utils;

import java.lang.reflect.Method;

/**
 * Optional cross-module runtime checkpoint hook.
 *
 * The base game and shared utility module do not depend on Android APIs.
 * When running inside the Android application this forwards stage markers
 * to AndroidCrashDiagnostics; desktop or test runtimes simply no-op.
 */
public final class RuntimeDiagnostics {

    private static final String ANDROID_REPORTER =
            "com.shatteredpixel.shatteredpixeldungeon.android.AndroidCrashDiagnostics";

    private static volatile Method markMethod;
    private static volatile boolean lookupAttempted;

    private RuntimeDiagnostics() {
    }

    public static void mark(String stage) {
        try {
            Method method = markMethod;
            if (method == null && !lookupAttempted) {
                synchronized (RuntimeDiagnostics.class) {
                    method = markMethod;
                    if (method == null && !lookupAttempted) {
                        lookupAttempted = true;
                        Class<?> reporter = Class.forName(ANDROID_REPORTER);
                        method = reporter.getMethod("markStage", String.class);
                        markMethod = method;
                    }
                }
            }
            if (method != null) {
                method.invoke(null, stage);
            }
        } catch (Throwable ignored) {
            // Runtime diagnostics are optional and must never change game behaviour.
        }
    }
}
