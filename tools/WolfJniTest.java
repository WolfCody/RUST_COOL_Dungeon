package com.shatteredpixel.shatteredpixeldungeon.utils;

import java.util.Arrays;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.FloatBuffer;
import static com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge.*;

/** Exercise the real JNI exports, including a complete 240-interval report. */
public final class WolfJniTest {
    private static void check(boolean ok) {
        if (!ok) throw new AssertionError("Wolf JNI frame or upload mismatch");
    }

    private static void clawAndWolfHud() {
        float[] layout = new float[144], readouts = new float[140];
        float[] previous = new float[116], legacy = new float[112];
        check(nativeClawLayout(1536, 691, 44, 8, 22, 10, 1f, .8f, layout));
        check(nativeClawLayout(1536, 691, 44, 8, 22, 10, 1f, .8f, legacy));
        check(nativeClawLayout(1536, 691, 44, 8, 22, 10, 1f, .8f, previous));
        check(nativeClawLayout(1536, 691, 44, 8, 22, 10, 1f, .8f, readouts));
        check(Arrays.equals(readouts, Arrays.copyOf(layout, 140)));
        check(Arrays.equals(legacy, Arrays.copyOf(layout, 112)));
        check(Arrays.equals(previous, Arrays.copyOf(layout, 116)));
        check(!nativeClawLayout(1536, 691, 44, 8, 22, 10, 1f, .8f, new float[139]));
        check(nativeClawTouch(new float[141], .5f, .5f, -1, 0) == -1);
        check(nativeClawTouch(previous, .5f, .5f, -1, 0) == 23);
        check(nativeClawTouch(layout, .01f, .6f, -1, 0) == -1);
        check(nativeClawTouch(layout, layout[136] + layout[138]/2, layout[137] + layout[139]/2, -1, 0) == 22);
        check(Math.abs(layout[138] * 1536 - layout[139] * 691) < .01f);
        check(layout[140] + layout[142] < .40f && layout[141] + layout[143] <= layout[137]);
        check(Math.abs(layout[142] * 1536 - layout[143] * 691) < .01f);
        for (int mask = 1; mask < 256; mask++) {
            int rank = 0;
            check(nativeTacticalWheelChoice(mask, 0f, 0f) == -1);
            for (int slot = 0; slot < 8; slot++) {
                if ((mask & (1 << slot)) == 0) continue;
                double angle = Math.PI * 2 * rank++ / Integer.bitCount(mask) - Math.PI * .5;
                check(nativeTacticalWheelChoice(mask, (float)Math.cos(angle) * .22f,
                        (float)Math.sin(angle) * .22f) == slot);
            }
        }
        check(layout[113] + layout[115] < .25f && layout[57] + layout[59] < .33f);
        for (int i : new int[]{3, 4, 7, 11, 15}) {
            int off = i * 4;
            int fingers = (1 << 22) | (1 << 23) | (1 << 12);
            check(nativeClawTouch(layout, layout[off] + layout[off+2]/2,
                    layout[off+1] + layout[off+3]/2, -1, fingers) == i);
        }
        int occupied = 0;
        int[] expected = {22, 23, 12, 11};
        float[] x = {.10f, .92f, layout[48] + layout[50] / 2, layout[44] + layout[46] / 2};
        float[] y = {.78f, .96f, layout[49] + layout[51] / 2, layout[45] + layout[47] / 2};
        for (int i = 0; i < 4; i++) {
            check(nativeClawTouch(layout, x[i], y[i], -1, occupied) == expected[i]);
            occupied |= 1 << expected[i];
        }
        check(nativeClawTouch(legacy, x[2], y[2], -1, occupied) == -1);
        check(nativeClawTouch(layout, layout[84] + layout[86]/2, layout[85] + layout[87]/2,
                1 << 16, occupied) == 16);
        check(nativeClawStick(.04f, .04f, false) == 0L);
        check((nativeClawStick(0f, 1f, false) & (1L << 32)) != 0);
        float[] mesh = new float[4096];
        int count = nativeWolfHealthMesh(mesh);
        check(count > 1000 && count <= mesh.length && count % 7 == 0);
        check(nativeWolfHealthMesh(new float[8]) == 0);
        for (int i = 0; i < count; i++) check(Float.isFinite(mesh[i]));
        long healthy = nativeWolfHealthStyle(1f, 0f);
        long hit = nativeWolfHealthStyle(1f, .42f);
        check((healthy & 255L) < 20 && (hit & 255L) == 255 && (hit >>> 24) != 0);
        System.out.println("Wolf adaptive HUD, four independent lanes and paper-doll JNI OK");
    }

    private static void realtimeStatusTail() {
        int w = 12, n = w*w, cell = w*2+2;
        int[] tiles = new int[n], directions = new int[n], empty = new int[0];
        Arrays.fill(tiles, 1);
        Arrays.fill(directions, -1);
        float[] ceiling = new float[n];
        Arrays.fill(ceiling, 2.8f);
        boolean[] free = new boolean[n], blocked = new boolean[n];
        Arrays.fill(free, true);
        long session = nativeCreateFromLevelV2(w,w,cell,-1,1L,1,0,2.5f,2.5f,0f,
                20,20,new float[n],ceiling,directions,new int[n],new float[n],blocked,blocked,free,
                blocked,empty,tiles,empty,empty,empty,"",new float[5],true);
        check(session != 0);
        try {
            int[] mapping = new int[13];
            for (int i = 0; i < 12; i++) mapping[i] = i;
            check(nativeTacticalUse(session,mapping,mapping,0,6,1,-1,-1,0) > 0);
            float[] state = new float[STATE_FLOATS];
            float[] legacy = new float[LEGACY_STATE_FLOATS];
            float[] model = new float[nativeAk47TriangleCount()*3*GPU_VERTEX_STRIDE+GPU_VIEWMODEL_METADATA_FLOATS];
            float[] profile = new FpsRenderStats().buffer;
            check(nativeStepV2(session,0f,0f,0f,0f,0f,0f,false,false,false,false,false,
                    0,5,1f,new float[0],legacy,model,profile)>=0);
            check(nativeStepV2(session,0f,0f,0f,0f,0f,0f,false,false,false,false,false,
                    0,5,1f,new float[0],state,model,profile)>=0);
            check(state[REALTIME_HASTE_SECONDS] == 8f && state[REALTIME_POISON_SECONDS] == 0f);
            check(nativeStepV2(session,1f/60f,0f,0f,0f,0f,0f,false,false,false,false,false,
                    0,5,1f,new float[0],state,model,profile)>=0);
            check(state[REALTIME_HASTE_SECONDS] > 0f && state[REALTIME_HASTE_SECONDS] < 8f);
        } finally {
            nativeDestroy(session);
        }
    }

