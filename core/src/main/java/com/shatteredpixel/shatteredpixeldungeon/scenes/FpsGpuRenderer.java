package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.badlogic.gdx.Gdx;
import com.badlogic.gdx.graphics.GL20;
import com.badlogic.gdx.graphics.GL30;
import com.badlogic.gdx.graphics.Mesh;
import com.badlogic.gdx.graphics.PerspectiveCamera;
import com.badlogic.gdx.graphics.Pixmap;
import com.badlogic.gdx.graphics.Texture;
import com.badlogic.gdx.graphics.TextureData;
import com.badlogic.gdx.graphics.VertexAttribute;
import com.badlogic.gdx.graphics.VertexAttributes;
import com.badlogic.gdx.graphics.glutils.FrameBuffer;
import com.badlogic.gdx.graphics.glutils.PixmapTextureData;
import com.badlogic.gdx.graphics.glutils.ShaderProgram;
import com.badlogic.gdx.math.Matrix4;
import com.badlogic.gdx.math.Vector3;
import com.badlogic.gdx.math.collision.BoundingBox;
import com.shatteredpixel.shatteredpixeldungeon.Assets;
import com.shatteredpixel.shatteredpixeldungeon.SPDSettings;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.npcs.NPC;
import com.shatteredpixel.shatteredpixeldungeon.actors.mobs.npcs.TownResident;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsEnemySpriteCatalog;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.shatteredpixel.shatteredpixeldungeon.sprites.ItemSpriteSheet;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;
import com.shatteredpixel.shatteredpixeldungeon.utils.FpsRenderStats;

import java.nio.FloatBuffer;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.Map;

/**
 * Android GLES 3.0 hardware renderer for the Rust-owned FPS scene.
 *
 * LibGDX owns the EGL context and Android Surface lifecycle. This renderer
 * intentionally reuses that current context rather than creating a competing
 * ANativeWindow/EGL context from Rust. Rust supplies immutable world triangles
 * and animated model-space AK/paw triangles; GLES performs perspective,
 * depth testing, back-face culling, lighting and low-resolution post-process.
 */
public final class FpsGpuRenderer implements AutoCloseable {

    private int worldWidth = SPDSettings.wolfWorldWidth();
    private final float film = SPDSettings.wolfFilm() / 100f;
    private final Texture.TextureFilter sampling = SPDSettings.wolfSmooth()
            ? Texture.TextureFilter.Linear : Texture.TextureFilter.Nearest;
    private static final int STRIDE = RustFpsBridge.GPU_VERTEX_STRIDE;
    private static final int MAX_ENEMY_VERTICES = 16_384;
    // 64 visible heaps can each need up to four 3D backpack prop boxes.
    private static final int MAX_ITEM_VERTICES = 16_384;
    private static final int BEAM_SLICES = 12;
    private static final int BEAM_SEGMENTS = 24;
    private static final int BEAM_RADIAL_BANDS = 3;
    private static final int BEAM_VERTEX_STRIDE = 7;
    private static final int MAX_BEAM_VERTICES = BEAM_SLICES * BEAM_RADIAL_BANDS
            * BEAM_SEGMENTS * 6;
    private static final float[] BEAM_RADII = {0.0f, 0.44f, 0.82f, 1.0f};
    private static final float[] BEAM_ALPHA = {1.0f, 0.76f, 0.30f, 0.0f};

    // Both owner rigs share the unlit atlas shader and inverted outline.
    // The other viewmodels retain the original two-sided, lit foreground pass.
    private static final String JACK_VERTEX = String.join("\n",
            "#version 300 es",
            "precision highp float;",
            "in vec3 a_position;",
            "in vec3 a_normal;",
            "in vec2 a_texCoord0;",
            "in vec4 a_color;",
            "uniform mat4 u_projViewTrans;",
            "uniform mat4 u_model;",
            "uniform mat4 u_joints[10];",
            "out vec2 v_uv;",
            "out vec3 v_tint;",
            "out vec3 v_rigPos;",
            "void main() {",
            "  vec4 local = u_joints[int(a_normal.x)] * vec4(a_position, 1.0);",
            "  if (a_normal.z > 0.0) {",
            "    vec4 other = u_joints[int(a_normal.y)] * vec4(a_position, 1.0);",
            "    local = mix(local, other, a_normal.z);",
            "  }",
            "  vec4 rig = u_model * local;",
            "  gl_Position = u_projViewTrans * rig;",
            "  v_rigPos = rig.xyz;",
            "  v_uv = a_texCoord0;",
            "  v_tint = a_color.rgb;",
            "}");

    private static final String JACK_FRAGMENT = String.join("\n",
            "#version 300 es",
            "precision highp float;",
            "uniform sampler2D u_atlas;",
            "uniform sampler2D u_black_Wolf_Dzek;",
            "uniform bool u_dzekAtlasReady;",
            "in vec2 v_uv;",
            "in vec3 v_tint;",
            "in vec3 v_rigPos;",
            "uniform bool u_moonRig;",
            "uniform vec3 u_eye;",
            "uniform float u_charge;",
            "uniform bool u_freedDzek;",
            "uniform float u_departure;",
            "uniform float u_blindness;",
            "out vec4 fragColor;",
            "void main() {",
            "  vec3 texel = v_uv.x < -2.5 ? vec3(1.0) : v_uv.x <= -1.0 ? (u_dzekAtlasReady ? texture(u_black_Wolf_Dzek, vec2(-v_uv.x - 1.0, v_uv.y)).rgb : vec3(0.14, 0.14, 0.16))",
            "                               : texture(u_atlas, v_uv).rgb;",
            "  vec3 color = texel * v_tint;",
            "  if (!u_moonRig && v_uv.x < -2.5) {",
            "    vec3 n = cross(dFdx(v_rigPos), dFdy(v_rigPos));",
            "    n *= inversesqrt(max(dot(n,n),1e-20));",
            "    color *= 0.64 + 0.39 * abs(dot(n,vec3(0.34,0.81,0.47)));",
            "  }",
            "  if (u_moonRig) {",
            // The normal channel carries joint indices. Recover the low-poly face
            // normal after skinning so the moon catches each moving facet.
            "    vec3 n = cross(dFdx(v_rigPos), dFdy(v_rigPos));",
            "    n *= inversesqrt(max(dot(n,n),1e-20));",
            "    vec3 toEye = u_eye - v_rigPos;",
            "    float dist = max(length(toEye),0.001);",
            "    float rim = 1.0 - clamp(abs(dot(n,toEye / dist)),0.0,1.0);",
            "    float key = max(0.0,dot(n,normalize(vec3(0.52,1.0,0.31))));",
            "    color *= vec3(0.82,0.82,0.94) + key * vec3(0.86,0.33,0.29);",
            "    color += rim * rim * vec3(0.23,0.046,0.048);",
            "    color += u_charge * vec3(0.68,0.048,0.008) * (v_uv.x <= -1.0 ? 0.27*rim : 1.0);",
            "    color = mix(color,vec3(0.100,0.074,0.083),(1.0-exp(-dist*0.018))*0.68);",
            "    if (u_freedDzek) color = texel * v_tint * (0.87 + 0.53 * key) + rim * rim * vec3(0.13,0.12,0.09);",
            "    if (abs(u_departure) > 0.78) {",
            "      float depart = smoothstep(0.78,0.99,abs(u_departure));",
            "      float fragment = fract(sin(dot(floor(v_rigPos*43.0),vec3(12.9898,78.233,37.719))) * 43758.5453);",
            "      if (fragment < depart) discard;",
            "      color = mix(color,u_departure > 0.0 ? vec3(1.0,0.83,0.49) : vec3(0.48,0.065,0.035),depart * 0.86);",
            "    }",
            "    color *= exp(-dist*u_blindness);",
            "  }",
            "  fragColor = vec4(color, 1.0);",
            "}");

    private static final String WORLD_VERTEX = String.join("\n",
            "#version 300 es",
            "precision highp float;",
            "in vec3 a_position;",
            "in vec3 a_normal;",
            "in vec2 a_texCoord0;",
            "in vec4 a_color;",
            "uniform mat4 u_projViewTrans;",
            "uniform mat4 u_view;",
            "uniform mat4 u_model;",
            "uniform float u_fieldBody;",
            "uniform highp int u_groceryMask;",
            "uniform float u_liftHeight;",
            "uniform float u_gateClosed;",
            "uniform vec2 u_dungeonScale;",
            "uniform float u_townTime;",
            "uniform vec3 u_cameraPos;",
            "out vec3 v_worldPos;",
            "out vec3 v_normal;",
            "out vec2 v_uv;",
            "out vec4 v_color;",
            "out float v_viewDepth;",
            "void main() {",
            "  vec4 world = u_model * vec4(a_position, 1.0);",
            "  if (u_fieldBody > 0.5) {",
            "    vec3 p = a_position;",
            "    p.z += 0.011*sin(2.2*u_townTime)*clamp((p.z-0.9)/0.5,0.0,1.0);",
            "    p.x += a_texCoord0.x*0.08*sin(2.6*u_townTime+a_texCoord0.x);",
            "    world = u_model * vec4(p, 1.0);",
            "  }",
            "  if (u_dungeonScale.x > 0.0 && abs(a_color.a - 0.77) < 0.002) {",
            "    float w = a_texCoord0.x;",
            "    float t = u_townTime + a_texCoord0.y;",
            "    world.x += w * 0.045 * sin(t * 9.0);",
            "    world.y += w * 0.032 * sin(t * 12.0 + 1.0);",
            "    world.z += w * 0.055 * sin(t * 8.1);",
            "  }",
            "  bool rail = abs(a_color.a - 0.80) < 0.001;",
            "  bool gate = abs(a_color.a - 0.81) < 0.001;",
            "  if (gate) world.y = 74.0 + sign(world.y - 74.0) * mix(0.90, abs(world.y - 74.0), u_gateClosed);",
            "  if (gate || rail || abs(a_color.a - 0.79) < 0.001) world.z += u_liftHeight;",
            "  v_worldPos = world.xyz;",
            "  v_normal = normalize(transpose(inverse(mat3(u_model))) * a_normal);",
            "  v_uv = a_texCoord0;",
            "  v_color = a_color;",
            "  v_viewDepth = length((u_view * world).xyz);",
            "  gl_Position = u_projViewTrans * world;",
            "  if ((rail && u_liftHeight <= 0.0) || (gate && u_gateClosed <= 0.0)) gl_Position = vec4(2.0,2.0,2.0,1.0);",
            // Only Rust-authored shelf boxes use a material ID above one.
            // Clip every vertex of a hidden box before rasterization and depth writes.
            "  if (a_color.a >= 2.0 && a_color.a < 18.0) {",
            "    int code = int(a_color.a) - 2;",
            "    int damage = (u_groceryMask >> (2 * (code & 7))) & 3;",
            "    v_color.a = 1.0;",
            "    if (damage >= 2 || (damage == 1 && code >= 8)) {",
            "      gl_Position = vec4(2.0, 2.0, 2.0, 1.0);",
            "    } else if (damage == 1) {",
            "      v_color.rgb *= vec3(0.76, 0.52, 0.36);",
            "    }",
            "  }",
            "}");

    // One bilinear sample regardless of how many fixtures are in the town.
    private static final String SCENE_LIGHT = String.join("\n",
            "uniform sampler2D u_townLight;",
            "uniform vec2 u_townScale;",
            "uniform float u_dzekDawn;",
            "uniform vec2 u_dungeonScale;",
            "uniform float u_townTime;",
            "uniform float u_flashlightRange;",
            "float beamFade(float axialDistance) {",
            "  float edge = max(0.30, 0.55 * u_flashlightRange);",
            "  return 1.0 - smoothstep(0.10, edge, axialDistance - u_flashlightRange);",
            "}",
            "vec3 townLight(vec3 p) {",
            "  vec3 f = texture(u_townLight, p.xy * u_townScale).rgb;",
            "  float dz = p.z - f.b * 8.0;",
            "  float t = u_townTime + dot(floor(p.xy / 8.0), vec2(2.7, 0.4));",
            "  float flame = 1.0 + 0.074 * sin(t * 7.1) + 0.044 * sin(t * 13.3);",
            "  float h = p.z - 0.55;",
            "  return vec3(1.25, 0.80, 0.40) * f.r / (1.0 + 0.19 * dz * dz)",
            "       + vec3(1.65, 0.63, 0.14) * f.g * flame / (1.0 + 0.25 * h * h);",
            "}",
            "float torchFlicker(vec2 p) {",
            "  float t = u_townTime + dot(p, vec2(0.71, 0.43));",
            "  return 1.0 + 0.065 * sin(t * 8.1) + 0.035 * sin(t * 15.3);",
            "}",
            "vec3 dungeonLight(vec3 p) {",
            "  vec3 f = texture(u_townLight, p.xy * u_dungeonScale).rgb;",
            "  float dz = p.z - (f.b / max(f.r, 0.004)) * 8.0;",
            "  return vec3(1.30, 0.72, 0.30) * f.r * torchFlicker(p.xy) / (1.0 + 0.36 * dz * dz);",
            "}");

    private static final String WORLD_FRAGMENT = String.join("\n",
            "#version 300 es",
            "precision highp float;",
            "in vec3 v_worldPos;",
            "in vec3 v_normal;",
            "in vec2 v_uv;",
            "in vec4 v_color;",
            "in float v_viewDepth;",
            "uniform mat4 u_view;",
            "uniform vec3 u_cameraPos;",
            "uniform vec3 u_sunDirection;",
            "uniform vec3 u_fogColor;",
            "uniform float u_fogDensity;",
            "uniform vec3 u_flashPos;",
            "uniform vec3 u_flashColor;",
            "uniform float u_flashRadius;",
            "uniform float u_flashIntensity;",
            "uniform vec3 u_flashlightPos;",
            "uniform vec3 u_flashlightDirection;",
            "uniform vec3 u_flashlightColor;",
            "uniform float u_flashlightIntensity;",
            "uniform float u_redMoon;",
            "uniform vec4 u_moonShadow;", // Ground anchor, attack glow and visibility.
            "uniform vec2 u_moonStairs;", // Campaign only, unlocked.

            "uniform float u_viewmodelPass;",
            "uniform sampler2D u_tileAtlas;",
            "uniform sampler2D u_black_Wolf_Dzek;",
            "uniform bool u_dzekAtlasReady;",
            "uniform sampler2D u_waterTexture;",
            "uniform vec2 u_waterUvScale;",
            "uniform float u_waterOffset;",
            "uniform float u_useTileAtlas;",
            "uniform sampler2D u_surfaceAtlas;",
            "uniform sampler2D u_gallery;",
            SCENE_LIGHT,
            "out vec4 fragColor;",
            "float moonHash(vec2 p) {",
            "  vec3 q = fract(vec3(p.xyx) * 0.1031);",
            "  q += dot(q, q.yzx + 33.33);",
            "  return fract((q.x+q.y)*q.z);",
            "}",
            "float moonNoise(vec2 p) {",
            "  vec2 i = floor(p), f = fract(p);",
            "  f = f*f*(3.0-2.0*f);",
            "  return mix(mix(moonHash(i),moonHash(i+vec2(1,0)),f.x),",
            "             mix(moonHash(i+vec2(0,1)),moonHash(i+vec2(1,1)),f.x), f.y);",
            "}",
            "void main() {",
            "  vec3 normal = normalize(v_normal);",
            // The WF516 reflex plane writes depth only on luminous pixels.
            // Angular projection keeps the mark on the aim ray under roll,
            // recoil and camera lag. The real hood clips it off-axis.
            "  if (u_viewmodelPass > 0.5 && abs(v_uv.x-20.0) < 0.001) {",
            "    vec3 d = mat3(u_view) * (v_worldPos - u_cameraPos);",
            "    float radius = length(d.xy) / max(0.001,-d.z);",
            "    float aa = max(fwidth(radius),0.0005);",
            "    float ring = abs(radius-0.020);",
            "    if (radius > max(0.005,aa*0.96) && ring > max(0.0017,aa*0.54)) discard;",
            "    float core = 1.0-smoothstep(0.001,0.004+aa,radius);",
            "    fragColor = vec4(1.0,0.035+0.32*core,0.025,1.0);",
            "    return;",
            "  }",
            "  if (u_viewmodelPass > 1.5) {",
            "    vec3 view = normalize(u_cameraPos - v_worldPos);",
            "    vec3 n = faceforward(normal, -view, normal);",
            "    float rim = 1.0 - clamp(dot(view,n),0.0,1.0);",
            "    vec3 key = normalize(view + vec3(0.0,0.0,1.05) + cross(view,vec3(0.0,0.0,0.66)));",
            "    vec3 lit = v_color.rgb * (0.58+0.58*max(0.0,dot(key,n)));",
            "    lit += rim*rim*rim*vec3(0.16,0.09,0.1);",
            "    fragColor = vec4(mix(lit,v_color.rgb,v_uv.y),1.0);",
            "    return;",
            "  }",
            "  vec3 sunDir = normalize(u_sunDirection);",
            "  float diffuse = max(dot(normal, sunDir), 0.0);",
            "  bool dungeon = u_dungeonScale.x > 0.0 && u_viewmodelPass < 0.5;",
            "  float ambient = u_viewmodelPass > 0.5 ? 0.62 : (dungeon ? 0.13 : 0.38);",
            "  float diffuseGain = u_viewmodelPass > 0.5 ? 0.35 : (dungeon ? 0.19 : 0.70);",
            "  float hardLight = ambient + diffuse * diffuseGain;",
            "  float stoneGrain = 0.965 + 0.035 * fract(sin(dot(floor(v_uv * 8.0), vec2(12.9898, 78.233))) * 43758.5453);",
            "  vec3 albedo = v_color.rgb;",
            // WF516 rest-space finish. Break up long flat faces with abrasion
            // and glancing edge light, without a separate texture upload.
            "  if (u_viewmodelPass > 0.5 && v_uv.x > 7.0 && v_uv.x < 14.0) {",
            "    vec2 p = v_uv * 382.0;",
            "    float grain = moonHash(floor(p));",
            "    float cut = moonHash(floor(vec2(p.x*0.085, p.y+p.x*0.25)));",
            "    float scuff = smoothstep(0.93,1.0,cut) * smoothstep(0.35,1.0,grain);",
            "    float edge = 1.0 - abs(dot(normal,normalize(v_worldPos-u_cameraPos)));",
            "    if (albedo.r > albedo.g*2.0) {",
            "      fragColor = vec4(albedo * (3.25 + 0.45*grain),1.0);",
            "      return;",
            "    }",
            "    albedo *= 0.78 + 0.32*grain;",
            "    albedo += vec3(0.095,0.089,0.084)*scuff + vec3(0.022)*edge*edge;",
            "  }",
            "  if (u_viewmodelPass > 0.5 && v_uv.x <= -1.0) {",
            "    albedo *= u_dzekAtlasReady ? texture(u_black_Wolf_Dzek, vec2(-v_uv.x - 1.0, v_uv.y)).rgb : vec3(0.14, 0.14, 0.16);",
            "  }",
            // Scroll material tags are confined to the foreground pass. The
            // original item atlas supplies ink, not the silhouette of the 3D paper.
            "  if (u_viewmodelPass > 0.5 && v_color.a >= 0.849 && v_color.a <= 0.951) {",
            "    vec4 paper = texture(u_tileAtlas, v_uv);",
            // Transparent sprite padding becomes parchment, not a fake cutout.
            // Only Rust's destroyed mesh cells are allowed to make holes.
            "    bool burning = v_color.a > 0.900;",
            "    float heat = clamp((v_color.a - (burning ? 0.901 : 0.85)) / 0.049, 0.0, 1.0);",
            // The shared curved paper normals create a soft rolled-edge shade;
            // emissive ink remains independent of the viewmodel lighting.
            "    vec3 viewDir = normalize(u_cameraPos - v_worldPos + vec3(0.0001));",
            "    float paperShade = 0.68 + 0.32 * abs(dot(normal, viewDir));",
            "    vec2 texel = floor(v_uv * vec2(256.0, 512.0));",
            "    float fiber = fract(sin(dot(texel, vec2(12.9898, 78.233))) * 43758.5453);",
            "    vec3 blank = vec3(0.77, 0.61, 0.36) * (0.94 + 0.12 * fiber);",
            "    vec3 parchment = mix(blank, paper.rgb, paper.a) * paperShade;",
            "    vec3 ink = mix(v_color.rgb, vec3(1.0, 0.91, 0.66), heat * heat * 0.33);",
            "    if (burning) {",
            "      parchment *= mix(1.0, 0.21, smoothstep(0.0, 0.65, heat));",
            "      ink = mix(vec3(0.92, 0.22, 0.035), v_color.rgb, 0.38);",
            "    }",
            "    float emission = burning ? heat * heat : heat;",
            "    fragColor = vec4(mix(parchment, ink, emission), 1.0);",
            "    return;",
            "  }",
            "  if (u_viewmodelPass > 0.5 && abs(v_color.a - 0.97) < 0.002) {",
            "    fragColor = vec4(v_color.rgb, 1.0);",
            "    return;",
            "  }",
            // Fracture material tags are opaque. Continuous panel UVs keep
            // the grain aligned across cells, including detached shards.
            "  bool fractureFace = abs(v_color.a - 0.83) < 0.002;",
            "  bool fractureEdge = abs(v_color.a - 0.84) < 0.002;",
            "  if (fractureFace || fractureEdge) {",
            "    float warp = 0.003 * sin(v_uv.y * 27.0) + 0.002 * sin(v_uv.y * 73.0);",
            "    float grain = sin((v_uv.x + warp) * 390.0);",
            "    float fine = sin((v_uv.x - warp) * 913.0);",
            "    float plank = smoothstep(0.02, 0.08, abs(fract(v_uv.x * 6.0) - 0.5));",
            "    albedo *= (0.91 + 0.09 * grain + 0.035 * fine) * mix(0.64, 1.0, plank);",
            "    if (fractureFace) {",
            "      float insetX = step(0.12, v_uv.x) * step(v_uv.x, 0.88);",
            "      float insetZ = max(step(0.13, v_uv.y) * step(v_uv.y, 0.43),",
            "                         step(0.58, v_uv.y) * step(v_uv.y, 0.88));",
            "      albedo *= mix(1.0, 0.64, insetX * insetZ);",
            "    }",
            "    stoneGrain = 1.0;",
            "  }",
            "  bool town = u_townScale.x > 0.0 && u_viewmodelPass < 0.5;",
            "  bool surface = town && u_useTileAtlas > 0.5;",
            // Opaque materials emitted only by the Rust Red Moon mesh.
            "  if (u_redMoon > 0.5 && abs(v_color.a - 0.66) < 0.002) {",
            "    vec3 d = normalize(v_worldPos - u_cameraPos);",
            "    vec3 moon = normalize(vec3(0.52,1.0,0.31));",
            "    float a = clamp(dot(d,moon),-1.0,1.0);",
            "    float halo = exp((a-1.0)*21.0);",
            "    float h = smoothstep(0.0,0.72,max(d.z,0.0));",
            "    vec2 wind = vec2(d.x*11.0+d.y*5.0,d.z*17.0+d.y*3.0);",
            "    float cloud = moonNoise(wind)*0.74+moonNoise(wind*2.3+4.0)*0.26;",
            "    float deck = smoothstep(0.17,0.58,d.z)*smoothstep(0.40,0.64,cloud);",
            "    vec3 sky = mix(vec3(0.146,0.085,0.095),vec3(0.065,0.046,0.057),h);",
            "    sky += halo*vec3(0.150,0.013,0.024);",
            "    sky = mix(sky,sky*vec3(0.55,0.60,0.62),deck);",
            "    float edge = max(fwidth(a),0.000035);",
            "    float disk = smoothstep(0.9915-edge,0.9915+edge,a);",
            "    float mare = 0.95+0.075*moonNoise(d.xz*51.0);",
            "    fragColor=vec4(mix(sky,vec3(0.47,0.094,0.123)*mare,disk),1.0);",
            "    return;",
            "  }",
            "  if (u_redMoon > 0.5 && abs(v_color.a - 0.67) < 0.002) {",
            "    vec2 p = v_worldPos.xy;",
            "    vec2 soil = p*vec2(3.1,4.6);",
            "    float shale = moonNoise(soil);",
            "    float fine = mix(moonNoise(soil*2.3+8.0),0.5,smoothstep(0.09,0.56,length(fwidth(p))));",
            "    float ashBed = moonNoise(p*0.47+12.0);",
            "    vec3 color = v_color.rgb*(0.29+0.32*shale+0.22*fine+0.16*ashBed);",
            "    vec2 foot = (p-u_moonShadow.xy)*vec2(1.08,1.45);",
            "    float r2 = dot(foot,foot);",
            "    color *= 1.0 - u_moonShadow.w * 0.78 * (1.0-smoothstep(0.03,0.76,r2));",
            "    color += vec3(0.24,0.016,0.004)*u_moonShadow.z*(1.0-smoothstep(0.1,3.0,r2));",
            // Etched stair glyphs share the ash material, preserving the one-draw court.
            "    if (u_moonStairs.x > 0.5) {",
            "      bool down = p.y > 19.0;",
            "      vec2 q = p - vec2(15.5,down ? 27.5 : 10.5);",
            "      float edge = max(abs(q.x),abs(q.y));",
            "      if (edge < 0.5) {",
            "        bool locked = u_moonStairs.y < 0.5;",
            "        vec3 ink = locked ? vec3(0.48,0.032,0.017) : (down ? vec3(0.96,0.62,0.22) : vec3(0.33,0.61,0.70));",
            "        float arrow = abs((down ? -q.y : q.y) + abs(q.x) - 0.12);",
            "        float glyph = locked ? abs(abs(q.x)-abs(q.y)) : arrow;",
            "        float signMask = (1.0-smoothstep(0.035,0.065,glyph))*step(edge,0.265);",
            "        float border = 1.0-smoothstep(0.015,0.042,abs(edge-0.44));",
            "        color = mix(color*0.42,ink,max(signMask,border));",
            "      }",
            "    }",
            "    float mist = (1.0-exp(-max(0.0,v_viewDepth)*0.018))*0.68;",
            "    fragColor=vec4(mix(color,vec3(0.100,0.074,0.083),mist),1.0);",
            "    return;",
            "  }",
            "  if (u_redMoon > 0.5 && abs(v_color.a - 0.68) < 0.002) {",
            "    float chips = 0.88 + 0.12 * sin(dot(floor(v_worldPos*7.0),vec3(0.8,1.1,2.3)));",
            "    float mist = (1.0-exp(-max(0.0,v_viewDepth)*0.009)) * 0.45;",
            "    fragColor = vec4(mix(v_color.rgb * chips, vec3(0.115,0.053,0.064), mist), 1.0);",
            "    return;",
            "  }",
            "  if (surface && abs(v_color.a - 0.69) < 0.002) {",
            "    float range = length(v_worldPos-u_cameraPos);",
            "    float haze = 1.0-exp(-range*0.010);",
            "    vec3 sun = normalize(u_sunDirection);",
            "    float light = max(dot(normal,sun),0.0);",
            "    vec3 land = albedo * (vec3(0.63,0.72,0.82) + vec3(0.70,0.44,0.21)*light);",
            "    vec3 air = mix(vec3(0.32,0.25,0.28),vec3(0.45,0.37,0.32),u_dzekDawn);",
            "    fragColor = vec4(mix(land,air,haze)*exp(-max(u_fogDensity-0.1,0.0)*range),1.0);",
            "    return;",
            "  }",
            "  if (surface && abs(v_color.a - 0.62) < 0.002) {",
            "    vec3 dir = normalize(v_worldPos - u_cameraPos);",
            "    vec3 dusk = mix(vec3(0.39,0.22,0.24), vec3(0.045,0.08,0.17), smoothstep(0.0,0.7,dir.z));",
            "    vec3 star = floor(dir * 136.0);",
            "    float glint = fract(sin(dot(star, vec3(19.61,72.43,8.71))) * 13187.0);",
            "    if (u_dzekDawn > 0.5) {",
            "      vec3 sun = normalize(vec3(-0.92,0.25,0.16));",
            "      float facing = max(dot(dir,sun),0.0);",
            "      float horizon = smoothstep(0.0,0.65,dir.z);",
            "      vec3 dawn = mix(vec3(0.59,0.31,0.21),vec3(0.15,0.29,0.46),horizon);",
            "      dawn += vec3(0.48,0.24,0.075) * pow(facing,8.0) * (1.0-horizon);",
            "      vec3 solar = vec3(1.0,0.94,0.71);",
            "      fragColor = vec4(mix(dawn,solar,smoothstep(0.9990,0.9996,facing)),1.0);",
            "    } else {",
            "      float facing = max(dot(dir,normalize(vec3(-0.92,0.25,0.10))),0.0);",
            "      dusk += vec3(0.56,0.24,0.055)*pow(facing,9.0)*(1.0-smoothstep(0.0,0.55,dir.z));",
            "      dusk += vec3(0.08,0.035,0.02)*moonNoise(dir.xy*27.0+dir.z*11.0);",
            "      fragColor = vec4(mix(dusk,vec3(1.0,0.78,0.40),smoothstep(0.9991,0.9996,facing)),1.0);",
            "    }",
            "    return;",
            "  } else if (surface && abs(v_color.a - 0.71) < 0.002) {",
            "    albedo = texture(u_gallery, v_uv).rgb;",
            "    stoneGrain = 1.0;",
            "  } else if (surface && abs(v_color.a - 0.60) < 0.002) {",
            "    vec2 plane = abs(normal.z) > 0.8 ? v_worldPos.xy",
            "                 : vec2(dot(v_worldPos.xy, abs(normal.yx)), v_worldPos.z);",
            "    float slot = floor(v_uv.x + 0.5);",
            "    vec2 origin = vec2(mod(slot, 4.0), floor(slot * 0.25));",
            "    vec2 cellUV = (floor(fract(plane) * 32.0) + 0.5) / 32.0;",
            "    albedo = texture(u_surfaceAtlas, (origin + cellUV) * 0.25).rgb * v_uv.y;",
            "    stoneGrain = 1.0;",
            "  } else if (u_useTileAtlas > 0.5 && v_color.a > 0.45 && v_color.a < 0.55) {",
            "    vec4 texel = texture(u_tileAtlas, v_uv);",
            "    // Atlas row 2 contains transparent shoreline masks, not water.",
            "    bool water = normal.z > 0.8 && v_uv.y >= 0.125 && v_uv.y < 0.1875;",
            "    vec3 base = water ? texture(u_waterTexture, v_worldPos.xy * u_waterUvScale + vec2(0.0, u_waterOffset)).rgb : albedo;",
            "    albedo = mix(base, texel.rgb, texel.a);",
            "  }",
            "  if (dungeon && abs(v_color.a - 0.77) < 0.002) {",
            "    fragColor = vec4(albedo * torchFlicker(v_worldPos.xy) * exp(-u_fogDensity * v_viewDepth), 1.0);",
            "    return;",
            "  }",
            "  vec3 lit = albedo * hardLight * stoneGrain;",
            "  // GuNTest: alternating banks of fluorescent and emergency fixtures.",
            "  bool rangeMat = u_viewmodelPass < 0.5 && v_color.a > 0.633 && v_color.a < 0.648;",
            "  if (rangeMat) {",
            "    if (abs(v_color.a-0.641)<0.002) {",
            "      fragColor = vec4(albedo*1.3,1.0);",
            "      return;",
            "    }",
            "    vec3 p = v_worldPos;",
            "    vec2 plane = abs(normal.z) > 0.8 ? p.xy : vec2(p.x+p.y,p.z);",
            "    vec3 white = vec3(mod(p.x,9.)-4.5,mod(p.y,8.)-4.,p.z-3.17);",
            "    vec3 red = vec3(white.x,mod(p.y+4.,8.)-4.,white.z);",
            "    float overhead = (0.5+0.5*max(0.,-dot(normal,normalize(white))))/(1.+dot(white,white)*.21);",
            "    float alarm = (0.42+0.58*max(0.,-dot(normal,normalize(red))))/(1.+dot(red,red)*.42);",
            "    vec3 light = vec3(.157,.169,.174)+vec3(1.08,1.23,1.36)*overhead+vec3(1.86,.025,.022)*alarm;",
            "    if (v_color.a < .638) {",
            "      float grit = moonHash(floor(plane*121.));",
            "      float stain = moonNoise(plane*3.)*.32 + moonNoise(plane*19.)*.22;",
            "      vec2 joint = abs(fract(plane*vec2(.8,1.25)+.5)-.5);",
            "      float seam = mix(.53,1.,smoothstep(.002,.012,min(joint.x,joint.y)));",
            "      albedo *= (.43+stain+.43*grit)*seam;",
            "      if (normal.z > .85) {",
            "        vec3 r = reflect(normalize(p-u_cameraPos),normal);",
            "        vec2 at = p.xy + r.xy*(3.2/max(.18,r.z));",
            "        float dx = mod(at.x,9.)-4.5;",
            "        vec2 dy = vec2(mod(at.y,8.),mod(at.y+4.,8.))-4.;",
            "        vec2 gloss = 1./(1.+dx*dx*1.8+dy*dy*4.);",
            "        albedo += (.055+grit*.28)*(gloss.x+vec3(2.,.05,.03)*gloss.y);",
            "      }",
            "    } else {",
            "      light += .46*hardLight + .31*pow(max(0.,1.-abs(dot(normal,normalize(p-u_cameraPos)))),3.);",
            "    }",
            "    lit = albedo * light;",
            "  }",
            "  if (dungeon && !rangeMat) lit += albedo * dungeonLight(v_worldPos + normal * 0.15);",
            "  if (town) {",
            "    vec3 dusk = vec3(0.50, 0.57, 0.75) * (0.85 + 0.45 * diffuse);",
            "    vec3 dawn = vec3(0.70,0.65,0.59) + vec3(0.55,0.31,0.12) * diffuse;",
            "    lit = albedo * (mix(dusk,dawn,u_dzekDawn) + townLight(v_worldPos + normal * 0.12));",
            "    if (surface && abs(v_color.a - 0.76) < 0.002) lit = albedo * 1.55;",
            "  }",
            "  vec3 toFlash = u_flashPos - v_worldPos;",
            "  float flashDistance = length(toFlash);",
            "  float flashRangeFade = 1.0 - smoothstep(u_flashRadius * 0.55, u_flashRadius, flashDistance);",
            "  float flashAttenuation = flashRangeFade / (1.0 + 0.55 * flashDistance + 0.18 * flashDistance * flashDistance);",
            "  float flashDiffuse = max(dot(normal, normalize(toFlash + vec3(0.0001))), 0.0);",
            "  lit += u_flashColor * flashAttenuation * flashDiffuse * u_flashIntensity * 3.2;",
            "  vec3 L = u_flashlightPos - v_worldPos;",
            "  float d = length(L);",
            "  vec3 l = L / max(d, 0.0001);",
            "  float coneDot = dot(-l, normalize(u_flashlightDirection));",
            "  float spot = 0.35 * smoothstep(0.72, 0.88, coneDot)",
            "             + 0.65 * smoothstep(0.88, 0.97, coneDot);",
            "  float attenuation = 1.0 / (1.0 + 0.09 * d + 0.05 * d * d);",
            "  float flashlightDiff = 0.20 + 0.80 * max(dot(normal, l), 0.0);",
            "  float rangeFade = (1.0 - smoothstep(12.0, 16.0, d)) * beamFade(d * coneDot);",
            "  float flashlightLight = spot * attenuation * flashlightDiff * 1.7;",
            "  vec3 bounce = min(vec3(1.0), vec3(0.07) + albedo * 1.25);",
            "  lit += bounce * u_flashlightColor * flashlightLight * rangeFade * u_flashlightIntensity;",
            "  if (u_viewmodelPass > 0.5) lit = lit * 3.2 + vec3(0.025);",
            "  float fog = exp(-u_fogDensity * v_viewDepth);",
            "  vec3 colour = mix(u_fogColor, lit, clamp(fog, 0.0, 1.0));",
            "  float outputAlpha = (rangeMat || fractureFace || fractureEdge || surface || (u_useTileAtlas > 0.5 && v_color.a > 0.45 && v_color.a < 0.55)) ? 1.0 : v_color.a;",
            "  fragColor = vec4(colour, outputAlpha);",
            "}");

