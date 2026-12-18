// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.android;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.ClipData;
import android.content.ContentResolver;
import android.content.ContentValues;
import android.content.Intent;
import android.net.Uri;
import android.os.Build;
import android.os.Environment;
import android.provider.MediaStore;
import android.util.Log;
import android.widget.Toast;

import androidx.core.content.FileProvider;
import com.badlogic.gdx.backends.android.AndroidApplication;
import com.badlogic.gdx.backends.android.AndroidEventListener;
import com.badlogic.gdx.files.FileHandle;
import com.badlogic.gdx.graphics.Pixmap;
import com.badlogic.gdx.graphics.PixmapIO;

import java.io.File;
import java.io.FileInputStream;
import java.io.IOException;
import java.io.OutputStream;
import java.util.UUID;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.atomic.AtomicBoolean;

/** Android presentation only. Captures never read the screen or touch campaign files. */
final class AndroidLabPhotos {
    private static final String MIME = "image/png";
    private static final int CREATE_PNG = 17548;
    private static final long CACHE_TTL = 3L * 24 * 60 * 60 * 1000;
    private static final ExecutorService WORKER = Executors.newSingleThreadExecutor(runnable -> {
        Thread thread = new Thread(runnable, "wolf-lab-photos");
        thread.setDaemon(true);
        return thread;
    });
    private static final AtomicBoolean BUSY = new AtomicBoolean();

    private AndroidLabPhotos() {}

    static void present(AndroidApplication app, Pixmap photo) {
        if (photo == null) {
            notice(app, R.string.lab_photo_failed);
            return;
        }
        if (!BUSY.compareAndSet(false, true)) {
            photo.dispose();
            return;
        }
        WORKER.execute(() -> encode(app, photo));
    }

    private static void encode(AndroidApplication app, Pixmap photo) {
        File file = null;
        int width = photo.getWidth();
        int height = photo.getHeight();
        try {
            File dir = new File(app.getCacheDir(), "lab-photos");
            if (!dir.isDirectory() && !dir.mkdirs()) throw new IOException("Photo cache unavailable");
            File[] expired = dir.listFiles(f -> f.isFile() && f.getName().endsWith(".png")
                    && f.lastModified() < System.currentTimeMillis() - CACHE_TTL);
            if (expired != null) for (File old : expired) old.delete();
            file = new File(dir, "Wolf-Haven-" + System.currentTimeMillis()
                    + "-" + UUID.randomUUID().toString().substring(0, 8) + ".png");
            PixmapIO.PNG png = new PixmapIO.PNG();
            try {
                // GL rows are bottom-up; flip only while writing.
                png.setFlipY(true);
                png.setCompression(3);
                png.write(new FileHandle(file), photo);
            } finally {
                png.dispose();
            }
        } catch (IOException | RuntimeException error) {
            if (file != null) file.delete();
            BUSY.set(false);
            fail(app, error);
            return;
        } finally {
            photo.dispose();
        }
        File ready = file;
        app.runOnUiThread(() -> showOptions(app, ready, width, height));
    }

    private static boolean alive(Activity app) {
        return !app.isFinishing() && !app.isDestroyed();
    }