    private static void campaignRide(int depth, boolean live, int hz) {
        int w = 12, n = w*w, cell = w*2+2;
        int[] tiles = new int[n], directions = new int[n], empty = new int[0];
        Arrays.fill(tiles, 1);
        tiles[cell] = depth == 1 ? 8 : 7;
        float[] ceiling = new float[n];
        Arrays.fill(ceiling, 2.8f);
        Arrays.fill(directions, -1);
        boolean[] free = new boolean[n], blocked = new boolean[n];
        Arrays.fill(free, true);
        long session = nativeCreateFromLevelV2(w,w,cell,-1,1L,depth,0,2.5f,2.5f,0f,
                20,20,new float[n],ceiling,directions,new int[n],new float[n],blocked,blocked,free,
                blocked,empty,tiles,empty,empty,empty,"",new float[5],live);
        check(session != 0);
        try {
            float[] fx = new float[4609*GPU_VERTEX_STRIDE];
            check(nativeCampaignLift(session,depth,cell,0f)==0);
            check(nativeCampaignLift(session,3-depth,-1,0f)==0);
            check(nativeCampaignLift(session,3-depth,cell,0f)==(live?1:0));
            check(nativeThrowAllowance(session,false)==(live?4:0));
            check(nativeThrowAllowance(session,true)==0);
            if (!live) return;
            check(nativeReserveThrow(session,1)==0);
            float start = 0;
            int phase = 1;
            for (int frame=0; frame<hz*3 && phase==1; frame++) {
                int count = nativeCopySceneFx(session,fx);
                check(count>0 && count%36==0);
                if (frame==0) start=fx[0];
                phase=nativeCampaignLift(session,0,cell,1f/hz);
            }
            check(phase==2 && Math.abs(fx[0]-start)>3.5f);
            check(nativeCampaignLift(session,-2,-1,0f)==0);
            check(nativeCampaignLift(session,-1,-1,0f)==1);
            for (int frame=0;frame<hz;frame++) phase=nativeCampaignLift(session,0,-1,1f/hz);
            check(phase==0 && nativeCopySceneFx(session,fx)==0);
            check(nativeThrowModel(new float[16])==0);
            check(nativeThrowModel(new float[4096*GPU_VERTEX_STRIDE])==1140*36);
            check(nativeReserveThrow(session,0)==0);
            int token=nativeReserveThrow(session,1);
            check(token>0 && !nativeConfirmThrow(session,token,false));
            token=nativeReserveThrow(session,1);
            check(nativeConfirmThrow(session,token,true));
            check(!nativeConfirmThrow(session,token,true) && nativeReserveThrow(session,1)==0);
            check(nativeResetClock(session));
            float[] state=new float[STATE_FLOATS];
            float[] model=new float[nativeAk47TriangleCount()*3*GPU_VERTEX_STRIDE+GPU_VIEWMODEL_METADATA_FLOATS];
            float[] stats=new FpsRenderStats().buffer;
            int edges=0, flight=0, pulse=0;
            for(int i=0; i<hz*2; i++) {
                check(nativeStepV2(session,1f/hz,0f,0f,0f,0f,0f,false,false,false,false,false,
                        0,5,1f,new float[0],state,model,stats)>=0);
                if ((nativeThrowStatus(session)&2)!=0) edges++;
                check((nativeThrowStatus(session)&2)==0);
                int count=nativeCopySceneFx(session,fx);
                if (count>0) {
                    check(count%36==0 && count<=24*36*GPU_VERTEX_STRIDE);
                    if (fx[4]<0) flight++; else pulse++;
                }
            }
            check(edges==1 && flight>0 && pulse>0 && nativeThrowStatus(session)==0);
            check(!nativeShelfOverlay(session,true,new int[8]));
            System.out.println("Lift and throw round-trip, depth "+depth+", "+hz+" Hz OK");
        } finally {
            nativeDestroy(session);
        }
    }

    private static FloatBuffer directFloats(int count) {
        return ByteBuffer.allocateDirect(count * Float.BYTES).order(ByteOrder.nativeOrder()).asFloatBuffer();
    }

    private static void compareDirect(long session, float[] packed, float[] bounds, int[] tiles, int car) {
        float[] layoutBounds = new float[bounds.length];
        long layout = nativeWorldUploadLayout(session, layoutBounds);
        check((int)(layout >>> 32) == packed.length / GPU_VERTEX_STRIDE && (int)layout == car);
        check(Arrays.equals(layoutBounds, bounds));
        check(nativeWorldUploadLayout(session, new float[1]) == -1);
        int carFloats = car * GPU_VERTEX_STRIDE;
        int terrainFloats = packed.length - carFloats;
        FloatBuffer terrain = directFloats(terrainFloats);
        FloatBuffer moving = car == 0 ? null : directFloats(carFloats);
        check(nativeCopyWorldUploadDirect(session, terrain, moving, tiles, tiles) == car);
        for (int i = 0; i < terrainFloats; i++) {
            check(Float.floatToRawIntBits(terrain.get(i)) == Float.floatToRawIntBits(packed[i]));
        }
        for (int i = 0; i < carFloats; i++) {
            check(Float.floatToRawIntBits(moving.get(i)) == Float.floatToRawIntBits(packed[terrainFloats + i]));
        }
        check(nativeCopyWorldUploadDirect(session, FloatBuffer.allocate(terrainFloats), moving, tiles, tiles) == -1);
        check(nativeCopyWorldUploadDirect(session, terrain.asReadOnlyBuffer(), moving, tiles, tiles) == -1);
        check(nativeCopyWorldUploadDirect(session, directFloats(terrainFloats - 1), moving, tiles, tiles) == -1);
        if (car > 0) {
            check(nativeCopyWorldUploadDirect(session, terrain, terrain.duplicate(), tiles, tiles) == -1);
            check(nativeCopyWorldUploadDirect(session, terrain, null, tiles, tiles) == -1);
        }
        System.out.println("Direct JNI matches all " + packed.length + " floats; no staging array required (" +
                packed.length * Float.BYTES + " bytes); car vertices: " + car);
    }

    private static void campaignRegionProps(int depth) {
        int w = 12, n = w*w, start = w*2+2, prop = w*5+5;
        int[] tiles = new int[n], directions = new int[n], empty = new int[0];
        Arrays.fill(tiles, 1);
        Arrays.fill(directions, -1);
        float[] floors = new float[n], ceilings = new float[n];
        Arrays.fill(floors, .6f);
        Arrays.fill(ceilings, 3.4f);
        boolean[] solid = new boolean[n], passable = new boolean[n], no = new boolean[n];
        Arrays.fill(passable, true);
        tiles[prop] = 33; tiles[prop+2] = 34;
        solid[prop] = solid[prop+2] = true;
        passable[prop] = passable[prop+2] = false;
        long session = nativeCreateFromLevelV2(w,w,start,-1,1L,depth,0,2.5f,2.5f,0f,
                20,20,floors,ceilings,directions,new int[n],new float[n],solid,solid,passable,
                no,empty,tiles,empty,empty,empty,"",new float[5],true);
        check(session != 0);
        try {
            int count = nativeWorldMeshVertexCount(session);
            float[] packed = new float[count * GPU_VERTEX_STRIDE];
            float[] bounds = new float[64*7];
            check(nativeCopyWorldUpload(session,packed,bounds,tiles,tiles) == 0);
            int model = 0, flame = 0;
            for (int i = 0; i < packed.length; i += GPU_VERTEX_STRIDE) {
                if (packed[i+1] > 5f && packed[i+1] < 6f &&
                        ((packed[i] > 5f && packed[i] < 6f) || (packed[i] > 7f && packed[i] < 8f))) {
                    check(packed[i+2] >= .6f && packed[i+2] <= 1.951f);
                    if (packed[i+11] == .77f) {
                        check(packed[i+6] >= 0f && packed[i+6] <= 1f);
                        flame++;
                    } else {
                        check(packed[i+11] == 1f);
                        model++;
                    }
                }
            }
            check(model > 200 && flame == (depth == 16 ? 108 : 0));
            compareDirect(session,packed,bounds,tiles,0);
            System.out.println("Campaign regional props JNI depth " + depth + ": " + model + " opaque and " + flame + " flame vertices");
        } finally {
            nativeDestroy(session);
        }
    }