    private static final String RAT_BILLBOARD_VERTEX = String.join("\n",
            "#version 300 es",
            "precision highp float;",
            "in vec3 a_position;",
            "in vec2 a_texCoord0;",
            "uniform mat4 u_projViewTrans;",
            "uniform mat4 u_view;",
            "out vec2 v_uv;",
            "out vec3 v_worldPos;",
            "out float v_viewDepth;",
            "void main() {",
            "  vec4 world = vec4(a_position, 1.0);",
            "  v_uv = a_texCoord0;",
            "  v_worldPos = world.xyz;",
            "  v_viewDepth = length((u_view * world).xyz);",
            "  gl_Position = u_projViewTrans * world;",
            "}");

    private static final String RAT_BILLBOARD_FRAGMENT = String.join("\n",
            "#version 300 es",
            "precision highp float;",
            "in vec2 v_uv;",
            "in vec3 v_worldPos;",
            "in float v_viewDepth;",
            "uniform sampler2D u_texture;",
            "uniform float u_shadowPass;",
            "uniform float u_alpha;",
            "uniform vec3 u_spriteTint;",
            "uniform vec3 u_flashlightPos;",
            "uniform vec3 u_flashlightDirection;",
            "uniform vec3 u_flashlightColor;",
            "uniform float u_flashlightIntensity;",
            "uniform vec3 u_fogColor;",
            "uniform float u_fogDensity;",
            SCENE_LIGHT,
            "out vec4 fragColor;",
            "void main() {",
            "  if (u_shadowPass > 0.5) {",
            "    float radius = length((v_uv - vec2(0.5)) * vec2(1.0, 1.0));",
            "    float alpha = (1.0 - smoothstep(0.32, 0.98, radius)) * 0.30;",
            "    if (alpha < 0.01) discard;",
            "    fragColor = vec4(vec3(0.008, 0.009, 0.012), alpha);",
            "    return;",
            "  }",
            "  vec4 texel = texture(u_texture, v_uv);",
            "  if (texel.a < 0.05) discard;",
            "  vec3 L = u_flashlightPos - v_worldPos;",
            "  float d = max(length(L), 0.0001);",
            "  vec3 l = L / d;",
            "  float cosine = dot(-l, normalize(u_flashlightDirection));",
            "  float cone = smoothstep(0.82, 0.95, cosine) * beamFade(d * cosine);",
            "  float light = 0.18 + cone * 1.55 / (1.0 + 0.10 * d + 0.12 * d * d) * u_flashlightIntensity;",
            "  vec3 lit = texel.rgb * (vec3(0.18) + u_flashlightColor * (light - 0.18));",
            "  if (u_townScale.x > 0.0) lit += texel.rgb * (mix(vec3(0.35,0.38,0.48),vec3(0.62,0.56,0.47),u_dzekDawn) + townLight(v_worldPos));",
            "  if (u_dungeonScale.x > 0.0) lit += texel.rgb * dungeonLight(v_worldPos);",
            "  float fog = exp(-u_fogDensity * v_viewDepth);",
            "  vec3 colour = mix(u_fogColor, lit, clamp(fog, 0.0, 1.0));",
            "  fragColor = vec4(colour * u_spriteTint, texel.a * u_alpha);",
            "}"); 

    private static final String BEAM_VERTEX = String.join("\n",
            "#version 300 es",
            "precision highp float;",
            "in vec3 a_position;",
            "in vec4 a_color;",
            "uniform mat4 u_projViewTrans;",
            "out vec4 v_color;",
            "void main() {",
            "  v_color = a_color;",
            "  gl_Position = u_projViewTrans * vec4(a_position, 1.0);",
            "}");

    private static final String BEAM_FRAGMENT = String.join("\n",
            "#version 300 es",
            "precision highp float;",
            "in vec4 v_color;",
            "uniform float u_intensity;",
            "out vec4 fragColor;",
            "void main() {",
            "  fragColor = vec4(v_color.rgb, v_color.a * u_intensity);",
            "}");

    private static final String FLASH_VERTEX = String.join("\n",
            "#version 300 es",
            "precision highp float;",
            "in vec3 a_position;",
            "in vec2 a_texCoord0;",
            "uniform mat4 u_projViewTrans;",
            "out vec2 v_uv;",
            "void main() {",
            "  v_uv = a_texCoord0;",
            "  gl_Position = u_projViewTrans * vec4(a_position, 1.0);",
            "}");

    private static final String FLASH_FRAGMENT = String.join("\n",
            "#version 300 es",
            "precision highp float;",
            "in vec2 v_uv;",
            "uniform float u_flashIntensity;",
            "uniform float u_time;",
            "out vec4 fragColor;",
            "void main() {",
            "  vec2 p = (v_uv - vec2(0.5)) * 2.0;",
            "  float radius = length(vec2(p.x * 0.78, p.y * 1.18));",
            "  float core = exp(-radius * radius * 15.0);",
            "  float plume = exp(-abs(p.x) * 3.0) * exp(-abs(p.y) * 1.55)",
            "      * (1.0 - smoothstep(0.15, 1.0, abs(p.y)));",
            "  float forkX = 0.18 * sin(u_time * 71.0 + p.y * 8.0);",
            "  float fork = exp(-abs(p.x - forkX) * 13.0) * exp(-abs(p.y) * 3.1);",
            "  float flicker = 0.88 + 0.12 * sin(u_time * 89.0 + p.x * 17.0 + p.y * 9.0);",
            "  float alpha = clamp((core * 1.10 + plume * 0.34 + fork * 0.16)",
            "      * u_flashIntensity * flicker, 0.0, 1.0);",
            "  vec3 colour = mix(vec3(1.0, 0.15, 0.015), vec3(1.0, 0.52, 0.10),",
            "      clamp(core * 1.8, 0.0, 1.0));",
            "  colour = mix(colour, vec3(1.0, 0.94, 0.76), clamp(core * 1.35, 0.0, 1.0));",
            "  fragColor = vec4(colour, alpha);",
            "}");
    
    private static final String QUAD_VERTEX = String.join("\n",
            "#version 300 es",
            "precision highp float;",
            "in vec2 a_position;",
            "in vec2 a_texCoord0;",
            "out vec2 v_uv;",
            "void main() {",
            "  v_uv = a_texCoord0;",
            "  gl_Position = vec4(a_position, 0.0, 1.0);",
            "}");

    private float[] yogGate;
    private final float[] cuts = new float[16];
    private static final String POST_FRAGMENT = String.join("\n",
            "#version 300 es",
            "precision highp float;",
            "in vec2 v_uv;",
            "uniform sampler2D u_scene;",
            "uniform vec2 u_resolution;",
            "uniform float u_lens;",
            "uniform vec4 u_gate;",
            "uniform vec4 u_cuts[4];",
            "uniform float u_chroma;",
            "uniform float u_vignette;",
            "uniform float u_critical;",
            "uniform float u_grain;",
            "uniform float u_scanlines;",
            "uniform float u_time;",
            "out vec4 fragColor;",
            "float noise(vec2 p) {",
            "  return fract(sin(dot(p, vec2(12.9898, 78.233)) + u_time * 17.0) * 43758.5453);",
            "}",
            "void main() {",
            "  float aspect = u_resolution.x / max(u_resolution.y, 1.0);",
            "  vec2 centred = (v_uv - 0.5) * vec2(aspect, 1.0);",
            "  float radius2 = dot(centred, centred);",
            "  float maxRadius = length(vec2(aspect * 0.5, 0.5));",
            "  float radius = sqrt(radius2);",
            "  float radial01 = radius / max(maxRadius, 0.0001);",
            "  float warped01 = radial01 * (1.0 + u_lens * (radial01 * radial01 - 1.0));",
            "  vec2 warped = radius > 0.0001 ? centred * (warped01 / radial01) : centred;",
            "  vec2 uv = 0.5 + warped / vec2(aspect, 1.0);",
            "  if (u_gate.x > 0.0) {",
            "    float bend = u_gate.x * (0.027 + 0.28*u_gate.y) / (0.1 + 6.0*radius2);",
            "    vec2 pull = warped + vec2(-warped.y, warped.x)*bend;",
            "    uv = 0.5 + pull*(1.0 + 0.6*u_gate.y)/vec2(aspect,1.0);",
            "  }",
            "  vec4 power = u_cuts[3];",
            "  vec2 invAspect = vec2(1.0/aspect,1.0);",
            "  vec2 sampleUV = 0.5+(uv-0.5)*(1.0-0.047*power.w);",
            "  uv = sampleUV;",
            "  vec2 tear = vec2(0.0);",
            "  float scar = 0.0, core = 0.0;",
            "  if (any(greaterThan(power.xyz,vec3(0.0)))) {",
            "    for (int i=0; i<3; ++i) {",
            "      if (power[i]<=0.0) continue;",
            "      vec4 line = u_cuts[i];",
            "      vec2 n = normalize(line.zw);",
            "      float d = dot((sampleUV-line.xy)*vec2(aspect,1.0),n);",
            "      float k = power[i];",
            "      uv += sign(d)*invAspect*line.zw*k*k;",
            "      float glow = k*exp(-abs(d)*84.0);",
            "      tear += invAspect*n*glow*0.009;",
            "      scar += glow;",
            "      core = max(core,k*(1.0-smoothstep(0.0008,0.0038,abs(d))));",
            "    }",
            "  }",
            "  vec2 radial = normalize(centred + vec2(0.00001));",
            "  vec2 fringe = tear + radial * (u_chroma * radius2) / vec2(aspect, 1.0);",
            "  float inside = step(0.0, uv.x) * step(uv.x, 1.0) * step(0.0, uv.y) * step(uv.y, 1.0);",
            "  float red = texture(u_scene, clamp(uv + fringe, 0.0, 1.0)).r;",
            "  float green = texture(u_scene, clamp(uv, 0.0, 1.0)).g;",
            "  float blue = texture(u_scene, clamp(uv - fringe, 0.0, 1.0)).b;",
            "  vec3 colour = vec3(red, green, blue);",
            "  float vignette = 1.0 - u_vignette * smoothstep(0.20, 1.50, radius2);",
            "  float heartbeat = u_critical * (0.55 + 0.45 * sin(u_time * 6.28318));",
            "  float redEdge = smoothstep(0.12, 1.45, radius2);",
            "  vec3 dangerTint = vec3(colour.r * 1.08, colour.g * 0.58, colour.b * 0.55);",
            "  colour = mix(colour, dangerTint, heartbeat * redEdge * 0.32);",
            "  float grain = (noise(gl_FragCoord.xy) - 0.5) * u_grain;",
            "  float scan = 1.0 - u_scanlines * (0.5 + 0.5 * sin(gl_FragCoord.y * 3.14159265));",
            "  float dither = (noise(floor(gl_FragCoord.xy * 0.25)) - 0.5) * 0.018;",
            "  colour = max(colour * vignette * scan + grain + dither, vec3(0.0));",
            "  colour = (vec3(1.0) - exp(-colour * 1.8)) / (1.0 - exp(-1.8));",
            "  colour = mix(vec3(dot(colour, vec3(0.299, 0.587, 0.114))), colour, 0.85);",
            "  colour = clamp(colour, 0.0, 1.0);",
            "  colour *= inside;",
            "  colour = mix(colour,vec3(1.0)-colour,power.w);",
            "  colour += vec3(1.0,0.012,0.046)*scar;",
            "  colour = mix(colour,vec3(1.0,0.96,0.89),smoothstep(0.0,0.55,core));",
            "  if (u_gate.x > 0.0) {",
            "    float t = u_gate.w;",
            "    float a = atan(centred.y, centred.x + 0.000001);",
            "    float iris = u_gate.x*(0.17 + 1.55*u_gate.y);",
            "    float swirl = a + 4.0*radius - 2.7*t;",
            "    float r = radius - iris*(1.0 + 0.038*sin(7.0*swirl) + 0.024*sin(13.0*a+8.0*t));",
            "    float veins = pow(abs(sin(17.0*swirl+2.0*sin(9.0*a+t))), 12.0);",
            "    float rim = 0.012 / (0.012 + abs(r));",
            "    float streak = veins * exp(-abs(r)*6.0);",
            "    vec3 abyss = vec3(0.12,0.002,0.014)*(0.6+0.4*sin(8.0*swirl+24.0*radius));",
            "    colour = mix(abyss,colour,smoothstep(-0.015,0.015,r));",
            "    colour += vec3(1.0,0.033,0.017)*(rim*1.6+streak)*u_gate.x;",
            "    colour += vec3(1.0,0.65,0.38)*pow(rim,5.0)*u_gate.x;",
            "    colour *= (1.0-u_gate.z) * smoothstep(0.0,0.003,min(v_uv.y,1.0-v_uv.y)-0.09*u_gate.x);",
            "  }",
            "  fragColor = vec4(colour, 1.0);",
            "}");

    private final ShaderProgram worldShader;
    private final ShaderProgram jackShader;
    private final Texture jackAtlas;
    private final Texture bladeAtlas;
    private final Texture black_Wolf_Dzek;
    private final ShaderProgram beamShader;
    private final ShaderProgram flashShader;
    private final ShaderProgram postShader;
    private final ShaderProgram ratBillboardShader;
    private final Texture ratTexture;
    private final Texture townAtlas;
    private final Texture townLightmap;
    private final Texture townGallery;
    private final Texture dungeonLightmap;
    private final Mesh dungeonTorchMesh;
    private final int dungeonTorchVertices;
    private Texture tileAtlas;
    private String terrainAtlasPath;
    private Texture waterTexture;
    private String waterTexturePath;
    private final Texture itemTexture;
    private final Mesh itemSpriteMesh;
    private final Mesh floatingItemSpriteMesh;
    private final float[] itemSpriteVertices = new float[RustFpsBridge.MAX_ITEMS * 6 * 5];
    private final float[] floatingItemSpriteVertices =
            new float[RustFpsBridge.MAX_ITEMS * 6 * 5];
    private int itemSpriteVertexCount;
    private int floatingItemSpriteVertexCount;
    private int terrainMapWidth;
    private final Mesh ratBillboardMesh;
    private final Mesh ratShadowMesh;
    private final Map<String, EnemySpriteBatch> enemySpriteBatches = new HashMap<>();
    private final Mesh fullscreenQuad;
    private final Mesh doorPanelMesh;
    private final Map<Long, Mesh> fracturedDoorMeshes = new HashMap<>();
    private float[] lastFractureData;
    private Mesh fractureDebrisMesh;
    private final Mesh flashlightBeamMesh;
    private Mesh challengeMesh;
    private float[] uploadedChallenge;
    private final Mesh muzzleFlashMesh;
    private final PerspectiveCamera worldCamera = new PerspectiveCamera();
    private final PerspectiveCamera weaponCamera = new PerspectiveCamera();
    private final Matrix4 modelMatrix = new Matrix4();
    private final Matrix4 doorModelMatrix = new Matrix4();
    private final Matrix4 identityMatrix = new Matrix4();
    private final Vector3 right = new Vector3();
    private final Vector3 up = new Vector3();
    private final Vector3 cameraDirection = new Vector3();
    private final Vector3 axisX = new Vector3();
    private float flashlightRange;
    private float blindnessFog;
    private final Vector3 flashlightPosition = new Vector3();
    private final Vector3 flashlightDirection = new Vector3();
    private final Vector3 flashPosition = new Vector3();
    private final Vector3 muzzleFlashCenter = new Vector3();
    private final Vector3 muzzleFlashForward = new Vector3();
    private final Vector3 beamRight = new Vector3();
    private final Vector3 beamUp = new Vector3();
    private final Vector3 tracerEnd = new Vector3();
    private final Vector3 tracerHead = new Vector3();
    private final Vector3 tracerTail = new Vector3();
    private final Vector3 impactSparkBasisRight = new Vector3();
    private final Vector3 impactSparkBasisUp = new Vector3();
    private final Vector3 impactSparkDirection = new Vector3();
    private final Vector3 impactSparkStart = new Vector3();
    private final Vector3 impactSparkEnd = new Vector3();
    private final Vector3 beamWorldUp = new Vector3(0.0f, 0.0f, 1.0f);
    private final float[] flashlightBeamVertices =
            new float[MAX_BEAM_VERTICES * BEAM_VERTEX_STRIDE];
    private final float[] muzzleFlashVertices = new float[6 * 5];
    private final float[] ratBillboardVertices =
            new float[RustFpsBridge.MAX_ENEMIES * 6 * 5];
    private final float[] ratShadowVertices =
            new float[RustFpsBridge.MAX_ENEMIES * 6 * 5];
    private final FloatBuilder enemyBuilder = new FloatBuilder(2_048);
    private final FloatBuilder itemBuilder = new FloatBuilder(1_024);
    private int ratBillboardVertexCount;
    private int ratShadowVertexCount;

    private Mesh worldMesh;
    private final BoundingBox[] staticBounds = new BoundingBox[64];
    private final int[] staticEnds = new int[64];
    private int staticRanges;
    private float liftHeight, gateClosed;
    private int groceryMask;
    private Mesh surfaceCarMesh;
    private int surfaceCarVertexCount;
    private final Matrix4 surfaceCarMatrix = new Matrix4();
    private float[] vehicleFrame;
    private static final int CRATE_VERTICES = 5 * 36;
    private final float[] uploadedCrates =
            new float[RustFpsBridge.VEHICLE_CRATE_CAPACITY * RustFpsBridge.VEHICLE_CRATE_STRIDE];
    private int uploadedCrateMask;

    public void setSurfaceVehiclePose(float[] pose) {
        if (vehicleFrame == null && pose != null && pose.length >= RustFpsBridge.VEHICLE_CRATE_START
                && pose[RustFpsBridge.VEHICLE_CRATE_COUNT] > 0) {
            // Reserve once on entry, before an impact can fill the whole debris pool.
            enemyBuilder.ensure(STRIDE * (RustFpsBridge.VEHICLE_CRATE_CAPACITY * CRATE_VERTICES
                    + RustFpsBridge.DEBRIS_CAPACITY * 36));
        }
        vehicleFrame = pose;
        surfaceCarMatrix.idt();
        if (pose != null) {
            surfaceCarMatrix.translate(pose[0], pose[1], 0f);
            surfaceCarMatrix.rotate(0f, 0f, 1f, (float)Math.toDegrees(pose[2]));
            surfaceCarMatrix.translate(-12f, -levelSnapshot.surfaceCarCenterY(), 0f);
        }
    }
    private Mesh sceneFxMesh, throwModel;
    private final Matrix4 throwTransform = new Matrix4();
    private final Vector3 pulseCenter = new Vector3();
    private final PerspectiveCamera cabinCamera = new PerspectiveCamera();
    private static final int FX_CAPACITY = 4608;
    private float[] sceneFx;
    private Mesh enemyMesh;
    private Mesh itemMesh;
    private Mesh weaponMesh;
    private Mesh dzekBodyMesh;
    private Mesh moonBossMesh;
    private final float[] moonFxVertices;
    private final Matrix4 dzekBodyMatrix = new Matrix4();
    private FrameBuffer sceneBuffer;
    private boolean labPhotoRequested;
    private Pixmap labPhoto;

    void requestLabPhoto() { labPhotoRequested = true; }

    Pixmap takeLabPhoto() {
        Pixmap result = labPhoto;
        labPhoto = null;
        labPhotoRequested = false;
        return result;
    }
    private RustFpsBridge uploadedWorldBridge;
    private long uploadedWorldGeneration = -1;
    private int worldVertexCount;
    private int enemyVertexCount;
    private int itemVertexCount;
    private int sceneWidth = -1;
    private int sceneHeight = -1;

    int internalWidth() { return sceneWidth; }
    int internalHeight() { return sceneHeight; }
    private float postTime;
    private boolean firstRenderCompleted;
    private float[] uploadedWeaponVertices;
    private int uploadedWeaponRevision = -1;
    private final FpsLevelSnapshot levelSnapshot;
    private final ArrayList<NPC> neutralNpcs = new ArrayList<>();
    private final ArrayList<TownResident> residents = new ArrayList<>();

    private FpsRenderStats stats;

    private final boolean redMoon;
    private final boolean highlandTown;
    private final float[] freeDzekPose;
    private int freeDzekCell = -1;