    private static void showOptions(AndroidApplication app, File file, int width, int height) {
        if (!alive(app)) {
            BUSY.set(false);
            return;
        }
        try {
            AlertDialog dialog = new AlertDialog.Builder(app)
                    .setTitle(R.string.lab_photo_title)
                    .setMessage(app.getString(R.string.lab_photo_details, width, height))
                    .setNegativeButton(android.R.string.cancel, null)
                    .setNeutralButton(R.string.lab_photo_save, (d, which) -> {
                        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                            WORKER.execute(() -> saveDownloads(app, file));
                        } else {
                            pickSaveLocation(app, file);
                        }
                    })
                    .setPositiveButton(R.string.lab_photo_share, (d, which) -> share(app, file))
                    .create();
            dialog.setOnDismissListener(ignored -> BUSY.set(false));
            dialog.show();
        } catch (RuntimeException error) {
            BUSY.set(false);
            fail(app, error);
        }
    }

    private static void share(Activity app, File file) {
        try {
            Uri image = FileProvider.getUriForFile(app, app.getPackageName() + ".labphotos", file);
            Intent send = new Intent(Intent.ACTION_SEND).setType(MIME)
                    .putExtra(Intent.EXTRA_STREAM, image)
                    .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
            send.setClipData(ClipData.newUri(app.getContentResolver(), file.getName(), image));
            app.startActivity(Intent.createChooser(send, app.getText(R.string.lab_photo_share)));
        } catch (RuntimeException error) {
            fail(app, error);
        }
    }

    private static void saveDownloads(Activity app, File file) {
        ContentResolver resolver = app.getContentResolver();
        Uri uri = null;
        try {
            ContentValues item = new ContentValues();
            item.put(MediaStore.MediaColumns.DISPLAY_NAME, file.getName());
            item.put(MediaStore.MediaColumns.MIME_TYPE, MIME);
            item.put(MediaStore.MediaColumns.RELATIVE_PATH, Environment.DIRECTORY_DOWNLOADS);
            item.put(MediaStore.MediaColumns.IS_PENDING, 1);
            uri = resolver.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, item);
            if (uri == null) throw new IOException("No Downloads URI");
            copy(resolver, file, uri);
            ContentValues visible = new ContentValues();
            visible.put(MediaStore.MediaColumns.IS_PENDING, 0);
            if (resolver.update(uri, visible, null, null) != 1) throw new IOException("Download not published");
            notice(app, R.string.lab_photo_saved_downloads);
        } catch (IOException | RuntimeException error) {
            if (uri != null) {
                try { resolver.delete(uri, null, null); }
                catch (RuntimeException ignored) { /* Still report the original failure. */ }
            }
            fail(app, error);
        }
    }

    private static void pickSaveLocation(AndroidApplication app, File file) {
        Intent request = new Intent(Intent.ACTION_CREATE_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE)
                .setType(MIME).putExtra(Intent.EXTRA_TITLE, file.getName());
        AndroidEventListener listener = new AndroidEventListener() {
            @Override public void onActivityResult(int code, int result, Intent data) {
                if (code != CREATE_PNG) return;
                app.getHandler().post(() -> app.removeAndroidEventListener(this));
                Uri destination = data == null ? null : data.getData();
                if (result != Activity.RESULT_OK || destination == null) return;
                WORKER.execute(() -> {
                    try {
                        copy(app.getContentResolver(), file, destination);
                        notice(app, R.string.lab_photo_saved);
                    } catch (IOException | RuntimeException error) {
                        fail(app, error);
                    }
                });
            }
        };
        app.addAndroidEventListener(listener);
        try {
            app.startActivityForResult(request, CREATE_PNG);
        } catch (RuntimeException error) {
            app.removeAndroidEventListener(listener);
            fail(app, error);
        }
    }

    private static void copy(ContentResolver resolver, File file, Uri destination) throws IOException {
        try (FileInputStream input = new FileInputStream(file);
             OutputStream output = resolver.openOutputStream(destination, "w")) {
            if (output == null) throw new IOException("No output stream");
            byte[] buffer = new byte[32 * 1024];
            for (int count; (count = input.read(buffer)) != -1; ) output.write(buffer, 0, count);
        }
    }

    private static void fail(Activity app, Exception error) {
        Log.w("WolfLabPhoto", "Screenshot export failed", error);
        notice(app, R.string.lab_photo_failed);
    }

    private static void notice(Activity app, int text) {
        app.runOnUiThread(() -> {
            if (alive(app)) Toast.makeText(app, text, Toast.LENGTH_SHORT).show();
        });
    }
}
