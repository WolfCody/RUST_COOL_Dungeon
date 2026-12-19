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
 *
 * This program is distributed in the hope that it will be useful,
 * but WITHOUT ANY WARRANTY; without even the implied warranty of
 * MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
 * GNU General Public License for more details.
 *
 * You should have received a copy of the GNU General Public License
 * along with this program.  If not, see <http://www.gnu.org/licenses/>
 */

package com.shatteredpixel.shatteredpixeldungeon.android;

import android.app.Activity;
import android.content.ContentResolver;
import android.content.Context;
import android.content.Intent;
import android.content.UriPermission;
import android.content.pm.ActivityInfo;
import android.database.Cursor;
import android.graphics.Rect;
import android.net.ConnectivityManager;
import android.net.Uri;
import android.os.Build;
import android.provider.DocumentsContract;
import android.provider.OpenableColumns;
import android.view.DisplayCutout;
import android.view.View;
import android.view.Window;
import android.view.WindowInsets;
import android.view.WindowManager;
import com.badlogic.gdx.Gdx;
import com.badlogic.gdx.backends.android.AndroidApplication;
import com.badlogic.gdx.backends.android.AndroidEventListener;
import com.badlogic.gdx.graphics.Pixmap;
import com.badlogic.gdx.graphics.g2d.PixmapPacker;
import com.badlogic.gdx.graphics.g2d.freetype.FreeTypeFontGenerator;
import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.shatteredpixel.shatteredpixeldungeon.ShatteredPixelDungeon;
import com.watabou.noosa.Game;
import com.watabou.utils.PlatformSupport;
import com.watabou.utils.RectF;

import java.io.InputStream;
import java.io.OutputStream;
import java.util.HashMap;
import java.util.List;
import java.util.concurrent.ArrayBlockingQueue;
import java.util.concurrent.Executor;
import java.util.concurrent.ThreadPoolExecutor;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

public class AndroidPlatformSupport extends PlatformSupport {

	public AndroidPlatformSupport() {
		// Initialize the worker on activity startup, not on the first audible car frame.
		AndroidJukeboxTrack.startWorker();
	}
	
    @Override
    public boolean isWolfPublicAlpha() { return BuildConfig.WOLF_PUBLIC_ALPHA; }

    @Override
    public boolean supportsLabPhoto() {
        return !isWolfPublicAlpha() && Gdx.app instanceof AndroidApplication;
    }

    @Override
    public void presentLabPhoto(Pixmap image) {
        if (supportsLabPhoto()) {
            AndroidLabPhotos.present((AndroidApplication) Gdx.app, image);
        } else {
            super.presentLabPhoto(image);
        }
    }

	public void updateDisplaySize(){
		AndroidLauncher.instance.setRequestedOrientation(
				ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE);
		// Normal resize rebuilds the scene when landscape dimensions have arrived.
	}

