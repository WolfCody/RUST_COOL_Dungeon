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

import com.badlogic.gdx.Gdx;
import com.badlogic.gdx.files.FileHandle;
import com.badlogic.gdx.graphics.Pixmap;
import com.badlogic.gdx.utils.GdxRuntimeException;
import com.watabou.glwrap.Texture;

import java.util.Arrays;
import java.util.HashMap;

public class TextureCache {
	
	private static HashMap<Object,SmartTexture> all = new HashMap<>();

	public synchronized static SmartTexture createSolid( int color ) {
		final String key = "1x1:" + color;
		
		if (all.containsKey( key )) {
			
			return all.get( key );
			
		} else {
			
			Pixmap pixmap =new Pixmap( 1, 1, Pixmap.Format.RGBA8888 );
			// convert from Noosa ARGB to libGdx RGBA
			pixmap.setColor( (color << 8) | (color >>> 24) );
			pixmap.fill();
			
			SmartTexture tx = new SmartTexture( pixmap );
			all.put( key, tx );
			
			return tx;
		}
	}
	
	public synchronized static SmartTexture createGradient( int... colors ) {
		
		final String key = "gradient:" + Arrays.toString(colors);
		
		if (all.containsKey( key )) {
			
			return all.get( key );
			
		} else {
			
			Pixmap pixmap = new Pixmap( colors.length, 1, Pixmap.Format.RGBA8888);
			for (int i=0; i < colors.length; i++) {
				// convert from Noosa ARGB to libGdx RGBA
				pixmap.drawPixel( i, 0, (colors[i] << 8) | (colors[i] >>> 24) );
			}
			SmartTexture tx = new SmartTexture( pixmap );

			tx.filter( Texture.LINEAR, Texture.LINEAR );
			tx.wrap( Texture.CLAMP, Texture.CLAMP );

			all.put( key, tx );
			return tx;
		}
		
	}

	//texture is created at given size, but size is not enforced if it already exists
	//texture contents are also not enforced, make sure you know the texture's state!
	public synchronized static SmartTexture create( Object key, int width, int height ) {

		if (all.containsKey( key )) {

			return all.get( key );

		} else {

			SmartTexture tx = new SmartTexture(new Pixmap( width, height, Pixmap.Format.RGBA8888 ));

			tx.filter( Texture.LINEAR, Texture.LINEAR );
			tx.wrap( Texture.CLAMP, Texture.CLAMP );

			all.put( key, tx );

			return tx;
		}
	}
	
	public synchronized static void remove( Object key ){
		SmartTexture tx = all.get( key );
		if (tx != null){
			all.remove(key);
			tx.delete();
		}
	}

	public synchronized static SmartTexture get( Object src ) {
		
		if (all.containsKey( src )) {
			
			return all.get( src );
			
		} else if (src instanceof SmartTexture) {
			
			return (SmartTexture)src;
			
		} else {

			SmartTexture tx = src instanceof String
					? new SmartTexture((String) src, getBitmap(src))
					: new SmartTexture(getBitmap(src));
			all.put( src, tx );
			return tx;
		}
		
	}
	
	public synchronized static void clear() {
		
		for (Texture txt : all.values()) {
			txt.delete();
		}
		all.clear();
		
	}
	
	/** Drop only reproducible native pixel storage; keep texture objects and mutable data. */
	public synchronized static long trimFilePixels() {
		long bytes = 0;
		for (SmartTexture tx : all.values()) bytes += tx.releaseFilePixels();
		return bytes;
	}

	/** Render-thread handoff: unload classic file textures from both CPU and GPU.
	 * Any texture subsequently needed by the FPS HUD or 2D is recreated on bind. */
	public synchronized static void evictFileTextures() {
		for (SmartTexture tx : all.values()) tx.evictFileTexture();
	}

	public synchronized static long residentPixmapBytes() {
		long bytes = 0;
		for (SmartTexture tx : all.values()) bytes += tx.residentPixelBytes();
		return bytes;
	}

	public synchronized static void reload() {
		Texture.clear();
		for (SmartTexture tx : all.values()) {
			tx.reload();
		}
	}
	
	public static Pixmap getBitmap( Object src ) {

		if (src instanceof Integer) {
			// libGDX does not support Android resource integer handles.
			throw new GdxRuntimeException(
					"Cannot load texture from unsupported Android resource id: " + src);
		}

		if (src instanceof String) {
			String path = (String) src;
			if (path.isEmpty()) {
				throw new GdxRuntimeException("Cannot load texture from an empty asset path");
			}
			if (Gdx.files == null) {
				throw new GdxRuntimeException(
						"Cannot load internal texture asset '" + path
								+ "': libGDX file system is not initialized");
			}

			FileHandle file = Gdx.files.internal(path);
			if (!file.exists()) {
				throw new GdxRuntimeException(
						"Internal texture asset is missing: '" + path + "'");
			}
			try {
				return new Pixmap(file);
			} catch (RuntimeException e) {
				throw new GdxRuntimeException(
						"Failed to decode internal texture asset '" + path + "'", e);
			}
		}

		if (src instanceof Pixmap) {
			return (Pixmap) src;
		}

		throw new GdxRuntimeException(
				"Unsupported texture source: " + (src == null ? "null" : src.getClass().getName()));
	}
	
	public synchronized static boolean contains( Object key ) {
		return all.containsKey( key );
	}
	
}
