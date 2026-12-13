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

package com.watabou.noosa;

import com.badlogic.gdx.Gdx;
import com.badlogic.gdx.graphics.GL20;
import com.watabou.glscripts.Script;
import com.watabou.glwrap.Attribute;
import com.watabou.glwrap.Quad;
import com.watabou.glwrap.Uniform;
import com.watabou.glwrap.Vertexbuffer;
import com.watabou.utils.DeviceCompat;

import java.nio.Buffer;
import java.nio.FloatBuffer;
import java.nio.ShortBuffer;

public class NoosaScript extends Script {
	
	public Uniform uCamera;
	public Uniform uModel;
	public Uniform uTex;
	public Uniform uColorM;
	public Uniform uColorA;
	public Attribute aXY;
	public Attribute aUV;
	
	private Camera lastCamera;
	private final int[] isolatedVao = new int[1];
	private int streamVertices;
	private int streamIndices;
	
	public NoosaScript() {

		super();
		compile( shader() );
		
		uCamera	= uniform( "uCamera" );
		uModel	= uniform( "uModel" );
		uTex	= uniform( "uTex" );
		uColorM	= uniform( "uColorM" );
		uColorA	= uniform( "uColorA" );
		aXY		= attribute( "aXYZW" );
		aUV		= attribute( "aUV" );

		// Noosa and LibGDX FPS share the context, not vertex-array state.
		if (Gdx.gl30 != null) {
			Gdx.gl30.glGenVertexArrays(1, isolatedVao, 0);
			streamVertices = Gdx.gl.glGenBuffer();
			streamIndices = Gdx.gl.glGenBuffer();
			Gdx.gl30.glBindVertexArray(isolatedVao[0]);
			Quad.setupIndices();
			Gdx.gl30.glBindVertexArray(0);
		} else {
			Quad.setupIndices();
			Quad.bindIndices();
		}
		
	}
	
	@Override
	public void use() {
		super.use();
		lastCamera = null;
		if (Gdx.gl30 == null) {
			aXY.enable();
			aUV.enable();
		}
	}

	/** Bind only Noosa's attributes; never inherit a LibGDX mesh VAO. */
	private void beginIsolatedDraw() {
		Gdx.gl30.glBindVertexArray(isolatedVao[0]);
		aXY.enable();
		aUV.enable();
		Quad.bindIndices();
	}

	private void endIsolatedDraw() {
		Gdx.gl.glBindBuffer(GL20.GL_ARRAY_BUFFER, 0);
		Gdx.gl30.glBindVertexArray(0);
	}

	private void streamClientVertices(FloatBuffer vertices, int floats) {
		if (floats < 0 || floats > vertices.limit() || floats % 4 != 0) {
			throw new IllegalArgumentException("Invalid Noosa vertex range");
		}
		FloatBuffer upload = vertices.duplicate();
		((Buffer)upload).position(0);
		((Buffer)upload).limit(floats);
		Gdx.gl.glBindBuffer(GL20.GL_ARRAY_BUFFER, streamVertices);
		Gdx.gl.glBufferData(GL20.GL_ARRAY_BUFFER, floats * Float.BYTES, upload, GL20.GL_STREAM_DRAW);
		aXY.vertexBuffer(2, 4, 0);
		aUV.vertexBuffer(2, 4, 2);
	}

	public void drawElements(FloatBuffer vertices, ShortBuffer indices, int size) {
		if (size == 0) return;
		if (size < 0 || size > indices.remaining() || vertices.limit() % 4 != 0) {
			throw new IllegalArgumentException("Invalid Noosa indexed draw");
		}
		if (Gdx.gl30 != null) {
			ShortBuffer upload = indices.duplicate();
			((Buffer)upload).limit(upload.position() + size);
			for (int i = upload.position(); i < upload.limit(); i++) {
				if ((upload.get(i) & 0xffff) >= vertices.limit() / 4) {
					throw new IllegalArgumentException("Noosa index exceeds vertex range");
				}
			}
			beginIsolatedDraw();
			try {
				streamClientVertices(vertices, vertices.limit());
				Gdx.gl.glBindBuffer(GL20.GL_ELEMENT_ARRAY_BUFFER, streamIndices);
				Gdx.gl.glBufferData(GL20.GL_ELEMENT_ARRAY_BUFFER, size * Short.BYTES, upload, GL20.GL_STREAM_DRAW);
				Gdx.gl.glDrawElements(GL20.GL_TRIANGLES, size, GL20.GL_UNSIGNED_SHORT, 0);
			} finally {
				endIsolatedDraw();
			}
			return;
		}
		((Buffer)vertices).position(0);
		aXY.vertexPointer(2, 4, vertices);
		((Buffer)vertices).position(2);
		aUV.vertexPointer(2, 4, vertices);
		Quad.releaseIndices();
		Gdx.gl20.glDrawElements(GL20.GL_TRIANGLES, size, GL20.GL_UNSIGNED_SHORT, indices);
		Quad.bindIndices();
	}

	public void drawQuad(FloatBuffer vertices) {
		drawQuadSet(vertices, 1);
	}

	public void drawQuad(Vertexbuffer buffer) {
		drawQuadSet(buffer, 1, 0);
	}