    public FpsGpuRenderer(FpsLevelSnapshot snapshot, boolean redMoon, boolean blackWolfDzek) {
        this.redMoon = redMoon;
        highlandTown = snapshot != null && snapshot.depth == 0
                && snapshot.height == com.shatteredpixel.shatteredpixeldungeon.levels.SurfaceTownLevel.HEIGHT;
        freeDzekPose = snapshot != null && snapshot.depth == 0
                && com.shatteredpixel.shatteredpixeldungeon.Statistics.dzekFreed
                ? new float[160] : null;
        // Same vertex format and capacity contract as dungeon_render::moon_fx.
        moonFxVertices = redMoon ? new float[3072 * BEAM_VERTEX_STRIDE] : null;
        levelSnapshot = snapshot;
        com.watabou.utils.RuntimeDiagnostics.mark("FpsGpuRenderer: creating world shader");
        ShaderProgram.pedantic = false;
        worldShader = new ShaderProgram(WORLD_VERTEX, WORLD_FRAGMENT);
        jackShader = new ShaderProgram(JACK_VERTEX, JACK_FRAGMENT);
        if (!jackShader.isCompiled()) {
            throw new IllegalStateException("Jack viewmodel shader failed: " + jackShader.getLog());
        }
        jackAtlas = new Texture(Gdx.files.internal("fps_models/jack_maw_texture.png"));
        jackAtlas.setFilter(Texture.TextureFilter.Nearest, Texture.TextureFilter.Nearest);
        bladeAtlas = new Texture(Gdx.files.internal("fps_models/jack_blade_texture.png"));
        bladeAtlas.setFilter(Texture.TextureFilter.Linear, Texture.TextureFilter.Linear);
        black_Wolf_Dzek = (blackWolfDzek || redMoon || freeDzekPose != null) ? loadDzekAtlas() : null;
        com.watabou.utils.RuntimeDiagnostics.mark("FpsGpuRenderer: world shader created");
        beamShader = new ShaderProgram(BEAM_VERTEX, BEAM_FRAGMENT);
        com.watabou.utils.RuntimeDiagnostics.mark("FpsGpuRenderer: beam shader created");
        flashShader = new ShaderProgram(FLASH_VERTEX, FLASH_FRAGMENT);
        com.watabou.utils.RuntimeDiagnostics.mark("FpsGpuRenderer: muzzle shader created");
        postShader = new ShaderProgram(QUAD_VERTEX, POST_FRAGMENT);
        com.watabou.utils.RuntimeDiagnostics.mark("FpsGpuRenderer: post-process shader created");
        ratBillboardShader = new ShaderProgram(RAT_BILLBOARD_VERTEX, RAT_BILLBOARD_FRAGMENT);
        com.watabou.utils.RuntimeDiagnostics.mark("FpsGpuRenderer: rat billboard shader created");
        if (!worldShader.isCompiled()) {
            throw new IllegalStateException("GLES3 world shader failed: " + worldShader.getLog());
        }
        if (!beamShader.isCompiled()) {
            throw new IllegalStateException("GLES3 flashlight beam shader failed: " + beamShader.getLog());
        }
        if (!flashShader.isCompiled()) {
            throw new IllegalStateException("GLES3 muzzle flash shader failed: " + flashShader.getLog());
        }
        if (!postShader.isCompiled()) {
            throw new IllegalStateException("GLES3 retro post shader failed: " + postShader.getLog());
        }
        if (!ratBillboardShader.isCompiled()) {
            throw new IllegalStateException("GLES3 rat billboard shader failed: "
                    + ratBillboardShader.getLog());
        }

        terrainMapWidth = snapshot == null ? 0 : snapshot.width;
        terrainAtlasPath = snapshot == null ? null : snapshot.wallTexturePath;
        if (terrainAtlasPath == null || terrainAtlasPath.isEmpty()) {
            terrainAtlasPath = Assets.Environment.TILES_SEWERS;
        }
        tileAtlas = loadTerrainAtlas(terrainAtlasPath);
        updateWaterTexture(snapshot == null ? null : snapshot.waterTexturePath);
        byte[] lightmap = snapshot != null && snapshot.depth == 0
                ? nativeSurfaceLighting(snapshot.depth, snapshot.width, snapshot.height, snapshot.tileTypes)
                : null;
        if (lightmap != null) {
            townLightmap = townTexture(lightmap, snapshot.width * 4, snapshot.height * 4,
                    Texture.TextureFilter.Linear);
            townAtlas = townTexture(nativeSurfaceAtlas(), 128, 128, Texture.TextureFilter.Nearest);
            townGallery = new Texture(Gdx.files.internal("environment/wolf_haven_gallery.png"));
            townGallery.setFilter(Texture.TextureFilter.Linear, Texture.TextureFilter.Linear);
        } else {
            townLightmap = townAtlas = townGallery = null;
        }
        byte[] dungeonPixels = !redMoon && snapshot != null && snapshot.depth > 0
                ? nativeDungeonLighting(snapshot.depth, snapshot.worldSeed, snapshot.width,
                        snapshot.height, snapshot.tileTypes, snapshot.floorHeights, snapshot.ceilingHeights)
                : null;
        dungeonLightmap = dungeonPixels == null ? null
                : townTexture(dungeonPixels, snapshot.width * 4, snapshot.height * 4,
                        Texture.TextureFilter.Linear);
        float[] fixtures = dungeonLightmap == null ? null
                : nativeDungeonTorches(snapshot.depth, snapshot.worldSeed, snapshot.width,
                        snapshot.height, snapshot.tileTypes, snapshot.floorHeights, snapshot.ceilingHeights);
        dungeonTorchVertices = fixtures == null ? 0 : fixtures.length / STRIDE;
        dungeonTorchMesh = dungeonTorchVertices == 0 ? null : createWorldMesh(dungeonTorchVertices);
        if (dungeonTorchMesh != null) dungeonTorchMesh.setVertices(fixtures);
        itemTexture = new Texture(Gdx.files.internal(Assets.Sprites.ITEMS));
        itemTexture.setFilter(Texture.TextureFilter.Nearest, Texture.TextureFilter.Nearest);
        itemTexture.setWrap(Texture.TextureWrap.ClampToEdge, Texture.TextureWrap.ClampToEdge);
        itemSpriteMesh = new Mesh(false, RustFpsBridge.MAX_ITEMS * 6, 0,
                new VertexAttribute(VertexAttributes.Usage.Position, 3, "a_position"),
                new VertexAttribute(VertexAttributes.Usage.TextureCoordinates, 2, "a_texCoord0"));
        floatingItemSpriteMesh = new Mesh(false, RustFpsBridge.MAX_ITEMS * 6, 0,
                new VertexAttribute(VertexAttributes.Usage.Position, 3, "a_position"),
                new VertexAttribute(VertexAttributes.Usage.TextureCoordinates, 2, "a_texCoord0"));
        ratTexture = new Texture(Gdx.files.internal(Assets.Sprites.RAT));
        ratTexture.setFilter(Texture.TextureFilter.Nearest, Texture.TextureFilter.Nearest);
        ratTexture.setWrap(Texture.TextureWrap.ClampToEdge, Texture.TextureWrap.ClampToEdge);
        ratBillboardMesh = new Mesh(false, RustFpsBridge.MAX_ENEMIES * 6, 0,
                new VertexAttribute(VertexAttributes.Usage.Position, 3, "a_position"),
                new VertexAttribute(VertexAttributes.Usage.TextureCoordinates, 2, "a_texCoord0"));
        ratShadowMesh = new Mesh(false, RustFpsBridge.MAX_ENEMIES * 6, 0,
                new VertexAttribute(VertexAttributes.Usage.Position, 3, "a_position"),
                new VertexAttribute(VertexAttributes.Usage.TextureCoordinates, 2, "a_texCoord0"));

        doorPanelMesh = createDoorPanelMesh();
        flashlightBeamMesh = new Mesh(false, MAX_BEAM_VERTICES, 0,
                new VertexAttribute(VertexAttributes.Usage.Position, 3, "a_position"),
                new VertexAttribute(VertexAttributes.Usage.ColorUnpacked, 4, "a_color"));
        muzzleFlashMesh = new Mesh(false, 6, 0,
                new VertexAttribute(VertexAttributes.Usage.Position, 3, "a_position"),
                new VertexAttribute(VertexAttributes.Usage.TextureCoordinates, 2, "a_texCoord0"));

        fullscreenQuad = new Mesh(true, 6, 0,
                new VertexAttribute(VertexAttributes.Usage.Position, 2, "a_position"),
                new VertexAttribute(VertexAttributes.Usage.TextureCoordinates, 2, "a_texCoord0"));
        // The FPS world uses a +Z-up PerspectiveCamera and this raw GLES quad.
        // Preserve the framebuffer's OpenGL lower-left origin: output bottom
        // samples v=0 and output top samples v=1. Reversing these UVs mirrors
        // the complete 3D frame vertically (floor overhead, ceiling underfoot).
        fullscreenQuad.setVertices(new float[] {
                -1.0f, -1.0f, 0.0f, 0.0f,
                 1.0f, -1.0f, 1.0f, 0.0f,
                 1.0f,  1.0f, 1.0f, 1.0f,
                -1.0f, -1.0f, 0.0f, 0.0f,
                 1.0f,  1.0f, 1.0f, 1.0f,
                -1.0f,  1.0f, 0.0f, 1.0f
        });

        com.watabou.utils.RuntimeDiagnostics.mark("FpsGpuRenderer: creating GPU meshes");
        enemyMesh = createDynamicWorldMesh(MAX_ENEMY_VERTICES);
        itemMesh = createDynamicWorldMesh(MAX_ITEM_VERTICES);
        com.watabou.utils.RuntimeDiagnostics.mark("FpsGpuRenderer: constructor complete");
    }

    /** Compatibility call shape for legacy render callers. The requested
     * world revision is now authoritative in the bridge, not a heap array. */
    public void render(RustFpsBridge bridge, boolean inCabin, float[] state, float[] worldVertices, float[] worldBounds,
                       float[] weaponVertices, float[] doorPanelData, float[] fractureData, float[] fractureDebris,
                       int fractureDebrisFloats, int carVertices, int[] itemSpriteIds,
                       int currentTerrainMapWidth, String currentTerrainAtlasPath,
                       String currentWaterTexturePath, FpsRenderStats frameStats) {
        render(bridge, inCabin, state, weaponVertices, doorPanelData, fractureData, fractureDebris,
                fractureDebrisFloats, itemSpriteIds, currentTerrainMapWidth, currentTerrainAtlasPath,
                currentWaterTexturePath, frameStats);
    }

    public void render(RustFpsBridge bridge, boolean inCabin, float[] state,
                       float[] weaponVertices,
                       float[] doorPanelData, float[] fractureData, float[] fractureDebris,
                       int fractureDebrisFloats, int[] itemSpriteIds,
                       int currentTerrainMapWidth, String currentTerrainAtlasPath,
                       String currentWaterTexturePath, FpsRenderStats frameStats) {
        stats = frameStats;
        int screenWidth = Math.max(1, Gdx.graphics.getWidth());
        int screenHeight = Math.max(1, Gdx.graphics.getHeight());
        // Ignore transient portrait surface callbacks until Android applies landscape.
        if (screenWidth <= screenHeight) {
            return;
        }
        // Android persists these checkpoints with a synchronous file write.
        // A completed first frame must not re-arm the markers on every frame.
        boolean firstFrame = !firstRenderCompleted;
        if (firstFrame) {
            com.watabou.utils.RuntimeDiagnostics.mark("FpsGpuRenderer.render: first frame begin");
        }
        updateTerrainAtlas(currentTerrainMapWidth, currentTerrainAtlasPath);
        updateWaterTexture(currentWaterTexturePath);
        if (state == null || state.length < RustFpsBridge.STATE_FLOATS
                || weaponVertices == null || doorPanelData == null
                || doorPanelData.length % RustFpsBridge.DOOR_PANEL_FLOAT_STRIDE != 0) {
            throw new IllegalArgumentException("FPS GPU frame data is incomplete");
        }
        int weaponFloatCount = weaponVertices.length - RustFpsBridge.GPU_VIEWMODEL_METADATA_FLOATS;
        if (weaponFloatCount <= 0 || weaponFloatCount % STRIDE != 0) {
            throw new IllegalArgumentException("Rust AK viewmodel has invalid vertex or muzzle metadata");
        }
        int weaponVertexCount = weaponFloatCount / STRIDE;
        blindnessFog = !inCabin && state[RustFpsBridge.PLAYER_BLINDNESS_SECONDS] > 0f ? 1.65f : 0f;
        liftHeight = state[RustFpsBridge.LIFT_HEIGHT];
        gateClosed = state[RustFpsBridge.LIFT_GATE];
        groceryMask = (int) state[RustFpsBridge.GROCERY_MASK];
        uploadWorldIfChanged(bridge);
        if (weaponMesh == null) {
            weaponMesh = createDynamicWorldMesh(weaponVertexCount);
            uploadedWeaponVertices = null;
        }
        int weaponRevision = (int)state[RustFpsBridge.WEAPON_GEOMETRY_REVISION];
        if (uploadedWeaponVertices != weaponVertices || uploadedWeaponRevision != weaponRevision) {
            uploadVertices(weaponMesh, weaponVertices, weaponFloatCount);
            uploadedWeaponVertices = weaponVertices;
            uploadedWeaponRevision = weaponRevision;
        }

        boolean capture = labPhotoRequested;
        labPhotoRequested = false;
        int targetWidth = capture ? LabPhotoSize.width(screenWidth, screenHeight) : worldWidth;
        int targetHeight = LabPhotoSize.height(targetWidth, screenWidth, screenHeight);
        try {
            ensureSceneBuffer(targetWidth, targetHeight);
        } catch (RuntimeException unavailable) {
            // Back off for this renderer only. Repeated allocation failures
            // must not interrupt the run or write a new user preference.
            if (!capture && worldWidth == 480) throw unavailable;
            Gdx.app.error("WolfFrame", "High-resolution framebuffer unavailable", unavailable);
            if (!capture) worldWidth = 480;
            capture = false;
            targetWidth = worldWidth;
            targetHeight = LabPhotoSize.height(targetWidth, screenWidth, screenHeight);
            ensureSceneBuffer(targetWidth, targetHeight);
        }

        float[] inspection = bridge.dzekInspectorFrame();
        yogGate = bridge.yogGateFrame();
        java.util.Arrays.fill(cuts, 0f);
        updateCamera(state, yogGate != null ? yogGate : inspection, targetWidth, targetHeight);
        // Container billboards need the current camera-facing basis.
        updateItemSprites(state, itemSpriteIds);
        updateDynamicEnemies(state, bridge.gunTestFrame());
        sceneBuffer.begin();
        try {
            GL30 gl = Gdx.gl30;
            gl.glViewport(0, 0, sceneWidth, sceneHeight);
            gl.glClearColor(0.008f, 0.010f, 0.013f, 1.0f);
            gl.glClearDepthf(1.0f);
            gl.glEnable(GL30.GL_DEPTH_TEST);
            gl.glDepthFunc(GL30.GL_LEQUAL);
            gl.glDepthMask(true);
            gl.glEnable(GL30.GL_CULL_FACE);
            gl.glCullFace(GL30.GL_BACK);
            gl.glFrontFace(GL30.GL_CCW);
            gl.glDisable(GL30.GL_BLEND);
            gl.glClear(GL30.GL_COLOR_BUFFER_BIT | GL30.GL_DEPTH_BUFFER_BIT);

            if (inspection != null && inspection[21] > .5f) {
                drawDzekBody(bridge, gl, inspection);
            } else {
                float flash = clamp(state[RustFpsBridge.MUZZLE_FLASH], 0.0f, 1.0f);
                // The flash loses its hot core quickly, leaving only a short amber afterglow.
                flash *= flash;

                // The exact GLB muzzle socket is appended after the Rust vertex stream.
                // Transform it with the same matrix used for the selected firearm and wolf paws.
                configureWeaponCamera(targetWidth, targetHeight, state);
                copyRustViewmodelMatrix(state);
                int metadata = weaponFloatCount;
                flashPosition.set(weaponVertices[metadata],
                        weaponVertices[metadata + 1], weaponVertices[metadata + 2]).mul(modelMatrix);
                int lens = RustFpsBridge.FLASHLIGHT_ORIGIN;
                flashlightPosition.set(state[lens], state[lens + 1], state[lens + 2]);
                flashlightRange = state[RustFpsBridge.FLASHLIGHT_RANGE];
                flashlightDirection.set(axisX).nor();
                float flashlightIntensity = flashlightRange > 0f
                        ? clamp(state[RustFpsBridge.FLASHLIGHT_ON], 0.0f, 1.0f) : 0f;

                float worldFlash = flash;
                Vector3 worldLight = flashPosition;
                if (!inCabin && bridge.sceneFxVisible() && vehicleFrame == null) {
                    prepareSceneFx(bridge);
                    if (sceneFx[4] > 0f && sceneFx[5] == 0f) {
                        worldLight = pulseCenter.set(sceneFx[0], sceneFx[1], sceneFx[2]);
                        worldFlash = sceneFx[4] * sceneFx[4];
                    }
                }
                if (redMoon) {
                    float[] frame = bridge.moonBossFrame();
                    float[] pose = bridge.moonBossPalette();
                    worldShader.bind();
                    worldShader.setUniformf("u_moonStairs", levelSnapshot == null ? 0f : 1f,
                            frame == null ? 0f : frame[RustFpsBridge.MOON_DEFEATED]);
                    if (pose == null) worldShader.setUniformf("u_moonShadow", 0f, 0f, 0f, 0f);
                    else worldShader.setUniformf("u_moonShadow", pose[12], pose[13],
                            pose[RustFpsBridge.MOON_GLOW], 1f);
                }
                drawWorldMesh(worldMesh, worldVertexCount, worldCamera, worldLight, worldFlash,
                        flashlightPosition, flashlightDirection, flashlightIntensity, 0.075f, true);
                drawWorldMesh(dungeonTorchMesh, dungeonTorchVertices, worldCamera, flashPosition, flash,
                        flashlightPosition, flashlightDirection, flashlightIntensity, 0.075f);
                if (surfaceCarMesh != null) {
                    worldShader.bind();
                    setWorldUniforms(worldCamera, flashPosition, flash, flashlightPosition,
                            flashlightDirection, flashlightIntensity, 0.075f, surfaceCarMatrix);
                    surfaceCarMesh.render(worldShader, GL20.GL_TRIANGLES, 0, surfaceCarVertexCount);
                }
                if (redMoon) drawMoonBoss(bridge, gl);
                else if (freeDzekCell >= 0) drawFreeDzek(gl);
                drawWorldMesh(enemyMesh, enemyVertexCount, worldCamera, worldLight, worldFlash,
                        flashlightPosition, flashlightDirection, flashlightIntensity, 0.075f);
                if (!inCabin && bridge.sceneFxVisible() && vehicleFrame == null) {
                    drawThrowable(flashlightIntensity);
                }
                drawRatBillboards(gl, flashlightPosition, flashlightDirection, flashlightIntensity);
                drawEnemySpriteBillboards(gl, flashlightPosition, flashlightDirection, flashlightIntensity);
                drawItemSprites(gl, flashlightPosition, flashlightDirection, flashlightIntensity);
                refreshFractureMeshes(fractureData);
                drawDoorPanels(gl, doorPanelData, flashPosition, flash,
                        flashlightPosition, flashlightDirection, flashlightIntensity);

                if (fractureDebrisFloats > 0) {
                    int count = fractureDebrisFloats / STRIDE;
                    if (fractureDebrisMesh == null || fractureDebrisMesh.getMaxVertices() < count) {
                        if (fractureDebrisMesh != null) fractureDebrisMesh.dispose();
                        fractureDebrisMesh = createDynamicWorldMesh(count);
                    }
                    uploadVertices(fractureDebrisMesh, fractureDebris, fractureDebrisFloats);
                    drawWorldMesh(fractureDebrisMesh, count, worldCamera, flashPosition, flash,
                            flashlightPosition, flashlightDirection, flashlightIntensity, 0.075f);
                }

                // Translucent volumetric slices are depth-tested against the opaque
                // world, so masonry blocks the beam instead of letting it shine through.
                drawChallengeBoundary(gl, bridge.challengeMesh());
                if (redMoon) drawMoonFx(gl, bridge);
                else drawWaygate(gl, bridge);
                if (flashlightIntensity > 0.01f) {
                    drawFlashlightBeam(gl, flashlightPosition, flashlightDirection, flashlightIntensity);
                }
                // Draw the authoritative Rust shot segment before clearing depth for the
                // foreground weapon. The world depth buffer occludes the additive tracer.
                if (inCabin) {
                    gl.glClear(GL30.GL_DEPTH_BUFFER_BIT);
                    drawCabin(bridge, targetHeight);
                } else if (vehicleFrame == null && yogGate == null) {
                    drawTracer(gl, state);
                    drawImpactSparks(gl, state);
                    drawCasingsAndPelletImpacts(gl, state);

                    // The detached DEV camera sees the full body in world depth.
                    // Never draw the first-person weapon over this third-person view.
                    if (inspection != null) {
                        drawDzekBody(bridge, gl, inspection);
                    } else if (!redMoon || !bridge.moonCinematic()) {
                        // Separate foreground depth pass for the on-foot viewmodel.
                        gl.glClear(GL30.GL_DEPTH_BUFFER_BIT);
                        int slot = (int)state[RustFpsBridge.ACTIVE_WEAPON];
                        // During a potion or scroll animation Rust sends the ordinary paw rig,
                        // whose skin matrices are zero; the equipped slot stays unchanged.
                        if ((slot == RustFpsBridge.JACK_THE_RIPPER || RustFpsBridge.blade(slot))
                                && weaponVertices[metadata + 3 + 15] != 0f) {
                            drawSkinned(gl, weaponVertexCount, weaponVertices, metadata + 3,
                                    RustFpsBridge.blade(slot) ? bladeAtlas : jackAtlas);
                        } else {
                            drawWeaponMesh(weaponVertexCount, flashPosition, flash,
                                    flashlightPosition, flashlightDirection, flashlightIntensity);
                            if (flash > 0.015f) {
                                drawMuzzleFlash(gl, flashPosition, flash);
                            }
                        }
                    }
                }
            }
        } finally {
            sceneBuffer.end();
        }

        postTime += Gdx.graphics.getDeltaTime();
        if (capture) {
            // Read the final post-processed world into its own target. No HUD,
            // dialogue or Noosa child has drawn yet, including on cinematic frames.
            FrameBuffer photoBuffer = null;
            try {
                photoBuffer = new FrameBuffer(Pixmap.Format.RGBA8888, targetWidth, targetHeight, false);
                photoBuffer.begin();
                try {
                    drawRetroOutput(targetWidth, targetHeight, state);
                    labPhoto = Pixmap.createFromFrameBuffer(0, 0, targetWidth, targetHeight);
                    // The post shader currently writes alpha=1; keep the result lossless RGBA.
                } finally {
                    photoBuffer.end();
                }
            } catch (RuntimeException unavailable) {
                Gdx.app.error("LabPhoto", "Clean render capture failed", unavailable);
            } finally {
                if (photoBuffer != null) photoBuffer.dispose();
            }
        }
        Gdx.gl30.glBindFramebuffer(GL30.GL_FRAMEBUFFER, 0);
        drawRetroOutput(screenWidth, screenHeight, state);
        if (stats != null) stats.worldDone(System.nanoTime(), worldVertexCount);
        if (firstFrame) {
            com.watabou.utils.RuntimeDiagnostics.mark("FpsGpuRenderer.render: first frame completed");
            firstRenderCompleted = true;
        }
    }

    private int sceneFxFloats;

    private void prepareSceneFx(RustFpsBridge bridge) {
        if (sceneFx == null) sceneFx = new float[(1 + FX_CAPACITY) * STRIDE];
        sceneFxFloats = bridge.copySceneFx(sceneFx);
        if (sceneFxFloats <= 0) return;
        if (sceneFxMesh == null) sceneFxMesh = createDynamicWorldMesh(FX_CAPACITY);
        uploadVertices(sceneFxMesh, sceneFx, STRIDE, sceneFxFloats);
    }

    private void drawThrowable(float lamp) {
        pulseCenter.set(sceneFx[0], sceneFx[1], sceneFx[2]);
        if (sceneFx[4] < 0f && sceneFx[5] == 0f) {
            if (throwModel == null) {
                float[] vertices = new float[4096 * STRIDE];
                int count = RustFpsBridge.nativeThrowModel(vertices);
                if (count <= 0) return;
                throwModel = createWorldMesh(count / STRIDE);
                uploadVertices(throwModel, vertices, count);
            }
            throwTransform.setToTranslation(pulseCenter).rotate(Vector3.X, sceneFx[3]);
            worldShader.bind();
            setWorldUniforms(worldCamera, pulseCenter, 0f, flashlightPosition,
                    flashlightDirection, lamp, 0.075f, throwTransform);
            throwModel.render(worldShader, GL20.GL_TRIANGLES);
        }
        drawWorldMesh(sceneFxMesh, sceneFxFloats / STRIDE, worldCamera, pulseCenter,
                sceneFx[5] == 0f ? Math.max(0f, sceneFx[4]) : 0f,
                flashlightPosition, flashlightDirection, lamp, 0.075f);
    }

    private void drawCabin(RustFpsBridge bridge, int height) {
        prepareSceneFx(bridge);
        cabinCamera.viewportWidth = sceneWidth;
        cabinCamera.viewportHeight = height;
        cabinCamera.fieldOfView = 74f;
        cabinCamera.near = 0.025f;
        cabinCamera.far = 5f;
        cabinCamera.position.set(0f, 0f, sceneFx[0]);
        cabinCamera.direction.set(0f, 1f, 0f);
        cabinCamera.up.set(0f, 0f, 1f);
        cabinCamera.update();
        drawWorldMesh(sceneFxMesh, sceneFxFloats / STRIDE, cabinCamera, cabinCamera.position, 0f,
                cabinCamera.position, cabinCamera.direction, 0.75f, 0.015f);
    }

    private void uploadWorldIfChanged(RustFpsBridge bridge) {
        long generation = bridge.worldUploadGeneration();
        if (uploadedWorldBridge == bridge && uploadedWorldGeneration == generation && worldMesh != null) return;
        int total = bridge.worldMeshVertexCount();
        int carVertices = bridge.carVertices();
        if (total <= 0 || total % 3 != 0 || total > 500_000 || carVertices < 0
                || carVertices >= total || carVertices % 3 != 0) {
            throw new IllegalArgumentException("Invalid packed world geometry");
        }
        int terrain = total - carVertices;
        if (surfaceCarMesh != null && carVertices != surfaceCarVertexCount) {
            surfaceCarMesh.dispose();
            surfaceCarMesh = null;
        }
        if (carVertices > 0 && surfaceCarMesh == null) surfaceCarMesh = createWorldMesh(carVertices);
        if (worldMesh == null || terrain != worldVertexCount) {
            if (worldMesh != null) worldMesh.dispose();
            worldMesh = createWorldMesh(terrain);
        }
        // getVerticesBuffer(true) marks the VBO dirty. Data is uploaded by
        // LibGDX on bind using the FloatBuffer limit set by the bridge.
        FloatBuffer terrainBuffer = worldMesh.getVerticesBuffer(true);
        FloatBuffer carBuffer = surfaceCarMesh == null ? null : surfaceCarMesh.getVerticesBuffer(true);
        bridge.copyWorldUpload(terrainBuffer, carBuffer);
        if (stats != null) stats.meshWrite(total * STRIDE);
        surfaceCarVertexCount = carVertices;
        worldVertexCount = terrain;
        uploadedWorldBridge = bridge;
        uploadedWorldGeneration = generation;
        updateStaticRanges(bridge.worldBounds());
    }

    // Called only on upload. A missing or incomplete table falls back to a full draw.
    private void updateStaticRanges(float[] bounds) {
        staticRanges = 0;
        if (bounds == null || bounds.length != staticBounds.length * 7) return;
        Vector3 low = new Vector3();
        Vector3 high = new Vector3();
        int previous = 0;
        for (int i = 0; i < staticBounds.length; i++) {
            int base = i * 7;
            int end = (int) bounds[base];
            if (end <= previous || end > worldVertexCount || end % 3 != 0) return;
            // Slight padding at clip planes to tolerate camera matrix rounding.
            low.set(bounds[base + 1], bounds[base + 2], bounds[base + 3]).sub(0.02f, 0.02f, 0.02f);
            high.set(bounds[base + 4], bounds[base + 5], bounds[base + 6]).add(0.02f, 0.02f, 0.02f);
            if (staticBounds[i] == null) staticBounds[i] = new BoundingBox();
            staticBounds[i].set(low, high);
            staticEnds[i] = end;
            previous = end;
            if (end == worldVertexCount) {
                staticRanges = i + 1;
                return;
            }
        }
    }

    // Keep submission order and merge neighboring draws. After two gaps,
    // include any intervening hidden triangles to cap the pass at three draws.
    private void drawStaticRanges(PerspectiveCamera camera) {
        int start = -1;
        int end = 0;
        int draws = 0;
        for (int i = 0; i < staticRanges; i++) {
            if (camera.frustum.boundsInFrustum(staticBounds[i])) {
                if (start < 0) start = i == 0 ? 0 : staticEnds[i - 1];
                end = staticEnds[i];
            } else if (start >= 0 && draws < 2) {
                submitStatic(start, end - start);
                draws++;
                start = -1;
            }
        }
        if (start >= 0) submitStatic(start, end - start);
    }

    private void submitStatic(int start, int count) {
        worldMesh.render(worldShader, GL20.GL_TRIANGLES, start, count);
        if (stats != null) stats.staticDraw(count);
    }

    private static native byte[] nativeSurfaceLighting(int depth, int width, int height, int[] tiles);
    private static native byte[] nativeSurfaceAtlas();
    private static native byte[] nativeDungeonLighting(int depth, long seed, int width, int height,
            int[] tiles, float[] floors, float[] ceilings);
    private static native float[] nativeDungeonTorches(int depth, long seed, int width, int height,
            int[] tiles, float[] floors, float[] ceilings);

    private static Texture townTexture(byte[] rgba, int width, int height, Texture.TextureFilter filter) {
        if (rgba == null || rgba.length != width * height * 4) {
            throw new IllegalStateException("Invalid Wolf Haven texture buffer");
        }
        Pixmap pixels = new Pixmap(width, height, Pixmap.Format.RGBA8888);
        pixels.getPixels().put(rgba).position(0);
        // Keep the generated pixels until close() for Android context restoration.
        Texture texture = new Texture(new PixmapTextureData(pixels, pixels.getFormat(), false, false, true));
        texture.setFilter(filter, filter);
        texture.setWrap(Texture.TextureWrap.ClampToEdge, Texture.TextureWrap.ClampToEdge);
        return texture;
    }

    private static Texture loadDzekAtlas() {
        com.watabou.utils.RuntimeDiagnostics.mark("FpsGpuRenderer: loading black_Wolf_Dzek atlas");
        TextureData data = DzekAtlas.decode(Gdx.files.internal(DzekAtlas.PATH));
        if (data == null) {
            // Both foreground shaders use a neutral dark material rather than
            // sampling a different atlas. Keep the geometry and sockets intact.
            return null;
        }
        Texture texture = new Texture(data);
        texture.setFilter(Texture.TextureFilter.Nearest, Texture.TextureFilter.Nearest);
        return texture;
    }

    private Texture loadTerrainAtlas(String path) {
        Texture texture = new Texture(Gdx.files.internal(path));
        texture.setFilter(Texture.TextureFilter.Nearest, Texture.TextureFilter.Nearest);
        texture.setWrap(Texture.TextureWrap.ClampToEdge, Texture.TextureWrap.ClampToEdge);
        if (texture.getWidth() != 256 || texture.getHeight() != 256) {
            texture.dispose();
            throw new IllegalStateException("Terrain atlas must be the original 256x256 16px tile sheet: " + path);
        }
        return texture;
    }

    /**
     * A campaign can move between regions and floors without reconstructing
     * the FPS frame layer. Keep the atlas and row-major tile lookup dimensions
     * synchronized with the currently active level instead of retaining the
     * first floor's texture/width for the lifetime of the renderer.
     */
    private void updateTerrainAtlas(int mapWidth, String requestedPath) {
        if (mapWidth < 0) {
            throw new IllegalArgumentException("Terrain map width cannot be negative");
        }
        String path = requestedPath == null || requestedPath.isEmpty()
                ? (terrainAtlasPath == null ? Assets.Environment.TILES_SEWERS : terrainAtlasPath)
                : requestedPath;
        if (!path.equals(terrainAtlasPath)) {
            Texture replacement = loadTerrainAtlas(path);
            Texture previous = tileAtlas;
            tileAtlas = replacement;
            terrainAtlasPath = path;
            if (previous != null) previous.dispose();
            uploadedWorldGeneration = -1;
        }
        if (mapWidth > 0 && terrainMapWidth != mapWidth) {
            terrainMapWidth = mapWidth;
            uploadedWorldGeneration = -1;
        }
    }

    private void updateWaterTexture(String requestedPath) {
        String path = requestedPath == null || requestedPath.isEmpty()
                ? Assets.Environment.WATER_SEWERS : requestedPath;
        if (path.equals(waterTexturePath)) return;
        Texture replacement = new Texture(Gdx.files.internal(path));
        replacement.setFilter(Texture.TextureFilter.Nearest, Texture.TextureFilter.Nearest);
        replacement.setWrap(Texture.TextureWrap.Repeat, Texture.TextureWrap.Repeat);
        Texture previous = waterTexture;
        waterTexture = replacement;
        waterTexturePath = path;
        if (previous != null) previous.dispose();
    }

    /** Draw a normal campaign sprite from the same cached atlas as world heaps. */
    void drawInventoryIcon(com.badlogic.gdx.graphics.g2d.SpriteBatch batch, int image,
            float x, float y, float size) {
        com.watabou.utils.RectF frame = ItemSpriteSheet.film.get(image);
        if (frame == null) return;
        int srcX = Math.round(frame.left * itemTexture.getWidth());
        int srcY = Math.round(frame.top * itemTexture.getHeight());
        int srcW = Math.round(frame.width() * itemTexture.getWidth());
        int srcH = Math.round(frame.height() * itemTexture.getHeight());
        if (srcW <= 0 || srcH <= 0) return;
        float factor = size / Math.max(srcW, srcH);
        float w = srcW * factor, h = srcH * factor;
        batch.draw(itemTexture, x + (size - w) * .5f, y + (size - h) * .5f,
                w, h, srcX, srcY, srcW, srcH, false, false);
    }

