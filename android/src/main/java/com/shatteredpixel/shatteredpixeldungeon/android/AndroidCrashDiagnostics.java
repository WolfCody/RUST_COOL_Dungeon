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

package com.shatteredpixel.shatteredpixeldungeon.android;

import android.app.Activity;
import android.app.ActivityManager;
import android.app.AlertDialog;
import android.app.ApplicationExitInfo;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.ContentResolver;
import android.content.ContentValues;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageInfo;
import android.net.Uri;
import android.os.Build;
import android.os.Environment;
import android.os.Process;
import android.provider.MediaStore;
import android.widget.Toast;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.io.IOException;
import java.io.PrintWriter;
import java.io.StringWriter;
import java.util.zip.ZipEntry;
import java.util.zip.ZipOutputStream;
import java.nio.charset.StandardCharsets;
import java.text.SimpleDateFormat;
import java.util.Date;
import java.util.List;
import java.util.Locale;

/**
 * Captures Java crashes immediately and Android process-exit details on the
 * next launch. All files remain in the app's private files directory.
 *
 * This deliberately does not replace Android's crash handling: after writing
 * the report, the previously installed uncaught-exception handler is invoked.
 */
public final class AndroidCrashDiagnostics {

    private static final String REPORT_FILE = "wolf-last-crash-report.txt";
    private static final String STAGE_FILE = "wolf-last-runtime-stage.txt";
    private static final String EXIT_MARKER_FILE = "wolf-last-exit-marker.txt";
    private static final String NATIVE_TRACE_FILE = "wolf-last-native-tombstone.pb";
    private static final int MAX_TRACE_BYTES = 2 * 1024 * 1024;

    private static final Object LOCK = new Object();
    private static volatile Context appContext;
    private static volatile String currentStage = "process started";
    private static volatile String persistedStage;
    private static volatile boolean installed;

    private AndroidCrashDiagnostics() {
    }

    public static void install(Context context) {
        if (installed || context == null) {
            return;
        }
        synchronized (LOCK) {
            if (installed) {
                return;
            }
            appContext = context.getApplicationContext();
            capturePreviousProcessExit(appContext);

            final Thread.UncaughtExceptionHandler previous =
                    Thread.getDefaultUncaughtExceptionHandler();
            Thread.setDefaultUncaughtExceptionHandler((thread, error) -> {
                try {
                    writeJavaCrash(thread, error);
                } catch (Throwable ignored) {
                    // Crash reporting must never hide the original exception.
                }
                if (previous != null) {
                    previous.uncaughtException(thread, error);
                } else {
                    Process.killProcess(Process.myPid());
                    System.exit(10);
                }
            });
            installed = true;
            markStage("AndroidLauncher.onCreate: crash reporter installed");
        }
    }

    /** Persist the last known application stage so native crashes are diagnosable. */
    public static void markStage(String stage) {
        if (stage == null || stage.trim().isEmpty()) {
            return;
        }
        if (stage.equals(currentStage)) {
            return;
        }
        currentStage = stage;
        Context context = appContext;
        if (context == null || stage.equals(persistedStage)) {
            return;
        }
        persistedStage = stage;
        String value = timestamp(System.currentTimeMillis())
                + "\nThread: " + Thread.currentThread().getName()
                + "\nStage: " + stage + "\n";
        writeText(new File(context.getFilesDir(), STAGE_FILE), value);
    }

    /** Offer the previous run's report after the LibGDX surface has initialized. */
    public static void showPreviousReport(Activity activity) {
        if (activity == null || activity.isFinishing()) {
            return;
        }
        Context context = activity.getApplicationContext();
        File reportFile = new File(context.getFilesDir(), REPORT_FILE);
        String report = readText(reportFile);
        if (report == null || report.trim().isEmpty()) {
            return;
        }

        File traceFile = new File(context.getFilesDir(), NATIVE_TRACE_FILE);
        boolean hasNativeTrace = traceFile.isFile() && traceFile.length() > 0;
        String dialogMessage = report
                + (hasNativeTrace
                    ? "\\n\\nNative tombstone is saved. Use “Save ZIP” to export it."
                    : "\\n\\nNo native tombstone file is available for this report.");
        activity.runOnUiThread(() -> new AlertDialog.Builder(activity)
                .setTitle("Previous run stopped unexpectedly")
                .setMessage(dialogMessage)
                .setPositiveButton("Save ZIP", (dialog, which) ->
                        saveDiagnosticPackage(activity))
                .setNeutralButton("Copy report", (dialog, which) -> {
                    ClipboardManager clipboard = (ClipboardManager)
                            activity.getSystemService(Context.CLIPBOARD_SERVICE);
                    if (clipboard != null) {
                        clipboard.setPrimaryClip(ClipData.newPlainText(
                                "RUST COOL Dungeon crash report", report));
                        Toast.makeText(activity,
                                "Crash report copied. Paste it into the chat.",
                                Toast.LENGTH_LONG).show();
                    }
                })
                // Dismissing the dialog must never delete the only copy of a tombstone.
                .setNegativeButton("Later", null)
                .show());
    }