    private static void campaignBookshelf() {
        int w = 12, n = w*w, start = w*2+2, shelf = w*5+5;
        int[] tiles = new int[n], directions = new int[n], empty = new int[0];
        Arrays.fill(tiles, 1);
        Arrays.fill(directions, -1);
        float[] floors = new float[n], ceilings = new float[n];
        Arrays.fill(floors, .6f);
        Arrays.fill(ceilings, 3.4f);
        boolean[] solid = new boolean[n], passable = new boolean[n], no = new boolean[n];
        Arrays.fill(passable, true);
        tiles[shelf] = 27;
        tiles[shelf-w] = 4;
        solid[shelf] = solid[shelf-w] = true;
        passable[shelf] = passable[shelf-w] = false;
        long session = nativeCreateFromLevelV2(w,w,start,-1,1L,6,0,2.5f,2.5f,0f,
                20,20,floors,ceilings,directions,new int[n],new float[n],solid,solid,passable,
                no,empty,tiles,empty,empty,empty,"",new float[5],true);
        check(session != 0);
        try {
            int count = nativeWorldMeshVertexCount(session);
            check(count > 432 && count % 3 == 0);
            float[] packed = new float[count * GPU_VERTEX_STRIDE];
            float[] bounds = new float[64*7];
            check(nativeCopyWorldUpload(session, packed, bounds, tiles, tiles) == 0);
            int props = 0;
            for (int i = 0; i < packed.length; i += GPU_VERTEX_STRIDE) {
                if (packed[i] > 5f && packed[i] < 6f && packed[i+1] > 5f && packed[i+1] < 6f) {
                    check(packed[i+2] >= .6f && packed[i+2] <= 2.421f);
                    check(packed[i+11] == 1f);
                    props++;
                }
            }
            check(props == 432);
            compareDirect(session, packed, bounds, tiles, 0);
            System.out.println("Campaign bookshelf JNI: 432 opaque Rust vertices, direct upload matches");
        } finally {
            nativeDestroy(session);
        }
    }

    private static void world(long session) {
        int count = nativeWorldMeshVertexCount(session);
        check(count > 0 && count % 3 == 0);
        float[] out = new float[count * GPU_VERTEX_STRIDE];
        float[] bounds = new float[64 * 7];
        int[] empty = new int[0];
        check(nativeCopyWorldUpload(session, out, bounds, empty, empty) == 0);
        float[] original = out.clone();
        int[] tiles = new int[20 * 18]; // Rust training arena
        Arrays.fill(tiles, 17);
        check(nativeCopyWorldUpload(session, out, bounds, tiles, tiles) == 0);
        check(!Arrays.equals(out, original));
        compareDirect(session, out, bounds, tiles, 0);
        check(nativeCopyWorldUpload(session, out, bounds, empty, empty) == 0);
        check(Arrays.equals(out, original));
        try {
            nativeCopyWorldUpload(session, out, bounds, tiles, empty);
            throw new AssertionError("incomplete visual tables accepted");
        } catch (IllegalArgumentException expected) {
            check(Arrays.equals(out, original));
        }
    }

    // Exercise the unchanged frame layout as well as the extended drive.
    private static void drive(long session, boolean[] blocked, boolean live) {
        float[] old = new float[11], frame = new float[VEHICLE_FRAME_LENGTH];
        check(nativeBeginSurfaceVehicle(session, blocked));
        check(nativeStepSurfaceVehicle(session, 0, 0, 0, false, false, old));
        check(old[0] == 12f && old[VEHICLE_SPEED] == 0f);
        nativeEndSurfaceVehicle(session);

        check(nativeBeginSurfaceVehicle(session, blocked));
        check(!nativeStepSurfaceVehicle(session, 0, 0, 0, false, false, new float[12]));
        Arrays.fill(frame, -77f);
        check(nativeStepSurfaceVehicle(session, 0, 0, 0, false, false, frame));
        check(frame[VEHICLE_CRATE_COUNT] == (live ? 4 : 0));
        check(frame[VEHICLE_DEBRIS_COUNT] == 0);
        check(frame[VEHICLE_DEBRIS_COUNT + 1] == -77f);
        if (live) {
            check(frame[VEHICLE_CRATE_START] == 18.5f);
            check(!nativeStepSurfaceVehicle(session, 0, 0, 0, false, false, old));
            boolean broken = false;
            for (int i = 0; i < 100; i++) {
                check(nativeStepSurfaceVehicle(session, 1f / 60f, 1f, 0, false, false, frame));
                if (frame[VEHICLE_IMPACT] == 1f) {
                    check(frame[VEHICLE_CRATE_COUNT] == 3 && frame[VEHICLE_DEBRIS_COUNT] == 9);
                    check(frame[VEHICLE_SPEED] > 0 && frame[VEHICLE_DEBRIS_COUNT + 1] > 17f);
                    broken = true;
                    break;
                }
            }
            check(broken);
        }
        nativeEndSurfaceVehicle(session);
        if (live) {
            check(nativeBeginSurfaceVehicle(session, blocked));
            check(nativeStepSurfaceVehicle(session, 0, 0, 0, false, true, frame));
            check(frame[VEHICLE_CRATE_COUNT] == 4 && frame[VEHICLE_DEBRIS_COUNT] == 0);
            nativeEndSurfaceVehicle(session);
        }
    }

    private static void town(int h, boolean live, int[] backpack, String names, int expectedCapacity) {
        int w = 25, n = w * h, row = h == 19 ? 4 : 22;
        int[] tiles = new int[n], direction = new int[n], none = new int[0];
        float[] ceiling = new float[n];
        boolean[] solid = new boolean[n], passable = new boolean[n];
        Arrays.fill(direction, -1);
        Arrays.fill(ceiling, 2.8f);
        for (int cell = 0; cell < n; cell++) {
            int x = cell % w, y = cell / w;
            boolean wall = x == 0 || y == 0 || x == w - 1 || y == h - 1;
            boolean bay = x >= 10 && x < 14 && y >= row && y < row + 2;
            solid[cell] = wall || bay;
            passable[cell] = !solid[cell];
            tiles[cell] = wall ? 4 : bay ? 23 : 1;
        }
        long session = nativeCreateFromLevelV2(w, h, w + 1, -1, 1L, 0, 0,
                1.5f, 1.5f, 0f, 20, 20, new float[n], ceiling, direction, new int[n],
                new float[n], solid, solid, passable, new boolean[n], none, tiles,
                none, none, backpack, names, new float[5], live);
        check(session != 0);
        try {
            if (backpack.length > 0) {
                float[] state = new float[STATE_FLOATS];
                float[] model = new float[nativeAk47TriangleCount() * 3 * GPU_VERTEX_STRIDE
                        + GPU_VIEWMODEL_METADATA_FLOATS];
                check(nativeStepV2(session, 0f, 0f, 0f, 0f, 0f, 0f,
                        false, false, false, false, false, 0, 5, 1f,
                        new float[0], state, model, new FpsRenderStats().buffer) >= 0);
                check(state[BACKPACK_CAPACITY] == expectedCapacity && state[BACKPACK_ITEM_COUNT] == 21);
                for (int i = 0; i < 21; i++) {
                    int off = BACKPACK_ITEMS_START + i * BACKPACK_ITEM_STRIDE;
                    check(state[off] == i + 1 && state[off + 1] == i + 1 && state[off + 2] == 0);
                }
                System.out.println("Full campaign backpack JNI: 21 preserved slots");
                return;
            }
            int count = nativeWorldMeshVertexCount(session);
            float[] packed = new float[count * GPU_VERTEX_STRIDE];
            float[] bounds = new float[64 * 7];
            int car = nativeCopyWorldUpload(session, packed, bounds, tiles, tiles);
            check(car > 500 && car < 2500 && car % 3 == 0);
            compareDirect(session, packed, bounds, tiles, car);
            for (int i = (count - car) * GPU_VERTEX_STRIDE; i < packed.length; i += GPU_VERTEX_STRIDE) {
                check(packed[i] >= 10 && packed[i] <= 14 && packed[i + 11] == 1f);
            }
            int last = 0;
            for (int i = 0; i < bounds.length && bounds[i] > 0; i += 7) {
                check(bounds[i] > last && bounds[i] <= count - car);
                last = (int)bounds[i];
            }
            if (count > 8190) check(last == count - car);
            boolean[] blocked = solid.clone();
            for (int y = row; y < row + 2; y++) {
                Arrays.fill(blocked, y * w + 10, y * w + 14, false);
            }
            drive(session, blocked, live && (h == 155 || h == 181));
            check(nativeWorldMeshVertexCount(session) == count);
            float[] after = new float[packed.length];
            check(nativeCopyWorldUpload(session, after, bounds, tiles, tiles) == car);
            check(Arrays.equals(packed, after));
            System.out.println("Town JNI " + h + " live=" + live + ", stable mesh and vehicle OK");
        } finally {
            nativeDestroy(session);
        }
    }