    private void updateItemSprites(float[] state, int[] spriteIds) {
        itemSpriteVertexCount = 0;
        floatingItemSpriteVertexCount = 0;
        int count = Math.max(0, Math.min(RustFpsBridge.MAX_ITEMS,
                (int)state[RustFpsBridge.ITEM_COUNT]));
        if (count == 0) return;

        int textureWidth = itemTexture.getWidth();
        int textureHeight = itemTexture.getHeight();
        if (textureWidth != 256 || textureHeight != 512) {
            throw new IllegalStateException(
                    "Item atlas must stay 256x512 to match ItemSpriteSheet.film");
        }

        // Match the +Z-up world camera basis used by updateCamera().
        float rightX = worldCamera.direction.y;
        float rightY = -worldCamera.direction.x;
        float rightLength = (float)Math.sqrt(rightX * rightX + rightY * rightY);
        if (rightLength > 0.0001f) {
            rightX /= rightLength;
            rightY /= rightLength;
        } else {
            rightX = 1.0f;
            rightY = 0.0f;
        }

        for (int index = 0; index < count; index++) {
            int base = RustFpsBridge.ITEM_DATA_START + index * RustFpsBridge.ITEM_DATA_STRIDE;
            int renderBase = RustFpsBridge.ITEM_RENDER_DATA_START
                    + index * RustFpsBridge.ITEM_RENDER_DATA_STRIDE;
            if (state[renderBase + 1] < 0f) continue; // Rust marks offstage cells.
            int image = spriteIds != null && index < spriteIds.length
                    ? spriteIds[index] : ItemSpriteSheet.SOMETHING;
            com.watabou.utils.RectF itemFrame = ItemSpriteSheet.film.get(image);
            if (itemFrame == null) {
                image = ItemSpriteSheet.SOMETHING;
                itemFrame = ItemSpriteSheet.film.get(image);
            }
            if (itemFrame == null) {
                throw new IllegalStateException("ItemSpriteSheet has no fallback sprite frame");
            }

            // Use the exact per-sprite TextureFilm frame (not the whole 16x16
            // slot), including each source sprite's actual pixel aspect ratio.
            float insetU = 0.5f / textureWidth;
            float insetV = 0.5f / textureHeight;
            float u0 = itemFrame.left + insetU;
            float u1 = itemFrame.right - insetU;
            float vTop = itemFrame.top + insetV;
            float vBottom = itemFrame.bottom - insetV;
            float spriteWidth = ItemSpriteSheet.film.width(image);
            float spriteHeight = ItemSpriteSheet.film.height(image);

            float x = state[base] + 0.5f;
            float y = state[base + 1] + 0.5f;
            float floorZ = Float.isFinite(state[renderBase]) ? state[renderBase] : 0.0f;
            int heapType = Math.round(state[base + 2]);
            boolean uprightContainer = heapType >= 2 && heapType <= 5;
            boolean floatingLoot = heapType == 0 || heapType == 1;
            float[] targetVertices = floatingLoot
                    ? floatingItemSpriteVertices : itemSpriteVertices;
            int offset = (floatingLoot
                    ? floatingItemSpriteVertexCount : itemSpriteVertexCount) * 5;

            if (uprightContainer || floatingLoot) {
                float halfWidth;
                float height;
                float bottom;
                float billboardRightX = rightX;
                float billboardRightY = rightY;

                if (floatingLoot) {
                    // Ordinary dropped items hover gently above the floor and
                    // make a tiny slow yawing motion, like a subtle loot pickup.
                    float phase = x * 1.73f + y * 2.17f + image * 0.11f;
                    float bob = (float)Math.sin(postTime * 2.35f + phase) * 0.055f;
                    float dance = (float)Math.sin(postTime * 1.45f + phase * 0.73f) * 0.085f;
                    float cosDance = (float)Math.cos(dance);
                    float sinDance = (float)Math.sin(dance);
                    billboardRightX = rightX * cosDance - rightY * sinDance;
                    billboardRightY = rightX * sinDance + rightY * cosDance;
                    float pixelScale = 0.58f / 16.0f;
                    halfWidth = spriteWidth * pixelScale * 0.5f;
                    height = spriteHeight * pixelScale;
                    bottom = floorZ + 0.22f + bob;
                } else {
                    float pixelScale = 0.80f / 16.0f;
                    halfWidth = spriteWidth * pixelScale * 0.5f;
                    height = spriteHeight * pixelScale;
                    bottom = floorZ + 0.012f;
                }

                float top = bottom + height;
                float leftX = x - billboardRightX * halfWidth;
                float leftY = y - billboardRightY * halfWidth;
                float rightVertexX = x + billboardRightX * halfWidth;
                float rightVertexY = y + billboardRightY * halfWidth;
                offset = writeItemSpriteVertex(targetVertices, offset,
                        leftX, leftY, bottom, u0, vBottom);
                offset = writeItemSpriteVertex(targetVertices, offset,
                        rightVertexX, rightVertexY, bottom, u1, vBottom);
                offset = writeItemSpriteVertex(targetVertices, offset,
                        rightVertexX, rightVertexY, top, u1, vTop);
                offset = writeItemSpriteVertex(targetVertices, offset,
                        leftX, leftY, bottom, u0, vBottom);
                offset = writeItemSpriteVertex(targetVertices, offset,
                        rightVertexX, rightVertexY, top, u1, vTop);
                writeItemSpriteVertex(targetVertices, offset,
                        leftX, leftY, top, u0, vTop);
            } else {
                // Skeleton/remains decorations stay settled on the floor.
                float pixelScale = 0.58f / 16.0f;
                float halfWidth = spriteWidth * pixelScale * 0.5f;
                float halfHeight = spriteHeight * pixelScale * 0.5f;
                float x0 = x - halfWidth;
                float x1 = x + halfWidth;
                float y0 = y - halfHeight;
                float y1 = y + halfHeight;
                offset = writeItemSpriteVertex(targetVertices, offset,
                        x0, y0, floorZ + 0.025f, u0, vBottom);
                offset = writeItemSpriteVertex(targetVertices, offset,
                        x1, y0, floorZ + 0.025f, u1, vBottom);
                offset = writeItemSpriteVertex(targetVertices, offset,
                        x1, y1, floorZ + 0.025f, u1, vTop);
                offset = writeItemSpriteVertex(targetVertices, offset,
                        x0, y0, floorZ + 0.025f, u0, vBottom);
                offset = writeItemSpriteVertex(targetVertices, offset,
                        x1, y1, floorZ + 0.025f, u1, vTop);
                writeItemSpriteVertex(targetVertices, offset,
                        x0, y1, floorZ + 0.025f, u0, vTop);
            }

            if (floatingLoot) {
                floatingItemSpriteVertexCount += 6;
            } else {
                itemSpriteVertexCount += 6;
            }
        }
        if (itemSpriteVertexCount > 0) {
            uploadVertices(itemSpriteMesh, itemSpriteVertices, itemSpriteVertexCount * 5);
        }
        if (floatingItemSpriteVertexCount > 0) {
            uploadVertices(floatingItemSpriteMesh,
                    floatingItemSpriteVertices, floatingItemSpriteVertexCount * 5);
        }
    }

    private static int writeItemSpriteVertex(float[] vertices, int offset,
                                             float x, float y, float z, float u, float v) {
        vertices[offset] = x;
        vertices[offset + 1] = y;
        vertices[offset + 2] = z;
        vertices[offset + 3] = u;
        vertices[offset + 4] = v;
        return offset + 5;
    }

    private void drawItemSprites(GL30 gl, Vector3 lampPosition,
                                 Vector3 lampDirection, float lampIntensity) {
        if (itemSpriteVertexCount <= 0 && floatingItemSpriteVertexCount <= 0) return;
        boolean cullingWasEnabled = gl.glIsEnabled(GL30.GL_CULL_FACE);
        gl.glDisable(GL30.GL_CULL_FACE);
        ratBillboardShader.bind();
        try {
            ratBillboardShader.setUniformMatrix("u_projViewTrans", worldCamera.combined);
            ratBillboardShader.setUniformMatrix("u_view", worldCamera.view);
            ratBillboardShader.setUniformf("u_flashlightPos",
                    lampPosition.x, lampPosition.y, lampPosition.z);
            ratBillboardShader.setUniformf("u_flashlightDirection",
                    lampDirection.x, lampDirection.y, lampDirection.z);
            ratBillboardShader.setUniformf("u_flashlightColor", 1.00f, 0.78f, 0.58f);
            ratBillboardShader.setUniformf("u_flashlightIntensity", lampIntensity);
            setSceneLight(ratBillboardShader);
            ratBillboardShader.setUniformf("u_fogColor", 0.008f, 0.010f, 0.014f);
            ratBillboardShader.setUniformf("u_fogDensity", Math.max(highlandTown ? 0.023f : 0.075f, blindnessFog));
            ratBillboardShader.setUniformf("u_spriteTint", 1f, 1f, 1f);
            ratBillboardShader.setUniformf("u_alpha", 1.0f);
            ratBillboardShader.setUniformf("u_shadowPass", 0.0f);
            ratBillboardShader.setUniformi("u_texture", 0);
            itemTexture.bind(0);

            if (itemSpriteVertexCount > 0) {
                ratBillboardShader.setUniformf("u_spriteTint", 1f, 1f, 1f);
                ratBillboardShader.setUniformf("u_alpha", 1.0f);
                gl.glDisable(GL30.GL_BLEND);
                gl.glDepthMask(true);
                itemSpriteMesh.render(ratBillboardShader, GL20.GL_TRIANGLES,
                        0, itemSpriteVertexCount);
            }
            if (floatingItemSpriteVertexCount > 0) {
                ratBillboardShader.setUniformf("u_alpha", 0.78f);
                gl.glEnable(GL30.GL_BLEND);
                gl.glBlendFunc(GL20.GL_SRC_ALPHA, GL20.GL_ONE_MINUS_SRC_ALPHA);
                // Keep the opaque world depth test, but do not let translucent
                // loot write depth and incorrectly hide items behind it.
                gl.glDepthMask(false);
                floatingItemSpriteMesh.render(ratBillboardShader, GL20.GL_TRIANGLES,
                        0, floatingItemSpriteVertexCount);
            }
        } finally {
            if (cullingWasEnabled) gl.glEnable(GL30.GL_CULL_FACE);
            gl.glDepthMask(true);
            gl.glDisable(GL30.GL_BLEND);
        }
    }

    private void drawWorldMesh(Mesh mesh, int vertexCount, PerspectiveCamera camera,
                               Vector3 flashPosition, float flash, Vector3 lampPosition,
                               Vector3 lampDirection, float lampIntensity, float fogDensity) {
        drawWorldMesh(mesh, vertexCount, camera, flashPosition, flash, lampPosition,
                lampDirection, lampIntensity, fogDensity, false);
    }

    private void drawWorldMesh(Mesh mesh, int vertexCount, PerspectiveCamera camera,
                               Vector3 flashPosition, float flash, Vector3 lampPosition,
                               Vector3 lampDirection, float lampIntensity, float fogDensity,
                               boolean useTileAtlas) {
        if (mesh == null || vertexCount <= 0) {
            return;
        }
        worldShader.bind();
        setWorldUniforms(camera, flashPosition, flash, lampPosition, lampDirection,
                lampIntensity, fogDensity, identityMatrix);
        worldShader.setUniformf("u_redMoon", redMoon && mesh == worldMesh ? 1.0f : 0.0f);
        worldShader.setUniformf("u_useTileAtlas", useTileAtlas ? 1.0f : 0.0f);
        worldShader.setUniformi("u_tileAtlas", 0);
        if (useTileAtlas) {
            worldShader.setUniformi("u_groceryMask", groceryMask);
            worldShader.setUniformf("u_liftHeight", liftHeight);
            worldShader.setUniformf("u_gateClosed", gateClosed);
            if (townLightmap != null) {
                worldShader.setUniformi("u_surfaceAtlas", 2);
                worldShader.setUniformi("u_gallery", 3);
                townAtlas.bind(2);
                townGallery.bind(3);
                townLightmap.bind(4);
            }
            worldShader.setUniformi("u_waterTexture", 1);
            worldShader.setUniformf("u_waterUvScale",
                    16.0f / waterTexture.getWidth(), 16.0f / waterTexture.getHeight());
            // Global world coordinates keep neighbouring water cells seamless.
            worldShader.setUniformf("u_waterOffset", (postTime * 0.10f) % 1.0f);
            waterTexture.bind(1);
            tileAtlas.bind(0);
        }
        if (mesh == worldMesh) {
            if (staticRanges > 1) drawStaticRanges(camera);
            else submitStatic(0, vertexCount);
        } else {
            mesh.render(worldShader, GL20.GL_TRIANGLES, 0, vertexCount);
        }
    }

    private static long doorKey(float x, float y) {
        return ((long)(int)x << 32) | ((int)y & 0xffffffffL);
    }

    private void clearFractureMeshes() {
        for (Mesh mesh : fracturedDoorMeshes.values()) {
            if (mesh != null) mesh.dispose();
        }
        fracturedDoorMeshes.clear();
    }

    private void refreshFractureMeshes(float[] data) {
        if (data == lastFractureData) return;
        if (data == null) throw new IllegalArgumentException("Missing fracture geometry");
        // Keep VBOs whose local geometry is unchanged. A contact on one door
        // should not force every previously damaged door back across the GPU bus.
        Map<Long, Mesh> next = new HashMap<>();
        for (int offset = 0; offset < data.length;) {
            if (data.length - offset < STRIDE) {
                throw new IllegalArgumentException("Incomplete fracture header");
            }
            long key = doorKey(data[offset], data[offset + 1]);
            int count = (int)data[offset + 2];
            offset += STRIDE;
            if (count < 0 || count > data.length - offset || count % (3 * STRIDE) != 0
                    || next.size() >= 16 || next.containsKey(key)) {
                throw new IllegalArgumentException("Invalid fracture geometry");
            }
            Mesh mesh = fracturedDoorMeshes.remove(key);
            if (count == 0) {
                if (mesh != null) mesh.dispose();
                mesh = null;
            } else if (!sameFractureGeometry(key, data, offset, count) || mesh == null) {
                if (mesh == null || mesh.getMaxVertices() < count / STRIDE) {
                    if (mesh != null) mesh.dispose();
                    mesh = createDynamicWorldMesh(count / STRIDE);
                }
                uploadVertices(mesh, data, offset, count);
            }
            next.put(key, mesh);
            offset += count;
        }
        clearFractureMeshes();
        fracturedDoorMeshes.putAll(next);
        lastFractureData = data;
    }

    private boolean sameFractureGeometry(long key, float[] data, int offset, int count) {
        if (lastFractureData == null) return false;
        for (int i = 0; i + STRIDE <= lastFractureData.length;) {
            long previousKey = doorKey(lastFractureData[i], lastFractureData[i + 1]);
            int previousCount = (int)lastFractureData[i + 2];
            i += STRIDE;
            if (previousKey == key) {
                if (previousCount != count) return false;
                for (int n = 0; n < count; n++) {
                    if (lastFractureData[i + n] != data[offset + n]) return false;
                }
                return true;
            }
            i += previousCount;
        }
        return false;
    }

    private void drawDoorPanels(GL30 gl, float[] panelData, Vector3 flashPosition, float flash,
                                Vector3 lampPosition, Vector3 lampDirection, float lampIntensity) {
        if (panelData.length == 0) {
            return;
        }
        boolean cullingWasEnabled = gl.glIsEnabled(GL30.GL_CULL_FACE);
        gl.glDisable(GL30.GL_CULL_FACE);
        worldShader.bind();
        try {
            for (int offset = 0; offset + RustFpsBridge.DOOR_PANEL_FLOAT_STRIDE <= panelData.length;
                 offset += RustFpsBridge.DOOR_PANEL_FLOAT_STRIDE) {
                float centerX = panelData[offset];
                float centerY = panelData[offset + 1];
                float bottom = panelData[offset + 2];
                float top = panelData[offset + 3];
                boolean alongY = panelData[offset + 4] > 0.5f;
                float open = clamp(panelData[offset + 5], 0.0f, 1.0f);
                float shift = 0.88f * open;
                float x = centerX + (alongY ? 0.0f : shift);
                float y = centerY + (alongY ? shift : 0.0f);
                float height = Math.max(0.1f, top - bottom);

                doorModelMatrix.setToTranslation(x, y, bottom);
                // The source panel is authored with its length on local X and
                // thickness on local Y. Scaling alone cannot exchange those axes:
                // doing so only shrinks local X and enlarges local Y, producing a
                // nearly square leaf. Rotate the whole local basis first, then
                // apply one consistent width/thickness scale in that basis.
                // alongY=true spans world Y (perpendicular to an east/west passage).
                if (alongY) {
                    doorModelMatrix.rotate(0.0f, 0.0f, 1.0f, 90.0f);
                }
                doorModelMatrix.scale(0.85f, 0.14f, height);
                setWorldUniforms(worldCamera, flashPosition, flash, lampPosition, lampDirection,
                        lampIntensity, 0.075f, doorModelMatrix);
                long key = doorKey(centerX, centerY);
                if (fracturedDoorMeshes.containsKey(key)) {
                    Mesh damaged = fracturedDoorMeshes.get(key);
                    if (damaged != null) damaged.render(worldShader, GL20.GL_TRIANGLES);
                } else {
                    doorPanelMesh.render(worldShader, GL20.GL_TRIANGLES);
                }
            }
        } finally {
            if (cullingWasEnabled) {
                gl.glEnable(GL30.GL_CULL_FACE);
            }
        }
    }

    private void drawDzekBody(RustFpsBridge bridge, GL30 gl, float[] frame) {
        if (dzekBodyMesh == null) {
            float[] vertices = bridge.dzekBodyVertices();
            if (vertices == null || vertices.length == 0 || vertices.length % (STRIDE * 3) != 0
                    || vertices.length > 8192 * 3 * STRIDE) return;
            dzekBodyMesh = createWorldMesh(vertices.length / STRIDE);
            uploadVertices(dzekBodyMesh, vertices, vertices.length);
        }
        System.arraycopy(frame, 5, dzekBodyMatrix.val, 0, 16);
        boolean culling = gl.glIsEnabled(GL30.GL_CULL_FACE);
        gl.glDisable(GL30.GL_CULL_FACE);
        try {
            worldShader.bind();
            setWorldUniforms(worldCamera, flashPosition, 0f, flashlightPosition,
                    Vector3.Y, 0f, 0f, dzekBodyMatrix);
            // Use the same color-preserving paw material with world-camera
            // projection and depth; no separate body texture or shader.
            worldShader.setUniformf("u_viewmodelPass", bridge.hasFieldOperator() ? 2f : 1f);
            worldShader.setUniformf("u_fieldBody", bridge.hasFieldOperator() ? 1f : 0f);
            worldShader.setUniformf("u_townTime", postTime);
            (black_Wolf_Dzek == null ? itemTexture : black_Wolf_Dzek).bind(5);
            worldShader.setUniformi("u_black_Wolf_Dzek", 5);
            worldShader.setUniformi("u_dzekAtlasReady", black_Wolf_Dzek != null ? 1 : 0);
            dzekBodyMesh.render(worldShader, GL20.GL_TRIANGLES);
        } finally {
            worldShader.setUniformf("u_fieldBody", 0f);
            worldShader.setUniformf("u_viewmodelPass", 0f);
            if (culling) gl.glEnable(GL30.GL_CULL_FACE);
        }
    }

    private void drawMoonBoss(RustFpsBridge bridge, GL30 gl) {
        float[] pose = bridge.moonBossPalette();
        if (pose == null) return;
        drawDzekRig(gl, pose, pose[RustFpsBridge.MOON_GLOW], false,
                (pose[RustFpsBridge.MOON_ACTION] == 38 || pose[RustFpsBridge.MOON_ACTION] == 49) ? pose[RustFpsBridge.MOON_PROGRESS]
                        : pose[RustFpsBridge.MOON_ACTION] == 39 ? -pose[RustFpsBridge.MOON_PROGRESS] : 0f);
    }

    private void drawFreeDzek(GL30 gl) {
        int cell = freeDzekCell;
        float x = cell % levelSnapshot.width + 0.5f, y = cell / levelSnapshot.width + 0.5f;
        float z = levelSnapshot.floorHeights[cell];
        if (!worldCamera.frustum.sphereInFrustum(x, y, z + 1f, 1.8f)) return;
        if (RustFpsBridge.nativeFreeDzekPose(x, y, z, postTime, freeDzekPose))
            drawDzekRig(gl, freeDzekPose, 0f, true, 0f);
    }

    private void drawDzekRig(GL30 gl, float[] pose, float glow, boolean freed, float departure) {
        if (moonBossMesh == null) {
            float[] vertices = RustFpsBridge.freeDzekVertices();
            if (vertices == null || vertices.length == 0 || vertices.length % (STRIDE * 3) != 0
                    || vertices.length > 65535 * STRIDE) return;
            moonBossMesh = createWorldMesh(vertices.length / STRIDE);
            uploadVertices(moonBossMesh, vertices, vertices.length);
        }

        // Joint matrices already include Rust's world transform. The rig is a
        // two-sided opaque mesh without the foreground sword's inverted hull.
        gl.glDisable(GL30.GL_CULL_FACE);
        try {
            jackShader.bind();
            jackShader.setUniformi("u_moonRig", 1);
            jackShader.setUniformf("u_eye", worldCamera.position);
            jackShader.setUniformf("u_charge", glow);
            jackShader.setUniformi("u_freedDzek", freed ? 1 : 0);
            jackShader.setUniformf("u_departure", departure);
            jackShader.setUniformf("u_blindness", blindnessFog);
            bindRig(bladeAtlas, worldCamera, identityMatrix, pose, 0);
            moonBossMesh.render(jackShader, GL20.GL_TRIANGLES);
        } finally {
            gl.glEnable(GL30.GL_CULL_FACE);
        }
    }

    private void drawSkinned(GL30 gl, int vertexCount, float[] vertices, int paletteOffset, Texture atlas) {
        // Back-face culling is essential for the black inverted hull.
        gl.glEnable(GL30.GL_CULL_FACE);
        gl.glCullFace(GL30.GL_BACK);
        gl.glFrontFace(GL30.GL_CCW);
        jackShader.bind();
        jackShader.setUniformi("u_moonRig", 0);
        bindRig(atlas, weaponCamera, modelMatrix, vertices, paletteOffset);
        weaponMesh.render(jackShader, GL20.GL_TRIANGLES, 0, vertexCount);
    }

    private void bindRig(Texture atlas, PerspectiveCamera camera, Matrix4 model,
                         float[] vertices, int paletteOffset) {
        (black_Wolf_Dzek == null ? atlas : black_Wolf_Dzek).bind(5);
        atlas.bind(0);
        jackShader.setUniformi("u_atlas", 0);
        jackShader.setUniformi("u_black_Wolf_Dzek", 5);
        jackShader.setUniformi("u_dzekAtlasReady", black_Wolf_Dzek != null ? 1 : 0);
        jackShader.setUniformMatrix("u_projViewTrans", camera.combined);
        jackShader.setUniformMatrix("u_model", model);
        jackShader.setUniformMatrix4fv("u_joints[0]", vertices, paletteOffset,
                RustFpsBridge.GPU_VIEWMODEL_METADATA_FLOATS - 3);
    }

    private void drawWeaponMesh(int vertexCount, Vector3 flashPosition, float flash,
                                Vector3 lampPosition, Vector3 lampDirection, float lampIntensity) {
        GL30 gl = Gdx.gl30;
        boolean cullingWasEnabled = gl.glIsEnabled(GL30.GL_CULL_FACE);
        // Imported GLB nodes contain mixed winding. Keep depth testing, but
        // draw the close viewmodel double-sided so the rifle and paws stay solid.
        gl.glDisable(GL30.GL_CULL_FACE);
        worldShader.bind();
        try {
            setWorldUniforms(weaponCamera, flashPosition, flash, lampPosition, lampDirection,
                    lampIntensity, 0.0f, modelMatrix);
            (black_Wolf_Dzek == null ? itemTexture : black_Wolf_Dzek).bind(5);
            worldShader.setUniformi("u_black_Wolf_Dzek", 5);
            worldShader.setUniformi("u_dzekAtlasReady", black_Wolf_Dzek != null ? 1 : 0);
            itemTexture.bind(0);
            weaponMesh.render(worldShader, GL20.GL_TRIANGLES, 0, vertexCount);
        } finally {
            if (cullingWasEnabled) {
                gl.glEnable(GL30.GL_CULL_FACE);
            }
        }
    }

    private void setSceneLight(ShaderProgram shader) {
        shader.setUniformf("u_flashlightRange", flashlightRange);
        shader.setUniformf("u_dzekDawn", freeDzekPose != null && townLightmap != null ? 1f : 0f);
        shader.setUniformf("u_dungeonScale", 0f, 0f);
        if (dungeonLightmap != null) {
            shader.setUniformi("u_townLight", 4);
            shader.setUniformf("u_dungeonScale", 1f / levelSnapshot.width, 1f / levelSnapshot.height);
            shader.setUniformf("u_townTime", postTime);
            dungeonLightmap.bind(4);
            Gdx.gl.glActiveTexture(GL20.GL_TEXTURE0);
        }
        if (townLightmap != null) {
            shader.setUniformi("u_townLight", 4);
            shader.setUniformf("u_townScale", 1f / levelSnapshot.width, 1f / levelSnapshot.height);
            shader.setUniformf("u_townTime", postTime);
        }
    }

    private void setWorldUniforms(PerspectiveCamera camera, Vector3 flashPosition,
                                  float flash, Vector3 lampPosition, Vector3 lampDirection,
                                  float lampIntensity, float fogDensity, Matrix4 model) {
        worldShader.setUniformMatrix("u_projViewTrans", camera.combined);
        worldShader.setUniformMatrix("u_view", camera.view);
        worldShader.setUniformMatrix("u_model", model);
        worldShader.setUniformf("u_cameraPos",
                camera.position.x, camera.position.y, camera.position.z);
        if (freeDzekPose != null && townLightmap != null)
            worldShader.setUniformf("u_sunDirection", -0.92f, 0.25f, 0.16f);
        else worldShader.setUniformf("u_sunDirection", -0.34f, 0.46f, 0.82f);
        worldShader.setUniformf("u_fogColor", 0.008f, 0.010f, 0.014f);
        worldShader.setUniformf("u_fogDensity", camera == worldCamera
                ? Math.max(highlandTown ? Math.min(fogDensity, 0.023f) : fogDensity, blindnessFog) : fogDensity);
        worldShader.setUniformf("u_flashPos",
                flashPosition.x, flashPosition.y, flashPosition.z);
        worldShader.setUniformf("u_flashColor", 1.0f, 0.34f, 0.12f);
        worldShader.setUniformf("u_flashRadius", 3.8f);
        worldShader.setUniformf("u_flashIntensity", flash);
        worldShader.setUniformf("u_flashlightPos",
                lampPosition.x, lampPosition.y, lampPosition.z);
        worldShader.setUniformf("u_flashlightDirection",
                lampDirection.x, lampDirection.y, lampDirection.z);
        worldShader.setUniformf("u_flashlightColor", 1.00f, 0.78f, 0.58f);
        worldShader.setUniformf("u_flashlightIntensity", lampIntensity);
        setSceneLight(worldShader);
        worldShader.setUniformf("u_viewmodelPass", camera == weaponCamera ? 1.0f : 0.0f);
        worldShader.setUniformf("u_redMoon", 0.0f);
        worldShader.setUniformf("u_useTileAtlas", 0.0f);
        worldShader.setUniformi("u_tileAtlas", 0);
    }

    private void updateCamera(float[] state, float[] inspection, int width, int height) {
        float yaw = inspection == null ? state[RustFpsBridge.RENDER_CAMERA_YAW] : inspection[3];
        float pitch = clamp(inspection == null ? state[RustFpsBridge.RENDER_CAMERA_PITCH] : inspection[4], -1.48f, 1.48f);
        float sinYaw = (float)Math.sin(yaw);
        float cosYaw = (float)Math.cos(yaw);
        float sinPitch = (float)Math.sin(pitch);
        float cosPitch = (float)Math.cos(pitch);

        // Keep the render basis identical to the Rust controller convention:
        // yaw zero looks along +Y, camera-right is +X, and world-up is +Z.
        // Derive up from right x forward so it cannot accidentally point down.
        cameraDirection.set(
                sinYaw * cosPitch,
                cosYaw * cosPitch,
                sinPitch).nor();
        right.set(cosYaw, -sinYaw, 0.0f).nor();
        up.set(right).crs(cameraDirection).nor();
        float roll = inspection == null ? state[RustFpsBridge.RENDER_CAMERA_ROLL] : 0f;
        up.rotate(cameraDirection, (float)Math.toDegrees(roll)).nor();

        worldCamera.viewportWidth = width;
        worldCamera.viewportHeight = height;
        // The project camera convention specifies a vertical 72-degree FOV.
        // Keep it constant across landscape aspect ratios.
        worldCamera.fieldOfView = 72.0f;
        worldCamera.near = 0.05f;
        worldCamera.far = redMoon ? 110.0f : highlandTown ? 390.0f : 48.0f;
        // Apply Rust's bodycam lateral sway along the actual camera-right
        // basis so the world and the attached AK/paws share the same offset.
        right.set(cameraDirection).crs(up).nor();
        if (inspection == null) {
            worldCamera.position.set(
                    state[RustFpsBridge.RENDER_CAMERA_POSITION_X],
                    state[RustFpsBridge.RENDER_CAMERA_POSITION_Y],
                    state[RustFpsBridge.RENDER_CAMERA_POSITION_Z])
                    .mulAdd(right, state[RustFpsBridge.RENDER_CAMERA_OFFSET_X]);
        } else {
            worldCamera.position.set(inspection[0], inspection[1], inspection[2]);
        }
        worldCamera.direction.set(cameraDirection);
        worldCamera.up.set(up);
        worldCamera.update();

    }