    /**
     * Export the private report and native protobuf tombstone as one ZIP.
     * Android 10+ writes directly to the public Downloads collection without
     * requesting broad storage permissions, then opens the system share sheet.
     */
    private static void saveDiagnosticPackage(Activity activity) {
        Context context = activity.getApplicationContext();
        File reportFile = new File(context.getFilesDir(), REPORT_FILE);
        File traceFile = new File(context.getFilesDir(), NATIVE_TRACE_FILE);
        File stageFile = new File(context.getFilesDir(), STAGE_FILE);
        if (!reportFile.isFile() && !traceFile.isFile()) {
            Toast.makeText(activity, "No saved crash report is available.",
                    Toast.LENGTH_LONG).show();
            return;
        }

        String stamp = new SimpleDateFormat("yyyyMMdd-HHmmss", Locale.US)
                .format(new Date(System.currentTimeMillis()));
        String archiveName = "rust-cool-diagnostics-" + stamp + ".zip";
        File temporaryArchive = new File(context.getCacheDir(), archiveName);
        try {
            try (ZipOutputStream zip = new ZipOutputStream(
                    new FileOutputStream(temporaryArchive))) {
                addToArchive(zip, reportFile, "diagnostic-report.txt");
                addToArchive(zip, stageFile, "last-runtime-stage.txt");
                addToArchive(zip, traceFile, "native-tombstone.pb");
            }

            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                ContentValues values = new ContentValues();
                values.put(MediaStore.MediaColumns.DISPLAY_NAME, archiveName);
                values.put(MediaStore.MediaColumns.MIME_TYPE, "application/zip");
                values.put(MediaStore.MediaColumns.RELATIVE_PATH,
                        Environment.DIRECTORY_DOWNLOADS + "/RUST COOL Dungeon");
                values.put(MediaStore.MediaColumns.IS_PENDING, 1);

                ContentResolver resolver = context.getContentResolver();
                Uri savedUri = resolver.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, values);
                if (savedUri == null) {
                    throw new IOException("Android could not create a Downloads entry");
                }
                try (InputStream input = new FileInputStream(temporaryArchive);
                     OutputStream output = resolver.openOutputStream(savedUri)) {
                    if (output == null) {
                        throw new IOException("Android could not open the Downloads entry");
                    }
                    copyStream(input, output);
                    output.flush();
                } catch (IOException error) {
                    resolver.delete(savedUri, null, null);
                    throw error;
                }

                ContentValues completed = new ContentValues();
                completed.put(MediaStore.MediaColumns.IS_PENDING, 0);
                resolver.update(savedUri, completed, null, null);
                Toast.makeText(activity,
                        "Diagnostic ZIP saved to Downloads/RUST COOL Dungeon.",
                        Toast.LENGTH_LONG).show();

                Intent send = new Intent(Intent.ACTION_SEND);
                send.setType("application/zip");
                send.putExtra(Intent.EXTRA_STREAM, savedUri);
                send.setClipData(ClipData.newUri(
                        resolver, "RUST COOL Dungeon diagnostics", savedUri));
                send.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
                try {
                    activity.startActivity(Intent.createChooser(
                            send, "Send crash diagnostics"));
                } catch (RuntimeException ignored) {
                    // The ZIP is already available in Downloads.
                }
            } else {
                File documents = context.getExternalFilesDir(Environment.DIRECTORY_DOCUMENTS);
                if (documents == null || (!documents.isDirectory() && !documents.mkdirs())) {
                    throw new IOException("App documents directory is unavailable");
                }
                File destination = new File(documents, archiveName);
                try (InputStream input = new FileInputStream(temporaryArchive);
                     OutputStream output = new FileOutputStream(destination)) {
                    copyStream(input, output);
                    output.flush();
                }
                Toast.makeText(activity,
                        "Diagnostic ZIP saved: " + destination.getAbsolutePath(),
                        Toast.LENGTH_LONG).show();
            }
        } catch (Exception error) {
            Toast.makeText(activity,
                    "Could not export diagnostics: " + error.getMessage(),
                    Toast.LENGTH_LONG).show();
        } finally {
            deleteQuietly(temporaryArchive);
        }
    }

    private static void addToArchive(ZipOutputStream archive, File source, String entryName)
            throws IOException {
        if (!source.isFile()) {
            return;
        }
        archive.putNextEntry(new ZipEntry(entryName));
        try (InputStream input = new FileInputStream(source)) {
            byte[] buffer = new byte[8192];
            int count;
            while ((count = input.read(buffer)) != -1) {
                archive.write(buffer, 0, count);
            }
        }
        archive.closeEntry();
    }

    private static void copyStream(InputStream input, OutputStream output) throws IOException {
        byte[] buffer = new byte[8192];
        int count;
        while ((count = input.read(buffer)) != -1) {
            output.write(buffer, 0, count);
        }
    }

    private static void writeJavaCrash(Thread thread, Throwable error) {
        Context context = appContext;
        if (context == null) {
            return;
        }
        StringWriter stack = new StringWriter();
        error.printStackTrace(new PrintWriter(stack));
        String report = header(context)
                + "\nCrash type: Java uncaught exception"
                + "\nThread: " + (thread == null ? "unknown" : thread.getName())
                + "\nLast stage: " + readLastStage(context)
                + "\n\nException:\n" + stack;
        writeText(new File(context.getFilesDir(), REPORT_FILE), report);
    }

    private static void capturePreviousProcessExit(Context context) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.R) {
            return;
        }
        try {
            ActivityManager manager = (ActivityManager)
                    context.getSystemService(Context.ACTIVITY_SERVICE);
            if (manager == null) {
                return;
            }
            List<ApplicationExitInfo> exits = manager.getHistoricalProcessExitReasons(
                    context.getPackageName(), 0, 8);
            if (exits == null || exits.isEmpty()) {
                return;
            }

            long lastRecorded = readLong(new File(context.getFilesDir(), EXIT_MARKER_FILE));
            ApplicationExitInfo latestUnexpected = null;
            long newestTimestamp = lastRecorded;

            for (ApplicationExitInfo exit : exits) {
                if (exit == null) {
                    continue;
                }
                long timestamp = exit.getTimestamp();
                newestTimestamp = Math.max(newestTimestamp, timestamp);
                if (timestamp > lastRecorded
                        && isUnexpectedExitReason(exit.getReason())
                        && (latestUnexpected == null
                            || timestamp > latestUnexpected.getTimestamp())) {
                    latestUnexpected = exit;
                }
            }

            if (latestUnexpected != null) {
                StringBuilder details = new StringBuilder();
                details.append(header(context))
                        .append("\nCrash type: Android process exit")
                        .append("\nReason: ").append(reasonName(latestUnexpected.getReason()))
                        .append(" (code ").append(latestUnexpected.getReason()).append(')')
                        .append("\nTimestamp: ").append(timestamp(latestUnexpected.getTimestamp()))
                        .append("\nProcess: ").append(latestUnexpected.getProcessName())
                        .append("\nPID: ").append(latestUnexpected.getPid())
                        .append("\nStatus/signal: ").append(latestUnexpected.getStatus())
                        .append("\nLast PSS: ").append(latestUnexpected.getPss()).append(" KB")
                        .append("\nLast RSS: ").append(latestUnexpected.getRss()).append(" KB")
                        .append("\nSystem description: ")
                        .append(String.valueOf(latestUnexpected.getDescription()))
                        .append("\nLast app stage: ").append(readLastStage(context));

                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S
                        && latestUnexpected.getReason() == ApplicationExitInfo.REASON_CRASH_NATIVE) {
                    int traceBytes = saveNativeTrace(context, latestUnexpected);
                    details.append("\nNative tombstone trace: ")
                            .append(traceBytes > 0
                                    ? "captured (" + traceBytes + " bytes; protobuf format)"
                                    : "not provided by Android");
                }

                File reportFile = new File(context.getFilesDir(), REPORT_FILE);
                String previousReport = readText(reportFile);
                if (previousReport != null && previousReport.contains("Crash type: Java uncaught exception")) {
                    details.append("\n\nJava exception report from the same run:\n")
                            .append(previousReport);
                }
                writeText(reportFile, details.toString());
            }

            writeText(new File(context.getFilesDir(), EXIT_MARKER_FILE),
                    Long.toString(newestTimestamp));
        } catch (Throwable ignored) {
            // Older vendor Android builds may restrict or omit historical exit records.
        }
    }

    private static boolean isUnexpectedExitReason(int reason) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.R) {
            return false;
        }
        return reason == ApplicationExitInfo.REASON_CRASH
                || reason == ApplicationExitInfo.REASON_CRASH_NATIVE
                || reason == ApplicationExitInfo.REASON_ANR
                || reason == ApplicationExitInfo.REASON_LOW_MEMORY
                || reason == ApplicationExitInfo.REASON_SIGNALED
                || reason == ApplicationExitInfo.REASON_INITIALIZATION_FAILURE;
    }

    private static String reasonName(int reason) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            switch (reason) {
                case ApplicationExitInfo.REASON_CRASH: return "Java/native runtime crash";
                case ApplicationExitInfo.REASON_CRASH_NATIVE: return "Native crash";
                case ApplicationExitInfo.REASON_ANR: return "Application not responding";
                case ApplicationExitInfo.REASON_LOW_MEMORY: return "Low memory";
                case ApplicationExitInfo.REASON_SIGNALED: return "Process terminated by signal";
                case ApplicationExitInfo.REASON_INITIALIZATION_FAILURE: return "Process initialization failure";
                case ApplicationExitInfo.REASON_EXIT_SELF: return "Application requested exit";
                case ApplicationExitInfo.REASON_USER_REQUESTED: return "User requested stop";
                case ApplicationExitInfo.REASON_USER_STOPPED: return "User stopped process";
                default: return "Other Android process exit";
            }
        }
        return "Unknown";
    }

    private static int saveNativeTrace(Context context, ApplicationExitInfo exit) {
        InputStream input = null;
        FileOutputStream output = null;
        try {
            input = exit.getTraceInputStream();
            if (input == null) {
                return 0;
            }
            File traceFile = new File(context.getFilesDir(), NATIVE_TRACE_FILE);
            output = new FileOutputStream(traceFile, false);
            byte[] buffer = new byte[8192];
            int total = 0;
            int read;
            while ((read = input.read(buffer)) != -1) {
                if (total + read > MAX_TRACE_BYTES) {
                    return 0;
                }
                output.write(buffer, 0, read);
                total += read;
            }
            output.flush();
            output.getFD().sync();
            return total;
        } catch (Throwable ignored) {
            return 0;
        } finally {
            closeQuietly(input);
            closeQuietly(output);
        }
    }

    private static String header(Context context) {
        String versionName = "unknown";
        long versionCode = 0;
        try {
            PackageInfo info = context.getPackageManager().getPackageInfo(
                    context.getPackageName(), 0);
            versionName = info.versionName == null ? "unknown" : info.versionName;
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
                versionCode = info.getLongVersionCode();
            } else {
                //noinspection deprecation
                versionCode = info.versionCode;
            }
        } catch (Exception ignored) {
            // Package metadata is supplemental.
        }

        return "RUST COOL Dungeon diagnostic report"
                + "\nCreated: " + timestamp(System.currentTimeMillis())
                + "\nPackage: " + context.getPackageName()
                + "\nVersion: " + versionName + " (" + versionCode + ")"
                + "\nDevice: " + Build.MANUFACTURER + " " + Build.MODEL
                + "\nAndroid: " + Build.VERSION.RELEASE + " (API " + Build.VERSION.SDK_INT + ")"
                + "\nABI: " + Build.SUPPORTED_ABIS[0];
    }

    private static String readLastStage(Context context) {
        String stage = readText(new File(context.getFilesDir(), STAGE_FILE));
        return stage == null ? currentStage : stage.trim();
    }

    private static String timestamp(long time) {
        return new SimpleDateFormat("yyyy-MM-dd HH:mm:ss.SSS Z", Locale.US)
                .format(new Date(time));
    }

    private static void writeText(File file, String text) {
        FileOutputStream output = null;
        try {
            output = new FileOutputStream(file, false);
            output.write(text.getBytes(StandardCharsets.UTF_8));
            output.flush();
            output.getFD().sync();
        } catch (Throwable ignored) {
            // Diagnostics are best-effort and must never crash the game.
        } finally {
            closeQuietly(output);
        }
    }

    private static String readText(File file) {
        if (!file.isFile()) {
            return null;
        }
        FileInputStream input = null;
        ByteArrayOutputStream output = new ByteArrayOutputStream();
        try {
            input = new FileInputStream(file);
            byte[] buffer = new byte[4096];
            int read;
            while ((read = input.read(buffer)) != -1) {
                if (output.size() + read > 256 * 1024) {
                    break;
                }
                output.write(buffer, 0, read);
            }
            return new String(output.toByteArray(), StandardCharsets.UTF_8);
        } catch (Throwable ignored) {
            return null;
        } finally {
            closeQuietly(input);
        }
    }

    private static long readLong(File file) {
        String value = readText(file);
        if (value == null) {
            return 0L;
        }
        try {
            return Long.parseLong(value.trim());
        } catch (NumberFormatException ignored) {
            return 0L;
        }
    }

    private static void deleteQuietly(File file) {
        try {
            if (file.exists()) {
                //noinspection ResultOfMethodCallIgnored
                file.delete();
            }
        } catch (Throwable ignored) {
            // Best effort.
        }
    }

    private static void closeQuietly(java.io.Closeable closeable) {
        if (closeable != null) {
            try {
                closeable.close();
            } catch (Exception ignored) {
                // Best effort.
            }
        }
    }
}
