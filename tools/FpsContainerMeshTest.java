// SPDX-License-Identifier: GPL-3.0-or-later
package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;
import java.lang.reflect.*;

public final class FpsContainerMeshTest {
    static void check(boolean c, String s) { if (!c) throw new AssertionError(s); }
    static int stride = RustFpsBridge.GPU_VERTEX_STRIDE;
    static void heap(float[] state, int i, int kind, float floor, boolean hidden) {
        int base = RustFpsBridge.ITEM_DATA_START + i * RustFpsBridge.ITEM_DATA_STRIDE;
        int render = RustFpsBridge.ITEM_RENDER_DATA_START + i * RustFpsBridge.ITEM_RENDER_DATA_STRIDE;
        state[base] = i * 2f; state[base + 1] = 3f; state[base + 2] = kind;
        state[render] = floor; state[render + 1] = hidden ? -1 : 0;
    }
    public static void main(String[] args) throws Exception {
        Class<?> renderer = FpsGpuRenderer.class;
        Class<?> bc = Class.forName(renderer.getName() + "$FloatBuilder");
        Constructor<?> ctor = bc.getDeclaredConstructor(int.class); ctor.setAccessible(true);
        Object builder = ctor.newInstance(1024);
        Field size = bc.getDeclaredField("size"), data = bc.getDeclaredField("data");
        size.setAccessible(true); data.setAccessible(true);
        Method collect = renderer.getDeclaredMethod("collectContainerProps", float[].class, float[].class);
        Method build = renderer.getDeclaredMethod("buildContainerMesh", float[].class, int.class, bc);
        Method kind = renderer.getDeclaredMethod("isContainerKind", int.class);
        collect.setAccessible(true); build.setAccessible(true); kind.setAccessible(true);
        int max = RustFpsBridge.MAX_ITEMS;
        float[] state = new float[RustFpsBridge.ITEM_RENDER_DATA_START + max * RustFpsBridge.ITEM_RENDER_DATA_STRIDE];
        float[] props = new float[max * 4];
        state[RustFpsBridge.ITEM_COUNT] = 8;
        for (int i = 0; i < 8; i++) {
            heap(state, i, i, 0.5f, i == 4);
            check((Boolean)kind.invoke(null, i) == (i >= 2 && i <= 5), "wrong sprite partition");
        }
        int count = (Integer)collect.invoke(null, state, props);
        check(count == 12 && props[2] == 2 && props[6] == 3 && props[10] == 5,
                "ordinary loot/remains or hidden container leaked into opaque mesh");
        build.invoke(null, props, count, builder);
        check(size.getInt(builder) / stride == 288, "opaque vertex count");
        float[] v = (float[])data.get(builder);
        float cx = props[0], cy = props[1], cz = props[3] + .231f;
        for (int i = 0; i < 36 * stride; i += 3 * stride) {
            float x = (v[i] + v[i + stride] + v[i + stride*2]) / 3f;
            float y = (v[i+1] + v[i+stride+1] + v[i+stride*2+1]) / 3f;
            float z = (v[i+2] + v[i+stride+2] + v[i+stride*2+2]) / 3f;
            float dot = (x-cx)*v[i+3] + (y-cy)*v[i+4] + (z-cz)*v[i+5];
            check(dot > 0f, "inward-facing chest triangle " + i);
        }
        state[RustFpsBridge.ITEM_COUNT] = 1;
        heap(state, 0, 4, 1.75f, false);
        count = (Integer)collect.invoke(null, state, props);
        build.invoke(null, props, count, builder);
        check(size.getInt(builder) / stride == 84, "crystal geometry missing");
        v = (float[])data.get(builder);
        float minz = Float.POSITIVE_INFINITY, maxz = Float.NEGATIVE_INFINITY;
        for (int i = 0; i < size.getInt(builder); i += stride) {
            minz = Math.min(minz, v[i+2]); maxz = Math.max(maxz, v[i+2]);
            check(v[i+11] == 1f, "container alpha");
        }
        check(Math.abs(minz - 1.762f) < .001f && maxz > 2.2f, "not attached to raised floor");
        heap(state, 0, 0, 1.75f, false);
        count = (Integer)collect.invoke(null, state, props);
        build.invoke(null, props, count, builder);
        check(count == 0 && size.getInt(builder) == 0, "opened container left stale vertices");
        state[RustFpsBridge.ITEM_COUNT] = max;
        for (int i = 0; i < max; i++) heap(state, i, 2, 0f, false);
        count = (Integer)collect.invoke(null, state, props);
        build.invoke(null, props, count, builder);
        check(size.getInt(builder) / stride == max * 108, "max container vertex budget");
        System.out.println("PASS: container partition, culling normals, raised floor, opening and max budget");
    }
}
