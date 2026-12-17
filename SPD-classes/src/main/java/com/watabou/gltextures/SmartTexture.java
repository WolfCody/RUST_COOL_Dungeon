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

package com.watabou.gltextures;

import com.badlogic.gdx.graphics.Pixmap;
import com.badlogic.gdx.utils.GdxRuntimeException;
import com.watabou.glwrap.Texture;
import com.watabou.utils.RectF;

public class SmartTexture extends Texture {

	public int width;
	public int height;
	
	public int fModeMin;
	public int fModeMax;
	
	public int wModeH;
	public int wModeV;
	
	// Mutable textures keep their pixels. File-backed textures may release this
	// native allocation; use pixelMap() when reading an asset on the CPU.
	public Pixmap bitmap;
	private String assetPath;

	SmartTexture(String assetPath, Pixmap bitmap) {
		this(bitmap);
		this.assetPath = assetPath;
	}
	
	public Atlas atlas;

	public SmartTexture( Pixmap bitmap ) {
		this( bitmap, NEAREST, CLAMP, false );
	}

	public SmartTexture( Pixmap bitmap, int filtering, int wrapping, boolean premultiplied ) {

		if (bitmap == null) {
			throw new GdxRuntimeException(
					"SmartTexture requires a non-null Pixmap; inspect the texture source and asset-loading error");
		}

		this.bitmap = bitmap;
		width = bitmap.getWidth();
		height = bitmap.getHeight();
		this.fModeMin = this.fModeMax = filtering;
		this.wModeH = this.wModeV = wrapping;
		this.premultiplied = premultiplied;

	}

	@Override
	protected synchronized void generate() {
		Pixmap pixels = pixelMap();
		super.generate();
		super.bitmap( pixels );
		filter( fModeMin, fModeMax );
		wrap( wModeH, wModeV );
		releaseFilePixels();
	}

	@Override
	public void filter(int minMode, int maxMode) {
		fModeMin = minMode;
		fModeMax = maxMode;
		if (id != -1)
			super.filter( fModeMin, fModeMax );
	}

	@Override
	public void wrap( int s, int t ) {
		wModeH = s;
		wModeV = t;
		if (id != -1)
			super.wrap( wModeH, wModeV );
	}
	
	@Override
	public synchronized void bitmap( Pixmap bitmap ) {
		// Explicit pixel updates turn this into a mutable texture. They cannot
		// be reconstructed from an asset on context loss.
		assetPath = null;
		this.bitmap = bitmap;
		width = bitmap.getWidth();
		height = bitmap.getHeight();
		if (id == -1) bind();
		else super.bitmap(bitmap);
	}

	/** Borrow the decoded pixels on the render thread; do not retain or dispose them. */
	public synchronized Pixmap pixelMap() {
		if (bitmap == null && assetPath != null) {
			bitmap = TextureCache.getBitmap(assetPath);
		}
		if (bitmap == null) throw new GdxRuntimeException("Texture pixels have been deleted");
		return bitmap;
	}

	/** Native pixel-storage bytes, not Java object or GPU overhead. */
	synchronized long residentPixelBytes() {
		return bitmap == null ? 0 : bitmap.getPixels().capacity();
	}

	synchronized long releaseFilePixels() {
		if (assetPath == null || bitmap == null) return 0;
		long bytes = residentPixelBytes();
		bitmap.dispose();
		bitmap = null;
		return bytes;
	}
	
	/** Evict a reproducible GPU allocation without invalidating its Java identity. */
	synchronized void evictFileTexture() {
		if (assetPath == null) return;
		if (id != -1) super.delete();
		id = -1;
		releaseFilePixels();
	}

	public synchronized int getPixel( int x, int y ){
		int color = pixelMap().getPixel(x, y);
		// convert from libGdx RGBA to Noosa ARGB
		return ( (color << 24) | (color >>> 8) );
	}
	
	public void reload() {
		id = -1;
		// File textures are restored on first bind, not all at once after EGL loss.
		if (assetPath != null) releaseFilePixels();
		else generate();
	}
	
	@Override
	public synchronized void delete() {
		
		if (id != -1) super.delete();
		id = -1;
		assetPath = null;

		if (bitmap != null)
			bitmap.dispose();
		bitmap = null;
	}
	
	public RectF uvRect( float left, float top, float right, float bottom ) {
		return new RectF(
			left	/ width,
			top		/ height,
			right	/ width,
			bottom	/ height );
	}

	public RectF uvRectBySize(float left, float top, float width, float height){
		return uvRect(left, top, left+width, top+height);
	}
}