    private void configureWeaponCamera(int width, int height, float[] state) {
        weaponCamera.viewportWidth = width;
        weaponCamera.viewportHeight = height;
        // Match the requested vertical FOV for the foreground weapon camera.
        weaponCamera.fieldOfView = 72.0f;
        weaponCamera.near = 0.05f;
        weaponCamera.far = 12.0f;
        weaponCamera.position.set(worldCamera.position);
        weaponCamera.direction.set(worldCamera.direction);
        weaponCamera.up.set(worldCamera.up);
        weaponCamera.update();
    }

    private void copyRustViewmodelMatrix(float[] state) {
        System.arraycopy(state, RustFpsBridge.VIEWMODEL_MATRIX_START, modelMatrix.val, 0,
                RustFpsBridge.VIEWMODEL_MATRIX_FLOATS);
        float[] values = modelMatrix.val;
        axisX.set(values[Matrix4.M00], values[Matrix4.M10], values[Matrix4.M20]);
    }

    private void drawChallengeBoundary(GL30 gl, float[] vertices) {
        if (uploadedChallenge != vertices) {
            if (challengeMesh != null) challengeMesh.dispose();
            challengeMesh = null;
            uploadedChallenge = vertices;
            if (vertices.length >= 6 * BEAM_VERTEX_STRIDE) {
                challengeMesh = new Mesh(true, vertices.length / BEAM_VERTEX_STRIDE, 0,
                        new VertexAttribute(VertexAttributes.Usage.Position, 3, "a_position"),
                        new VertexAttribute(VertexAttributes.Usage.ColorUnpacked, 4, "a_color"));
                uploadVertices(challengeMesh, vertices, vertices.length);
            }
        }
        if (challengeMesh != null) drawAdditive(gl, challengeMesh, vertices.length);
    }

    private float[] gateVertices;

    private void drawWaygate(GL30 gl, RustFpsBridge bridge) {
        if (levelSnapshot == null || bridge.waygate() < 0) return;
        int cell = com.shatteredpixel.shatteredpixeldungeon.Dungeon.level.exit();
        if (cell <= 0 || cell >= levelSnapshot.floorHeights.length
                || com.shatteredpixel.shatteredpixeldungeon.Dungeon.level.map[cell] == com.shatteredpixel.shatteredpixeldungeon.levels.Terrain.LOCKED_EXIT) return;
        float x = cell % levelSnapshot.width + .5f, y = cell / levelSnapshot.width + .5f;
        float z = levelSnapshot.floorHeights[cell];
        if (worldCamera.position.dst2(x,y,z) > 24*24) return;
        if (gateVertices == null) gateVertices = new float[1024 * BEAM_VERTEX_STRIDE];
        int n = RustFpsBridge.nativeGateFx(x,y,z,postTime,gateVertices);
        if (n <= 0 || n > gateVertices.length || n % (BEAM_VERTEX_STRIDE*3) != 0) return;
        uploadVertices(flashlightBeamMesh, gateVertices, n);
        drawAdditive(gl, flashlightBeamMesh, n);
    }

    private void drawMoonFx(GL30 gl, RustFpsBridge bridge) {
        Vector3 eye = worldCamera.position;
        int count = bridge.moonFx(eye.x, eye.y, eye.z, worldCamera.combined.val,
                worldCamera.viewportWidth / worldCamera.viewportHeight, cuts, moonFxVertices);
        if (count <= 0 || count > moonFxVertices.length || count % (BEAM_VERTEX_STRIDE * 3) != 0) return;
        // This streaming VBO is reused by the subsequent flashlight and tracer
        // passes. No extra shader, texture or per-frame allocations.
        uploadVertices(flashlightBeamMesh, moonFxVertices, count);
        drawAdditive(gl, flashlightBeamMesh, count);
    }

    private void drawAdditive(GL30 gl, Mesh mesh, int floatCount) {
        boolean culling = gl.glIsEnabled(GL30.GL_CULL_FACE);
        gl.glEnable(GL30.GL_BLEND);
        gl.glBlendFunc(GL30.GL_SRC_ALPHA, GL30.GL_ONE);
        gl.glDepthMask(false);
        gl.glDisable(GL30.GL_CULL_FACE);
        beamShader.bind();
        try {
            beamShader.setUniformMatrix("u_projViewTrans", worldCamera.combined);
            beamShader.setUniformf("u_intensity", 1f);
            mesh.render(beamShader, GL20.GL_TRIANGLES, 0, floatCount / BEAM_VERTEX_STRIDE);
        } finally {
            gl.glDepthMask(true);
            gl.glDisable(GL30.GL_BLEND);
            if (culling) gl.glEnable(GL30.GL_CULL_FACE);
        }
    }

    private void drawFlashlightBeam(GL30 gl, Vector3 origin, Vector3 direction, float intensity) {
        int floatCount = buildFlashlightBeamVertices(origin, direction, intensity);
        if (floatCount <= 0) {
            return;
        }
        uploadVertices(flashlightBeamMesh, flashlightBeamVertices, floatCount);
        boolean cullingWasEnabled = gl.glIsEnabled(GL30.GL_CULL_FACE);
        gl.glEnable(GL30.GL_BLEND);
        gl.glBlendFunc(GL30.GL_SRC_ALPHA, GL30.GL_ONE);
        gl.glDepthMask(false);
        gl.glDisable(GL30.GL_CULL_FACE);
        beamShader.bind();
        try {
            beamShader.setUniformMatrix("u_projViewTrans", worldCamera.combined);
            beamShader.setUniformf("u_intensity", 1.0f);
            flashlightBeamMesh.render(beamShader, GL20.GL_TRIANGLES,
                    0, floatCount / BEAM_VERTEX_STRIDE);
        } finally {
            gl.glDepthMask(true);
            gl.glDisable(GL30.GL_BLEND);
            if (cullingWasEnabled) {
                gl.glEnable(GL30.GL_CULL_FACE);
            }
        }
    }

    /**
     * Draw simulated hostile projectiles and the player's cosmetic hitscan tracer.
     * Player firearm damage is already resolved in Rust; only its visual head
     * moves from the muzzle to the fixed impact endpoint.
     */
    private void drawTracer(GL30 gl, float[] state) {
        int offset = 0;
        for (int index = 0; index < RustFpsBridge.MAX_PROJECTILE_VISUALS; index++) {
            int data = RustFpsBridge.PROJECTILE_RENDER_DATA_START
                    + index * RustFpsBridge.PROJECTILE_RENDER_DATA_STRIDE;
            float intensity = clamp(state[data + 6], 0.0f, 1.0f);
            float projectileSpeed = state[data + 7];
            if (intensity <= 0.01f || Float.isNaN(projectileSpeed)
                    || Float.isInfinite(projectileSpeed) || projectileSpeed <= 0.0f) {
                continue;
            }

            tracerEnd.set(state[data], state[data + 1], state[data + 2]);
            beamUp.set(state[data + 3], state[data + 4], state[data + 5]);
            if (beamUp.len2() <= 0.000001f) {
                continue;
            }
            beamUp.nor();
            tracerHead.set(tracerEnd);
            float frameSeconds = Gdx.graphics.getDeltaTime();
            if (Float.isNaN(frameSeconds) || Float.isInfinite(frameSeconds) || frameSeconds <= 0.0f) {
                frameSeconds = 1.0f / 60.0f;
            }
            // Cover at least one render-frame of Rust projectile travel so fast
            // rounds stay visible instead of flickering as 7.5 cm pinpricks.
            float trailLength = clamp(projectileSpeed * frameSeconds * 1.25f, 0.32f, 1.8f);
            tracerTail.set(tracerEnd).mulAdd(beamUp, -trailLength);

            beamRight.set(beamUp).crs(worldCamera.direction);
            if (beamRight.len2() <= 0.000001f) {
                beamRight.set(worldCamera.up).crs(beamUp);
            }
            if (beamRight.len2() <= 0.000001f) {
                beamRight.set(1.0f, 0.0f, 0.0f);
            }
            beamRight.nor();

            if (offset + 12 * BEAM_VERTEX_STRIDE > flashlightBeamVertices.length) {
                break;
            }
            offset = appendTracerQuad(offset, tracerTail, tracerHead, 0.012f,
                    0.60f, 0.16f, 0.035f, intensity);
            offset = appendTracerQuad(offset, tracerTail, tracerHead, 0.0042f,
                    1.0f, 0.88f, 0.62f, intensity);
        }
        // Player hitscan tracer is an independent appended JNI record. The
        // existing projectile array above remains reserved for simulated hostile bolts.
        int shotTraceData = RustFpsBridge.SHOT_TRACER_DATA_START;
        float shotTraceIntensity = clamp(state[shotTraceData + 6], 0.0f, 1.0f);
        float shotTracerSpeed = state[shotTraceData + 7];
        if (shotTraceIntensity > 0.01f && !Float.isNaN(shotTracerSpeed)
                && !Float.isInfinite(shotTracerSpeed) && shotTracerSpeed > 0.0f) {
            tracerHead.set(state[shotTraceData], state[shotTraceData + 1],
                    state[shotTraceData + 2]);
            beamUp.set(state[shotTraceData + 3], state[shotTraceData + 4],
                    state[shotTraceData + 5]);
            if (beamUp.len2() > 0.000001f) {
                beamUp.nor();
                float frameSeconds = Gdx.graphics.getDeltaTime();
                if (Float.isNaN(frameSeconds) || Float.isInfinite(frameSeconds)
                        || frameSeconds <= 0.0f) {
                    frameSeconds = 1.0f / 60.0f;
                }
                float trailLength = clamp(shotTracerSpeed * frameSeconds * 1.25f,
                        0.32f, 1.8f);
                tracerTail.set(tracerHead).mulAdd(beamUp, -trailLength);
                beamRight.set(beamUp).crs(worldCamera.direction);
                if (beamRight.len2() <= 0.000001f) {
                    beamRight.set(worldCamera.up).crs(beamUp);
                }
                if (beamRight.len2() <= 0.000001f) {
                    beamRight.set(1.0f, 0.0f, 0.0f);
                }
                beamRight.nor();
                if (offset + 12 * BEAM_VERTEX_STRIDE <= flashlightBeamVertices.length) {
                    offset = appendTracerQuad(offset, tracerTail, tracerHead, 0.012f,
                            0.60f, 0.16f, 0.035f, shotTraceIntensity);
                    offset = appendTracerQuad(offset, tracerTail, tracerHead, 0.0042f,
                            1.0f, 0.88f, 0.62f, shotTraceIntensity);
                }
            }
        }
        if (offset == 0) {
            return;
        }
        uploadVertices(flashlightBeamMesh, flashlightBeamVertices, offset);

        boolean cullingWasEnabled = gl.glIsEnabled(GL30.GL_CULL_FACE);
        gl.glEnable(GL30.GL_BLEND);
        gl.glBlendEquation(GL30.GL_FUNC_ADD);
        gl.glBlendFunc(GL30.GL_ONE, GL30.GL_ONE);
        gl.glDepthMask(false);
        gl.glDisable(GL30.GL_CULL_FACE);
        beamShader.bind();
        try {
            beamShader.setUniformMatrix("u_projViewTrans", worldCamera.combined);
            beamShader.setUniformf("u_intensity", 1.0f);
            flashlightBeamMesh.render(beamShader, GL20.GL_TRIANGLES, 0,
                    offset / BEAM_VERTEX_STRIDE);
        } finally {
            gl.glDepthMask(true);
            gl.glDisable(GL30.GL_BLEND);
            if (cullingWasEnabled) {
                gl.glEnable(GL30.GL_CULL_FACE);
            }
        }
    }

    /** Depth-tested dust and a brief hot centre, both anchored at the Rust contact. */
    private int appendPelletImpacts(float[] state) {
        int debris = Math.max(0, Math.min(RustFpsBridge.DEBRIS_CAPACITY, (int)state[RustFpsBridge.DEBRIS_COUNT]));
        int header = RustFpsBridge.DEBRIS_START + debris * RustFpsBridge.DEBRIS_STRIDE;
        int count = Math.min(RustFpsBridge.MAX_PELLET_IMPACTS, (int)state[header]);
        if (count <= 0) return 0;
        float life = clamp(state[header + 1], 0f, 1f);
        float heat = clamp((life - 0.76f) * 4.2f, 0f, 1f);
        float pixelScale = 2f / (worldCamera.viewportHeight * worldCamera.projection.val[Matrix4.M11]);
        impactSparkBasisRight.set(worldCamera.direction).crs(worldCamera.up).nor();
        int offset = 0;
        for (int i = 0; i < count; i++) {
            int p = header + RustFpsBridge.PELLET_FX_HEADER + i * RustFpsBridge.PELLET_FX_STRIDE;
            muzzleFlashCenter.set(state[p], state[p + 1], state[p + 2]);
            float depth = impactSparkDirection.set(muzzleFlashCenter).sub(worldCamera.position)
                    .dot(worldCamera.direction);
            if (depth <= worldCamera.near || depth >= worldCamera.far) continue;
            // A tiny depth bias keeps the centre visible on a coplanar wall.
            muzzleFlashCenter.mulAdd(worldCamera.direction, -0.008f);
            float pixel = depth * pixelScale;
            // Bound the footprint in the 480-wide scene buffer even at a distance.
            float radius = clamp(0.025f, 1.45f * pixel, 2.1f * pixel);
            offset = appendPelletDisc(offset, radius * (2.6f - 1.1f * life),
                    0.86f, 0.67f, 0.47f, 0.55f * life);
            offset = appendPelletDisc(offset, radius, 0.03f + heat * 0.97f,
                    0.02f + heat * 0.82f, 0.016f + heat * 0.57f, Math.min(1f, life * 3f));
        }
        return offset;
    }

    private int appendPelletDisc(int offset, float radius, float red, float green, float blue, float alpha) {
        impactSparkStart.set(muzzleFlashCenter).mulAdd(impactSparkBasisRight, radius);
        for (int edge = 0; edge < 4; edge++) {
            Vector3 axis = (edge & 1) == 0 ? worldCamera.up : impactSparkBasisRight;
            impactSparkEnd.set(muzzleFlashCenter).mulAdd(axis, edge == 0 || edge == 3 ? radius : -radius);
            offset = putBeamVertex(flashlightBeamVertices, offset,
                    muzzleFlashCenter.x, muzzleFlashCenter.y, muzzleFlashCenter.z, red, green, blue, alpha);
            offset = putBeamVertex(flashlightBeamVertices, offset,
                    impactSparkStart.x, impactSparkStart.y, impactSparkStart.z, red, green, blue, 0f);
            offset = putBeamVertex(flashlightBeamVertices, offset,
                    impactSparkEnd.x, impactSparkEnd.y, impactSparkEnd.z, red, green, blue, 0f);
            impactSparkStart.set(impactSparkEnd);
        }
        return offset;
    }

    /** Both effects use the same alpha blend and a single preallocated mesh. */
    private void drawCasingsAndPelletImpacts(GL30 gl, float[] state) {
        int offset = appendPelletImpacts(state);
        for (int index = 0; index < RustFpsBridge.MAX_RENDERED_CASINGS; index++) {
            int data = RustFpsBridge.CASING_RENDER_DATA_START
                    + index * RustFpsBridge.CASING_RENDER_DATA_STRIDE;
            float life = clamp(state[data + 6], 0.0f, 1.0f);
            if (life <= 0.01f) {
                continue;
            }

            float hull = state[data + 7];
            float length = hull > 0.5f ? 0.074f : 0.052f;
            float radius = hull > 0.5f ? 0.0055f : 0.0038f;
            float fade = clamp(life * 4.0f, 0.0f, 1.0f);
            tracerHead.set(state[data], state[data + 1], state[data + 2]);
            beamUp.set(state[data + 3], state[data + 4], state[data + 5]);
            if (beamUp.len2() <= 0.000001f) {
                beamUp.set(0.0f, 0.0f, 1.0f);
            } else {
                beamUp.nor();
            }
            tracerTail.set(tracerHead).mulAdd(beamUp, -length * 0.5f);
            tracerEnd.set(tracerHead).mulAdd(beamUp, length * 0.5f);

            beamRight.set(beamUp).crs(worldCamera.direction);
            if (beamRight.len2() <= 0.000001f) {
                beamRight.set(worldCamera.up).crs(beamUp);
            }
            if (beamRight.len2() <= 0.000001f) {
                beamRight.set(1.0f, 0.0f, 0.0f);
            }
            beamRight.nor();

            // First face gives the casing its dark brass body.
            offset = appendTracerQuad(offset, tracerTail, tracerEnd, radius,
                    0.40f, 0.25f, 0.075f, fade);
            // A crossed narrow face catches the flashlight without a glow effect.
            beamRight.set(beamUp).crs(worldCamera.up);
            if (beamRight.len2() <= 0.000001f) {
                beamRight.set(1.0f, 0.0f, 0.0f);
            }
            beamRight.nor();
            offset = appendTracerQuad(offset, tracerTail, tracerEnd, radius * 0.48f,
                    0.72f, 0.53f, 0.22f, fade * 0.88f);
        }
        if (offset == 0) {
            return;
        }

        uploadVertices(flashlightBeamMesh, flashlightBeamVertices, offset);
        boolean cullingWasEnabled = gl.glIsEnabled(GL30.GL_CULL_FACE);
        gl.glEnable(GL30.GL_BLEND);
        gl.glBlendEquation(GL30.GL_FUNC_ADD);
        gl.glBlendFunc(GL30.GL_SRC_ALPHA, GL30.GL_ONE_MINUS_SRC_ALPHA);
        gl.glDepthMask(false);
        gl.glDisable(GL30.GL_CULL_FACE);
        beamShader.bind();
        try {
            beamShader.setUniformMatrix("u_projViewTrans", worldCamera.combined);
            beamShader.setUniformf("u_intensity", 1.0f);
            flashlightBeamMesh.render(beamShader, GL20.GL_TRIANGLES, 0,
                    offset / BEAM_VERTEX_STRIDE);
        } finally {
            gl.glDepthMask(true);
            gl.glDisable(GL30.GL_BLEND);
            if (cullingWasEnabled) {
                gl.glEnable(GL30.GL_CULL_FACE);
            }
        }
    }

    private void drawImpactSparks(GL30 gl, float[] state) {
        int data = RustFpsBridge.IMPACT_FX_DATA_START;
        float intensity = clamp(state[data + 3], 0.0f, 1.0f);
        if (intensity <= 0.01f) {
            return;
        }

        // The burst is a visual-only camera-facing fan at the authoritative
        // Rust impact point. Its direction is deterministic, so it allocates
        // nothing and remains stable across frames.
        muzzleFlashCenter.set(state[data], state[data + 1], state[data + 2])
                .mulAdd(worldCamera.direction, -0.008f);
        impactSparkBasisRight.set(worldCamera.direction).crs(worldCamera.up);
        if (impactSparkBasisRight.len2() <= 0.000001f) {
            impactSparkBasisRight.set(1.0f, 0.0f, 0.0f);
        }
        impactSparkBasisRight.nor();
        impactSparkBasisUp.set(impactSparkBasisRight).crs(worldCamera.direction).nor();

        float age = 1.0f - intensity;
        float travel = age * 0.10f;
        float streakLength = 0.018f + intensity * 0.040f;
        float phase = (muzzleFlashCenter.x * 0.73f + muzzleFlashCenter.y * 0.41f) * 0.37f;
        int offset = 0;
        for (int i = 0; i < 6; i++) {
            float angle = phase + i * 1.04719755f;
            float cosine = (float)Math.cos(angle);
            float sine = (float)Math.sin(angle);
            impactSparkDirection.set(impactSparkBasisRight).scl(cosine)
                    .mulAdd(impactSparkBasisUp, sine);
            impactSparkStart.set(muzzleFlashCenter)
                    .mulAdd(impactSparkDirection, travel);
            impactSparkEnd.set(impactSparkStart)
                    .mulAdd(impactSparkDirection, streakLength * (0.70f + 0.30f * (i & 1)));

            beamUp.set(impactSparkEnd).sub(impactSparkStart).nor();
            beamRight.set(beamUp).crs(worldCamera.direction);
            if (beamRight.len2() <= 0.000001f) {
                beamRight.set(worldCamera.up).crs(beamUp);
            }
            if (beamRight.len2() <= 0.000001f) {
                beamRight.set(1.0f, 0.0f, 0.0f);
            }
            beamRight.nor();

            offset = appendTracerQuad(offset, impactSparkStart, impactSparkEnd, 0.0028f,
                    1.0f, 0.31f, 0.045f, intensity * 0.82f);
            offset = appendTracerQuad(offset, impactSparkStart, impactSparkEnd, 0.00075f,
                    1.0f, 0.88f, 0.58f, intensity);
        }
        if (offset == 0) {
            return;
        }
        uploadVertices(flashlightBeamMesh, flashlightBeamVertices, offset);

        boolean cullingWasEnabled = gl.glIsEnabled(GL30.GL_CULL_FACE);
        gl.glEnable(GL30.GL_BLEND);
        gl.glBlendEquation(GL30.GL_FUNC_ADD);
        gl.glBlendFunc(GL30.GL_ONE, GL30.GL_ONE);
        gl.glDepthMask(false);
        gl.glDisable(GL30.GL_CULL_FACE);
        beamShader.bind();
        try {
            beamShader.setUniformMatrix("u_projViewTrans", worldCamera.combined);
            beamShader.setUniformf("u_intensity", 1.0f);
            flashlightBeamMesh.render(beamShader, GL20.GL_TRIANGLES, 0,
                    offset / BEAM_VERTEX_STRIDE);
        } finally {
            gl.glDepthMask(true);
            gl.glDisable(GL30.GL_BLEND);
            if (cullingWasEnabled) {
                gl.glEnable(GL30.GL_CULL_FACE);
            }
        }
    }

    private int appendTracerQuad(int offset, Vector3 start, Vector3 end, float halfWidth,
                                 float red, float green, float blue, float intensity) {
        offset = putTracerVertex(offset, start, 1.0f, halfWidth,
                red, green, blue, intensity);
        offset = putTracerVertex(offset, end, 1.0f, halfWidth,
                red, green, blue, intensity);
        offset = putTracerVertex(offset, end, -1.0f, halfWidth,
                red, green, blue, intensity);
        offset = putTracerVertex(offset, start, 1.0f, halfWidth,
                red, green, blue, intensity);
        offset = putTracerVertex(offset, end, -1.0f, halfWidth,
                red, green, blue, intensity);
        return putTracerVertex(offset, start, -1.0f, halfWidth,
                red, green, blue, intensity);
    }

    private int putTracerVertex(int offset, Vector3 centre, float sideSign, float halfWidth,
                                float red, float green, float blue, float intensity) {
        flashlightBeamVertices[offset] = centre.x + beamRight.x * sideSign * halfWidth;
        flashlightBeamVertices[offset + 1] = centre.y + beamRight.y * sideSign * halfWidth;
        flashlightBeamVertices[offset + 2] = centre.z + beamRight.z * sideSign * halfWidth;
        flashlightBeamVertices[offset + 3] = red * intensity;
        flashlightBeamVertices[offset + 4] = green * intensity;
        flashlightBeamVertices[offset + 5] = blue * intensity;
        flashlightBeamVertices[offset + 6] = 1.0f;
        return offset + BEAM_VERTEX_STRIDE;
    }

    private int buildFlashlightBeamVertices(Vector3 origin, Vector3 direction, float intensity) {
        beamRight.set(direction).crs(beamWorldUp);
        if (beamRight.len2() < 0.000001f) {
            beamRight.set(1.0f, 0.0f, 0.0f);
        }
        beamRight.nor();
        beamUp.set(beamRight).crs(direction).nor();

        int offset = 0;
        for (int slice = 0; slice < BEAM_SLICES; slice++) {
            float distance = 0.65f + slice * 0.72f;
            if (distance >= flashlightRange) break;
            float nearFade = smoothStep(0.20f, 1.35f, distance);
            float farFade = 1.0f - smoothStep(7.1f, 8.9f, distance);
            float longitudinalFade = nearFade * farFade;
            float radius = distance * 0.15f;
            float alphaBase = 0.012f * longitudinalFade * intensity;
            float centreX = origin.x + direction.x * distance;
            float centreY = origin.y + direction.y * distance;
            float centreZ = origin.z + direction.z * distance;

            for (int band = 0; band < BEAM_RADIAL_BANDS; band++) {
                float innerRadius = radius * BEAM_RADII[band];
                float outerRadius = radius * BEAM_RADII[band + 1];
                float innerAlpha = alphaBase * BEAM_ALPHA[band];
                float outerAlpha = alphaBase * BEAM_ALPHA[band + 1];
                for (int segment = 0; segment < BEAM_SEGMENTS; segment++) {
                    float angleA = (float)(Math.PI * 2.0 * segment / BEAM_SEGMENTS);
                    float angleB = (float)(Math.PI * 2.0 * (segment + 1) / BEAM_SEGMENTS);
                    float cosA = (float)Math.cos(angleA);
                    float sinA = (float)Math.sin(angleA);
                    float cosB = (float)Math.cos(angleB);
                    float sinB = (float)Math.sin(angleB);

                    float ax0 = centreX + (beamRight.x * cosA + beamUp.x * sinA) * innerRadius;
                    float ay0 = centreY + (beamRight.y * cosA + beamUp.y * sinA) * innerRadius;
                    float az0 = centreZ + (beamRight.z * cosA + beamUp.z * sinA) * innerRadius;
                    float bx0 = centreX + (beamRight.x * cosB + beamUp.x * sinB) * innerRadius;
                    float by0 = centreY + (beamRight.y * cosB + beamUp.y * sinB) * innerRadius;
                    float bz0 = centreZ + (beamRight.z * cosB + beamUp.z * sinB) * innerRadius;
                    float ax1 = centreX + (beamRight.x * cosA + beamUp.x * sinA) * outerRadius;
                    float ay1 = centreY + (beamRight.y * cosA + beamUp.y * sinA) * outerRadius;
                    float az1 = centreZ + (beamRight.z * cosA + beamUp.z * sinA) * outerRadius;
                    float bx1 = centreX + (beamRight.x * cosB + beamUp.x * sinB) * outerRadius;
                    float by1 = centreY + (beamRight.y * cosB + beamUp.y * sinB) * outerRadius;
                    float bz1 = centreZ + (beamRight.z * cosB + beamUp.z * sinB) * outerRadius;

                    offset = putBeamVertex(flashlightBeamVertices, offset,
                            ax0, ay0, az0, innerAlpha);
                    offset = putBeamVertex(flashlightBeamVertices, offset,
                            ax1, ay1, az1, outerAlpha);
                    offset = putBeamVertex(flashlightBeamVertices, offset,
                            bx1, by1, bz1, outerAlpha);
                    offset = putBeamVertex(flashlightBeamVertices, offset,
                            ax0, ay0, az0, innerAlpha);
                    offset = putBeamVertex(flashlightBeamVertices, offset,
                            bx1, by1, bz1, outerAlpha);
                    offset = putBeamVertex(flashlightBeamVertices, offset,
                            bx0, by0, bz0, innerAlpha);
                }
            }
        }
        return offset;
    }

    private static int putBeamVertex(float[] output, int offset,
                                     float x, float y, float z, float alpha) {
        return putBeamVertex(output, offset, x, y, z, 0.92f, 0.62f, 0.34f, alpha);
    }

    private static int putBeamVertex(float[] output, int offset, float x, float y, float z,
                                     float red, float green, float blue, float alpha) {
        output[offset] = x;
        output[offset + 1] = y;
        output[offset + 2] = z;
        output[offset + 3] = red;
        output[offset + 4] = green;
        output[offset + 5] = blue;
        output[offset + 6] = alpha;
        return offset + BEAM_VERTEX_STRIDE;
    }

    private void drawMuzzleFlash(GL30 gl, Vector3 muzzlePosition, float intensity) {
        // A small camera-facing flame is anchored at the transformed GLB muzzle
        // socket, not at a guessed offset from the camera.
        muzzleFlashCenter.set(muzzlePosition).mulAdd(axisX, 0.055f);
        float width = 0.085f * (0.88f + intensity * 0.12f);
        float height = 0.060f * (0.88f + intensity * 0.12f);
        buildMuzzleFlashQuad(muzzleFlashCenter, width, height);
        uploadVertices(muzzleFlashMesh, muzzleFlashVertices, muzzleFlashVertices.length);

        boolean cullingWasEnabled = gl.glIsEnabled(GL30.GL_CULL_FACE);
        gl.glEnable(GL30.GL_BLEND);
        gl.glBlendFunc(GL30.GL_SRC_ALPHA, GL30.GL_ONE);
        gl.glDepthMask(false);
        gl.glDisable(GL30.GL_CULL_FACE);
        flashShader.bind();
        try {
            flashShader.setUniformMatrix("u_projViewTrans", weaponCamera.combined);
            flashShader.setUniformf("u_flashIntensity", intensity);
            flashShader.setUniformf("u_time", postTime);
            muzzleFlashMesh.render(flashShader, GL20.GL_TRIANGLES);
        } finally {
            gl.glDepthMask(true);
            gl.glDisable(GL30.GL_BLEND);
            if (cullingWasEnabled) {
                gl.glEnable(GL30.GL_CULL_FACE);
            }
        }
    }

    private void buildMuzzleFlashQuad(Vector3 centre, float width, float height) {
        // Two triangles, with UVs chosen so the shader keeps the white-hot core
        // in the centre and the orange flame at the feathered edge.
        int offset = 0;
        offset = putFlashVertex(offset, centre, -width, -height, 0.0f, 0.0f);
        offset = putFlashVertex(offset, centre, width, -height, 1.0f, 0.0f);
        offset = putFlashVertex(offset, centre, width, height, 1.0f, 1.0f);
        offset = putFlashVertex(offset, centre, -width, -height, 0.0f, 0.0f);
        offset = putFlashVertex(offset, centre, width, height, 1.0f, 1.0f);
        putFlashVertex(offset, centre, -width, height, 0.0f, 1.0f);
    }

    private int putFlashVertex(int offset, Vector3 centre,
                               float rightOffset, float upOffset, float u, float v) {
        muzzleFlashVertices[offset] = centre.x + right.x * rightOffset + up.x * upOffset;
        muzzleFlashVertices[offset + 1] = centre.y + right.y * rightOffset + up.y * upOffset;
        muzzleFlashVertices[offset + 2] = centre.z + right.z * rightOffset + up.z * upOffset;
        muzzleFlashVertices[offset + 3] = u;
        muzzleFlashVertices[offset + 4] = v;
        return offset + 5;
    }