    private static void profile(long session) {
        float[] state = new float[STATE_FLOATS];
        float[] model = new float[nativeAk47TriangleCount() * 3 * GPU_VERTEX_STRIDE
                + GPU_VIEWMODEL_METADATA_FLOATS];
        float[] modifiers = new float[0];
        FpsRenderStats stats = new FpsRenderStats();
        float[] out = stats.buffer;
        Arrays.fill(state, RAT_BILLBOARD_DATA_START, VIEWMODEL_MATRIX_START, -77f);
        for (int i = 0; i <= 240; i++) {
            if (i > 0) {
                stats.begin(0);
                stats.staticDraw(60);
                stats.meshWrite(64);
                stats.worldDone(2_000_000, 120);
                stats.finish(2_500_000);
            }
            check(nativeStepV2(session, i == 240 ? .2f : 0f, 0f, 0f, 0f, 0f, 0f,
                    false, false, false, false, false, 0, 5, 1f,
                    modifiers, state, model, out) >= 0);
            if (i < 240) check(out[0] == 0f);
        }
        check(out[0] > 0 && out[9] == 2f && out[10] == 0.5f);
        check(out[11] == 50 && out[12] == 1 && out[13] == 256 && out[14] == 256 && out[15] == 240);
        int stall = FpsRenderStats.STALL_REPORT;
        check(out[stall] == 1f && Math.abs(out[stall + 1] - 133.333f) < .01f);
        check(out[stall + 2] > 0f && out[stall + 3] == 200f && out[stall + 4] > 0f);
        for (int i = RAT_BILLBOARD_DATA_START; i < VIEWMODEL_MATRIX_START; i++) {
            check(state[i] == -77f);
        }
        check(state[VIEWMODEL_MATRIX_START + 15] == 1f && state[DEBRIS_COUNT] == 0f);
        int skipped = VIEWMODEL_MATRIX_START - RAT_BILLBOARD_DATA_START;
        System.out.println("Wolf JNI skipped " + (skipped * 4) + " B per training frame");
        check(nativeResetClock(session));
    }

    private static void jackTheRipper(long session) {
        float[] state = new float[STATE_FLOATS];
        float[] modifiers = new float[0];
        float[] out = new FpsRenderStats().buffer;
        int tail = nativeAk47TriangleCount() * 3 * GPU_VERTEX_STRIDE;
        float[] model = new float[tail + GPU_VIEWMODEL_METADATA_FLOATS];
        for (int i = 1; i <= JACK_THE_RIPPER; i++) {
            check(nativeStepV2(session, 0f, 0f, 0f, 0f, 0f, 0f,
                    false, false, false, false, true, 0, 5, 1f,
                    modifiers, state, model, out) >= 0);
            check(state[ACTIVE_WEAPON] == i);
        }
        check(GPU_VIEWMODEL_METADATA_FLOATS == 163 && Math.abs(model[tail] - 0.795f) < 0.001f);
        float revision = state[WEAPON_GEOMETRY_REVISION];
        float[] rest = model.clone();
        // A sentinel in the Java copy must survive animated frames. JNI should
        // update only the trailing socket and palette after the initial upload.
        model[0] = 123f;
        int events = 0;
        for (int frame = 0; frame < 110; frame++) {
            check(nativeStepV2(session, 1f / 60f, 0f, 0f, 0f, 0f, 0f,
                    false, frame == 0, frame == 1, false, false, 0, 5, 1f,
                    modifiers, state, model, out) >= 0);
            check(state[WEAPON_GEOMETRY_REVISION] == revision && model[0] == 123f);
            // This arena has no debris. The volley starts immediately after its count.
            int header = DEBRIS_START;
            check(state[DEBRIS_COUNT] == 0 && state[SHOT_TRACER_DATA_START + 6] == 0);
            if (frame == 0) {
                check(state[header] == 10 && state[header + 1] > 0.9f);
                int p = header + PELLET_FX_HEADER;
                for (int i = 0; i < MAX_PELLET_IMPACTS; i++, p += PELLET_FX_STRIDE) {
                    check(Float.isFinite(state[p]) && Float.isFinite(state[p + 2]));
                    check(Math.abs(state[p + 1] - 9f) < 0.001f);
                    if (i > 0) check(state[p] != state[p - PELLET_FX_STRIDE]
                            || state[p + 2] != state[p + 2 - PELLET_FX_STRIDE]);
                }
            }
            if (frame == 15) check(state[header] == 10 && state[header + 1] < 0.55f);
            if (frame >= 31) check(state[header] == 0 && state[header + 1] == 0);
            if (frame == 2) check(Math.abs(model[tail + 1] - rest[tail + 1]) > 0.04f);
            if (state[EXTRA_AUDIO_FLAGS] != 0) {
                check(state[EXTRA_AUDIO_FLAGS] == 64);
                events++;
            }
        }
        check(events == 3);
        check(nativeStepV2(session, 0f, 0f, 0f, 0f, 0f, 0f,
                false, false, false, false, true, 0, 5, 1f,
                modifiers, state, model, out) >= 0);
        check(state[ACTIVE_WEAPON] == BERSERK && model[0] != 123f);
        check(state[MAGAZINE] == 0 && state[RESERVE_AMMO] == 0 && state[EXTRA_AUDIO_FLAGS] == 128);
        revision = state[WEAPON_GEOMETRY_REVISION];
        rest = model.clone();
        model[0] = 123f;
        int bladeEvents = 0;
        for (int frame = 0; frame < 216; frame++) {
            check(nativeStepV2(session, 1f / 60f, 0f, 0f, 0f, 0f, 0f,
                    false, frame == 0, frame == 90, false, false, 0, 5, 1f,
                    modifiers, state, model, out) >= 0);
            check(state[WEAPON_GEOMETRY_REVISION] == revision && model[0] == 123f);
            check(state[MAGAZINE] == 0 && state[RESERVE_AMMO] == 0 && state[RELOADING] == 0);
            check(state[SHOT_TRACER_DATA_START + 6] == 0 && state[MUZZLE_FLASH] == 0);
            if (frame == 41 || frame == 149) {
                check(state[PARRY_STATUS] == (frame == 41 ? BLADE_SWEEP : BLADE_HEAVY));
                check(Math.abs(state[BLADE_PROGRESS] - 0.5f) < 0.001f);
            }
            if (frame == 84 || frame == 210) {
                check(state[PARRY_STATUS] == 0 && state[BLADE_PROGRESS] == 0);
            }
            if (frame == 33 || frame == 135) {
                check(Math.abs(model[tail + 3] - rest[tail + 3]) > 0.01f);
            }
            bladeEvents |= (int)state[EXTRA_AUDIO_FLAGS];
        }
        // The sweep catches the approaching arena enemy; the heavy lands on the floor.
        check(bladeEvents == ((1 << 9) | (1 << 10) | (1 << 13) | (1 << 14)));
        check(nativeStepV2(session, 0f, 0f, 0f, 0f, 0f, 0f,
                false, false, false, false, true, 0, 5, 1f,
                modifiers, state, model, out) >= 0);
        check(state[ACTIVE_WEAPON] == KATANA && model[0] != 123f);
        check(state[MAGAZINE] == 0 && state[RESERVE_AMMO] == 0 && !java.util.Arrays.equals(model, rest));
        check(nativeStepV2(session, 0f, 0f, 0f, 0f, 0f, 0f,
                false, false, false, false, true, 0, 5, 1f,
                modifiers, state, model, out) >= 0);
        check(state[ACTIVE_WEAPON] == 0);
        // ADS changes only the model matrix and optional HUD tail.
        float beforeSight = state[WEAPON_GEOMETRY_REVISION];
        model[0] = 123f;
        for (int i = 0; i < 16; i++) {
            check(nativeStepV2(session, 1f / 60f, 0f, 0f, 0f, 0f, 0f,
                    false, false, false, false, false, 32, 5, 1f,
                    modifiers, state, model, out) >= 0);
        }
        check(state[WF516_SIGHT] == 1f && state[WEAPON_GEOMETRY_REVISION] == beforeSight && model[0] == 123f);
        System.out.println("Eight JNI slots, Jack contacts, Berserk skin, sweep and heavy cues OK");
    }

