// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.android;

import android.content.pm.PackageInfo;
import android.content.pm.PackageManager;
import android.os.Build;

/** Shared by startup, crash diagnostics and the missing-native recovery activity. */
final class AndroidPackageCompat {
    private AndroidPackageCompat() {}

    static long versionCode(PackageInfo info) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) return info.getLongVersionCode();
        return legacyCode(info);
    }

    @SuppressWarnings("deprecation") // API 21-27 only.
    private static int legacyCode(PackageInfo info) {
        return info.versionCode;
    }

    static String installer(PackageManager manager, String name) {
        try {
            String installer = Build.VERSION.SDK_INT >= Build.VERSION_CODES.R
                    ? manager.getInstallSourceInfo(name).getInstallingPackageName()
                    : legacyInstaller(manager, name);
            if (installer != null) return installer;
        } catch (PackageManager.NameNotFoundException | RuntimeException ignored) {
            // Installation metadata can be unavailable for sideloaded builds.
        }
        return "???";
    }

    @SuppressWarnings("deprecation") // No InstallSourceInfo before API 30.
    private static String legacyInstaller(PackageManager manager, String name) {
        return manager.getInstallerPackageName(name);
    }
}