	private static Rect stableBars(WindowInsets insets) {
		if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
			android.graphics.Insets bars = insets.getInsetsIgnoringVisibility(WindowInsets.Type.systemBars());
			return new Rect(bars.left, 0, bars.right, bars.bottom);
		}
		return legacyBars(insets);
	}

	@SuppressWarnings("deprecation") // API 28-29 have no typed insets.
	private static Rect legacyBars(WindowInsets insets) {
		return new Rect(insets.getStableInsetLeft(), 0, insets.getStableInsetRight(), insets.getStableInsetBottom());
	}

	public boolean supportsFullScreen(){
		//We support hiding the navigation bar or gesture bar, if it is present
		// on Android 9+ we check for this, on earlier just assume it's present
		if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
			WindowInsets insets = AndroidLauncher.instance.getApplicationWindow().getDecorView().getRootWindowInsets();
			if (insets == null) return false;
			Rect bars = stableBars(insets);
			return bars.bottom > 0 || bars.right > 0 || bars.left > 0;
		} else {
			return true;
		}
	}

	@Override
	public RectF getDisplayCutout() {
		RectF cutoutRect = new RectF();

		//some extra logic here is because cutouts can apparently be returned inverted
		if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
			WindowInsets root = AndroidLauncher.instance.getApplicationWindow().getDecorView().getRootWindowInsets();
			if (root == null) return cutoutRect;
			DisplayCutout cutout = root.getDisplayCutout();

			Rect largest = null;
			if (cutout != null) {
				for (Rect r : cutout.getBoundingRects()) {
					if (largest == null
							|| Math.abs(r.height() * r.width()) > Math.abs(largest.height() * largest.width())) {
						largest = r;
					}
				}
			}

			if (largest != null){
				cutoutRect.left = Math.min(largest.left, largest.right);
				cutoutRect.right = Math.max(largest.left, largest.right);
				cutoutRect.top  = Math.min(largest.top, largest.bottom);
				cutoutRect.bottom  = Math.max(largest.top, largest.bottom);
			}
		}

		return cutoutRect;
	}

	@Override
	public RectF getSafeInsets( int level ) {
		RectF insets = new RectF();

		//getting insets technically works down to 6.0 Marshmallow, but we let the device handle all of that prior to 9.0 Pie
		if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P && !AndroidLauncher.instance.isInMultiWindowMode()) {
			WindowInsets rootInsets = AndroidLauncher.instance.getApplicationWindow().getDecorView().getRootWindowInsets();
			if (rootInsets != null) {

				//Navigation bar (never on the top)
				if (!SPDSettings.fullscreen()) {
					Rect bars = stableBars(rootInsets);
					insets.left = Math.max(insets.left, bars.left);
					insets.right = Math.max(insets.right, bars.right);
					insets.bottom = Math.max(insets.bottom, bars.bottom);
				}

				//display cutout
				if (level > INSET_BLK) {
					DisplayCutout cutout = rootInsets.getDisplayCutout();

					if (cutout != null) {
						boolean largeCutout = false;
						boolean cutoutsPresent = false;

						int screenSize = Game.width * Game.height;
						for (Rect r : cutout.getBoundingRects()) {
							//use abs as some cutouts can apparently be returned inverted
							int cutoutSize = Math.abs(r.height() * r.width());
							//display cutouts are considered large if they take up more than 0.75%
							// of the screen/ in reality we want less than about 0.5%,
							// but some cutouts over-report their size, Pixel devices especially =S
							if (cutoutSize > 0){
								cutoutsPresent = true;
								if (cutoutSize * 133.33f >= screenSize) {
									largeCutout = true;
								}
							}
						}

						if (!cutoutsPresent){
							//if we get no cutouts reported, assume the device is lying to us
							// and there actually is a cutout, which we must assume is large =S
							largeCutout = true;
						}

						if (largeCutout || level == INSET_ALL) {
							insets.left = Math.max(insets.left, cutout.getSafeInsetLeft());
							insets.top = Math.max(insets.top, cutout.getSafeInsetTop());
							insets.right = Math.max(insets.right, cutout.getSafeInsetRight());
							insets.bottom = Math.max(insets.bottom, cutout.getSafeInsetBottom());
						}
					}
				}
			}
		}
		return insets;
	}

	public void updateSystemUI() {
		AndroidLauncher.instance.runOnUiThread(() -> {
			boolean fullscreen = Build.VERSION.SDK_INT < Build.VERSION_CODES.N
					|| !AndroidLauncher.instance.isInMultiWindowMode();
			Window window = AndroidLauncher.instance.getWindow();
			applyGameWindowFlags(window, fullscreen);
		});
	}

	// LibGDX owns this window. Preserve its layout flags and multi-window
	// behavior until controller-based edge-to-edge layout is tested on devices.
	@SuppressWarnings("deprecation")
	private void applyGameWindowFlags(Window window, boolean fullscreen) {
		int hide = WindowManager.LayoutParams.FLAG_FULLSCREEN;
		int show = WindowManager.LayoutParams.FLAG_FORCE_NOT_FULLSCREEN;
		window.setFlags(fullscreen ? hide : show, hide | show);
		int flags = View.SYSTEM_UI_FLAG_LAYOUT_STABLE | View.SYSTEM_UI_FLAG_FULLSCREEN
				| View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN;
		if (supportsFullScreen() && SPDSettings.fullscreen()) {
			flags |= View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
					| View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY;
		}
		window.getDecorView().setSystemUiVisibility(flags);
	}

	@Override
	public boolean connectedToUnmeteredNetwork() {
		//Returns true if using unmetered connection
		return !((ConnectivityManager) AndroidLauncher.instance.getSystemService(Context.CONNECTIVITY_SERVICE)).isActiveNetworkMetered();
	}

	@Override
	public boolean supportsVibration() {
		return true; //always true on Android
	}

	@Override
	//Note that this returns the URI string, not just the folder name!
	public String getExternalDataFolder(String folderName) {
		//accepts either a folder name or a full URI
		String URIString = null;
		if (folderName != null && folderName.startsWith("content://")){
			URIString = folderName;
		}

		ContentResolver resolver = ((AndroidApplication)Gdx.app).getContentResolver();
		List<UriPermission> Uris = resolver.getPersistedUriPermissions();

		Uri folderURI = null;
		for (UriPermission p : Uris){
			if (p.isReadPermission() && p.isWritePermission()){
				if (URIString != null){
					if (URIString.equals(p.getUri().toString())){
						folderURI = p.getUri();
					}
				} else if (folderName != null && !folderName.isEmpty()){
					String name = p.getUri().getLastPathSegment();
					name = name.substring(name.indexOf(':')+1);
					if (name.equalsIgnoreCase(folderName)) {
						folderURI = p.getUri();
					}
				} else {
					folderURI = p.getUri();
				}
			}
		}

		if (folderURI != null){

			//check if this folder we have permission for actually exists
			Uri documentList = DocumentsContract.buildChildDocumentsUriUsingTree(folderURI, DocumentsContract.getTreeDocumentId(folderURI));
			Cursor cursor = resolver.query(documentList, null, null, null, null);
			//clear our URI permission if folder was deleted and try again
			if (cursor == null){
				resolver.releasePersistableUriPermission(folderURI, Intent.FLAG_GRANT_READ_URI_PERMISSION
						| Intent.FLAG_GRANT_WRITE_URI_PERMISSION);
				return getExternalDataFolder(folderName);
			}

			return folderURI.toString();
		} else {
			return null;
		}
	}

	private static final int LOCAL_AUDIO_CODE = 1235;
	private static final Executor AUDIO_METADATA = new ThreadPoolExecutor(1, 1, 0L,
			TimeUnit.MILLISECONDS, new ArrayBlockingQueue<>(2), task -> {
				Thread thread = new Thread(task, "Wolf Haven audio titles");
				thread.setDaemon(true);
				return thread;
			}, new ThreadPoolExecutor.DiscardPolicy());
	// UI thread only. Never reuse the saved-game folder picker's callback.
	private AndroidEventListener localAudioListener;

	@Override
	public boolean supportsLocalAudio() {
		return Gdx.app instanceof AndroidApplication;
	}

	@Override
	public void chooseLocalAudio(LocalAudioCallback callback) {
		if (!supportsLocalAudio()) {
			callback.selected(null, "");
			return;
		}
		AndroidApplication app = (AndroidApplication)Gdx.app;
		app.runOnUiThread(() -> {
			if (app.isFinishing() || app.isDestroyed() || localAudioListener != null) {
				app.postRunnable(() -> callback.selected(null, ""));
				return;
			}
			Intent request = new Intent(Intent.ACTION_OPEN_DOCUMENT);
			request.addCategory(Intent.CATEGORY_OPENABLE);
			request.setType("audio/*");
			request.putExtra(Intent.EXTRA_LOCAL_ONLY, true);
			request.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
			localAudioListener = new AndroidEventListener() {
				@Override
				public void onActivityResult(int requestCode, int resultCode, Intent data) {
					if (requestCode != LOCAL_AUDIO_CODE) return;
					// Defer listener removal until libGDX has dispatched results to every listener.
					app.getHandler().post(() -> {
						if (localAudioListener != this) return;
						clearLocalAudioListener(app);
						if (resultCode != Activity.RESULT_OK) {
							app.postRunnable(() -> callback.selected(null, null));
							return;
						}
						Uri selected = data != null ? data.getData() : null;
						if (!isContentDocument(selected)) {
							app.postRunnable(() -> callback.selected(null, ""));
							return;
						}
						// A provider's optional name should never delay the selection indefinitely
						// or block file opening, the UI, or the render thread.
						AtomicBoolean delivered = new AtomicBoolean();
						app.getHandler().postDelayed(() -> {
							if (delivered.compareAndSet(false, true)) {
								app.postRunnable(() -> callback.selected(selected.toString(), null));
							}
						}, 250L);
						AUDIO_METADATA.execute(() -> {
							String name = localAudioName(app.getContentResolver(), selected);
							// Temporary read access only. Do not persist the grant or copy the media.
							if (delivered.compareAndSet(false, true)) {
								app.postRunnable(() -> callback.selected(selected.toString(), name));
							}
						});
					});
				}
			};
			app.addAndroidEventListener(localAudioListener);
			try {
				app.startActivityForResult(request, LOCAL_AUDIO_CODE);
			} catch (RuntimeException error) {
				clearLocalAudioListener(app);
				app.postRunnable(() -> callback.selected(null, ""));
			}
		});
	}

	private void clearLocalAudioListener(AndroidApplication app) {
		app.removeAndroidEventListener(localAudioListener);
		localAudioListener = null;
	}

	private static boolean isContentDocument(Uri uri) {
		return uri != null && ContentResolver.SCHEME_CONTENT.equals(uri.getScheme())
				&& uri.getAuthority() != null;
	}

	private static String localAudioName(ContentResolver resolver, Uri uri) {
		try (Cursor cursor = resolver.query(uri, new String[] {OpenableColumns.DISPLAY_NAME},
				null, null, null)) {
			if (cursor != null && cursor.moveToFirst()) {
				int column = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME);
				String name = column < 0 ? null : cursor.getString(column);
				if (name != null) {
					// Bound UI text from external document providers and strip line/control characters.
					String oneLine = name.substring(0, Math.min(name.length(), 96))
							.replaceAll("[\\p{Cntrl}\\p{Zl}\\p{Zp}]", " ").trim();
					return oneLine.isEmpty() ? null : oneLine;
				}
			}
		} catch (RuntimeException ignored) {
			// A missing or inaccessible metadata column should not reject playable audio.
		}
		return null;
	}

	@Override
	public SpatialTrack openSpatialTrack(String source, boolean local, boolean looping,
			float position, SpatialTrackEvents events) {
		if (!(Gdx.app instanceof AndroidApplication) || source == null) return null;
		Uri document = local ? Uri.parse(source) : null;
		if (local && !isContentDocument(document)) return null;
		return AndroidJukeboxTrack.open((AndroidApplication)Gdx.app, source, document, looping, position, events);
	}

	private static AndroidEventListener listener;
	private static final int FOLDER_CODE = 1234;

	@Override
	public void createExternalDataFolder(String folderName, FolderCreationCallback callback) {
		Intent intent;
		intent = new Intent(Intent.ACTION_OPEN_DOCUMENT_TREE);

		//just a suggestion, only works if the folder already exists =S
		if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
			intent.putExtra(DocumentsContract.EXTRA_INITIAL_URI, folderName);
		}

		//handling the result of the intent
		if (listener == null){
			listener = new AndroidEventListener() {
				@Override
				public void onActivityResult(int requestCode, int resultCode, Intent data) {
					if (requestCode == FOLDER_CODE){
						if (resultCode == Activity.RESULT_OK && data != null){
							Uri uri = data.getData();

							//this lets us retain permissions until user changes the folder or app is uninstalled
							((AndroidApplication)Gdx.app).getContentResolver().takePersistableUriPermission(uri,
									(Intent.FLAG_GRANT_READ_URI_PERMISSION
											| Intent.FLAG_GRANT_WRITE_URI_PERMISSION));

							callback.call(uri.toString());

						} else {
							callback.call(null);
						}
					}
				}
			};
			((AndroidApplication)Gdx.app).addAndroidEventListener(listener);
		}

		//we launch the activity flow here, which shows a folder creator/selector UI to the user.
		((AndroidApplication)Gdx.app).startActivityForResult(intent, FOLDER_CODE);
	}

	private Uri getExternalDataFile(String foldername, String filename, boolean create) {
		Uri folder = Uri.parse(getExternalDataFolder(foldername));
		ContentResolver resolver = ((AndroidApplication)Gdx.app).getContentResolver();

		try {

			//if file already exists, return its Uri
			Uri documentList = DocumentsContract.buildChildDocumentsUriUsingTree(folder, DocumentsContract.getTreeDocumentId(folder));
			Cursor cursor = resolver.query(documentList, null, null, null, null);
			if (cursor != null){
				int displayIdx = cursor.getColumnIndex(DocumentsContract.Document.COLUMN_DISPLAY_NAME);
				int IDIdx = cursor.getColumnIndex(DocumentsContract.Document.COLUMN_DOCUMENT_ID);
				while (cursor.moveToNext()){
					if (filename.equals(cursor.getString(displayIdx))){
						return DocumentsContract.buildDocumentUriUsingTree(folder, cursor.getString(IDIdx));
					}
				}
			}

			if (!create){
				return null;
			}

			//otherwise, create the file
			folder = DocumentsContract.buildDocumentUriUsingTree(folder, DocumentsContract.getTreeDocumentId(folder));
			Uri document = DocumentsContract.createDocument(resolver, folder, "application/octet-stream", filename);
			return document;
		} catch (Exception e) {
			return null;
		}

	}

	@Override
	public InputStream readExternalDataFile(String folderName, String fileName) {
		Uri file = getExternalDataFile(folderName, fileName, false);
		if (file == null){
			return null;
		}
		ContentResolver resolver = ((AndroidApplication)Gdx.app).getContentResolver();
		try {
			return resolver.openInputStream(file);
		} catch (Exception e) {
			return null;
		}
	}

	@Override
	public OutputStream writeExternalDataFile(String folderName, String fileName) {
		Uri file = getExternalDataFile(folderName, fileName, true);
		ContentResolver resolver = ((AndroidApplication)Gdx.app).getContentResolver();
		try {
			//always overwrites, just calling this deletes file contents!
			return resolver.openOutputStream(file, "wt");
		} catch (Exception e) {
			return null;
		}
	}

	/* FONT SUPPORT */
	
	//droid sans / roboto, or a custom pixel font, for use with Latin and Cyrillic languages
	private static FreeTypeFontGenerator basicFontGenerator;
	//droid sans / nanum gothic / noto sans, for use with Korean
	private static FreeTypeFontGenerator KRFontGenerator;
	//droid sans / noto sans, for use with Chinese
	private static FreeTypeFontGenerator ZHFontGenerator;
	//droid sans / noto sans, for use with Japanese
	private static FreeTypeFontGenerator JPFontGenerator;
	//droid sans / noto sans, for use with Arabic
	private static FreeTypeFontGenerator ARFontGenerator;

	//special logic for handling korean android 6.0 font oddities
	private static boolean koreanAndroid6OTF = false;
	
	@Override
	public void setupFontGenerators(int pageSize, boolean systemfont) {
		//don't bother doing anything if nothing has changed
		if (fonts != null && this.pageSize == pageSize && this.systemfont == systemfont){
			return;
		}
		this.pageSize = pageSize;
		this.systemfont = systemfont;

		resetGenerators(false);
		fonts = new HashMap<>();
		basicFontGenerator = KRFontGenerator = ZHFontGenerator = JPFontGenerator = null;
		
		if (systemfont && Gdx.files.absolute("/system/fonts/Roboto-Regular.ttf").exists()) {
			basicFontGenerator = new FreeTypeFontGenerator(Gdx.files.absolute("/system/fonts/Roboto-Regular.ttf"));
		} else if (systemfont && Gdx.files.absolute("/system/fonts/DroidSans.ttf").exists()){
			basicFontGenerator = new FreeTypeFontGenerator(Gdx.files.absolute("/system/fonts/DroidSans.ttf"));
		} else {
			basicFontGenerator = new FreeTypeFontGenerator(Gdx.files.internal("fonts/pixel_font.ttf"));
		}
		
		//android 7.0+. all asian fonts are nicely contained in one spot
		if (Gdx.files.absolute("/system/fonts/NotoSansCJK-Regular.ttc").exists()) {
			//typefaces are 0-JP, 1-KR, 2-SC, 3-TC.
			int typeFace;
			switch (SPDSettings.language()) {
				case JAPANESE:
					typeFace = 0;
					break;
				case KOREAN:
					typeFace = 1;
					break;
				case CHI_SMPL:
				default:
					typeFace = 2;
					break;
				case CHI_TRAD:
					typeFace = 3;
					break;
			}
			KRFontGenerator = ZHFontGenerator = JPFontGenerator = new FreeTypeFontGenerator(Gdx.files.absolute("/system/fonts/NotoSansCJK-Regular.ttc"), typeFace);
			
		//otherwise we have to go over a few possibilities.
		} else {
			
			//Korean font generators
			if (Gdx.files.absolute("/system/fonts/NanumGothic.ttf").exists()){
				KRFontGenerator = new FreeTypeFontGenerator(Gdx.files.absolute("/system/fonts/NanumGothic.ttf"));
			} else if (Gdx.files.absolute("/system/fonts/NotoSansKR-Regular.otf").exists()){
				KRFontGenerator = new FreeTypeFontGenerator(Gdx.files.absolute("/system/fonts/NotoSansKR-Regular.otf"));
				koreanAndroid6OTF = true;
			}
			
			//Chinese font generators
			//we don't use a separate generator for traditional chinese because
			// NotoSansTC-Regular and NotoSansHant-Regular seem to only contain some hant-specific
			// ways to draw certain symbols, too much messing for old android
			if (Gdx.files.absolute("/system/fonts/NotoSansSC-Regular.otf").exists()){
				ZHFontGenerator = new FreeTypeFontGenerator(Gdx.files.absolute("/system/fonts/NotoSansSC-Regular.otf"));
			} else if (Gdx.files.absolute("/system/fonts/NotoSansHans-Regular.otf").exists()){
				ZHFontGenerator = new FreeTypeFontGenerator(Gdx.files.absolute("/system/fonts/NotoSansHans-Regular.otf"));
			}
			
			//Japaneses font generators
			if (Gdx.files.absolute("/system/fonts/NotoSansJP-Regular.otf").exists()){
				JPFontGenerator = new FreeTypeFontGenerator(Gdx.files.absolute("/system/fonts/NotoSansJP-Regular.otf"));
			}
			
			//set up a fallback generator for any remaining fonts
			FreeTypeFontGenerator fallbackGenerator;
			if (Gdx.files.absolute("/system/fonts/DroidSansFallback.ttf").exists()){
				fallbackGenerator = new FreeTypeFontGenerator(Gdx.files.absolute("/system/fonts/DroidSansFallback.ttf"));
			} else {
				//no fallback font, just set to null =/
				fallbackGenerator = null;
			}
			
			if (KRFontGenerator == null) KRFontGenerator = fallbackGenerator;
			if (ZHFontGenerator == null) ZHFontGenerator = fallbackGenerator;
			if (JPFontGenerator == null) JPFontGenerator = fallbackGenerator;
			
		}

		//Arabic font generators
		//TODO arabic font might need its own splitting rules here, NotoNaskhArabic doesn't seem to include common english symbols like ( or )
		if (Gdx.files.absolute("/system/fonts/NotoNaskhArabic-Regular.ttf").exists()){
			ARFontGenerator = new FreeTypeFontGenerator(Gdx.files.absolute("/system/fonts/NotoNaskhArabic-Regular.ttf"));
		} else if (Gdx.files.absolute("/system/fonts/NotoNaskh-Regular.ttf").exists()){
			ARFontGenerator = new FreeTypeFontGenerator(Gdx.files.absolute("/system/fonts/NotoNaskh-Regular.ttf"));
		} else {
			ARFontGenerator = null;
		}

		if (basicFontGenerator != null) fonts.put(basicFontGenerator, new HashMap<>());
		if (KRFontGenerator != null) fonts.put(KRFontGenerator, new HashMap<>());
		if (ZHFontGenerator != null) fonts.put(ZHFontGenerator, new HashMap<>());
		if (JPFontGenerator != null) fonts.put(JPFontGenerator, new HashMap<>());
		if (ARFontGenerator != null) fonts.put(ARFontGenerator, new HashMap<>());
		
		//would be nice to use RGBA4444 to save memory, but this causes problems on some gpus =S
		packer = new PixmapPacker(pageSize, pageSize, Pixmap.Format.RGBA8888, 1, false);
	}

	private static Matcher KRMatcher = Pattern.compile("\\p{InHangul_Syllables}").matcher("");
	private static Matcher ZHMatcher = Pattern.compile("\\p{InCJK_Unified_Ideographs}|\\p{InCJK_Symbols_and_Punctuation}|\\p{InHalfwidth_and_Fullwidth_Forms}").matcher("");
	private static Matcher JPMatcher = Pattern.compile("\\p{InHiragana}|\\p{InKatakana}").matcher("");
	private static Matcher ARMatcher = Pattern.compile("\\p{InArabic}|\\p{InARABIC_PRESENTATION_FORMS_B}").matcher("");

	@Override
	protected FreeTypeFontGenerator getGeneratorForString( String input ){
		if (KRMatcher.reset(input).find()){
			return KRFontGenerator;
		} else if (ZHMatcher.reset(input).find()){
			return ZHFontGenerator;
		} else if (JPMatcher.reset(input).find()){
			return JPFontGenerator;
		} else if (ARMatcher.reset(input).find()){
			return ARFontGenerator;
		} else {
			return basicFontGenerator;
		}
	}

	//splits on:
	// newline for layout
	// chinese/japanese for font choice
	// '('/')' for font choice and layout in Arabic
	// '_'/'**' for highlighting
	private Pattern regularsplitter = Pattern.compile(
			"(?<=\n)|(?=\n)|(?<=_)|(?=_)|(?<=\\*\\*)|(?=\\*\\*)|" +
					"(?<=\\))|(?=\\))|(?<=\\()|(?=\\()|"+
					"(?<=\\p{InHiragana})|(?=\\p{InHiragana})|" +
					"(?<=\\p{InKatakana})|(?=\\p{InKatakana})|" +
					"(?<=\\p{InCJK_Unified_Ideographs})|(?=\\p{InCJK_Unified_Ideographs})|" +
					"(?<=\\p{InCJK_Symbols_and_Punctuation})|(?=\\p{InCJK_Symbols_and_Punctuation})|" +
					"(?<=\\p{InHalfwidth_and_Fullwidth_Forms})|(?=\\p{InHalfwidth_and_Fullwidth_Forms})");

	//additionally splits on spaces, so that each word can be laid out individually
	private Pattern regularsplitterMultiline = Pattern.compile(
			"(?<= )|(?= )|(?<=\n)|(?=\n)|(?<=_)|(?=_)|(?<=\\*\\*)|(?=\\*\\*)|" +
					"(?<=\\))|(?=\\))|(?<=\\()|(?=\\()|"+
					"(?<=\\p{InHiragana})|(?=\\p{InHiragana})|" +
					"(?<=\\p{InKatakana})|(?=\\p{InKatakana})|" +
					"(?<=\\p{InCJK_Unified_Ideographs})|(?=\\p{InCJK_Unified_Ideographs})|" +
					"(?<=\\p{InCJK_Symbols_and_Punctuation})|(?=\\p{InCJK_Symbols_and_Punctuation})|" +
					"(?<=\\p{InHalfwidth_and_Fullwidth_Forms})|(?=\\p{InHalfwidth_and_Fullwidth_Forms})");
	
	//splits on each non-hangul character. Needed for weird android 6.0 font files
	private Pattern android6KRSplitter = Pattern.compile(
			"(?<= )|(?= )|(?<=\n)|(?=\n)|(?<=_)|(?=_)|(?<=\\*\\*)|(?=\\*\\*)|" +
					"(?!\\p{InHangul_Syllables})|(?<!\\p{InHangul_Syllables})");

	@Override
	public String[] splitforTextBlock(String text, boolean multiline) {
		if (koreanAndroid6OTF && getGeneratorForString(text) == KRFontGenerator){
			return android6KRSplitter.split(text);
		} else if (multiline) {
			return regularsplitterMultiline.split(text);
		} else {
			return regularsplitter.split(text);
		}
	}
	
}