    private static float smoothStep(float edge0, float edge1, float value) {
        float t = clamp((value - edge0) / Math.max(edge1 - edge0, 0.000001f), 0.0f, 1.0f);
        return t * t * (3.0f - 2.0f * t);
    }

    // A single reusable builder for all four articulated rigs. The local axes
    // match Agent::eye, including the displacement of the visor behind cover.
    private final GunRig gunRig = new GunRig();
    private static final class GunRig {
        private static final int BLACK = 0x191C21, WEB = 0x393D41, IRON = 0x54595A;
        private static final int LENS = 0xFB4828, FLASH = 0xFFBF66;
        private static final int[] FATIGUES = {0x595A50, 0x535E65, 0x635D54, 0x4C5056};
        private FloatBuilder out;
        private float x, y, fx, fy, lean, upright, fall;

        private void part(int color, float f, float l, float z, float a, float b, float c) {
            part(color, f, l, z, a, b, c, 0f, 0f);
        }

        // Chamfer helmet, cloth and plate edges. Reuse two octagonal rings.
        private final float[][] points = new float[16][3];
        private static final float[][] BEVEL = {
                {-.6f,-1},{.6f,-1},{1,-.6f},{1,.6f},{.6f,1},{-.6f,1},{-1,.6f},{-1,-.6f}
        };

        private void part(int color, float f, float l, float z, float a, float b, float c,
                          float rake, float skew) {
            boolean rounded = a>.051f && b>.051f && c>.014f;
            int count = rounded ? 8 : 4;
            float[][] p = points;
            for (int i = 0; i < count*2; i++) {
                float[] sign = rounded ? BEVEL[i%8] : BOX_SIGNS[i];
                float up = i<count ? -1f : 1f;
                float u = f + sign[0]*a + up*rake;
                float h = z + up*c;
                float v = l + sign[1]*b + up*skew
                        + lean*Math.min(1f, Math.max(0f,(h-.63f)/.56f));
                float d = u*upright - (h-.53f)*fall;
                p[i][0] = x + fx*d - fy*v;
                p[i][1] = y + fy*d + fx*v;
                p[i][2] = Math.max(.013f, h*upright + (.19f + u*.69f)*fall);
            }
            float red = (color >> 16)/255f, green = (color >> 8 & 255)/255f, blue = (color & 255)/255f;
            int start = out.size;
            for (int i = 0; i < count; i++) {
                int j = (i+1)%count;
                appendEnemyTriangle(out,p[i],p[j],p[j+count],red,green,blue);
                appendEnemyTriangle(out,p[i],p[j+count],p[i+count],red,green,blue);
                if (i>0 && j>0) {
                    appendEnemyTriangle(out,p[0],p[j],p[i],red,green,blue);
                    appendEnemyTriangle(out,p[count],p[i+count],p[j+count],red,green,blue);
                }
            }
            float material = color == LENS || color == FLASH ? .641f : .646f;
            for (int i = start+11; i < out.size; i += STRIDE) out.data[i] = material;
        }

        void append(FloatBuilder builder, float[] p, int k, int id) {
            out = builder;
            x = p[k]; y = p[k+1]; fx = p[k+2]; fy = p[k+3];
            lean = p[k+4];
            float stride = (float)Math.sin(p[k+5])*.145f;
            float reload = (float)Math.sin(p[k+7]*Math.PI/2.45f);
            boolean firing = p[k+6] > 0, fallen = p[k+10] > 0;
            upright = (float)Math.cos(p[k+10]*1.5707963f);
            fall = (float)Math.sin(p[k+10]*1.5707963f);
            int cloth = FATIGUES[id];
            float gun = 1.173f - .18f*reload + (firing ? .023f : 0);
            for (int i = -1; i <= 1; i += 2) {
                float step = (stride+.04f)*i;
                float knee = .065f+step*.69f;
                float lift = Math.max(0f,i*(float)Math.cos(p[k+5]))*.023f;
                part(BLACK, step+.028f, i*.131f, .074f+lift, .135f,.075f,.069f);
                part(cloth,(step+knee)*.5f,i*.129f,.249f+lift,.07f,.071f,.154f,(knee-step)*.5f,0);
                part(WEB,knee+.061f,i*.129f,.383f+lift,.038f,.071f,.068f);
                part(cloth,knee*.5f,i*.116f,.535f+lift*.5f,.095f,.086f,.162f,-knee*.5f,-i*.015f);
                part(WEB,0,i*.205f,.62f,.079f,.043f,.095f);
                part(cloth,.081f,i*.24f,.989f,.08f,.076f,.167f,-.083f,-i*.015f);
                part(IRON,.008f,i*.244f,1.115f,.102f,.086f,.078f);
                part(id%2==0?0xC43B24:0xDCA750,.012f,i*.331f,1.111f,.059f,.005f,.024f);
                float grip = i < 0 ? .257f : .478f-.162f*reload;
                float hand = i < 0 ? -.078f : -.025f;
                float handZ = gun - (i < 0 ? .096f : .05f);
                part(cloth,(grip+.154f)*.5f,(i*.25f+hand)*.5f,(handZ+.85f)*.5f,
                        .069f,.067f,(handZ-.79f)*.5f,(grip-.154f)*.5f,(hand-i*.25f)*.5f);
                part(BLACK,grip,hand,handZ,.057f,.054f,.052f);
            }
            part(cloth,0,0,.732f,.126f,.192f,.109f);
            part(BLACK,0,0,.784f,.14f,.21f,.036f);
            part(cloth,.016f,0,1.011f,.124f,.196f,.217f,.021f,0);
            part(WEB,-.137f,0,1.01f,.067f,.161f,.202f);
            part(IRON,-.172f,-.134f,1.242f,.008f,.008f,.128f);
            part(p[k+9]>0 ? WEB : BLACK,.146f,0,1.02f,.038f,.167f,.174f);
            for (int i=-1;i<=1;i++) {
                part(cloth,.19f,.096f*i,.934f,.037f,.042f,.078f);
                part(BLACK,.202f,.096f*i,.972f,.03f,.044f,.009f);
            }
            part(BLACK,.072f,0,1.316f,.103f,.111f,.115f);
            part(WEB,.169f,0,1.305f,.041f,.069f,.055f,-.016f,0);
            part(0x10151B,.177f,0,1.386f,.034f,.124f,.045f);
            for (int side=-1; side<=1; side+=2) {
                part(fallen ? WEB : LENS,.212f,side*.054f,1.395f,.004f,.043f,.006f);
                part(IRON,.174f,side*.068f,1.292f,.034f,.022f,.025f);
                part(BLACK,.208f,side*.068f,1.292f,.006f,.016f,.018f);
                part(BLACK,.147f,side*.147f,1.148f,.028f,.025f,.079f);
                part(IRON,.174f,side*.147f,1.128f,.008f,.022f,.016f);
            }
            part(0xADB0A7,.185f,.065f,1.109f,.004f,.04f,.014f);
            for (int j=0; j<=id; j++) part(BLACK,.191f,.038f+.017f*j,1.11f,.004f,.004f,.013f);
            if (p[k+8]>0) {
                part(cloth,.052f,0,1.453f,.156f,.151f,.045f);
                part(IRON,.04f,0,1.51f,.127f,.128f,.018f);
                part(BLACK,.206f,0,1.464f,.023f,.04f,.037f);
                for (int i=-1;i<=1;i++) part(WEB,.028f,i*.138f,1.374f,.069f,.021f,.068f);
            }
            part(WEB,.152f,-.082f,gun,.109f,.042f,.044f);
            part(BLACK,.344f,-.082f,gun,.142f,.042f,.055f);
            part(IRON,.316f,-.082f,gun+.082f,.045f,.03f,.032f);
            part(WEB,.35f,-.082f,gun-.116f-.08f*reload,.041f,.027f,.085f,-.013f,0);
            part(WEB,.536f,-.082f,gun,.109f,.034f,.038f);
            for (int j=0; j<6; j++) part(IRON,.444f+j*.035f,-.082f,gun+.04f,.009f,.03f,.006f);
            part(BLACK,.712f,-.082f,gun,.085f,.017f,.017f);
            part(IRON,.795f,-.082f,gun,.044f,.026f,.026f);
            if (firing) {
                part(FLASH,.93f,-.082f,gun,.101f,.027f,.027f);
                part(FLASH,.881f,-.082f,gun,.03f,.015f,.106f,.052f,0);
            }
        }
    }

    private void updateDynamicEnemies(float[] state, float[] drill) {
        freeDzekCell = -1;
        FloatBuilder builder = enemyBuilder;
        builder.clear();
        ratBillboardVertexCount = 0;
        ratShadowVertexCount = 0;
        for (EnemySpriteBatch batch : enemySpriteBatches.values()) {
            batch.vertexCount = 0;
        }
        if (drill != null) {
            for (int i = 0; i < 4; i++) gunRig.append(builder, drill, 48+i*12, i);
            updateOpaqueBatch(builder, state);
            return;
        }
        int count = Math.max(0, Math.min(RustFpsBridge.MAX_ENEMIES,
                (int)state[RustFpsBridge.ENEMY_COUNT]));
        float playerX = state[RustFpsBridge.PLAYER_X];
        float playerY = state[RustFpsBridge.PLAYER_Y];

        for (int index = 0; index < count; index++) {
            int base = RustFpsBridge.ENEMY_DATA_START + index * RustFpsBridge.ENEMY_DATA_STRIDE;
            float x = state[base];
            float y = state[base + 1];
            int visualKind = Math.max(0, (int)state[base + 4]);
            int renderBase = RustFpsBridge.ENEMY_RENDER_DATA_START
                    + index * RustFpsBridge.ENEMY_RENDER_DATA_STRIDE;
            if (state[renderBase + 3] < 0f) continue; // Do not draw a proxy either.

            if (visualKind == FpsEnemySpriteCatalog.RAT) {
                if (state[renderBase + 3] < 0.5f) {
                    continue;
                }
                int vertexFloats = RustFpsBridge.RAT_BILLBOARD_VERTEX_FLOATS;
                int billboardSource = RustFpsBridge.RAT_BILLBOARD_DATA_START
                        + index * vertexFloats;
                int shadowSource = RustFpsBridge.RAT_SHADOW_DATA_START
                        + index * vertexFloats;
                System.arraycopy(state, billboardSource, ratBillboardVertices,
                        ratBillboardVertexCount * 5, vertexFloats);
                System.arraycopy(state, shadowSource, ratShadowVertices,
                        ratShadowVertexCount * 5, vertexFloats);
                ratBillboardVertexCount += 6;
                ratShadowVertexCount += 6;
                continue;
            }

            if (visualKind > 1 && state[renderBase + 3] >= 0.5f) {
                FpsEnemySpriteCatalog.Sheet sheet = FpsEnemySpriteCatalog.get(visualKind);
                if (sheet != null) {
                    int animationKind = Math.max(0, Math.min(3, Math.round(state[renderBase + 4])));
                    float elapsed = Math.max(0.0f, state[renderBase]);
                    int[] frames;
                    int fps;
                    switch (animationKind) {
                        case 1:
                            frames = sheet.runFrames;
                            fps = Math.max(1, sheet.runFps);
                            break;
                        case 2:
                            frames = sheet.attackFrames;
                            fps = Math.max(1, sheet.attackFps);
                            break;
                        case 3:
                            frames = sheet.deathFrames;
                            fps = Math.max(1, sheet.deathFps);
                            break;
                        default:
                            frames = sheet.idleFrames;
                            fps = Math.max(1, sheet.idleFps);
                            break;
                    }
                    int animationFrame = (int)Math.floor(elapsed * fps);
                    if (animationKind == 3 && animationFrame >= frames.length) {
                        continue;
                    }
                    int frameSlot = animationKind <= 1
                            ? animationFrame % frames.length
                            : Math.min(animationFrame, frames.length - 1);
                    int frameIndex = frames[frameSlot];
                    float dx = playerX - x;
                    float dy = playerY - y;
                    float enemyYaw = (float)Math.atan2(dx, dy);
                    float rightX = (float)Math.cos(enemyYaw);
                    float rightY = -(float)Math.sin(enemyYaw);
                    appendEnemySpriteBillboard(
                            enemySpriteBatch(sheet), sheet, frameIndex,
                            state[renderBase + 1] > 0.5f,
                            x, y, state[renderBase + 2], rightX, rightY);
                    continue;
                }
                // A missing catalog entry safely falls through to the proxy silhouette.
                visualKind = 0;
            }

            if (state[base + 3] < 0.5f) {
                continue;
            }
            float dx = playerX - x;
            float dy = playerY - y;
            float enemyYaw = (float)Math.atan2(dx, dy);
            float forwardX = (float)Math.sin(enemyYaw);
            float forwardY = (float)Math.cos(enemyYaw);
            float rightX = (float)Math.cos(enemyYaw);
            float rightY = -(float)Math.sin(enemyYaw);
            float hpFraction = clamp(state[base + 2] / 80.0f, 0.0f, 1.0f);
            appendEnemyArchetype(builder, visualKind, x, y,
                    forwardX, forwardY, rightX, rightY, hpFraction);
        }

        // Draw live peaceful NPCs on every campaign floor, not just floor 0.
        // The same depth-tested sprite pass handles wall occlusion; these
        // characters never become hostile Rust actors or combat contacts.
        if (levelSnapshot != null) {
            levelSnapshot.collectFrameNpcs(neutralNpcs, residents);
            for (int i = 0; i < neutralNpcs.size(); i++) {
                NPC npc = neutralNpcs.get(i);
                int cell = npc.pos;
                FpsEnemySpriteCatalog.Sheet sheet = FpsEnemySpriteCatalog.neutralNpcSheet(npc);
                if (sheet == null || cell < 0 || cell >= levelSnapshot.floorHeights.length) continue;
                float x = cell % levelSnapshot.width + 0.5f;
                float y = cell / levelSnapshot.width + 0.5f;
                float yaw = (float)Math.atan2(playerX - x, playerY - y);
                int frame = sheet.idleFrames[(int)(Math.max(0f, postTime) * sheet.idleFps) % sheet.idleFrames.length];
                appendEnemySpriteBillboard(enemySpriteBatch(sheet), sheet, frame, false,
                        x, y, levelSnapshot.floorHeights[cell], (float)Math.cos(yaw), -(float)Math.sin(yaw));
            }
            for (int i = 0; i < residents.size(); i++) {
                TownResident resident = residents.get(i);
                int cell = resident.pos;
                if (cell < 0 || cell >= levelSnapshot.floorHeights.length) continue;
                if (resident.role == TownResident.Role.DZEK_FREE && freeDzekPose != null) {
                    freeDzekCell = cell;
                    continue;
                }
                float x = cell % levelSnapshot.width + 0.5f;
                float y = cell / levelSnapshot.width + 0.5f;
                float yaw = (float)Math.atan2(playerX - x, playerY - y);
                FpsEnemySpriteCatalog.Sheet sheet = FpsEnemySpriteCatalog.townResidentSheet(resident.role);
                int frame = sheet.idleFrames[(int)(Math.max(0f, postTime) * sheet.idleFps) % sheet.idleFrames.length];
                EnemySpriteBatch residentBatch = enemySpriteBatch(sheet);
                if (resident.role.heroClass != null) {
                    int columns = Math.max(1, residentBatch.texture.getWidth() / sheet.frameWidth);
                    int rows = Math.max(1, residentBatch.texture.getHeight() / sheet.frameHeight);
                    frame += columns * Math.min(resident.role.armorTier(), rows - 1);
                }
                float rightX = (float)Math.cos(yaw);
                float rightY = -(float)Math.sin(yaw);
                float floorZ = levelSnapshot.floorHeights[cell];
                appendEnemySpriteBillboard(residentBatch, sheet, frame, false,
                        x, y, floorZ, rightX, rightY);
                int weapon = resident.role.weaponImage();
                if (weapon >= 0) {
                    // Separate visual-only item billboard, slightly in front of the body.
                    boolean rifle = resident.role.isGuard();
                    FpsEnemySpriteCatalog.Sheet gear = rifle ? FpsEnemySpriteCatalog.TOWN_RIFLE : FpsEnemySpriteCatalog.TOWN_WEAPON;
                    float dx = playerX - x;
                    float dy = playerY - y;
                    float distance = Math.max(0.001f, (float)Math.sqrt(dx * dx + dy * dy));
                    appendEnemySpriteBillboard(enemySpriteBatch(gear), gear, rifle ? 0 : weapon, false,
                            x + rightX * 0.27f + dx / distance * 0.045f,
                            y + rightY * 0.27f + dy / distance * 0.045f,
                            floorZ + 0.32f, rightX, rightY);
                }
            }
        }

        for (int i = 0; i <= RustFpsBridge.MIRROR_COUNT; i++) {
            boolean prism = i == RustFpsBridge.MIRROR_COUNT;
            int offset = prism ? RustFpsBridge.PRISM_START
                    : RustFpsBridge.MIRROR_START + i * RustFpsBridge.MIRROR_STRIDE;
            if (offset + 3 >= state.length || state[offset + 3] < 0.5f) continue;
            FpsEnemySpriteCatalog.Sheet sheet = FpsEnemySpriteCatalog.mirrorImageSheet();
            if (sheet == null) break;
            EnemySpriteBatch batch = prism ? enemySpriteBatches.computeIfAbsent(
                    "prism:" + sheet.texturePath, key -> new EnemySpriteBatch(sheet.texturePath, true))
                    : enemySpriteBatch(sheet);
            int columns = Math.max(1, batch.texture.getWidth() / sheet.frameWidth);
            int rows = Math.max(1, batch.texture.getHeight() / sheet.frameHeight);
            int tier = Math.max(0, Math.min(rows - 1,
                    com.shatteredpixel.shatteredpixeldungeon.Dungeon.hero.tier()));
            float mx = state[offset], my = state[offset + 1];
            float yaw = (float) Math.atan2(playerX - mx, playerY - my);
            int pose = prism ? offset + 4
                    : RustFpsBridge.MIRROR_POSE_START + i * RustFpsBridge.MIRROR_POSE_STRIDE;
            float animation = pose + 1 < state.length ? state[pose + 1] : 0f;
            int localFrame;
            if (animation > 0f) {
                int phase = Math.min(3, (int) (animation * 15f));
                localFrame = phase == 3 ? 0 : 13 + phase;
            } else if (animation < 0f) {
                localFrame = 2 + (int) (-animation * 20f) % 6;
            } else {
                localFrame = sheet.idleFrames[(int) (Math.max(0f, postTime)
                        * sheet.idleFps) % sheet.idleFrames.length];
            }
            float heading = pose < state.length ? state[pose] : yaw;
            boolean flip = Math.sin(heading - yaw) < 0f;
            appendEnemySpriteBillboard(batch, sheet, columns * tier + localFrame, flip,
                    mx, my, state[offset + 2], (float) Math.cos(yaw), -(float) Math.sin(yaw));
        }

        updateOpaqueBatch(builder, state);
        if (ratBillboardVertexCount > 0) {
            uploadVertices(ratBillboardMesh, ratBillboardVertices, ratBillboardVertexCount * 5);
        }
        if (ratShadowVertexCount > 0) {
            uploadVertices(ratShadowMesh, ratShadowVertices, ratShadowVertexCount * 5);
        }
        for (EnemySpriteBatch batch : enemySpriteBatches.values()) {
            if (batch.vertexCount > 0) {
                uploadVertices(batch.mesh, batch.vertices, batch.vertexCount * 5);
            }
        }
    }

    private EnemySpriteBatch enemySpriteBatch(FpsEnemySpriteCatalog.Sheet sheet) {
        EnemySpriteBatch batch = enemySpriteBatches.get(sheet.texturePath);
        if (batch == null) {
            batch = new EnemySpriteBatch(sheet.texturePath);
            enemySpriteBatches.put(sheet.texturePath, batch);
        }
        return batch;
    }

    private void appendEnemySpriteBillboard(EnemySpriteBatch batch,
                                            FpsEnemySpriteCatalog.Sheet sheet,
                                            int frameIndex, boolean flip,
                                            float x, float y, float floorZ,
                                            float rightX, float rightY) {
        Texture texture = batch.texture;
        int textureWidth = texture.getWidth();
        int textureHeight = texture.getHeight();
        int columns = Math.max(1, textureWidth / sheet.frameWidth);
        int rows = Math.max(1, textureHeight / sheet.frameHeight);
        int safeFrame = Math.max(0, Math.min(columns * rows - 1, frameIndex));
        int column = safeFrame % columns;
        int row = safeFrame / columns;

        float uLeft = (column * sheet.frameWidth + 0.5f) / textureWidth;
        float uRight = (column * sheet.frameWidth + sheet.frameWidth - 0.5f) / textureWidth;
        if (flip) {
            float swap = uLeft;
            uLeft = uRight;
            uRight = swap;
        }
        float vTop = (row * sheet.frameHeight + 0.5f) / textureHeight;
        float vBottom = (row * sheet.frameHeight + sheet.frameHeight - 0.5f) / textureHeight;

        float height = Math.max(0.10f, sheet.frameHeight / 16.0f * sheet.worldScale);
        float width = height * sheet.frameWidth / (float)sheet.frameHeight;
        float halfWidth = width * 0.5f;
        float topZ = floorZ + height;
        float leftX = x - rightX * halfWidth;
        float leftY = y - rightY * halfWidth;
        float rightVertexX = x + rightX * halfWidth;
        float rightVertexY = y + rightY * halfWidth;

        batch.ensureCapacity(batch.vertexCount + 6);
        int at = batch.vertexCount * 5;
        at = writeBillboardVertex(batch.vertices, at, leftX, leftY, floorZ, uLeft, vBottom);
        at = writeBillboardVertex(batch.vertices, at, rightVertexX, rightVertexY, floorZ, uRight, vBottom);
        at = writeBillboardVertex(batch.vertices, at, rightVertexX, rightVertexY, topZ, uRight, vTop);
        at = writeBillboardVertex(batch.vertices, at, leftX, leftY, floorZ, uLeft, vBottom);
        at = writeBillboardVertex(batch.vertices, at, rightVertexX, rightVertexY, topZ, uRight, vTop);
        writeBillboardVertex(batch.vertices, at, leftX, leftY, topZ, uLeft, vTop);
        batch.vertexCount += 6;
    }

    private void drawEnemySpriteBillboards(GL30 gl, Vector3 lampPosition,
                                           Vector3 lampDirection, float lampIntensity) {
        boolean hasSprites = false;
        for (EnemySpriteBatch batch : enemySpriteBatches.values()) {
            if (batch.vertexCount > 0) {
                hasSprites = true;
                break;
            }
        }
        if (!hasSprites) {
            return;
        }

        boolean cullingWasEnabled = gl.glIsEnabled(GL30.GL_CULL_FACE);
        gl.glDisable(GL30.GL_CULL_FACE);
        ratBillboardShader.bind();
        try {
            ratBillboardShader.setUniformMatrix("u_projViewTrans", worldCamera.combined);
            ratBillboardShader.setUniformMatrix("u_view", worldCamera.view);
            ratBillboardShader.setUniformf("u_flashlightPos",
                    lampPosition.x, lampPosition.y, lampPosition.z);
            ratBillboardShader.setUniformf("u_flashlightDirection",
                    lampDirection.x, lampDirection.y, lampDirection.z);
            ratBillboardShader.setUniformf("u_flashlightColor", 1.00f, 0.78f, 0.58f);
            ratBillboardShader.setUniformf("u_flashlightIntensity", lampIntensity);
            setSceneLight(ratBillboardShader);
            ratBillboardShader.setUniformf("u_fogColor", 0.008f, 0.010f, 0.014f);
            ratBillboardShader.setUniformf("u_fogDensity", Math.max(highlandTown ? 0.023f : 0.075f, blindnessFog));
            ratBillboardShader.setUniformf("u_shadowPass", 0.0f);
            ratBillboardShader.setUniformf("u_spriteTint", 1f, 1f, 1f);
            ratBillboardShader.setUniformf("u_alpha", 1.0f);
            ratBillboardShader.setUniformi("u_texture", 0);
            gl.glDisable(GL30.GL_BLEND);
            for (EnemySpriteBatch batch : enemySpriteBatches.values()) {
                if (batch.vertexCount <= 0) {
                    continue;
                }
                if (batch.prism) {
                    float phase = postTime * 2f;
                    ratBillboardShader.setUniformf("u_spriteTint", 0.8f + 0.3f * (float) Math.sin(phase),
                            1.2f + 0.25f * (float) Math.sin(phase + 2f), 1.55f);
                } else {
                    ratBillboardShader.setUniformf("u_spriteTint", 1f, 1f, 1f);
                }
                batch.texture.bind(0);
                batch.mesh.render(ratBillboardShader, GL20.GL_TRIANGLES,
                        0, batch.vertexCount);
            }
        } finally {
            if (cullingWasEnabled) {
                gl.glEnable(GL30.GL_CULL_FACE);
            }
            gl.glDepthMask(true);
            gl.glDisable(GL30.GL_BLEND);
        }
    }

    private void appendRatBillboard(float x, float y, float floorZ, int frame,
                                    boolean flip, float rightX, float rightY) {
        int frameIndex = Math.max(0, Math.min(63, frame));
        int column = frameIndex % 16;
        int row = frameIndex / 16;
        // Sample texel centres rather than atlas cell edges; nearest filtering
        // then cannot pull a neighbour frame into a 16x15 pixel sprite.
        float uLeft = (column * 16.0f + 0.5f) / 256.0f;
        float uRight = (column * 16.0f + 15.5f) / 256.0f;
        if (flip) {
            float swap = uLeft;
            uLeft = uRight;
            uRight = swap;
        }
        float vTop = (row * 15.0f + 0.5f) / 64.0f;
        float vBottom = (row * 15.0f + 14.5f) / 64.0f;
        float halfWidth = 0.45f;
        float topZ = floorZ + 0.86f;
        float leftX = x - rightX * halfWidth;
        float leftY = y - rightY * halfWidth;
        float rightVertexX = x + rightX * halfWidth;
        float rightVertexY = y + rightY * halfWidth;
        int at = ratBillboardVertexCount * 5;
        // Pixmap/TextureFilm frame coordinates are top-down, but OpenGL's
        // uploaded texture rows are addressed from the lower edge: V=0 samples
        // the bottom row of the image. Therefore the billboard's floor vertices
        // must sample the frame's bottom and its head vertices the frame's top.
        // Keep horizontal facing flips independent from this vertical mapping.
        at = writeBillboardVertex(ratBillboardVertices, at, leftX, leftY, floorZ, uLeft, vBottom);
        at = writeBillboardVertex(ratBillboardVertices, at, rightVertexX, rightVertexY,
                floorZ, uRight, vBottom);
        at = writeBillboardVertex(ratBillboardVertices, at, rightVertexX, rightVertexY,
                topZ, uRight, vTop);
        at = writeBillboardVertex(ratBillboardVertices, at, leftX, leftY, floorZ, uLeft, vBottom);
        at = writeBillboardVertex(ratBillboardVertices, at, rightVertexX, rightVertexY,
                topZ, uRight, vTop);
        writeBillboardVertex(ratBillboardVertices, at, leftX, leftY, topZ, uLeft, vTop);
        ratBillboardVertexCount += 6;
    }

    private void appendRatShadow(float x, float y, float floorZ,
                                 float rightX, float rightY, float forwardX, float forwardY) {
        float halfWidth = 0.34f;
        float halfDepth = 0.16f;
        float z = floorZ + 0.012f;
        float leftX = x - rightX * halfWidth;
        float leftY = y - rightY * halfWidth;
        float rightVertexX = x + rightX * halfWidth;
        float rightVertexY = y + rightY * halfWidth;
        float backX = -forwardX * halfDepth;
        float backY = -forwardY * halfDepth;
        float frontX = forwardX * halfDepth;
        float frontY = forwardY * halfDepth;
        int at = ratShadowVertexCount * 5;
        at = writeBillboardVertex(ratShadowVertices, at,
                leftX + backX, leftY + backY, z, 0.0f, 0.0f);
        at = writeBillboardVertex(ratShadowVertices, at,
                rightVertexX + backX, rightVertexY + backY, z, 1.0f, 0.0f);
        at = writeBillboardVertex(ratShadowVertices, at,
                rightVertexX + frontX, rightVertexY + frontY, z, 1.0f, 1.0f);
        at = writeBillboardVertex(ratShadowVertices, at,
                leftX + backX, leftY + backY, z, 0.0f, 0.0f);
        at = writeBillboardVertex(ratShadowVertices, at,
                rightVertexX + frontX, rightVertexY + frontY, z, 1.0f, 1.0f);
        writeBillboardVertex(ratShadowVertices, at,
                leftX + frontX, leftY + frontY, z, 0.0f, 1.0f);
        ratShadowVertexCount += 6;
    }

    private static int writeBillboardVertex(float[] vertices, int offset,
                                            float x, float y, float z, float u, float v) {
        vertices[offset] = x;
        vertices[offset + 1] = y;
        vertices[offset + 2] = z;
        vertices[offset + 3] = u;
        vertices[offset + 4] = v;
        return offset + 5;
    }

