// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.badlogic.gdx.graphics.Mesh;
import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;

import java.lang.reflect.Field;
import java.nio.FloatBuffer;
import java.util.Arrays;

import static com.shatteredpixel.shatteredpixeldungeon.scenes.FpsCampaignDialogueTest.*;

public final class FpsWorldUploadTest {
    private static void step(RustFpsBridge bridge) {
        bridge.step(0, 0, 0, 0, 0, 0, false, false, false,
                false, false, 5, 1, new float[0]);
    }

    public static void main(String[] args) throws Exception {
        boot(args[0]);
        SPDSettings.wolfLive(true);
        initFloor(1, 912L);
        FpsLevelSnapshot floor = FpsLevelSnapshot.captureCurrentFloor();
        Field retainedArray = field(RustFpsBridge.class, "worldMeshVertices");
        Field visuals = field(FpsLevelSnapshot.class, "tileVisualRevision");
        try (RustFpsBridge bridge = new RustFpsBridge(floor)) {
            check(retainedArray.get(bridge) == null, "constructor allocated redundant mesh");
            int terrain = bridge.worldMeshVertexCount() - bridge.carVertices();
            check(terrain > 0 && bridge.carVertices() == 0, "dungeon mesh layout");
            Mesh mesh = (Mesh) method(FpsGpuRenderer.class, "createWorldMesh", int.class).invoke(null, terrain);
            try {
                FloatBuffer buffer = mesh.getVerticesBuffer(true);
                check(buffer.isDirect(), "LibGDX must supply a direct staging buffer");
                bridge.copyWorldUpload(buffer, null);
                check(retainedArray.get(bridge) == null, "direct copy retained heap mesh");
                check(mesh.getNumVertices() == terrain && buffer.position() == 0, "VBO float limit");
                float[] legacy = bridge.worldMeshVertices();
                check(buffer.limit() == legacy.length, "legacy size");
                for (int i = 0; i < legacy.length; i++) {
                    check(Float.floatToRawIntBits(buffer.get(i)) == Float.floatToRawIntBits(legacy[i]),
                            "production mesh differs at " + i);
                }
                long generation = bridge.worldUploadGeneration();
                step(bridge);
                check(bridge.worldUploadGeneration() == generation, "unchanged geometry invalidated");
                Arrays.fill(floor.floorTileVisuals, 17);
                visuals.setLong(floor, visuals.getLong(floor) + 1);
                step(bridge);
                check(bridge.worldUploadGeneration() == generation + 1
                        && retainedArray.get(bridge) == null, "atlas-only revisions must invalidate without allocation");
                bridge.copyWorldUpload(buffer, null);
                check(retainedArray.get(bridge) == null, "atlas refresh retained heap mesh");
                FloatBuffer fallback = FloatBuffer.allocate(buffer.limit());
                bridge.copyWorldUpload(fallback, null);
                check(retainedArray.get(bridge) == null && fallback.equals(buffer),
                        "heap fallback must produce identical geometry without retention");
                check(!Arrays.equals(legacy, bridge.worldMeshVertices()), "atlas edits must alter rendered UVs");
                System.out.println("Production bridge and LibGDX Mesh: direct transfer, stable revision, atlas refresh and array fallback OK");
            } finally {
                mesh.dispose();
            }
        }
    }
}