    private static void fractureRoundTrip() {
        int w = 12, n = w * w, cell = 6 * w + 6;
        int[] tiles = new int[n], direction = new int[n], none = new int[0];
        float[] ceiling = new float[n];
        boolean[] solid = new boolean[n], passable = new boolean[n];
        Arrays.fill(direction, -1);
        Arrays.fill(ceiling, 2.8f);
        for (int i = 0; i < n; i++) {
            int x = i % w, y = i / w;
            boolean wall = x == 0 || y == 0 || x == w - 1 || y == w - 1;
            solid[i] = wall || i == cell;
            passable[i] = !solid[i];
            tiles[i] = wall ? 4 : i == cell ? 5 : 1;
        }
        int[] saved = new int[7];
        saved[0] = cell;
        for (int piece : new int[]{43, 44, 51, 52}) {
            saved[1 + piece / 16] |= 2 << (2 * (piece % 16));
        }
        int[] projection = nativeFractureProjection(42L, saved);
        check(projection != null && projection.length == 12 * 14);
        check(Arrays.stream(projection).anyMatch(stage -> stage == 2));
        check(Arrays.equals(projection, nativeFractureProjection(42L, saved)));
        int[] corrupt = saved.clone();
        corrupt[1] = -1;
        check(nativeFractureProjection(42L, corrupt) == null);
        int[] duplicate = Arrays.copyOf(saved, 14);
        System.arraycopy(saved, 0, duplicate, 7, 7);
        check(nativeFractureProjection(42L, duplicate) == null);
        check(nativeFractureProjection(42L, new int[6]) == null);

        float[] previous = null;
        for (int attempt = 0; attempt < 2; attempt++) {
            long session = nativeCreateFromLevelV2(w, w, w + 1, -1, 42L, 1, 0,
                    1.5f, 1.5f, 0f, 20, 20, new float[n], ceiling, direction, new int[n],
                    new float[n], solid, solid, passable, new boolean[n], none, tiles,
                    none, none, none, "", new float[5], true);
            check(session != 0);
            try {
                long revision = nativeFractureRevision(session);
                check(nativeRestoreFractureData(session, saved));
                check(nativeFractureRevision(session) != revision);
                check(Arrays.equals(nativeFractureSaveData(session), saved));
                float[] mesh = nativeFractureMeshData(session);
                check(mesh != null && mesh.length > 12 && mesh[2] == mesh.length - 12);
                if (previous != null) check(Arrays.equals(previous, mesh));
                previous = mesh;
                check(!nativeRestoreFractureData(session, corrupt));
                check(Arrays.equals(nativeFractureSaveData(session), saved));
                check(Arrays.equals(nativeFractureMeshData(session), mesh));
                check(nativeCopyFractureDebris(session, new float[0]) == 0);
            } finally {
                nativeDestroy(session);
            }
        }
        System.out.println("Wolf Fracture JNI: projection, two session restores and corrupt record rejection OK");
    }

    private static void fractureImpactAndRestore(int depth, int branch, int doorType, boolean live) {
        int w = 12, n = w * w, cell = 6 * w + 6, spawn = 3 * w + 6;
        int[] tiles = new int[n], directions = new int[n], none = new int[0];
        boolean[] solid = new boolean[n], passable = new boolean[n];
        float[] ceiling = new float[n];
        Arrays.fill(directions, -1);
        Arrays.fill(ceiling, 2.8f);
        for (int i = 0; i < n; i++) {
            int x = i % w, y = i / w;
            boolean wall = x == 0 || y == 0 || x == w - 1 || y == w - 1
                    || i == cell - 1 || i == cell + 1;
            solid[i] = wall || i == cell;
            passable[i] = !solid[i];
            tiles[i] = wall ? 4 : i == cell ? doorType : 1;
        }
        long session = nativeCreateFromLevelV2(w, w, spawn, -1, 42L, depth, branch, 6.5f, 3.5f,
                0f, 20, 20, new float[n], ceiling, directions, new int[n], new float[n],
                solid, solid, passable, new boolean[n], none, tiles, none, none, none, "",
                new float[5], live);
        check(session != 0);
        try {
            float[] state = new float[STATE_FLOATS];
            float[] model = new float[nativeAk47TriangleCount() * 3 * GPU_VERTEX_STRIDE
                    + GPU_VIEWMODEL_METADATA_FLOATS];
            float[] profile = new FpsRenderStats().buffer;
            long version = nativeFractureRevision(session);
            check(nativeStepV2(session, .1f, 0f, 0f, 0f, 0f, 0f,
                    false, true, false, false, false, 0, 5, 1f,
                    new float[0], state, model, profile) >= 0);
            boolean expected = live && depth > 0 && doorType == 5;
            boolean clearedBarricade = live && depth > 0 && doorType == 13;
            int[] damage = nativeFractureSaveData(session);
            if (expected != (damage.length > 0)) {
                throw new AssertionError("Door fracture scope: depth=" + depth + ", branch=" + branch
                        + ", tile=" + doorType + ", live=" + live);
            }
            check((nativeFractureRevision(session) != version) == (expected || clearedBarricade));
            int[] wood = nativeClearedWood(session);
            check(Arrays.equals(wood, clearedBarricade ? new int[]{cell, 13, 1} : new int[0]));
            if (expected) {
                check(damage.length == 7 && damage[0] == cell);
                float[] mesh = nativeFractureMeshData(session);
                check(mesh != null && mesh.length > 12);
                check(nativeCopyFractureDebris(session, new float[0]) > 0);
                check(nativeRestoreFractureData(session, damage));
                check(Arrays.equals(nativeFractureSaveData(session), damage));
                check(Arrays.equals(nativeFractureMeshData(session), mesh));
            } else {
                check(!nativeRestoreFractureData(session, new int[]{cell, 2, 0, 0, 0, 0, 0}));
                check(nativeFractureSaveData(session).length == 0);
                int debris = nativeCopyFractureDebris(session, new float[0]);
                check(clearedBarricade ? debris > 0 : debris == 0);
            }
        } finally {
            nativeDestroy(session);
        }
    }