	public void drawQuadSet(FloatBuffer vertices, int size) {
		if (size == 0) return;
		// Four vertices per quad; unsigned-short indices can address 65536 vertices.
		if (size < 0 || size > 16384 || size > vertices.limit() / 16) {
			throw new IllegalArgumentException("Invalid Noosa quad vertex count");
		}
		if (Gdx.gl30 != null) {
			beginIsolatedDraw();
			try {
				streamClientVertices(vertices, size * 16);
				Gdx.gl.glDrawElements(GL20.GL_TRIANGLES, Quad.SIZE * size, GL20.GL_UNSIGNED_SHORT, 0);
			} finally {
				endIsolatedDraw();
			}
			return;
		}
		((Buffer)vertices).position(0);
		aXY.vertexPointer(2, 4, vertices);
		((Buffer)vertices).position(2);
		aUV.vertexPointer(2, 4, vertices);
		Quad.bindIndices();
		Gdx.gl20.glDrawElements(GL20.GL_TRIANGLES, Quad.SIZE * size, GL20.GL_UNSIGNED_SHORT, 0);
	}

	public void drawQuadSet(Vertexbuffer buffer, int length, int offset) {
		if (length == 0) return;
		boolean isolated = Gdx.gl30 != null;
		if (isolated) beginIsolatedDraw();
		try {
			buffer.updateGLData();
			buffer.bind();
			aXY.vertexBuffer(2, 4, 0);
			aUV.vertexBuffer(2, 4, 2);
			buffer.release();
			Quad.bindIndices();
			Gdx.gl20.glDrawElements(GL20.GL_TRIANGLES, Quad.SIZE * length,
					GL20.GL_UNSIGNED_SHORT, Quad.SIZE * Short.BYTES * offset);
		} finally {
			if (isolated) endIsolatedDraw();
		}
	}

	@Override
	public void delete() {
		if (Gdx.gl30 != null && isolatedVao[0] != 0) {
			Gdx.gl30.glDeleteVertexArrays(1, isolatedVao, 0);
			isolatedVao[0] = 0;
			Gdx.gl.glDeleteBuffer(streamVertices);
			Gdx.gl.glDeleteBuffer(streamIndices);
		}
		super.delete();
	}

	//a static brightness multiplier that is applied to all color math
	// values < 1 dim and decrease contrast, values above 1 brighten and increase contrast
	// <1 also squishes brightness values together a bit, >1 crushes some bright colors to white
	public static void brightness(float brightness){
		brightnessMulti = brightness;
	}

	public static float brightnessMulti = 1f;
	
	public void lighting( float rm, float gm, float bm, float am, float ra, float ga, float ba, float aa ) {
		rm *= brightnessMulti;
		gm *= brightnessMulti;
		bm *= brightnessMulti;

		uColorM.value4f( rm, gm, bm, am );
		uColorA.value4f( ra, ga, ba, aa );
	}
	
	public void resetCamera() {
		lastCamera = null;
	}
	
	public void camera( Camera camera ) {
		if (camera == null) {
			camera = Camera.main;
		}
		if (camera != lastCamera && camera.matrix != null) {
			lastCamera = camera;
			uCamera.valueM4( camera.matrix );

			if (!camera.fullScreen) {
				Gdx.gl20.glEnable( Gdx.gl20.GL_SCISSOR_TEST );

				//This fixes pixel scaling issues on some hidpi displays (mainly on macOS)
				// because for some reason all other openGL operations work on virtual pixels
				// but glScissor operations work on real pixels
				float xScale = DeviceCompat.getRealPixelScaleX();
				float yScale = DeviceCompat.getRealPixelScaleY();

				Gdx.gl20.glScissor(
						Math.round(camera.x * xScale),
						Math.round((Game.height - camera.screenHeight - camera.y) * yScale),
						Math.round(camera.screenWidth * xScale),
						Math.round(camera.screenHeight * yScale));
			} else {
				Gdx.gl20.glDisable( Gdx.gl20.GL_SCISSOR_TEST );
			}
		}
	}
	
	public static NoosaScript get() {
		return Script.use( NoosaScript.class );
	}
	
	
	protected String shader() {
		return SHADER;
	}
	
	private static final String SHADER =
		
		//vertex shader
		"uniform mat4 uCamera;\n" +
		"uniform mat4 uModel;\n" +
		"attribute vec4 aXYZW;\n" +
		"attribute vec2 aUV;\n" +
		"varying vec2 vUV;\n" +
		"void main() {\n" +
		"  gl_Position = uCamera * uModel * aXYZW;\n" +
		"  vUV = aUV;\n" +
		"}\n" +
		
		//this symbol separates the vertex and fragment shaders (see Script.compile)
		"//\n" +
		
		//fragment shader
		//preprocessor directives let us define precision on GLES platforms, and ignore it elsewhere
		"#ifdef GL_ES\n" +
		"  precision mediump float;\n" +
		"#endif\n" +
		"varying vec2 vUV;\n" +
		"uniform sampler2D uTex;\n" +
		"uniform vec4 uColorM;\n" +
		"uniform vec4 uColorA;\n" +
		"void main() {\n" +
		"  gl_FragColor = texture2D( uTex, vUV ) * uColorM + uColorA;\n" +
		"}\n";
}