    private void drawRatBillboards(GL30 gl, Vector3 lampPosition,
                                   Vector3 lampDirection, float lampIntensity) {
        if (ratBillboardVertexCount <= 0 && ratShadowVertexCount <= 0) {
            return;
        }
        boolean cullingWasEnabled = gl.glIsEnabled(GL30.GL_CULL_FACE);
        gl.glDisable(GL30.GL_CULL_FACE);
        ratBillboardShader.bind();
        try {
            ratBillboardShader.setUniformMatrix("u_projViewTrans", worldCamera.combined);
            ratBillboardShader.setUniformMatrix("u_view", worldCamera.view);
            ratBillboardShader.setUniformf("u_flashlightPos",
                    lampPosition.x, lampPosition.y, lampPosition.z);
            ratBillboardShader.setUniformf("u_flashlightDirection",
                    lampDirection.x, lampDirection.y, lampDirection.z);
            ratBillboardShader.setUniformf("u_flashlightColor", 1.00f, 0.78f, 0.58f);
            ratBillboardShader.setUniformf("u_flashlightIntensity", lampIntensity);
            setSceneLight(ratBillboardShader);
            ratBillboardShader.setUniformf("u_fogColor", 0.008f, 0.010f, 0.014f);
            ratBillboardShader.setUniformf("u_fogDensity", Math.max(highlandTown ? 0.023f : 0.075f, blindnessFog));
            ratBillboardShader.setUniformi("u_texture", 0);
            ratBillboardShader.setUniformf("u_spriteTint", 1f, 1f, 1f);
            ratBillboardShader.setUniformf("u_alpha", 1.0f);

            if (ratShadowVertexCount > 0) {
                gl.glEnable(GL30.GL_BLEND);
                gl.glBlendFunc(GL20.GL_SRC_ALPHA, GL20.GL_ONE_MINUS_SRC_ALPHA);
                gl.glDepthMask(false);
                ratBillboardShader.setUniformf("u_shadowPass", 1.0f);
                ratShadowMesh.render(ratBillboardShader, GL20.GL_TRIANGLES,
                        0, ratShadowVertexCount);
                gl.glDepthMask(true);
                gl.glDisable(GL30.GL_BLEND);
            }

            if (ratBillboardVertexCount > 0) {
                ratTexture.bind(0);
                ratBillboardShader.setUniformf("u_shadowPass", 0.0f);
                ratBillboardMesh.render(ratBillboardShader, GL20.GL_TRIANGLES,
                        0, ratBillboardVertexCount);
            }
        } finally {
            if (cullingWasEnabled) {
                gl.glEnable(GL30.GL_CULL_FACE);
            }
            gl.glDepthMask(true);
            gl.glDisable(GL30.GL_BLEND);
        }
    }

    /** Distinct low-poly silhouettes for original Shattered Pixel Dungeon Mob classes. */
    private static void appendEnemyArchetype(FloatBuilder out, int kind, float x, float y,
                                             float fx, float fy, float rx, float ry,
                                             float hpFraction) {
        switch (kind) {
            case 1: // Rat, albino rat and fetid rat: quadruped with a long tail.
                appendEnemyBox(out, x, y, 0.43f, 0.29f, 0.16f, 0.13f,
                        fx, fy, rx, ry, 0.18f, 0.16f, 0.13f);
                appendEnemyOctahedron(out, x + fx * 0.25f, y + fy * 0.25f,
                        0.47f, 0.14f, 0.16f, fx, fy, rx, ry, 0.25f, 0.21f, 0.17f);
                for (int side = -1; side <= 1; side += 2) {
                    appendEnemyBox(out, x + fx * 0.18f + rx * side * 0.10f,
                            y + fy * 0.18f + ry * side * 0.10f,
                            0.20f, 0.10f, 0.045f, 0.16f,
                            fx, fy, rx, ry, 0.12f, 0.105f, 0.09f);
                    appendEnemyBox(out, x - fx * 0.17f + rx * side * 0.10f,
                            y - fy * 0.17f + ry * side * 0.10f,
                            0.20f, 0.09f, 0.04f, 0.15f,
                            fx, fy, rx, ry, 0.12f, 0.105f, 0.09f);
                }
                appendEnemyBox(out, x - fx * 0.39f, y - fy * 0.39f,
                        0.33f, 0.22f, 0.035f, 0.035f,
                        fx, fy, rx, ry, 0.22f, 0.18f, 0.14f);
                break;
            case 2: // Snake: segmented body, raised neck and pointed head.
                for (int segment = 0; segment < 4; segment++) {
                    float distance = 0.30f - segment * 0.15f;
                    float height = 0.20f + segment * 0.045f;
                    appendEnemyOctahedron(out, x - fx * distance, y - fy * distance,
                            height, 0.105f - segment * 0.008f, 0.14f,
                            fx, fy, rx, ry, 0.24f, 0.19f, 0.12f);
                }
                appendEnemyOctahedron(out, x + fx * 0.24f, y + fy * 0.24f,
                        0.48f, 0.12f, 0.17f, fx, fy, rx, ry,
                        0.31f, 0.25f, 0.15f);
                break;
            case 3: // Gnoll family: hunched humanoid, long muzzle and ears.
                appendEnemyBox(out, x, y, 0.88f, 0.21f, 0.19f, 0.39f,
                        fx, fy, rx, ry, 0.20f, 0.14f, 0.095f);
                appendEnemyOctahedron(out, x + fx * 0.08f, y + fy * 0.08f,
                        1.43f, 0.17f, 0.20f, fx, fy, rx, ry,
                        0.33f, 0.22f, 0.13f);
                appendEnemyBox(out, x + fx * 0.26f, y + fy * 0.26f,
                        1.36f, 0.15f, 0.075f, 0.075f,
                        fx, fy, rx, ry, 0.30f, 0.18f, 0.11f);
                for (int side = -1; side <= 1; side += 2) {
                    appendEnemyBox(out, x + rx * side * 0.22f, y + ry * side * 0.22f,
                            1.49f, 0.055f, 0.055f, 0.17f,
                            fx, fy, rx, ry, 0.28f, 0.18f, 0.11f);
                    appendEnemyBox(out, x + rx * side * 0.27f, y + ry * side * 0.27f,
                            0.75f, 0.085f, 0.11f, 0.30f,
                            fx, fy, rx, ry, 0.09f, 0.07f, 0.055f);
                }
                appendEnemyBox(out, x, y, 0.25f, 0.13f, 0.15f, 0.23f,
                        fx, fy, rx, ry, 0.13f, 0.09f, 0.065f);
                break;
            case 4: // Crab family: wide shell, six legs and two claws.
                appendEnemyOctahedron(out, x, y, 0.51f, 0.28f, 0.42f,
                        fx, fy, rx, ry, 0.28f, 0.19f, 0.12f);
                for (int side = -1; side <= 1; side += 2) {
                    for (int leg = 0; leg < 3; leg++) {
                        float distance = 0.12f - leg * 0.18f;
                        appendEnemyBox(out,
                                x + fx * distance + rx * side * 0.34f,
                                y + fy * distance + ry * side * 0.34f,
                                0.27f, 0.15f, 0.07f, 0.055f,
                                fx, fy, rx, ry, 0.19f, 0.12f, 0.08f);
                    }
                    appendEnemyOctahedron(out, x + rx * side * 0.43f + fx * 0.24f,
                            y + ry * side * 0.43f + fy * 0.24f,
                            0.40f, 0.13f, 0.15f, fx, fy, rx, ry,
                            0.36f, 0.20f, 0.12f);
                }
                break;
            case 5: // Bat: small body and broad folded wings.
                appendEnemyOctahedron(out, x, y, 0.90f, 0.16f, 0.18f,
                        fx, fy, rx, ry, 0.12f, 0.10f, 0.095f);
                appendEnemyOctahedron(out, x + fx * 0.16f, y + fy * 0.16f,
                        1.08f, 0.10f, 0.12f, fx, fy, rx, ry,
                        0.18f, 0.13f, 0.12f);
                appendEnemyBox(out, x + rx * 0.27f, y + ry * 0.27f,
                        0.92f, 0.10f, 0.29f, 0.045f,
                        fx, fy, rx, ry, 0.12f, 0.09f, 0.075f);
                appendEnemyBox(out, x - rx * 0.27f, y - ry * 0.27f,
                        0.92f, 0.10f, 0.29f, 0.045f,
                        fx, fy, rx, ry, 0.12f, 0.09f, 0.075f);
                break;
            case 6: // Bee: striped abdomen and two thin wings.
                appendEnemyOctahedron(out, x - fx * 0.10f, y - fy * 0.10f,
                        0.74f, 0.19f, 0.30f, fx, fy, rx, ry,
                        0.63f, 0.39f, 0.10f);
                appendEnemyBox(out, x + fx * 0.20f, y + fy * 0.20f,
                        0.78f, 0.12f, 0.12f, 0.12f,
                        fx, fy, rx, ry, 0.16f, 0.12f, 0.075f);
                appendEnemyBox(out, x - fx * 0.22f, y - fy * 0.22f,
                        0.74f, 0.07f, 0.07f, 0.14f,
                        fx, fy, rx, ry, 0.11f, 0.085f, 0.04f);
                appendEnemyBox(out, x + rx * 0.18f, y + ry * 0.18f,
                        0.98f, 0.15f, 0.23f, 0.025f,
                        fx, fy, rx, ry, 0.45f, 0.50f, 0.48f);
                appendEnemyBox(out, x - rx * 0.18f, y - ry * 0.18f,
                        0.98f, 0.15f, 0.23f, 0.025f,
                        fx, fy, rx, ry, 0.45f, 0.50f, 0.48f);
                break;
            case 7: // Brute/golem: oversized shoulders, torso and heavy legs.
                appendEnemyBox(out, x, y, 1.00f, 0.29f, 0.29f, 0.48f,
                        fx, fy, rx, ry, 0.20f + hpFraction * 0.08f, 0.16f, 0.12f);
                appendEnemyOctahedron(out, x + fx * 0.05f, y + fy * 0.05f,
                        1.65f, 0.20f, 0.22f, fx, fy, rx, ry,
                        0.28f, 0.20f, 0.15f);
                for (int side = -1; side <= 1; side += 2) {
                    appendEnemyBox(out, x + rx * side * 0.35f, y + ry * side * 0.35f,
                            0.96f, 0.12f, 0.14f, 0.42f,
                            fx, fy, rx, ry, 0.25f, 0.18f, 0.13f);
                    appendEnemyBox(out, x + rx * side * 0.16f, y + ry * side * 0.16f,
                            0.30f, 0.14f, 0.14f, 0.28f,
                            fx, fy, rx, ry, 0.11f, 0.09f, 0.075f);
                }
                break;
            case 8: // Skeleton/wraith/ghoul: narrow rib cage and bone limbs.
                appendEnemyBox(out, x, y, 0.93f, 0.15f, 0.13f, 0.34f,
                        fx, fy, rx, ry, 0.54f, 0.48f, 0.34f);
                for (int rib = 0; rib < 3; rib++) {
                    appendEnemyBox(out, x, y, 0.80f + rib * 0.12f,
                            0.16f, 0.16f, 0.035f, fx, fy, rx, ry,
                            0.68f, 0.62f, 0.46f);
                }
                appendEnemyOctahedron(out, x, y, 1.45f, 0.15f, 0.17f,
                        fx, fy, rx, ry, 0.72f, 0.66f, 0.50f);
                for (int side = -1; side <= 1; side += 2) {
                    appendEnemyBox(out, x + rx * side * 0.25f, y + ry * side * 0.25f,
                            0.73f, 0.07f, 0.07f, 0.30f,
                            fx, fy, rx, ry, 0.53f, 0.48f, 0.35f);
                    appendEnemyBox(out, x + rx * side * 0.09f, y + ry * side * 0.09f,
                            0.24f, 0.07f, 0.07f, 0.20f,
                            fx, fy, rx, ry, 0.53f, 0.48f, 0.35f);
                }
                break;
            case 9: // DM machines: squat armored chassis and glowing core.
                appendEnemyBox(out, x, y, 0.84f, 0.30f, 0.30f, 0.36f,
                        fx, fy, rx, ry, 0.15f, 0.18f, 0.19f);
                appendEnemyBox(out, x, y, 1.22f, 0.22f, 0.24f, 0.10f,
                        fx, fy, rx, ry, 0.24f, 0.26f, 0.24f);
                appendEnemyOctahedron(out, x + fx * 0.29f, y + fy * 0.29f,
                        0.91f, 0.09f, 0.12f, fx, fy, rx, ry,
                        0.60f, 0.18f, 0.08f);
                for (int side = -1; side <= 1; side += 2) {
                    appendEnemyBox(out, x + rx * side * 0.32f, y + ry * side * 0.32f,
                            0.38f, 0.09f, 0.10f, 0.35f,
                            fx, fy, rx, ry, 0.12f, 0.14f, 0.15f);
                }
                break;
            case 10: // Goo/slime: low, wide, uneven blob.
                appendEnemyOctahedron(out, x, y, 0.38f, 0.29f, 0.43f,
                        fx, fy, rx, ry, 0.20f, 0.34f, 0.18f);
                appendEnemyOctahedron(out, x + fx * 0.10f, y + fy * 0.10f,
                        0.57f, 0.16f, 0.22f, fx, fy, rx, ry,
                        0.27f, 0.43f, 0.23f);
                appendEnemyBox(out, x + fx * 0.32f, y + fy * 0.32f,
                        0.49f, 0.045f, 0.07f, 0.025f,
                        fx, fy, rx, ry, 0.025f, 0.04f, 0.02f);
                break;
            case 11: // Mimic: chest body with a raised jaw/lid.
                appendEnemyBox(out, x, y, 0.38f, 0.33f, 0.34f, 0.22f,
                        fx, fy, rx, ry, 0.28f, 0.16f, 0.07f);
                appendEnemyBox(out, x + fx * 0.05f, y + fy * 0.05f,
                        0.69f, 0.33f, 0.34f, 0.10f,
                        fx, fy, rx, ry, 0.34f, 0.20f, 0.08f);
                appendEnemyOctahedron(out, x + fx * 0.30f, y + fy * 0.30f,
                        0.62f, 0.12f, 0.12f, fx, fy, rx, ry,
                        0.86f, 0.72f, 0.45f);
                break;
            case 12: // Piranha: horizontal fish with tail.
                appendEnemyOctahedron(out, x, y, 0.54f, 0.17f, 0.40f,
                        fx, fy, rx, ry, 0.40f, 0.30f, 0.20f);
                appendEnemyOctahedron(out, x + fx * 0.34f, y + fy * 0.34f,
                        0.54f, 0.12f, 0.16f, fx, fy, rx, ry,
                        0.48f, 0.36f, 0.22f);
                appendEnemyBox(out, x - fx * 0.43f, y - fy * 0.43f,
                        0.54f, 0.055f, 0.15f, 0.11f,
                        fx, fy, rx, ry, 0.33f, 0.24f, 0.14f);
                break;
            case 13: // Scorpio: armored body with a raised segmented tail.
                appendEnemyOctahedron(out, x, y, 0.45f, 0.20f, 0.29f,
                        fx, fy, rx, ry, 0.18f, 0.15f, 0.11f);
                appendEnemyBox(out, x + rx * 0.25f, y + ry * 0.25f,
                        0.31f, 0.09f, 0.12f, 0.06f,
                        fx, fy, rx, ry, 0.16f, 0.13f, 0.09f);
                appendEnemyBox(out, x - rx * 0.25f, y - ry * 0.25f,
                        0.31f, 0.09f, 0.12f, 0.06f,
                        fx, fy, rx, ry, 0.16f, 0.13f, 0.09f);
                for (int segment = 0; segment < 3; segment++) {
                    appendEnemyOctahedron(out, x - fx * (0.19f + segment * 0.10f),
                            y - fy * (0.19f + segment * 0.10f),
                            0.63f + segment * 0.16f, 0.09f, 0.11f,
                            fx, fy, rx, ry, 0.22f, 0.17f, 0.12f);
                }
                break;
            case 14: // Floating eye/wisp: orb with short radial spikes.
                appendEnemyOctahedron(out, x, y, 1.10f, 0.27f, 0.30f,
                        fx, fy, rx, ry, 0.29f, 0.18f, 0.13f);
                appendEnemyOctahedron(out, x + fx * 0.20f, y + fy * 0.20f,
                        1.10f, 0.10f, 0.10f, fx, fy, rx, ry,
                        0.75f, 0.20f, 0.10f);
                for (int side = -1; side <= 1; side += 2) {
                    appendEnemyBox(out, x + rx * side * 0.30f, y + ry * side * 0.30f,
                            1.10f, 0.09f, 0.11f, 0.035f,
                            fx, fy, rx, ry, 0.22f, 0.15f, 0.11f);
                }
                break;
            case 15: // Thief/bandit: hooded, lighter humanoid.
                appendEnemyBox(out, x, y, 0.84f, 0.17f, 0.15f, 0.34f,
                        fx, fy, rx, ry, 0.105f, 0.11f, 0.12f);
                appendEnemyOctahedron(out, x + fx * 0.04f, y + fy * 0.04f,
                        1.38f, 0.14f, 0.16f, fx, fy, rx, ry,
                        0.12f, 0.13f, 0.15f);
                appendEnemyBox(out, x + rx * 0.20f, y + ry * 0.20f,
                        0.67f, 0.07f, 0.08f, 0.27f,
                        fx, fy, rx, ry, 0.09f, 0.09f, 0.10f);
                appendEnemyBox(out, x - rx * 0.20f, y - ry * 0.20f,
                        0.67f, 0.07f, 0.08f, 0.27f,
                        fx, fy, rx, ry, 0.09f, 0.09f, 0.10f);
                appendEnemyBox(out, x + rx * 0.16f + fx * 0.23f,
                        y + ry * 0.16f + fy * 0.23f,
                        0.62f, 0.025f, 0.025f, 0.22f,
                        fx, fy, rx, ry, 0.32f, 0.30f, 0.25f);
                break;
            case 16: // Elemental families: floating core with angular flame shards.
                appendEnemyOctahedron(out, x, y, 1.02f, 0.23f, 0.25f,
                        fx, fy, rx, ry, 0.37f, 0.31f, 0.22f);
                appendEnemyOctahedron(out, x + fx * 0.05f, y + fy * 0.05f,
                        1.05f, 0.11f, 0.12f, fx, fy, rx, ry,
                        0.80f, 0.32f, 0.10f);
                for (int side = -1; side <= 1; side += 2) {
                    appendEnemyBox(out, x + rx * side * 0.20f, y + ry * side * 0.20f,
                            1.34f, 0.055f, 0.07f, 0.21f,
                            fx, fy, rx, ry, 0.70f, 0.31f, 0.10f);
                    appendEnemyOctahedron(out, x + fx * side * 0.14f,
                            y + fy * side * 0.14f, 0.67f, 0.08f, 0.12f,
                            fx, fy, rx, ry, 0.48f, 0.39f, 0.28f);
                }
                break;
            case 17: // Necromancers, shamans and warlocks: robe, hood and staff.
                appendEnemyBox(out, x, y, 0.76f, 0.23f, 0.25f, 0.50f,
                        fx, fy, rx, ry, 0.12f, 0.12f, 0.15f);
                appendEnemyOctahedron(out, x, y, 1.43f, 0.17f, 0.18f,
                        fx, fy, rx, ry, 0.18f, 0.17f, 0.20f);
                appendEnemyBox(out, x + rx * 0.30f, y + ry * 0.30f,
                        0.82f, 0.035f, 0.035f, 0.72f,
                        fx, fy, rx, ry, 0.34f, 0.25f, 0.15f);
                appendEnemyOctahedron(out, x + rx * 0.30f, y + ry * 0.30f,
                        1.54f, 0.10f, 0.11f, fx, fy, rx, ry,
                        0.42f, 0.30f, 0.18f);
                break;
            case 18: // Guards, monks and elite humanoids: plated chest and bracers.
                appendEnemyBox(out, x, y, 0.95f, 0.22f, 0.21f, 0.40f,
                        fx, fy, rx, ry, 0.23f, 0.22f, 0.18f);
                appendEnemyBox(out, x, y, 1.27f, 0.24f, 0.23f, 0.12f,
                        fx, fy, rx, ry, 0.39f, 0.35f, 0.27f);
                appendEnemyOctahedron(out, x + fx * 0.05f, y + fy * 0.05f,
                        1.52f, 0.15f, 0.16f, fx, fy, rx, ry,
                        0.54f, 0.43f, 0.30f);
                for (int side = -1; side <= 1; side += 2) {
                    appendEnemyBox(out, x + rx * side * 0.27f, y + ry * side * 0.27f,
                            0.80f, 0.09f, 0.11f, 0.31f,
                            fx, fy, rx, ry, 0.17f, 0.16f, 0.13f);
                    appendEnemyBox(out, x + rx * side * 0.12f, y + ry * side * 0.12f,
                            0.24f, 0.11f, 0.11f, 0.23f,
                            fx, fy, rx, ry, 0.18f, 0.16f, 0.13f);
                }
                break;
            case 19: // Fungal and rot-family mobs: stalk, cap and lateral tendrils.
                appendEnemyBox(out, x, y, 0.72f, 0.15f, 0.15f, 0.40f,
                        fx, fy, rx, ry, 0.28f, 0.22f, 0.15f);
                appendEnemyOctahedron(out, x + fx * 0.04f, y + fy * 0.04f,
                        1.25f, 0.27f, 0.30f, fx, fy, rx, ry,
                        0.32f, 0.39f, 0.20f);
                for (int side = -1; side <= 1; side += 2) {
                    appendEnemyBox(out, x + rx * side * 0.28f, y + ry * side * 0.28f,
                            0.72f, 0.12f, 0.045f, 0.23f,
                            fx, fy, rx, ry, 0.18f, 0.25f, 0.13f);
                    appendEnemyOctahedron(out, x + rx * side * 0.31f,
                            y + ry * side * 0.31f, 1.02f, 0.10f, 0.12f,
                            fx, fy, rx, ry, 0.40f, 0.48f, 0.22f);
                }
                break;
            case 20: // Crystal guardians, spires and statues: faceted stone/crystal.
                appendEnemyOctahedron(out, x, y, 0.95f, 0.28f, 0.31f,
                        fx, fy, rx, ry, 0.27f, 0.34f, 0.36f);
                appendEnemyOctahedron(out, x, y, 1.48f, 0.23f, 0.25f,
                        fx, fy, rx, ry, 0.40f, 0.56f, 0.60f);
                for (int side = -1; side <= 1; side += 2) {
                    appendEnemyOctahedron(out, x + rx * side * 0.30f,
                            y + ry * side * 0.30f, 1.02f, 0.13f, 0.16f,
                            fx, fy, rx, ry, 0.25f, 0.43f, 0.48f);
                    appendEnemyBox(out, x + rx * side * 0.16f,
                            y + ry * side * 0.16f, 0.28f,
                            0.14f, 0.14f, 0.26f,
                            fx, fy, rx, ry, 0.24f, 0.28f, 0.29f);
                }
                appendEnemyOctahedron(out, x, y, 1.90f, 0.09f, 0.10f,
                        fx, fy, rx, ry, 0.48f, 0.67f, 0.70f);
                break;
            case 21: // Demons: heavy torso, horned skull, wings and a rear tail.
                appendEnemyBox(out, x, y, 0.93f, 0.23f, 0.24f, 0.43f,
                        fx, fy, rx, ry, 0.24f, 0.10f, 0.075f);
                appendEnemyOctahedron(out, x + fx * 0.05f, y + fy * 0.05f,
                        1.52f, 0.18f, 0.19f, fx, fy, rx, ry,
                        0.35f, 0.14f, 0.10f);
                for (int side = -1; side <= 1; side += 2) {
                    appendEnemyBox(out, x + rx * side * 0.42f, y + ry * side * 0.42f,
                            1.12f, 0.12f, 0.27f, 0.065f,
                            fx, fy, rx, ry, 0.17f, 0.075f, 0.07f);
                    appendEnemyOctahedron(out, x + rx * side * 0.20f,
                            y + ry * side * 0.20f, 1.80f, 0.08f, 0.10f,
                            fx, fy, rx, ry, 0.48f, 0.19f, 0.12f);
                }
                appendEnemyBox(out, x - fx * 0.35f, y - fy * 0.35f,
                        0.45f, 0.22f, 0.05f, 0.05f,
                        fx, fy, rx, ry, 0.28f, 0.10f, 0.07f);
                break;
            case 22: // Named bosses: oversized armored humanoid with crown and pauldrons.
                appendEnemyBox(out, x, y, 1.10f, 0.34f, 0.32f, 0.58f,
                        fx, fy, rx, ry, 0.24f + hpFraction * 0.10f, 0.18f, 0.13f);
                appendEnemyBox(out, x, y, 1.67f, 0.25f, 0.24f, 0.13f,
                        fx, fy, rx, ry, 0.37f, 0.27f, 0.17f);
                appendEnemyOctahedron(out, x + fx * 0.06f, y + fy * 0.06f,
                        2.02f, 0.19f, 0.21f, fx, fy, rx, ry,
                        0.47f, 0.34f, 0.21f);
                for (int side = -1; side <= 1; side += 2) {
                    appendEnemyBox(out, x + rx * side * 0.40f, y + ry * side * 0.40f,
                            1.44f, 0.15f, 0.19f, 0.44f,
                            fx, fy, rx, ry, 0.28f, 0.20f, 0.13f);
                    appendEnemyOctahedron(out, x + rx * side * 0.30f,
                            y + ry * side * 0.30f, 2.13f, 0.09f, 0.11f,
                            fx, fy, rx, ry, 0.63f, 0.47f, 0.24f);
                }
                break;
            case 23: // Swarm/spinner: several small fast moving creatures in one cluster.
                for (int segment = 0; segment < 4; segment++) {
                    float offsetX = (segment % 2 == 0 ? -1.0f : 1.0f) * 0.13f;
                    float offsetY = (segment < 2 ? -1.0f : 1.0f) * 0.13f;
                    appendEnemyOctahedron(out, x + rx * offsetX + fx * offsetY,
                            y + ry * offsetX + fy * offsetY,
                            0.65f + (segment % 2) * 0.18f,
                            0.10f, 0.12f, fx, fy, rx, ry,
                            0.25f, 0.20f, 0.16f);
                }
                break;
            default: // Generic living mob: the existing biped placeholder.
                appendEnemyBox(out, x, y, 0.78f, 0.22f, 0.18f, 0.38f,
                        fx, fy, rx, ry,
                        0.075f + hpFraction * 0.025f, 0.060f, 0.052f);
                appendEnemyOctahedron(out, x, y, 1.40f, 0.17f, 0.20f,
                        fx, fy, rx, ry, 0.19f, 0.135f, 0.095f);
                appendEnemyBox(out, x + rx * 0.27f, y + ry * 0.27f,
                        0.73f, 0.09f, 0.12f, 0.30f,
                        fx, fy, rx, ry, 0.045f, 0.043f, 0.042f);
                appendEnemyBox(out, x - rx * 0.27f, y - ry * 0.27f,
                        0.73f, 0.09f, 0.12f, 0.30f,
                        fx, fy, rx, ry, 0.045f, 0.043f, 0.042f);
                appendEnemyBox(out, x + rx * 0.12f, y + ry * 0.12f,
                        0.22f, 0.10f, 0.13f, 0.22f,
                        fx, fy, rx, ry, 0.034f, 0.033f, 0.032f);
                appendEnemyBox(out, x - rx * 0.12f, y - ry * 0.12f,
                        0.22f, 0.10f, 0.13f, 0.22f,
                        fx, fy, rx, ry, 0.034f, 0.033f, 0.032f);
                break;
        }
    }