    private static void fractureAcrossDungeonDepths() {
        for (int depth = 0; depth <= 26; depth++) fractureImpactAndRestore(depth, 0, 5, true);
        fractureImpactAndRestore(12, 1, 5, true); // Mines.
        fractureImpactAndRestore(18, 1, 5, true); // Vault.
        fractureImpactAndRestore(22, 0, 5, false); // Wolf Live disabled.
        fractureImpactAndRestore(22, 0, 13, true); // Breakable barricade.
        fractureImpactAndRestore(22, 0, 13, false); // Inactive mode.
        fractureImpactAndRestore(0, 0, 13, true); // Town remains protected.
        for (int protectedDoor : new int[]{10, 16, 21, 31}) {
            fractureImpactAndRestore(22, 0, protectedDoor, true);
        }
        System.out.println("Wolf Fracture: live impacts, debris and exact restore at every depth, except town");
    }

    private static void klykiVisualTrail() {
        KlykiTrail trail = new KlykiTrail();
        float[] pose = new float[160], model = new float[16];
        float[] vertices = new float[KlykiTrail.MAX_FLOATS];
        for (int j = 0; j < 10; j++)
            for (int i = 0; i < 16; i += 5) pose[16*j+i] = 1f;
        for (int i = 0; i < 16; i += 5) model[i] = 1f;
        for (int hz : new int[]{30, 60, 120, 240}) {
            trail.clear();
            boolean brighter = false;
            check(trail.update(-1f,1f/hz,pose,0,model,vertices)==0);
            for (int i=1;i<=hz/4;i++) {
                pose[5*16+12] += 5f/hz;
                int n = trail.update(-1f,1f/hz,pose,0,model,vertices);
                check(n > 0 && n <= vertices.length && n % 42 == 0);
                for (int k=0;k<n;k++) check(Float.isFinite(vertices[k]));
                for (int k=6;k<n;k+=7) {
                    check(vertices[k]>=0f && vertices[k]<=KlykiTrail.MAX_ALPHA);
                    brighter |= vertices[k] > .24f;
                }
            }
            check(brighter);
            for (int i=0;i<=hz/8;i++) trail.update(-1f,1f/hz,pose,0,model,vertices);
            check(trail.update(-1f,1f/hz,pose,0,model,vertices)==0);
            check(trail.update(-2f,1f/hz,pose,0,model,vertices)==0);
            check(trail.update(0f,1f/hz,pose,0,model,vertices)==0);
            check(trail.update(1f,1f/hz,pose,0,model,vertices)==0);
        }
        System.out.println("Klyki trail: 30/60/120/240Hz, brighter bounded alpha, idle and hand-switch reset OK");
    }

    private static void wolfTwinFangs() {
        long session = nativeCreateV2(false);
        check(session != 0);
        try {
            check(nativeOperator(session, 7, false));
            int[] saved = nativeCampaignLoadout(session);
            saved[1] = BERSERK;
            check(nativeRestoreCampaignLoadout(session, saved));
            float[] state = new float[STATE_FLOATS];
            float[] model = new float[nativeAk47TriangleCount()*3*GPU_VERTEX_STRIDE + GPU_VIEWMODEL_METADATA_FLOATS];
            float[] report = new FpsRenderStats().buffer;
            check(nativeStepV2(session,0f,0f,0f,0f,0f,0f,false,false,false,false,false,
                    0,5,1f,new float[0],state,model,report)>=0);
            check(state[ACTIVE_WEAPON] == BERSERK);
            int end = model.length - GPU_VIEWMODEL_METADATA_FLOATS;
            int left = 0, right = 0, links = 0, moon = 0;
            for (int i = 0; i < end; i += GPU_VERTEX_STRIDE) {
                if (model[i+11] != 1f || model[i+6] < 0f) continue;
                if (model[i+3] == 5f || model[i+3] == 7f) left++;
                if (model[i+3] == 6f || model[i+3] == 8f) right++;
                if (model[i+3] == -1f) links++;
                if (model[i+3] == -2f) moon++;
            }
            check(left == 1167*3 && right == 1091*3 && links == 34*56*3 && moon == 270*3);
            float[] pose = Arrays.copyOfRange(model,end,model.length);
            boolean castTrail = false;
            for (int j=0;j<24;j++) {
                check(nativeStepV2(session,1f/60f,0f,0f,0f,0f,0f,false,true,false,false,false,
                        0,5,1f,new float[0],state,model,report)>=0);
                castTrail |= model[end] == -1f || model[end] == -2f;
            }
            check(castTrail);
            check(!Arrays.equals(pose, Arrays.copyOfRange(model,end,model.length)));
            check(state[ACTIVE_WEAPON] == BERSERK);
            check(Arrays.equals(saved,nativeCampaignLoadout(session)));
            // Finish the light cut, then press both pads for the authored
            // accelerated moon clip. Observe real mesh packet metadata.
            for (int j=0;j<100;j++) {
                check(nativeStepV2(session,1f/60f,0f,0f,0f,0f,0f,false,false,false,false,false,
                        0,5,1f,new float[0],state,model,report)>=0);
            }
            check(nativeStepV2(session,1f/60f,0f,0f,0f,0f,0f,false,true,true,false,false,
                    0,5,1f,new float[0],state,model,report)>=0);
            float peak = 0f;
            for (int j=0;j<190;j++) {
                check(nativeStepV2(session,1f/60f,0f,0f,0f,0f,0f,false,false,false,false,false,
                        0,5,1f,new float[0],state,model,report)>=0);
                peak=Math.max(peak,model[end]);
            }
            check(peak > .95f && model[end] == 0f);
            check(nativeStepV2(session,1f/60f,0f,0f,0f,0f,0f,false,true,false,false,false,
                    4,5,1f,new float[0],state,model,report)>=0);
            boolean twin=false;
            for(int j=0;j<50;j++) {
                check(nativeStepV2(session,1f/60f,0f,0f,0f,0f,0f,false,false,false,false,false,
                        0,5,1f,new float[0],state,model,report)>=0);
                twin |= model[end] == -3f;
            }
            check(twin && model[end]==0f);
            check(nativeStepV2(session,1f/60f,0f,0f,0f,0f,0f,false,false,false,false,false,
                    4,5,1f,new float[0],state,model,report)>=0);
            boolean guard=false;
            for(int j=0;j<53;j++) {
                check(nativeStepV2(session,1f/60f,0f,0f,0f,0f,0f,false,false,false,false,false,
                        0,5,1f,new float[0],state,model,report)>=0);
                guard |= state[PARRY_STATUS] == 2f;
            }
            check(guard);
            check(Arrays.equals(saved,nativeCampaignLoadout(session)));

            System.out.println("Wolf Klyki JNI: original sickles, 34 links, twin cast, crossed guard, accelerated moon clip and save slot OK");
        } finally {
            nativeDestroy(session);
        }
    }

    private static void campaignLoadoutRoundTrip() {
        long from = nativeCreateV2(false);
        long to = nativeCreateV2(false);
        try {
            int[] edited = nativeCampaignLoadout(from);
            check(edited != null && edited.length == 14);
            edited[1] = 6;
            edited[2] = 7;
            edited[4] = 2;
            edited[5] = 19;
            check(nativeRestoreCampaignLoadout(from, edited));
            int[] record = nativeCampaignLoadout(from);
            check(nativeRestoreCampaignLoadout(to, record));
            check(Arrays.equals(edited, nativeCampaignLoadout(to)));
            check(!nativeRestoreCampaignLoadout(to, new int[13]));
            record[10] = 4000;
            check(!nativeRestoreCampaignLoadout(to, record));
            check(Arrays.equals(edited, nativeCampaignLoadout(to)));
        } finally {
            nativeDestroy(from);
            nativeDestroy(to);
        }
    }

    private static void titleTerminal() {
        for (boolean night : new boolean[]{false, true}) {
            int size = night ? 192*128*4 : 64*74*4;
            var pixels = java.nio.ByteBuffer.allocateDirect(size);
            check(!RustTitleBridge.nativePaint(night, null));
            check(!RustTitleBridge.nativePaint(night, java.nio.ByteBuffer.allocate(size)));
            check(!RustTitleBridge.nativePaint(night, pixels.asReadOnlyBuffer()));
            check(!RustTitleBridge.nativePaint(night, java.nio.ByteBuffer.allocateDirect(size - 1)));
            pixels.put(0, (byte)0xff);
            check(RustTitleBridge.nativePaint(night, pixels));
            var crc = new java.util.zip.CRC32();
            crc.update(pixels);
            // Exact RGBA output of the previous array-based renderer.
            check(crc.getValue() == (night ? 2067040020L : 396118029L));
        }
        float[] p = new float[65];
        // Verify pixel-square portraits and the seventh save row across the raw JNI boundary.
        for (int mode : new int[]{8,9,17}) {
            int width = mode == 9 ? 180 : 400, height = mode == 9 ? 400 : 180;
            check(RustTitleBridge.nativeLayout(new float[]{width,height,16,5,10,3,mode}, p));
            for (int off = 0; off < 28; off += 4) {
                check(p[off]*width >= 15.99f && p[off+1]*height >= 4.99f);
                check((p[off]+p[off+2])*width <= width-9.99f);
                check((p[off+1]+p[off+3])*height <= height-2.99f);
                check(p[off+2] > 0 && p[off+3] > 0);
                if (mode != 17) check(Math.abs(p[off+2]*width-p[off+3]*height) < .01f);
            }
        }
        check(RustTitleBridge.nativeLayout(new float[]{400,180,16,5,10,3}, p));
        check(!RustTitleBridge.nativeLayout(new float[]{0,0,0,0,0,0}, p));
        check(!RustTitleBridge.nativeLayout(new float[]{400,180,16,5,10,3}, new float[64]));
        for (int i = 0; i < 12; i++) {
            int off = i*4;
            float x = p[off]+p[off+2]*.5f, y = p[off+1]+p[off+3]*.5f;
            check(RustTitleBridge.nativeHit(p,x,y,false)==i);
            check(RustTitleBridge.nativeHit(p,x,y,true)==(i==11?11:-1));
        }
        byte[] pixels = new byte[256*144*4];
        long state = RustTitleBridge.nativeFrame(p,256,144,0L,0f,-1,-1,false,false,pixels);
        check((state & RustTitleBridge.UPLOAD)!=0);
        byte[] old = pixels.clone();
        state = RustTitleBridge.nativeFrame(p,256,144,state,.016f,-1,-1,false,false,pixels);
        check((state & RustTitleBridge.UPLOAD)==0 && Arrays.equals(old,pixels));
        state = RustTitleBridge.nativeFrame(p,256,144,state,.016f,0,-1,true,false,pixels);
        check((state & RustTitleBridge.UPLOAD)!=0 && !Arrays.equals(old,pixels));
        for (int i=3;i<pixels.length;i+=4) check(pixels[i]==(byte)255);
        for (int update = 0; update <= 1; update++) {
            check(RustTitleBridge.nativeLayout(new float[]{400,180,16,5,10,3,update}, p));
            check(p[64] < 0);
            for (int i = 0; i < 2+update; i++) {
                int off = i*4;
                check(RustTitleBridge.nativeHit(p,p[off]+p[off+2]*.5f,p[off+1]+p[off+3]*.5f,false)==i);
            }
            check(RustTitleBridge.nativeHit(p,p[56]+p[58]*.5f,p[57]+p[59]*.5f,false)==-1);
            check((RustTitleBridge.nativeFrame(p,256,144,0L,0f,-1,-1,false,false,pixels)
                    & RustTitleBridge.UPLOAD)!=0);
        }
        for (int mode = 2; mode <= 3; mode++) {
            check(RustTitleBridge.nativeLayout(new float[]{180,400,8,28,0,20,mode}, p));
            check(p[64] < 0);
            for (int i = 4; i < 48; i++) check(p[i] == 0f);
            check(RustTitleBridge.nativeHit(p,p[0]+p[2]*.5f,p[1]+p[3]*.5f,false)==0);
            check((RustTitleBridge.nativeFrame(p,144,256,0L,0f,-1,-1,false,false,pixels)
                    & RustTitleBridge.UPLOAD)!=0);
        }
        for (int mode = 4; mode <= 5; mode++) {
            check(RustTitleBridge.nativeLayout(new float[]{400,180,16,5,10,3,mode}, p));
            check(p[0] + p[2] / 2f < .5f);
            for (int i = 0; i < 12; i++) {
                int off = i * 4;
                boolean visible = i == 0 || i == 4 || i == 5 || i == 6 || i == 7 || i == 8 || i == 11;
                check((p[off + 2] > 0f) == visible);
                if (visible) check(RustTitleBridge.nativeHit(p, p[off] + p[off+2]/2f,
                        p[off+1] + p[off+3]/2f, false) == i);
            }
            check((RustTitleBridge.nativeFrame(p,256,144,0L,0f,-1,-1,false,false,pixels)
                    & RustTitleBridge.UPLOAD)!=0);
        }
        ByteBuffer direct = ByteBuffer.allocateDirect(pixels.length);
        for (int mode = 4; mode <= 7; mode++) {
            check(RustTitleBridge.nativeLayout(new float[]{180,400,8,28,0,20,mode}, p));
            if (mode >= 6) for (int i = 4; i < 48; i++) check(p[i] == 0f);
            long clock = 0;
            for (int frame = 0; frame < 8; frame++) {
                float dt = frame == 0 ? 0 : frame % 2 == 0 ? .1f : .016f;
                boolean hidden = frame >= 3 && frame <= 5;
                long expected = RustTitleBridge.nativeFrame(p,144,256,clock,dt,-1,-1,false,hidden,pixels);
                check(RustTitleBridge.nativeFrameDirect(p,144,256,clock,dt,hidden,direct) == expected);
                for (int i = 0; i < pixels.length; i++) check(direct.get(i) == pixels[i]);
                clock = expected & ~RustTitleBridge.UPLOAD;
            }
        }
        for (ByteBuffer invalid : new ByteBuffer[]{null, direct.asReadOnlyBuffer(), ByteBuffer.allocate(pixels.length),
                ByteBuffer.allocateDirect(pixels.length - 1), ByteBuffer.allocateDirect(pixels.length + 1)}) {
            check(RustTitleBridge.nativeFrameDirect(p,144,256,0,0f,false,invalid) < 0);
        }
        check(RustTitleBridge.nativeFrameDirect(new float[64],144,256,0,0f,false,direct) < 0);
        check(RustTitleBridge.nativeFrameDirect(p,256,256,0,0f,false,direct) < 0);
        System.out.println("Wolf title and welcome layout, hit testing, cadence and native raster OK");
    }