    /** Restore the original Shattered Pixel Dungeon floor heaps as world-space props. */
    private void updateDynamicItems(float[] state) {
        FloatBuilder builder = itemBuilder;
        builder.clear();
        int count = Math.max(0, Math.min(RustFpsBridge.MAX_ITEMS,
                (int)state[RustFpsBridge.ITEM_COUNT]));
        for (int index = 0; index < count; index++) {
            int base = RustFpsBridge.ITEM_DATA_START + index * RustFpsBridge.ITEM_DATA_STRIDE;
            float x = state[base] + 0.5f;
            float y = state[base + 1] + 0.5f;
            int kind = Math.max(0, Math.min(7, (int)state[base + 2]));
            int stack = Math.max(1, (int)state[base + 3]);
            int renderBase = RustFpsBridge.ITEM_RENDER_DATA_START
                    + index * RustFpsBridge.ITEM_RENDER_DATA_STRIDE;
            if (state[renderBase + 1] < 0f) continue;
            float floorZ = Float.isFinite(state[renderBase]) ? state[renderBase] : 0.0f;
            int visual = Math.max(0, Math.min(13, (int)state[renderBase + 1]));
            // The Java renderer emits prop vertices relative to local Z=0.
            // Apply Rust's per-cell floor sample to every primitive so loot and
            // containers remain attached on stair landings and raised rooms.
            builder.zOffset = floorZ;
            float fx = 0.0f;
            float fy = 1.0f;
            float rx = 1.0f;
            float ry = 0.0f;

            switch (kind) {
                case 1: // FOR_SALE: a normal heap with a small brass sale marker.
                    appendEnemyOctahedron(builder, x, y, 0.18f, 0.12f, 0.14f,
                            fx, fy, rx, ry, 0.27f, 0.22f, 0.12f);
                    appendEnemyBox(builder, x, y, 0.29f, 0.045f, 0.045f, 0.045f,
                            fx, fy, rx, ry, 0.62f, 0.47f, 0.16f);
                    break;
                case 2: // CHEST.
                    appendEnemyBox(builder, x, y, 0.26f, 0.24f, 0.23f, 0.20f,
                            fx, fy, rx, ry, 0.30f, 0.17f, 0.075f);
                    appendEnemyBox(builder, x, y, 0.49f, 0.24f, 0.23f, 0.065f,
                            fx, fy, rx, ry, 0.40f, 0.23f, 0.095f);
                    appendEnemyBox(builder, x + fx * 0.245f, y + fy * 0.245f,
                            0.38f, 0.025f, 0.045f, 0.075f,
                            fx, fy, rx, ry, 0.60f, 0.42f, 0.15f);
                    break;
                case 3: // LOCKED_CHEST: reinforced bands and a visible lock plate.
                    appendEnemyBox(builder, x, y, 0.26f, 0.24f, 0.23f, 0.20f,
                            fx, fy, rx, ry, 0.18f, 0.15f, 0.13f);
                    appendEnemyBox(builder, x, y, 0.49f, 0.24f, 0.23f, 0.065f,
                            fx, fy, rx, ry, 0.25f, 0.20f, 0.16f);
                    appendEnemyBox(builder, x + fx * 0.25f, y + fy * 0.25f,
                            0.37f, 0.028f, 0.065f, 0.085f,
                            fx, fy, rx, ry, 0.72f, 0.55f, 0.18f);
                    break;
                case 4: // CRYSTAL_CHEST.
                    appendEnemyBox(builder, x, y, 0.25f, 0.22f, 0.22f, 0.18f,
                            fx, fy, rx, ry, 0.10f, 0.20f, 0.24f);
                    appendEnemyOctahedron(builder, x, y, 0.51f, 0.22f, 0.24f,
                            fx, fy, rx, ry, 0.25f, 0.47f, 0.54f);
                    appendEnemyOctahedron(builder, x, y, 0.57f, 0.10f, 0.12f,
                            fx, fy, rx, ry, 0.39f, 0.66f, 0.72f);
                    break;
                case 5: // TOMB: long stone sarcophagus.
                    appendEnemyBox(builder, x, y, 0.22f, 0.38f, 0.24f, 0.18f,
                            fx, fy, rx, ry, 0.30f, 0.29f, 0.26f);
                    appendEnemyBox(builder, x, y, 0.43f, 0.39f, 0.25f, 0.055f,
                            fx, fy, rx, ry, 0.43f, 0.42f, 0.37f);
                    break;
                case 6: // SKELETON: scattered pale bones.
                    appendEnemyBox(builder, x, y, 0.07f, 0.24f, 0.045f, 0.035f,
                            fx, fy, rx, ry, 0.64f, 0.58f, 0.43f);
                    appendEnemyBox(builder, x, y, 0.08f, 0.045f, 0.23f, 0.035f,
                            fx, fy, rx, ry, 0.64f, 0.58f, 0.43f);
                    appendEnemyOctahedron(builder, x + 0.10f, y - 0.10f,
                            0.09f, 0.08f, 0.09f, fx, fy, rx, ry,
                            0.72f, 0.65f, 0.49f);
                    break;
                case 7: // REMAINS: a small heap of bones and scraps.
                    appendEnemyOctahedron(builder, x, y, 0.12f, 0.11f, 0.17f,
                            fx, fy, rx, ry, 0.43f, 0.37f, 0.28f);
                    appendEnemyBox(builder, x - 0.10f, y + 0.06f, 0.08f,
                            0.16f, 0.025f, 0.025f,
                            fx, fy, rx, ry, 0.69f, 0.62f, 0.48f);
                    break;
                default: // HEAP: 3D model is selected from the actual top item's family.
                    switch (visual) {
                        case 1: // Lost backpack.
                        case 2: // Bag.
                            appendEnemyBox(builder, x, y, 0.22f, 0.17f, 0.15f, 0.19f,
                                    fx, fy, rx, ry, 0.19f, 0.16f, 0.12f);
                            appendEnemyBox(builder, x, y - 0.015f, 0.40f, 0.12f, 0.14f, 0.055f,
                                    fx, fy, rx, ry, 0.29f, 0.23f, 0.16f);
                            appendEnemyBox(builder, x, y + 0.155f, 0.25f, 0.045f, 0.018f, 0.16f,
                                    fx, fy, rx, ry, 0.50f, 0.40f, 0.25f);
                            appendEnemyBox(builder, x, y - 0.155f, 0.25f, 0.045f, 0.018f, 0.16f,
                                    fx, fy, rx, ry, 0.50f, 0.40f, 0.25f);
                            break;
                        case 3: // Weapon.
                            appendEnemyBox(builder, x, y, 0.16f, 0.34f, 0.035f, 0.035f,
                                    fx, fy, rx, ry, 0.20f, 0.21f, 0.20f);
                            appendEnemyBox(builder, x, y + 0.035f, 0.21f, 0.13f, 0.055f, 0.055f,
                                    fx, fy, rx, ry, 0.33f, 0.34f, 0.32f);
                            appendEnemyBox(builder, x, y - 0.13f, 0.13f, 0.11f, 0.045f, 0.035f,
                                    fx, fy, rx, ry, 0.16f, 0.17f, 0.16f);
                            break;
                        case 4: // Armour.
                            appendEnemyBox(builder, x, y, 0.22f, 0.18f, 0.18f, 0.20f,
                                    fx, fy, rx, ry, 0.31f, 0.32f, 0.29f);
                            appendEnemyBox(builder, x, y + 0.17f, 0.23f, 0.035f, 0.13f, 0.16f,
                                    fx, fy, rx, ry, 0.51f, 0.45f, 0.29f);
                            break;
                        case 5: // Potion.
                            appendEnemyOctahedron(builder, x, y, 0.17f, 0.13f, 0.10f,
                                    fx, fy, rx, ry, 0.16f, 0.38f, 0.52f);
                            appendEnemyBox(builder, x, y - 0.015f, 0.31f, 0.055f, 0.055f, 0.045f,
                                    fx, fy, rx, ry, 0.60f, 0.56f, 0.42f);
                            break;
                        case 6: // Scroll.
                            appendEnemyBox(builder, x, y, 0.13f, 0.19f, 0.13f, 0.045f,
                                    fx, fy, rx, ry, 0.70f, 0.61f, 0.39f);
                            appendEnemyBox(builder, x, y + 0.13f, 0.15f, 0.035f, 0.14f, 0.06f,
                                    fx, fy, rx, ry, 0.84f, 0.76f, 0.52f);
                            break;
                        case 7: // Bomb.
                            appendEnemyOctahedron(builder, x, y, 0.17f, 0.14f, 0.13f,
                                    fx, fy, rx, ry, 0.23f, 0.20f, 0.16f);
                            appendEnemyBox(builder, x, y, 0.32f, 0.035f, 0.035f, 0.065f,
                                    fx, fy, rx, ry, 0.58f, 0.42f, 0.18f);
                            break;
                        case 8: // Key.
                            appendEnemyBox(builder, x, y, 0.10f, 0.23f, 0.025f, 0.025f,
                                    fx, fy, rx, ry, 0.68f, 0.56f, 0.22f);
                            appendEnemyBox(builder, x, y + 0.18f, 0.10f, 0.08f, 0.035f, 0.035f,
                                    fx, fy, rx, ry, 0.83f, 0.72f, 0.34f);
                            break;
                        case 9: // Food.
                            appendEnemyOctahedron(builder, x, y, 0.16f, 0.13f, 0.12f,
                                    fx, fy, rx, ry, 0.54f, 0.34f, 0.14f);
                            break;
                        case 10: // Wand.
                            appendEnemyBox(builder, x, y, 0.21f, 0.27f, 0.025f, 0.025f,
                                    fx, fy, rx, ry, 0.26f, 0.19f, 0.12f);
                            appendEnemyOctahedron(builder, x, y + 0.22f, 0.24f, 0.055f, 0.045f,
                                    fx, fy, rx, ry, 0.36f, 0.55f, 0.64f);
                            break;
                        case 11: // Ring.
                            appendEnemyOctahedron(builder, x, y, 0.11f, 0.075f, 0.075f,
                                    fx, fy, rx, ry, 0.75f, 0.65f, 0.28f);
                            break;
                        case 12: // Artifact.
                            appendEnemyOctahedron(builder, x, y, 0.20f, 0.15f, 0.13f,
                                    fx, fy, rx, ry, 0.37f, 0.47f, 0.40f);
                            appendEnemyOctahedron(builder, x, y, 0.36f, 0.075f, 0.07f,
                                    fx, fy, rx, ry, 0.68f, 0.55f, 0.24f);
                            break;
                        case 13: // Gold.
                            appendEnemyBox(builder, x, y, 0.09f, 0.18f, 0.13f, 0.045f,
                                    fx, fy, rx, ry, 0.70f, 0.53f, 0.13f);
                            appendEnemyBox(builder, x + 0.03f, y - 0.025f, 0.17f, 0.13f, 0.12f, 0.035f,
                                    fx, fy, rx, ry, 0.88f, 0.72f, 0.22f);
                            break;
                        default:
                            appendEnemyOctahedron(builder, x, y, 0.15f, 0.12f, 0.14f,
                                    fx, fy, rx, ry, 0.32f, 0.25f, 0.16f);
                            if (stack > 1) {
                                appendEnemyOctahedron(builder, x + 0.10f, y - 0.06f,
                                        0.21f, 0.10f, 0.11f, fx, fy, rx, ry,
                                        0.43f, 0.34f, 0.19f);
                            }
                            if (stack > 4) {
                                appendEnemyOctahedron(builder, x - 0.10f, y + 0.06f,
                                        0.19f, 0.09f, 0.10f, fx, fy, rx, ry,
                                        0.38f, 0.30f, 0.17f);
                            }
                            break;
                    }
                    break;
            }
        }

        builder.zOffset = 0.0f;
        itemVertexCount = builder.size / STRIDE;
        if (itemVertexCount > MAX_ITEM_VERTICES) {
            throw new IllegalStateException("FPS item mesh exceeded its bounded vertex budget");
        }
        if (itemVertexCount > 0) {
            uploadVertices(itemMesh, builder.data, builder.size);
        }
    }

    // Immutable topology and builder-owned scratch: no short-lived arrays
    // for each procedural primitive on the Android render thread.
    private static final float[][] BOX_SIGNS = {
            {-1, -1, -1}, {1, -1, -1}, {1, 1, -1}, {-1, 1, -1},
            {-1, -1, 1}, {1, -1, 1}, {1, 1, 1}, {-1, 1, 1}
    };
    private static final int[][] BOX_FACES = {
            {0, 2, 1}, {0, 3, 2}, {4, 5, 6}, {4, 6, 7},
            {0, 4, 7}, {0, 7, 3}, {1, 2, 6}, {1, 6, 5},
            {0, 1, 5}, {0, 5, 4}, {3, 7, 6}, {3, 6, 2}
    };
    private static final int[][] OCTAHEDRON_FACES = {
            {0, 2, 4}, {0, 4, 3}, {0, 3, 5}, {0, 5, 2},
            {1, 4, 2}, {1, 3, 4}, {1, 5, 3}, {1, 2, 5}
    };

    private static void setPrimitivePoint(float[] point, float x, float y, float z) {
        point[0] = x;
        point[1] = y;
        point[2] = z;
    }

    // Reuse the depth-tested dynamic batch. Skip both geometry and upload
    // while the same crates are its only contents. Sprite uploads are independent.
    private void updateOpaqueBatch(FloatBuilder out, float[] state) {
        int visible = 0;
        int start = RustFpsBridge.VEHICLE_CRATE_START;
        int stride = RustFpsBridge.VEHICLE_CRATE_STRIDE;
        boolean cratesOnly = out.size == 0 && state[RustFpsBridge.DEBRIS_COUNT] == 0;
        boolean unchanged = cratesOnly;
        if (vehicleFrame != null && vehicleFrame.length >= start) {
            int count = Math.min(RustFpsBridge.VEHICLE_CRATE_CAPACITY,
                    Math.min((vehicleFrame.length - start) / stride,
                            (int)vehicleFrame[RustFpsBridge.VEHICLE_CRATE_COUNT]));
            for (int i = 0; i < count; i++) {
                int offset = i * stride;
                int p = start + offset;
                float x = vehicleFrame[p], y = vehicleFrame[p + 1];
                if (!worldCamera.frustum.sphereInFrustum(x, y, 0.5f, 0.87f)) continue;
                visible |= 1 << i;
                for (int j = 0; j < stride; j++) {
                    float value = vehicleFrame[p + j];
                    if (uploadedCrates[offset + j] != value) unchanged = false;
                    uploadedCrates[offset + j] = value;
                }
            }
        }
        if (visible != 0 && unchanged && visible == uploadedCrateMask) return;
        uploadedCrateMask = 0;
        for (int bits = visible; bits != 0; bits &= bits - 1) {
            if (out.size / STRIDE + CRATE_VERTICES > MAX_ENEMY_VERTICES) break;
            int p = Integer.numberOfTrailingZeros(bits) * stride;
            appendDriveCrate(out, uploadedCrates[p], uploadedCrates[p + 1], uploadedCrates[p + 2] > 0);
        }
        appendDebris(out, state);
        enemyVertexCount = out.size / STRIDE;
        if (enemyVertexCount > MAX_ENEMY_VERTICES) {
            throw new IllegalStateException("FPS enemy mesh exceeded its bounded vertex budget");
        }
        if (enemyVertexCount > 0) {
            uploadVertices(enemyMesh, out.data, out.size);
            if (cratesOnly) uploadedCrateMask = visible;
        }
    }

    // Rust supplies centre and damage. Two planks, a hazard stripe and two
    // dark steel hoops fit the one-tile footprint. Dents crush the upper plank.
    private static void appendDriveCrate(FloatBuilder out, float x, float y, boolean dented) {
        float top = dented ? 0.63f : 0.96f;
        appendEnemyBox(out, x, y, 0.17f, 0.47f, 0.47f, 0.17f,
                1, 0, 0, 1, 0.56f, 0.29f, 0.11f);
        appendEnemyBox(out, x, y, 0.40f, 0.48f, 0.48f, 0.06f,
                1, 0, 0, 1, 1.0f, dented ? 0.18f : 0.78f, 0.05f);
        appendEnemyBox(out, x, y, (top + 0.46f) * 0.5f, 0.47f, 0.47f, (top - 0.46f) * 0.5f,
                1, 0, 0, 1, 0.72f, 0.42f, 0.18f);
        for (int side = -1; side <= 1; side += 2) {
            appendEnemyBox(out, x, y + side * 0.32f, top * 0.5f + 0.015f,
                    0.495f, 0.05f, top * 0.5f, 1, 0, 0, 1, 0.16f, 0.18f, 0.21f);
        }
    }

    // Rust owns motion, collision, interpolation and lifetime. Count zero
    // leaves the stale tail untouched for both driving and on-foot frames.
    private void appendDebris(FloatBuilder out, float[] state) {
        int count = Math.min(RustFpsBridge.DEBRIS_CAPACITY, (int)state[RustFpsBridge.DEBRIS_COUNT]);
        for (int i = 0; i < count && out.size / STRIDE + 36 <= MAX_ENEMY_VERTICES; i++) {
            int p = RustFpsBridge.DEBRIS_START + i * RustFpsBridge.DEBRIS_STRIDE;
            float x = state[p], y = state[p + 1], z = state[p + 2], angle = state[p + 3], r = state[p + 4];
            if (!worldCamera.frustum.sphereInFrustum(x, y, z, r * 1.6f)) continue;
            float fx = (float)Math.sin(angle), fy = (float)Math.cos(angle);
            int kind = (int)state[p + 5];
            int color = kind == 1 ? 0xD43A22 : kind == 2 ? 0x53A052 : kind == 3 ? 0xEAB641 : 0xAA7040;
            appendEnemyBox(out, x, y, z, r, kind == 0 ? r * 0.35f : r * 0.72f,
                    kind == 0 ? r * 0.28f : r, fx, fy, -fy, fx,
                    (color >> 16) / 255f, ((color >> 8) & 255) / 255f, (color & 255) / 255f);
        }
    }

    private static void appendEnemyBox(FloatBuilder out, float centerX, float centerY,
                                       float centerZ, float halfForward, float halfRight,
                                       float halfHeight, float forwardX, float forwardY,
                                       float rightX, float rightY, float red, float green,
                                       float blue) {
        float[][] signs = BOX_SIGNS;
        float[][] points = out.primitivePoints;
        for (int i = 0; i < signs.length; i++) {
            float localForward = signs[i][0] * halfForward;
            float localRight = signs[i][1] * halfRight;
            points[i][0] = centerX + forwardX * localForward + rightX * localRight;
            points[i][1] = centerY + forwardY * localForward + rightY * localRight;
            points[i][2] = centerZ + signs[i][2] * halfHeight;
        }
        for (int[] face : BOX_FACES) {
            appendEnemyTriangle(out, points[face[0]], points[face[1]], points[face[2]],
                    red, green, blue);
        }
    }

    private static void appendEnemyOctahedron(FloatBuilder out, float x, float y, float z,
                                              float radius, float depth, float forwardX,
                                              float forwardY, float rightX, float rightY,
                                              float red, float green, float blue) {
        float[][] p = out.primitivePoints;
        setPrimitivePoint(p[0], x, y, z + radius);
        setPrimitivePoint(p[1], x, y, z - radius);
        setPrimitivePoint(p[2], x + forwardX * depth, y + forwardY * depth, z);
        setPrimitivePoint(p[3], x - forwardX * depth, y - forwardY * depth, z);
        setPrimitivePoint(p[4], x + rightX * depth, y + rightY * depth, z);
        setPrimitivePoint(p[5], x - rightX * depth, y - rightY * depth, z);
        for (int[] face : OCTAHEDRON_FACES) {
            appendEnemyTriangle(out, p[face[0]], p[face[1]], p[face[2]],
                    red, green, blue);
        }
    }

    private static void appendEnemyTriangle(FloatBuilder out, float[] a, float[] b, float[] c,
                                            float red, float green, float blue) {
        float ax = b[0] - a[0];
        float ay = b[1] - a[1];
        float az = b[2] - a[2];
        float bx = c[0] - a[0];
        float by = c[1] - a[1];
        float bz = c[2] - a[2];
        float nx = ay * bz - az * by;
        float ny = az * bx - ax * bz;
        float nz = ax * by - ay * bx;
        float length = (float)Math.sqrt(nx * nx + ny * ny + nz * nz);
        if (length <= 0.000001f) {
            return;
        }
        nx /= length;
        ny /= length;
        nz /= length;
        out.vertex(a[0], a[1], a[2], nx, ny, nz, 0.0f, 0.0f, red, green, blue, 1.0f);
        out.vertex(b[0], b[1], b[2], nx, ny, nz, 0.0f, 0.0f, red, green, blue, 1.0f);
        out.vertex(c[0], c[1], c[2], nx, ny, nz, 0.0f, 0.0f, red, green, blue, 1.0f);
    }

    private void drawRetroOutput(int width, int height, float[] state) {
        GL30 gl = Gdx.gl30;
        gl.glViewport(0, 0, width, height);
        gl.glDisable(GL30.GL_DEPTH_TEST);
        gl.glDisable(GL30.GL_CULL_FACE);
        gl.glDisable(GL30.GL_BLEND);
        gl.glClearColor(0.008f, 0.010f, 0.013f, 1.0f);
        gl.glClear(GL30.GL_COLOR_BUFFER_BIT);

        Texture sceneTexture = sceneBuffer.getColorBufferTexture();
        sceneTexture.bind(0);
        postShader.bind();
        postShader.setUniformi("u_scene", 0);
        postShader.setUniform4fv("u_cuts[0]", cuts, 0, 16);
        if (yogGate != null) postShader.setUniformf("u_gate", yogGate[5], yogGate[6], yogGate[7], yogGate[8]);
        else postShader.setUniformf("u_gate", 0f, 0f, 0f, 0f);
        postShader.setUniformf("u_resolution", (float)width, (float)height);
        // Apply one radial bodycam lens to the complete world + weapon
        // framebuffer. The native-resolution HUD is composed afterward.
        postShader.setUniformf("u_lens",
                clamp(state[RustFpsBridge.LENS_DISTORTION], 0.0f, 0.48f));
        postShader.setUniformf("u_chroma",
                film * clamp(state[RustFpsBridge.CHROMATIC_ABERRATION] * 0.30f, 0.0f, 0.055f));
        postShader.setUniformf("u_vignette",
                clamp(state[RustFpsBridge.VIGNETTE] * 1.4f, 0.0f, 0.60f));
        // A restrained red heartbeat appears only while the operator is
        // critically wounded. It is a visual cue and never changes gameplay.
        float criticalHealth = clamp((35.0f - Math.max(0.0f,
                state[RustFpsBridge.PLAYER_HP])) / 27.0f, 0.0f, 1.0f);
        if (state[RustFpsBridge.PLAYER_ALIVE] < 0.5f) {
            criticalHealth = 0.0f;
        }
        postShader.setUniformf("u_critical", criticalHealth);
        postShader.setUniformf("u_grain",
                film * clamp(state[RustFpsBridge.SENSOR_GRAIN] * 0.85f, 0.0f, 0.12f));
        postShader.setUniformf("u_scanlines",
                film * clamp(state[RustFpsBridge.SCANLINE_STRENGTH] * 0.60f, 0.0f, 0.08f));
        postShader.setUniformf("u_time", postTime);
        fullscreenQuad.render(postShader, GL20.GL_TRIANGLES);
    }

    private void ensureSceneBuffer(int width, int height) {
        if (sceneBuffer != null && sceneWidth == width && sceneHeight == height) {
            return;
        }
        FrameBuffer next = new FrameBuffer(Pixmap.Format.RGBA8888, width, height, true);
        try {
            next.getColorBufferTexture().setFilter(sampling, sampling);
        } catch (RuntimeException unavailable) {
            next.dispose();
            throw unavailable;
        }
        if (sceneBuffer != null) sceneBuffer.dispose();
        sceneBuffer = next;
        sceneWidth = width;
        sceneHeight = height;
    }

    /** Validate the Java source and actual VBO capacity before LibGDX's native copy. */
    private void uploadVertices(Mesh mesh, float[] data, int count) {
        uploadVertices(mesh, data, 0, count);
    }

    private void uploadVertices(Mesh mesh, float[] data, int offset, int count) {
        int stride = mesh.getVertexSize() / Float.BYTES;
        if (stride <= 0 || offset < 0 || offset % stride != 0
                || count < 0 || count > data.length - offset || count % stride != 0
                || count / stride > mesh.getMaxVertices()) {
            throw new IllegalArgumentException("FPS vertex upload exceeds mesh capacity: "
                    + count + " floats, stride=" + stride + ", max=" + mesh.getMaxVertices());
        }
        mesh.setVertices(data, offset, count);
        if (stats != null) stats.meshWrite(count);
    }

    private static Mesh createWorldMesh(int vertexCount) {
        return createMesh(true, vertexCount);
    }

    private Mesh createDoorPanelMesh() {
        FloatBuilder vertices = new FloatBuilder(STRIDE * 60);
        appendDoorBox(vertices);
        appendDoorInset(vertices, -0.081f, -1.0f);
        appendDoorInset(vertices, 0.081f, 1.0f);
        Mesh mesh = createWorldMesh(vertices.size / STRIDE);
        uploadVertices(mesh, vertices.data, vertices.size);
        return mesh;
    }

    private static void appendDoorBox(FloatBuilder out) {
        float x0 = -0.5f, x1 = 0.5f, y0 = -0.08f, y1 = 0.08f, z0 = 0.0f, z1 = 1.0f;
        float[] wood = {0.235f, 0.125f, 0.064f};
        appendDoorQuad(out, x0, y0, z0, x1, y0, z0, x1, y0, z1, x0, y0, z1,
                0, -1, 0, wood);
        appendDoorQuad(out, x0, y1, z0, x0, y1, z1, x1, y1, z1, x1, y1, z0,
                0, 1, 0, wood);
        appendDoorQuad(out, x0, y1, z0, x0, y0, z0, x0, y0, z1, x0, y1, z1,
                -1, 0, 0, wood);
        appendDoorQuad(out, x1, y0, z0, x1, y1, z0, x1, y1, z1, x1, y0, z1,
                1, 0, 0, wood);
        appendDoorQuad(out, x0, y1, z0, x1, y1, z0, x1, y0, z0, x0, y0, z0,
                0, 0, -1, wood);
        appendDoorQuad(out, x0, y0, z1, x1, y0, z1, x1, y1, z1, x0, y1, z1,
                0, 0, 1, wood);
    }

    private static void appendDoorInset(FloatBuilder out, float faceY, float normalY) {
        float[] inset = {0.125f, 0.065f, 0.033f};
        float x0 = -0.38f, x1 = 0.38f;
        appendDoorQuad(out, x0, faceY, 0.13f, x1, faceY, 0.13f,
                x1, faceY, 0.43f, x0, faceY, 0.43f,
                0, normalY, 0, inset);
        appendDoorQuad(out, x0, faceY, 0.58f, x1, faceY, 0.58f,
                x1, faceY, 0.88f, x0, faceY, 0.88f,
                0, normalY, 0, inset);
    }

    private static void appendDoorQuad(FloatBuilder out,
                                       float ax, float ay, float az,
                                       float bx, float by, float bz,
                                       float cx, float cy, float cz,
                                       float dx, float dy, float dz,
                                       float nx, float ny, float nz, float[] color) {
        appendDoorVertex(out, ax, ay, az, nx, ny, nz, 0.0f, 0.0f, color);
        appendDoorVertex(out, bx, by, bz, nx, ny, nz, 1.0f, 0.0f, color);
        appendDoorVertex(out, cx, cy, cz, nx, ny, nz, 1.0f, 1.0f, color);
        appendDoorVertex(out, ax, ay, az, nx, ny, nz, 0.0f, 0.0f, color);
        appendDoorVertex(out, cx, cy, cz, nx, ny, nz, 1.0f, 1.0f, color);
        appendDoorVertex(out, dx, dy, dz, nx, ny, nz, 0.0f, 1.0f, color);
    }

    private static void appendDoorVertex(FloatBuilder out, float x, float y, float z,
                                         float nx, float ny, float nz, float u, float v,
                                         float[] color) {
        out.vertex(x, y, z, nx, ny, nz, u, v,
                color[0], color[1], color[2], 1.0f);
    }

    private static Mesh createDynamicWorldMesh(int vertexCount) {
        return createMesh(false, vertexCount);
    }

    private static Mesh createMesh(boolean isStatic, int vertexCount) {
        return new Mesh(isStatic, Math.max(1, vertexCount), 0,
                new VertexAttribute(VertexAttributes.Usage.Position, 3, "a_position"),
                new VertexAttribute(VertexAttributes.Usage.Normal, 3, "a_normal"),
                new VertexAttribute(VertexAttributes.Usage.TextureCoordinates, 2, "a_texCoord0"),
                new VertexAttribute(VertexAttributes.Usage.ColorUnpacked, 4, "a_color"));
    }

    private static float clamp(float value, float min, float max) {
        return Math.max(min, Math.min(max, value));
    }

    @Override
    public void close() {
        if (labPhoto != null) {
            labPhoto.dispose();
            labPhoto = null;
        }
        uploadedWorldBridge = null;
        if (surfaceCarMesh != null) surfaceCarMesh.dispose();
        if (worldMesh != null) {
            worldMesh.dispose();
        }
        ratBillboardMesh.dispose();
        ratShadowMesh.dispose();
        itemSpriteMesh.dispose();
        floatingItemSpriteMesh.dispose();
        ratTexture.dispose();
        tileAtlas.dispose();
        if (dungeonTorchMesh != null) dungeonTorchMesh.dispose();
        if (dungeonLightmap != null) {
            dungeonLightmap.getTextureData().consumePixmap().dispose();
            dungeonLightmap.dispose();
        }
        if (townLightmap != null) {
            townLightmap.getTextureData().consumePixmap().dispose();
            townAtlas.getTextureData().consumePixmap().dispose();
            townLightmap.dispose();
            townAtlas.dispose();
            townGallery.dispose();
        }
        if (waterTexture != null) waterTexture.dispose();
        itemTexture.dispose();
        for (EnemySpriteBatch batch : enemySpriteBatches.values()) {
            batch.dispose();
        }
        enemySpriteBatches.clear();
        if (sceneFxMesh != null) sceneFxMesh.dispose();
        if (throwModel != null) throwModel.dispose();
        if (enemyMesh != null) {
            enemyMesh.dispose();
        }
        if (itemMesh != null) {
            itemMesh.dispose();
        }
        if (dzekBodyMesh != null) dzekBodyMesh.dispose();
        if (moonBossMesh != null) moonBossMesh.dispose();
        if (weaponMesh != null) {
            weaponMesh.dispose();
        }
        uploadedWeaponVertices = null;
        if (sceneBuffer != null) {
            sceneBuffer.dispose();
        }
        fullscreenQuad.dispose();
        doorPanelMesh.dispose();
        if (fractureDebrisMesh != null) fractureDebrisMesh.dispose();
        clearFractureMeshes();
        flashlightBeamMesh.dispose();
        if (challengeMesh != null) challengeMesh.dispose();
        muzzleFlashMesh.dispose();
        if (black_Wolf_Dzek != null) black_Wolf_Dzek.dispose();
        bladeAtlas.dispose();
        jackAtlas.dispose();
        jackShader.dispose();
        worldShader.dispose();
        beamShader.dispose();
        flashShader.dispose();
        postShader.dispose();
        ratBillboardShader.dispose();
    }

    private static final class EnemySpriteBatch {
        final Texture texture;
        Mesh mesh;
        float[] vertices = new float[RustFpsBridge.MAX_ENEMIES * 6 * 5];
        int vertexCount;

        final boolean prism;

        EnemySpriteBatch(String texturePath) {
            this(texturePath, false);
        }

        EnemySpriteBatch(String texturePath, boolean prism) {
            this.prism = prism;
            texture = new Texture(Gdx.files.internal(texturePath));
            texture.setFilter(Texture.TextureFilter.Nearest, Texture.TextureFilter.Nearest);
            texture.setWrap(Texture.TextureWrap.ClampToEdge, Texture.TextureWrap.ClampToEdge);
            mesh = createMesh(RustFpsBridge.MAX_ENEMIES * 6);
        }

        private static Mesh createMesh(int capacity) {
            return new Mesh(false, capacity, 0,
                    new VertexAttribute(VertexAttributes.Usage.Position, 3, "a_position"),
                    new VertexAttribute(VertexAttributes.Usage.TextureCoordinates, 2, "a_texCoord0"));
        }

        void ensureCapacity(int requiredVertices) {
            if (requiredVertices <= vertices.length / 5) return;
            int capacity = Math.max(requiredVertices, vertices.length / 5 * 2);
            float[] expanded = java.util.Arrays.copyOf(vertices, capacity * 5);
            Mesh replacement = createMesh(capacity);
            mesh.dispose();
            mesh = replacement;
            vertices = expanded;
        }

        void dispose() {
            mesh.dispose();
            texture.dispose();
        }
    }

    private static final class FloatBuilder {
        private final float[][] primitivePoints = new float[8][3];
        private float[] data;
        private int size;

        FloatBuilder(int capacity) {
            data = new float[Math.max(capacity, STRIDE * 36)];
        }

        float zOffset;

        void clear() {
            size = 0;
            zOffset = 0.0f;
        }

        void vertex(float x, float y, float z, float nx, float ny, float nz,
                    float u, float v, float red, float green, float blue, float alpha) {
            ensure(size + STRIDE);
            data[size] = x;
            data[size + 1] = y;
            data[size + 2] = z + zOffset;
            data[size + 3] = nx;
            data[size + 4] = ny;
            data[size + 5] = nz;
            data[size + 6] = u;
            data[size + 7] = v;
            data[size + 8] = red;
            data[size + 9] = green;
            data[size + 10] = blue;
            data[size + 11] = alpha;
            size += STRIDE;
        }

        private void ensure(int required) {
            if (required > data.length) {
                int next = Math.max(required, data.length * 2);
                float[] expanded = new float[next];
                System.arraycopy(data, 0, expanded, 0, size);
                data = expanded;
            }
        }
    }
}