    private static void blackWolfDzek() {
        long wolf = nativeCreateV2(true), standard = nativeCreateV2(true);
        check(wolf != 0 && standard != 0);
        try {
            check(nativeSetBlackWolfDzek(wolf, true));
            int tail = nativeAk47TriangleCount() * 3 * GPU_VERTEX_STRIDE;
            float[] avatar = new float[tail + GPU_VIEWMODEL_METADATA_FLOATS];
            float[] normal = avatar.clone();
            float[] state = new float[STATE_FLOATS], otherState = new float[STATE_FLOATS];
            float[] profile = new FpsRenderStats().buffer, modifiers = new float[0];
            for (int slot = 0; slot <= KATANA; slot++) {
                check(nativeStepV2(wolf, 0f, 0f, 0f, 0f, 0f, 0f,
                        false, false, false, false, slot != 0, 0, 5, 1f,
                        modifiers, state, avatar, profile) >= 0);
                check(nativeStepV2(standard, 0f, 0f, 0f, 0f, 0f, 0f,
                        false, false, false, false, slot != 0, 0, 5, 1f,
                        modifiers, otherState, normal, profile) >= 0);
                check(state[ACTIVE_WEAPON] == slot && otherState[ACTIVE_WEAPON] == slot);
                int vertices = 0;
                for (int i = 6; i < tail; i += GPU_VERTEX_STRIDE) {
                    if (avatar[i] <= -1f) vertices++;
                    check(normal[i] >= 0f);
                }
                check(vertices == 880 * 3);
            }
            float[] spectator = new float[23];
            check(!nativeDzekInspect(standard, 0, 0f, 0f, spectator));
            check(nativeDzekBody(standard) == null);
            check(nativeDzekInspect(wolf, 0, 0f, 0f, spectator));
            float[] first = spectator.clone();
            float[] body = nativeDzekBody(wolf);
            check(body != null && body.length == 7318 * 3 * GPU_VERTEX_STRIDE);
            for (int i = 0; i < body.length; i += GPU_VERTEX_STRIDE) {
                check(Float.isFinite(body[i]) && body[i+6] >= -2f && body[i+6] <= -1f);
            }
            check(nativeDzekInspect(wolf, 1, .25f, .12f, spectator));
            check(!Arrays.equals(first, spectator));
            check(Arrays.equals(Arrays.copyOfRange(first, 5, 21), Arrays.copyOfRange(spectator, 5, 21)));
            check(nativeDzekInspect(wolf, 3, 0f, 0f, spectator));
            check(spectator[21] == 1f);
            check(!nativeDzekInspect(wolf, 1, Float.NaN, 0f, spectator));
            check(!nativeDzekFly(wolf, .04f, 1f, 1f, 1f, 0f, 0f, spectator));
            check(nativeDzekInspect(wolf, 3, 0f, 0f, spectator)); // back to the level
            check(nativeDzekInspect(wolf, 4, 0f, 0f, spectator));
            float[] flyStart = spectator.clone();
            check(flyStart[22] == 1f);
            check(!nativeDzekFly(standard, .04f, 1f, 1f, 1f, .1f, .1f, spectator));
            check(!nativeDzekFly(wolf, .04f, 1f, Float.NaN, 1f, .1f, .1f, spectator));
            check(Arrays.equals(spectator, flyStart));
            check(nativeDzekFly(wolf, .04f, 1f, 1f, 1f, .1f, .1f, spectator));
            check(spectator[2] > flyStart[2] && spectator[3] != flyStart[3]
                    && spectator[4] != flyStart[4]);
            check(!Arrays.equals(Arrays.copyOf(flyStart, 2), Arrays.copyOf(spectator, 2)));
            check(Arrays.equals(Arrays.copyOfRange(first, 5, 21), Arrays.copyOfRange(spectator, 5, 21)));
            check(nativeDzekFly(wolf, .04f, 0f, 0f, 0f, 0f, 0f, new float[22]));
            check(nativeDzekInspect(wolf, 5, 0f, 0f, spectator) && spectator[22] == 1f);
            // A stray step with movement/fire/switch input cannot mutate gameplay.
            float[] before = state.clone();
            check(nativeStepV2(wolf, .08f, 1f, 1f, .5f, .4f, 0f,
                    true, true, true, true, true, 1, 5, 1f,
                    modifiers, state, avatar, profile) >= 0);
            check(state[PLAYER_X] == before[PLAYER_X] && state[PLAYER_Y] == before[PLAYER_Y]);
            check(state[PLAYER_YAW] == before[PLAYER_YAW] && state[ACTIVE_WEAPON] == before[ACTIVE_WEAPON]);
            check(nativeDzekInspect(wolf, -1, 0f, 0f, spectator));
            check(nativeDzekBody(wolf) == null);
            check(!nativeDzekInspect(wolf, 1, 0f, 0f, spectator));
            check(!nativeDzekFly(wolf, .04f, 1f, 0f, 0f, 0f, 0f, spectator));
            System.out.println("Full Dzek avatar, orbit and isolated paused free flight JNI OK");
            // Explicit opt-out invalidates the cache, even with the same weapon.
            check(nativeSetBlackWolfDzek(wolf, false));
            check(nativeStepV2(wolf, 0f, 0f, 0f, 0f, 0f, 0f,
                    false, false, false, false, false, 0, 5, 1f,
                    modifiers, state, avatar, profile) >= 0);
            for (int i = 6; i < tail; i += GPU_VERTEX_STRIDE) check(avatar[i] >= 0f);
            System.out.println("black_Wolf_Dzek class isolation, all seven GPU slots and JNI cache OK");
        } finally {
            nativeDestroy(wolf);
            nativeDestroy(standard);
        }
    }

    public static void main(String[] args) {
        System.load(args[0]);
        titleTerminal();
        blackWolfDzek();
        campaignLoadoutRoundTrip();
        wolfTwinFangs();
        klykiVisualTrail();
        realtimeStatusTail();
        clawAndWolfHud();
        campaignRide(1,false,60);
        for (int hz : new int[]{30,60,120}) {
            campaignRide(1,true,hz);
            campaignRide(2,true,hz);
        }
        campaignBookshelf();
        for (int depth : new int[]{6,11,16}) campaignRegionProps(depth);
        fractureRoundTrip();
        fractureAcrossDungeonDepths();
        town(19, true, new int[0], "", 20);
        town(155, false, new int[0], "", 20);
        town(155, true, new int[0], "", 20);
        town(181, true, new int[0], "", 20);
        int[] full = new int[21 * 8];
        String[] names = new String[21];
        for (int i = 0; i < 21; i++) {
            int off = i * 8;
            full[off] = i + 1;
            full[off + 1] = i + 1;
            full[off + 2] = i + 1;
            full[off + 3] = i + 1;
            names[i] = "Item " + (i + 1);
        }
        // Identical class and similarity keys do not prove the campaign items
        // are interchangeable (e.g. each can carry different custom state).
        full[4] = 1;
        full[8 + 1] = full[1];
        full[8 + 2] = full[2];
        full[8 + 4] = 1;
        town(19, true, full, String.join("\n", names), 21); // old, unprefixed layout
        int[] withCapacity = new int[full.length + 1];
        withCapacity[0] = 20; // even an overfull existing save must load intact
        System.arraycopy(full, 0, withCapacity, 1, full.length);
        town(19, true, withCapacity, String.join("\n", names), 20);
        long session = nativeCreateV2(true);
        check(session != 0);
        try {
            world(session);
            profile(session);
            jackTheRipper(session);
            System.out.println("Wolf JNI training arena, atlas refresh and render metrics OK");
        } finally {
            nativeDestroy(session);
        }
    }
}
