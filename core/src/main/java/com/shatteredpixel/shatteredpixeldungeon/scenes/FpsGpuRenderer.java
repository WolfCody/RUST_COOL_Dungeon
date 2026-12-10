package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.badlogic.gdx.Gdx;
import com.badlogic.gdx.graphics.GL20;
import com.badlogic.gdx.graphics.GL30;
import com.badlogic.gdx.graphics.Mesh;
import com.badlogic.gdx.graphics.PerspectiveCamera;
import com.badlogic.gdx.graphics.Pixmap;
import com.badlogic.gdx.graphics.Texture;
import com.badlogic.gdx.graphics.VertexAttribute;
import com.badlogic.gdx.graphics.VertexAttributes;
import com.badlogic.gdx.graphics.glutils.FrameBuffer;
import com.badlogic.gdx.graphics.glutils.ShaderProgram;
import com.badlogic.gdx.math.Matrix4;
import com.badlogic.gdx.math.Vector3;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;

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

    private static final int WORLD_WIDTH = 480;
    private static final int WORLD_HEIGHT = 270;
    private static final int STRIDE = RustFpsBridge.GPU_VERTEX_STRIDE;
    private static final int MAX_ENEMY_VERTICES = 16_384;
    private static final int MAX_ITEM_VERTICES = 8_192;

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
            "uniform vec3 u_cameraPos;",
            "out vec3 v_worldPos;",
            "out vec3 v_normal;",
            "out vec2 v_uv;",
            "out vec4 v_color;",
            "out float v_viewDepth;",
            "void main() {",
            "  vec4 world = u_model * vec4(a_position, 1.0);",
            "  v_worldPos = world.xyz;",
            "  v_normal = normalize(mat3(u_model) * a_normal);",
            "  v_uv = a_texCoord0;",
            "  v_color = a_color;",
            "  v_viewDepth = length((u_view * world).xyz);",
            "  gl_Position = u_projViewTrans * world;",
            "}");

    private static final String WORLD_FRAGMENT = String.join("\n",
            "#version 300 es",
            "precision highp float;",
            "in vec3 v_worldPos;",
            "in vec3 v_normal;",
            "in vec2 v_uv;",
            "in vec4 v_color;",
            "in float v_viewDepth;",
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
            "uniform float u_flashlightEnabled;",
            "uniform vec3 u_flashlightColor;",
            "uniform float u_flashlightIntensity;",
            "out vec4 fragColor;",
            "void main() {",
            "  vec3 normal = normalize(v_normal);",
            "  vec3 sunDir = normalize(u_sunDirection);",
            "  float diffuse = max(dot(normal, sunDir), 0.0);",
            "  float hardLight = 0.16 + diffuse * 0.86;",
            "  float stoneGrain = 0.965 + 0.035 * fract(sin(dot(floor(v_uv * 8.0), vec2(12.9898, 78.233))) * 43758.5453);",
            "  vec3 lit = v_color.rgb * hardLight * stoneGrain;",
            "  vec3 toFlash = u_flashPos - v_worldPos;",
            "  float flashDistance = length(toFlash);",
            "  float attenuation = max(1.0 - flashDistance / max(u_flashRadius, 0.001), 0.0);",
            "  float flashDiffuse = max(dot(normal, normalize(toFlash + vec3(0.0001))), 0.0);",
            "  lit += u_flashColor * attenuation * attenuation * flashDiffuse * u_flashIntensity * 1.8;",
            "  vec3 spotlightVector = v_worldPos - u_flashlightPos;",
            "  float spotlightDistance = length(spotlightVector);",
            "  vec3 spotlightRay = spotlightVector / max(spotlightDistance, 0.0001);",
            "  float spotlightCone = smoothstep(0.82, 0.95, dot(normalize(u_flashlightDirection), spotlightRay));",
            "  float spotlightRange = max(1.0 - spotlightDistance / 10.0, 0.0);",
            "  float spotlightDiffuse = max(dot(normal, -spotlightRay), 0.0);",
            "  lit += vec3(0.62, 0.66, 0.68) * spotlightCone * spotlightRange * spotlightRange * spotlightDiffuse * u_flashlightEnabled * 1.45;",
            "  vec3 fromLamp = v_worldPos - u_flashlightPos;",
            "  float lampDistance = length(fromLamp);",
            "  float lampAttenuation = max(1.0 - lampDistance / 8.5, 0.0);",
            "  float lampCone = smoothstep(0.72, 0.91, dot(normalize(fromLamp + vec3(0.00001)), normalize(u_flashlightDirection)));",
            "  float lampDiffuse = max(dot(normal, normalize(-fromLamp + vec3(0.00001))), 0.0);",
            "  lit += u_flashlightColor * lampAttenuation * lampAttenuation * lampCone * lampDiffuse * u_flashlightIntensity * 2.4;",
            "  float fog = exp(-u_fogDensity * v_viewDepth);",
            "  vec3 colour = mix(u_fogColor, lit, clamp(fog, 0.0, 1.0));",
            "  fragColor = vec4(colour, v_color.a);",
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

    private static final String POST_FRAGMENT = String.join("\n",
            "#version 300 es",
            "precision highp float;",
            "in vec2 v_uv;",
            "uniform sampler2D u_scene;",
            "uniform vec2 u_resolution;",
            "uniform float u_lens;",
            "uniform float u_chroma;",
            "uniform float u_vignette;",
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
            "  vec2 warped = centred * (1.0 + u_lens * radius2);",
            "  vec2 uv = 0.5 + warped / vec2(aspect, 1.0);",
            "  vec2 radial = normalize(centred + vec2(0.00001));",
            "  vec2 fringe = radial * (u_chroma * radius2) / vec2(aspect, 1.0);",
            "  float inside = step(0.0, uv.x) * step(uv.x, 1.0) * step(0.0, uv.y) * step(uv.y, 1.0);",
            "  float red = texture(u_scene, clamp(uv + fringe, 0.0, 1.0)).r;",
            "  float green = texture(u_scene, clamp(uv, 0.0, 1.0)).g;",
            "  float blue = texture(u_scene, clamp(uv - fringe, 0.0, 1.0)).b;",
            "  vec3 colour = vec3(red, green, blue);",
            "  float vignette = 1.0 - u_vignette * smoothstep(0.08, 0.90, radius2);",
            "  float grain = (noise(gl_FragCoord.xy) - 0.5) * u_grain;",
            "  float scan = 1.0 - u_scanlines * (0.5 + 0.5 * sin(gl_FragCoord.y * 3.14159265));",
            "  float dither = (noise(floor(gl_FragCoord.xy * 0.25)) - 0.5) * 0.035;",
            "  colour = max(colour * vignette * scan + grain + dither, vec3(0.0));",
            "  colour = floor(clamp(colour, 0.0, 1.0) * 4.0 + 0.5) / 4.0;",
            "  fragColor = vec4(colour * inside, 1.0);",
            "}");

    private final ShaderProgram worldShader;
    private final ShaderProgram postShader;
    private final Mesh fullscreenQuad;
    private final PerspectiveCamera worldCamera = new PerspectiveCamera();
    private final PerspectiveCamera weaponCamera = new PerspectiveCamera();
    private final Matrix4 modelMatrix = new Matrix4();
    private final Matrix4 identityMatrix = new Matrix4();
    private final Vector3 right = new Vector3();
    private final Vector3 up = new Vector3();
    private final Vector3 weaponPosition = new Vector3();
    private final Vector3 flashlightPosition = new Vector3();
    private final Vector3 flashlightDirection = new Vector3();
    private final Vector3 axisX = new Vector3();
    private final Vector3 axisY = new Vector3();
    private final Vector3 axisZ = new Vector3();
    private final Vector3 flashlightPosition = new Vector3();
    private final Vector3 flashlightDirection = new Vector3();

    private Mesh worldMesh;
    private Mesh enemyMesh;
    private Mesh itemMesh;
    private Mesh weaponMesh;
    private FrameBuffer sceneBuffer;
    private float[] uploadedWorldData;
    private int worldVertexCount;
    private int enemyVertexCount;
    private int itemVertexCount;
    private int sceneWidth = -1;
    private int sceneHeight = -1;
    private float postTime;
    private float flashlightEnabled;

    public FpsGpuRenderer() {
        ShaderProgram.pedantic = false;
        worldShader = new ShaderProgram(WORLD_VERTEX, WORLD_FRAGMENT);
        postShader = new ShaderProgram(QUAD_VERTEX, POST_FRAGMENT);
        if (!worldShader.isCompiled()) {
            throw new IllegalStateException("GLES3 world shader failed: " + worldShader.getLog());
        }
        if (!postShader.isCompiled()) {
            throw new IllegalStateException("GLES3 retro post shader failed: " + postShader.getLog());
        }

        fullscreenQuad = new Mesh(true, 6, 0,
                new VertexAttribute(VertexAttributes.Usage.Position, 2, "a_position"),
                new VertexAttribute(VertexAttributes.Usage.TextureCoordinates, 2, "a_texCoord0"));
        fullscreenQuad.setVertices(new float[] {
                -1.0f, -1.0f, 0.0f, 1.0f,
                 1.0f, -1.0f, 1.0f, 1.0f,
                 1.0f,  1.0f, 1.0f, 0.0f,
                -1.0f, -1.0f, 0.0f, 1.0f,
                 1.0f,  1.0f, 1.0f, 0.0f,
                -1.0f,  1.0f, 0.0f, 0.0f
        });

        enemyMesh = createDynamicWorldMesh(MAX_ENEMY_VERTICES);
        itemMesh = createDynamicWorldMesh(MAX_ITEM_VERTICES);
        ensureSceneBuffer(WORLD_WIDTH, WORLD_HEIGHT);
    }

    public void render(float[] state, float[] worldVertices, float[] weaponVertices) {
        if (state == null || state.length < RustFpsBridge.STATE_FLOATS
                || worldVertices == null || weaponVertices == null) {
            throw new IllegalArgumentException("FPS GPU frame data is incomplete");
        }
        uploadWorldIfChanged(worldVertices);
        updateDynamicEnemies(state);
        updateDynamicItems(state);
        if (weaponMesh == null) {
            weaponMesh = createDynamicWorldMesh(weaponVertices.length / STRIDE);
        }
        weaponMesh.setVertices(weaponVertices, 0, weaponVertices.length);

        int screenWidth = Math.max(1, Gdx.graphics.getWidth());
        int screenHeight = Math.max(1, Gdx.graphics.getHeight());
        int[] targetSize = chooseLowResolutionSize(screenWidth, screenHeight);
        ensureSceneBuffer(targetSize[0], targetSize[1]);

        updateCamera(state, targetSize[0], targetSize[1]);
        configureWeaponCamera(targetSize[0], targetSize[1], state);
        buildWeaponModelMatrix(state);
        flashlightEnabled = clamp(state[RustFpsBridge.FLASHLIGHT_ENABLED], 0.0f, 1.0f);
        // The beam starts at the actual lamp lens on the Rust-authored AK-102
        // attachment and follows that attachment's barrel axis.
        flashlightPosition.set(weaponPosition)
                .mulAdd(axisX, 0.995f)
                .mulAdd(axisY, 0.105f)
                .mulAdd(axisZ, 0.19f);
        flashlightDirection.set(axisX).nor();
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

            Vector3 cameraPosition = worldCamera.position;
            Vector3 flashPosition = new Vector3(cameraPosition)
                    .mulAdd(worldCamera.direction, 2.35f)
                    .mulAdd(right, 0.75f)
                    .mulAdd(up, -1.20f);
            float flash = clamp(state[RustFpsBridge.MUZZLE_FLASH], 0.0f, 1.0f);

            // Calculate the exact mounted-light transform from the same AK-102
            // model matrix used for the weapon and both attached wolf paws.
            configureWeaponCamera(targetSize[0], targetSize[1], state);
            buildWeaponModelMatrix(state);
            flashlightPosition.set(weaponPosition)
                    .mulAdd(axisX, 1.23f)
                    .mulAdd(axisY, 0.12f)
                    .mulAdd(axisZ, 0.185f);
            flashlightDirection.set(axisX).nor();
            float flashlightIntensity = clamp(state[RustFpsBridge.FLASHLIGHT_ON], 0.0f, 1.0f);

            drawWorldMesh(worldMesh, worldVertexCount, worldCamera, flashPosition, flash,
                    flashlightPosition, flashlightDirection, flashlightIntensity, 0.075f);
            drawWorldMesh(enemyMesh, enemyVertexCount, worldCamera, flashPosition, flash,
                    flashlightPosition, flashlightDirection, flashlightIntensity, 0.075f);
            drawWorldMesh(itemMesh, itemVertexCount, worldCamera, flashPosition, flash,
                    flashlightPosition, flashlightDirection, flashlightIntensity, 0.075f);

            // A separate foreground depth pass: retain world colour, clear only
            // depth, then depth-test the rifle and attached wolf paws together.
            gl.glClear(GL30.GL_DEPTH_BUFFER_BIT);
            drawWeaponMesh(weaponVertices.length / STRIDE, flashPosition, flash);
            drawWeaponMesh(weaponVertices.length / STRIDE, flashPosition, flash,
                    flashlightPosition, flashlightDirection, flashlightIntensity);
        } finally {
            sceneBuffer.end();
        }

        drawRetroOutput(screenWidth, screenHeight, state);
    }

    private void uploadWorldIfChanged(float[] worldVertices) {
        if (uploadedWorldData == worldVertices && worldMesh != null) {
            return;
        }
        int vertexCount = worldVertices.length / STRIDE;
        if (vertexCount <= 0 || vertexCount > 500_000 || worldVertices.length % STRIDE != 0) {
            throw new IllegalArgumentException("Rust world mesh has an invalid vertex layout");
        }
        if (worldMesh != null) {
            worldMesh.dispose();
        }
        worldMesh = createWorldMesh(vertexCount);
        worldMesh.setVertices(worldVertices);
        uploadedWorldData = worldVertices;
        worldVertexCount = vertexCount;
    }

    private void drawWorldMesh(Mesh mesh, int vertexCount, PerspectiveCamera camera,
                               Vector3 flashPosition, float flash, Vector3 lampPosition,
                               Vector3 lampDirection, float lampIntensity, float fogDensity) {
        if (mesh == null || vertexCount <= 0) {
            return;
        }
        worldShader.begin();
        try {
            setWorldUniforms(camera, flashPosition, flash, lampPosition, lampDirection,
                    lampIntensity, fogDensity, identityMatrix);
            mesh.render(worldShader, GL20.GL_TRIANGLES, 0, vertexCount);
        } finally {
            worldShader.end();
        }
    }

    private void drawWeaponMesh(int vertexCount, Vector3 flashPosition, float flash) {
        GL30 gl = Gdx.gl30;
        boolean cullingWasEnabled = gl.glIsEnabled(GL30.GL_CULL_FACE);
        // GLB source winding varies between nodes; keep depth testing but make
        // this close viewmodel double-sided so the rifle and attached paws remain visible.
        gl.glDisable(GL30.GL_CULL_FACE);
        worldShader.begin();
        try {
            setWorldUniforms(weaponCamera, flashPosition, flash, 0.0f, modelMatrix);
            worldShader.setUniformf("u_flashlightEnabled", 0.0f);
    private void drawWeaponMesh(int vertexCount, Vector3 flashPosition, float flash,
                                Vector3 lampPosition, Vector3 lampDirection, float lampIntensity) {
        worldShader.begin();
        try {
            setWorldUniforms(weaponCamera, flashPosition, flash, lampPosition, lampDirection,
                    lampIntensity, 0.0f, modelMatrix);
            weaponMesh.render(worldShader, GL20.GL_TRIANGLES, 0, vertexCount);
        } finally {
            worldShader.end();
            if (cullingWasEnabled) {
                gl.glEnable(GL30.GL_CULL_FACE);
            }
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
        worldShader.setUniformf("u_sunDirection", -0.34f, 0.46f, 0.82f);
        worldShader.setUniformf("u_fogColor", 0.008f, 0.010f, 0.014f);
        worldShader.setUniformf("u_fogDensity", fogDensity);
        worldShader.setUniformf("u_flashPos",
                flashPosition.x, flashPosition.y, flashPosition.z);
        worldShader.setUniformf("u_flashColor", 1.0f, 0.34f, 0.12f);
        worldShader.setUniformf("u_flashRadius", 4.6f);
        worldShader.setUniformf("u_flashIntensity", flash);
        worldShader.setUniformf("u_flashlightPos",
                flashlightPosition.x, flashlightPosition.y, flashlightPosition.z);
        worldShader.setUniformf("u_flashlightDirection",
                flashlightDirection.x, flashlightDirection.y, flashlightDirection.z);
        worldShader.setUniformf("u_flashlightEnabled", flashlightEnabled);
                lampPosition.x, lampPosition.y, lampPosition.z);
        worldShader.setUniformf("u_flashlightDirection",
                lampDirection.x, lampDirection.y, lampDirection.z);
        worldShader.setUniformf("u_flashlightColor", 0.72f, 0.78f, 0.72f);
        worldShader.setUniformf("u_flashlightIntensity", lampIntensity);
    }

    private void updateCamera(float[] state, int width, int height) {
        float yaw = state[RustFpsBridge.PLAYER_YAW];
        float pitch = clamp(state[RustFpsBridge.PLAYER_PITCH], -1.48f, 1.48f);
        float sinYaw = (float)Math.sin(yaw);
        float cosYaw = (float)Math.cos(yaw);
        float sinPitch = (float)Math.sin(pitch);
        float cosPitch = (float)Math.cos(pitch);

        Vector3 direction = new Vector3(
                sinYaw * cosPitch,
                cosYaw * cosPitch,
                sinPitch).nor();
        Vector3 cameraUp = new Vector3(
                -sinYaw * sinPitch,
                -cosYaw * sinPitch,
                cosPitch).nor();
        float roll = state[RustFpsBridge.CAMERA_ROLL];
        cameraUp.rotate(direction, (float)Math.toDegrees(roll)).nor();

        worldCamera.viewportWidth = width;
        worldCamera.viewportHeight = height;
        // Keep a 100-degree horizontal FOV in both portrait and landscape;
        // PerspectiveCamera expects the vertical angle.
        float aspect = (float)width / Math.max(height, 1);
        worldCamera.fieldOfView = (float)Math.toDegrees(
                2.0 * Math.atan(Math.tan(Math.toRadians(50.0)) / aspect));
        worldCamera.near = 0.05f;
        worldCamera.far = 48.0f;
        // Apply Rust's bodycam lateral sway along the actual camera-right
        // basis so the world and the attached AK/paws share the same offset.
        right.set(direction).crs(cameraUp).nor();
        worldCamera.position.set(
                state[RustFpsBridge.PLAYER_X],
                state[RustFpsBridge.PLAYER_Y],
                1.36f + state[RustFpsBridge.CAMERA_OFFSET_Y])
                .mulAdd(right, state[RustFpsBridge.CAMERA_OFFSET_X]);
        worldCamera.direction.set(direction);
        worldCamera.up.set(cameraUp);
        worldCamera.update();

        up.set(cameraUp);
    }

    private void configureWeaponCamera(int width, int height, float[] state) {
        float aspect = (float)width / Math.max(height, 1);
        // Keep a stable horizontal viewmodel FOV on portrait and landscape screens.
        weaponCamera.fieldOfView = (float)Math.toDegrees(
                2.0 * Math.atan(Math.tan(Math.toRadians(35.0)) / aspect));
        weaponCamera.viewportWidth = width;
        weaponCamera.viewportHeight = height;
        weaponCamera.near = 0.05f;
        weaponCamera.far = 12.0f;
        weaponCamera.position.set(worldCamera.position);
        weaponCamera.direction.set(worldCamera.direction);
        weaponCamera.up.set(worldCamera.up);
        weaponCamera.update();
    }

    private void buildWeaponModelMatrix(float[] state) {
        float recoil = clamp(state[RustFpsBridge.RECOIL] / 0.045f, 0.0f, 1.0f);
        float bobX = (float)Math.sin(state[RustFpsBridge.BOB_PHASE]) * 0.025f;
        float bobY = (float)Math.cos(state[RustFpsBridge.BOB_PHASE]) * 0.020f;
        float sway = state[RustFpsBridge.CAMERA_YAW_SWAY];
        float modelScale = 0.50f;

        // Bodycam composition: stock low/right, shortened muzzle toward the
        // reticle, and both wolf forearms below the handguard. The former
        // transform pushed the complete rifle far right and below the frustum.
        weaponPosition.set(weaponCamera.position)
                .mulAdd(weaponCamera.direction, 2.20f)
                .mulAdd(right, 0.55f + bobX + sway * 0.16f)
                .mulAdd(up, -0.27f + bobY - recoil * 0.08f);

        // The Rust mesh's +X runs from stock to muzzle. Cant it forward and
        // screen-left; +Y follows camera-up and +Z exposes the weapon's side.
        axisX.set(weaponCamera.direction).scl(0.82f)
                .mulAdd(right, -0.57f).nor().scl(modelScale);
        axisY.set(up).scl(modelScale);
        axisZ.set(axisX).crs(axisY).nor().scl(modelScale);
        // The glTF's local +X axis is the barrel/muzzle. Aim it forward and
        // slightly across the view so the muzzle sits near the reticle while
        // the stock and rear paw remain in the lower-right Bodycam frame.
        weaponPosition.set(weaponCamera.position)
                .mulAdd(weaponCamera.direction, 0.78f)
                .mulAdd(right, 0.34f + bobX + sway * 0.08f)
                .mulAdd(up, -0.38f + bobY - recoil * 0.10f);

        // Keep +X as the barrel axis, but yaw the rifle across the frame.
        // This exposes the model's broad side to the bodycam instead of looking
        // almost along its thickness; the negative-X stock stays to screen-right.
        axisX.set(weaponCamera.direction).mulAdd(right, -0.65f).nor().scl(0.32f);
        axisY.set(up).scl(0.32f);
        axisZ.set(axisX).crs(up).nor().scl(0.32f);

        modelMatrix.idt();
        float[] values = modelMatrix.val;
        values[Matrix4.M00] = axisX.x;
        values[Matrix4.M10] = axisX.y;
        values[Matrix4.M20] = axisX.z;
        values[Matrix4.M01] = axisY.x;
        values[Matrix4.M11] = axisY.y;
        values[Matrix4.M21] = axisY.z;
        values[Matrix4.M02] = axisZ.x;
        values[Matrix4.M12] = axisZ.y;
        values[Matrix4.M22] = axisZ.z;
        values[Matrix4.M03] = weaponPosition.x;
        values[Matrix4.M13] = weaponPosition.y;
        values[Matrix4.M23] = weaponPosition.z;
    }

    private void updateDynamicEnemies(float[] state) {
        FloatBuilder builder = new FloatBuilder(2_048);
        int count = Math.max(0, Math.min(RustFpsBridge.MAX_ENEMIES,
                (int)state[RustFpsBridge.ENEMY_COUNT]));
        float playerX = state[RustFpsBridge.PLAYER_X];
        float playerY = state[RustFpsBridge.PLAYER_Y];

        for (int index = 0; index < count; index++) {
            int base = RustFpsBridge.ENEMY_DATA_START + index * RustFpsBridge.ENEMY_DATA_STRIDE;
            if (state[base + 3] < 0.5f) {
                continue;
            }
            float x = state[base];
            float y = state[base + 1];
            float dx = playerX - x;
            float dy = playerY - y;
            float yaw = (float)Math.atan2(dx, dy);
            float forwardX = (float)Math.sin(yaw);
            float forwardY = (float)Math.cos(yaw);
            float rightX = (float)Math.cos(yaw);
            float rightY = -(float)Math.sin(yaw);
            float hpFraction = clamp(state[base + 2] / 80.0f, 0.0f, 1.0f);
            int visualKind = Math.max(0, Math.min(23, (int)state[base + 4]));

            appendEnemyArchetype(builder, visualKind, x, y,
                    forwardX, forwardY, rightX, rightY, hpFraction);
        }

        enemyVertexCount = builder.size / STRIDE;
        if (enemyVertexCount > MAX_ENEMY_VERTICES) {
            throw new IllegalStateException("FPS enemy mesh exceeded its bounded vertex budget");
        }
        if (enemyVertexCount > 0) {
            enemyMesh.setVertices(builder.data, 0, builder.size);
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
                for (int side : new int[] {-1, 1}) {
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
                for (int side : new int[] {-1, 1}) {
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
                for (int side : new int[] {-1, 1}) {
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
                for (int side : new int[] {-1, 1}) {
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
                for (int side : new int[] {-1, 1}) {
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
                for (int side : new int[] {-1, 1}) {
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
                for (int side : new int[] {-1, 1}) {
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
                for (int side : new int[] {-1, 1}) {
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
                for (int side : new int[] {-1, 1}) {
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
                for (int side : new int[] {-1, 1}) {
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
                for (int side : new int[] {-1, 1}) {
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
                for (int side : new int[] {-1, 1}) {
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
                for (int side : new int[] {-1, 1}) {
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
        FloatBuilder builder = new FloatBuilder(1_024);
        int count = Math.max(0, Math.min(RustFpsBridge.MAX_ITEMS,
                (int)state[RustFpsBridge.ITEM_COUNT]));
        for (int index = 0; index < count; index++) {
            int base = RustFpsBridge.ITEM_DATA_START + index * RustFpsBridge.ITEM_DATA_STRIDE;
            float x = state[base] + 0.5f;
            float y = state[base + 1] + 0.5f;
            int kind = Math.max(0, Math.min(7, (int)state[base + 2]));
            int stack = Math.max(1, (int)state[base + 3]);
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
                default: // HEAP: dropped items; stack size affects the pile silhouette.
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
        }

        itemVertexCount = builder.size / STRIDE;
        if (itemVertexCount > MAX_ITEM_VERTICES) {
            throw new IllegalStateException("FPS item mesh exceeded its bounded vertex budget");
        }
        if (itemVertexCount > 0) {
            itemMesh.setVertices(builder.data, 0, builder.size);
        }
    }

    private static void appendEnemyBox(FloatBuilder out, float centerX, float centerY,
                                       float centerZ, float halfForward, float halfRight,
                                       float halfHeight, float forwardX, float forwardY,
                                       float rightX, float rightY, float red, float green,
                                       float blue) {
        float[][] signs = {
                {-1, -1, -1}, {1, -1, -1}, {1, 1, -1}, {-1, 1, -1},
                {-1, -1, 1}, {1, -1, 1}, {1, 1, 1}, {-1, 1, 1}
        };
        float[][] points = new float[8][3];
        for (int i = 0; i < signs.length; i++) {
            float localForward = signs[i][0] * halfForward;
            float localRight = signs[i][1] * halfRight;
            points[i][0] = centerX + forwardX * localForward + rightX * localRight;
            points[i][1] = centerY + forwardY * localForward + rightY * localRight;
            points[i][2] = centerZ + signs[i][2] * halfHeight;
        }
        int[][] faces = {
                {0, 2, 1}, {0, 3, 2}, {4, 5, 6}, {4, 6, 7},
                {0, 4, 7}, {0, 7, 3}, {1, 2, 6}, {1, 6, 5},
                {0, 1, 5}, {0, 5, 4}, {3, 7, 6}, {3, 6, 2}
        };
        for (int[] face : faces) {
            appendEnemyTriangle(out, points[face[0]], points[face[1]], points[face[2]],
                    red, green, blue);
        }
    }

    private static void appendEnemyOctahedron(FloatBuilder out, float x, float y, float z,
                                              float radius, float depth, float forwardX,
                                              float forwardY, float rightX, float rightY,
                                              float red, float green, float blue) {
        float[][] p = {
                {x, y, z + radius},
                {x, y, z - radius},
                {x + forwardX * depth, y + forwardY * depth, z},
                {x - forwardX * depth, y - forwardY * depth, z},
                {x + rightX * depth, y + rightY * depth, z},
                {x - rightX * depth, y - rightY * depth, z}
        };
        int[][] faces = {
                {0, 2, 4}, {0, 4, 3}, {0, 3, 5}, {0, 5, 2},
                {1, 4, 2}, {1, 3, 4}, {1, 5, 3}, {1, 2, 5}
        };
        for (int[] face : faces) {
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
        gl.glBindFramebuffer(GL30.GL_FRAMEBUFFER, 0);
        gl.glViewport(0, 0, width, height);
        gl.glDisable(GL30.GL_DEPTH_TEST);
        gl.glDisable(GL30.GL_CULL_FACE);
        gl.glDisable(GL30.GL_BLEND);
        gl.glClearColor(0.008f, 0.010f, 0.013f, 1.0f);
        gl.glClear(GL30.GL_COLOR_BUFFER_BIT);

        Texture sceneTexture = sceneBuffer.getColorBufferTexture();
        sceneTexture.bind(0);
        postShader.begin();
        try {
            postShader.setUniformi("u_scene", 0);
            postShader.setUniformf("u_resolution", (float)width, (float)height);
            // Radial barrel warp is the camera lens itself: the whole rendered
            // world and the held AK/paws bend together, while the HUD stays sharp.
            postShader.setUniformf("u_lens",
                    clamp(state[RustFpsBridge.LENS_DISTORTION] * 1.0f, 0.0f, 0.24f));
            postShader.setUniformf("u_chroma",
                    clamp(state[RustFpsBridge.CHROMATIC_ABERRATION] * 0.30f, 0.0f, 0.055f));
            postShader.setUniformf("u_vignette",
                    clamp(state[RustFpsBridge.VIGNETTE] * 2.2f, 0.0f, 0.92f));
            postShader.setUniformf("u_grain",
                    clamp(state[RustFpsBridge.SENSOR_GRAIN] * 0.85f, 0.0f, 0.12f));
            postShader.setUniformf("u_scanlines",
                    clamp(state[RustFpsBridge.SCANLINE_STRENGTH] * 0.60f, 0.0f, 0.08f));
            postShader.setUniformf("u_time", postTime += Gdx.graphics.getDeltaTime());
            fullscreenQuad.render(postShader, GL20.GL_TRIANGLES);
        } finally {
            postShader.end();
        }
    }

    private void ensureSceneBuffer(int width, int height) {
        if (sceneBuffer != null && sceneWidth == width && sceneHeight == height) {
            return;
        }
        if (sceneBuffer != null) {
            sceneBuffer.dispose();
        }
        sceneBuffer = new FrameBuffer(Pixmap.Format.RGBA8888, width, height, true);
        sceneBuffer.getColorBufferTexture().setFilter(
                Texture.TextureFilter.Nearest, Texture.TextureFilter.Nearest);
        sceneWidth = width;
        sceneHeight = height;
    }

    private static int[] chooseLowResolutionSize(int width, int height) {
        float aspect = (float)width / Math.max(height, 1);
        if (aspect >= 1.0f) {
            return new int[] {WORLD_WIDTH, Math.max(1, Math.round(WORLD_WIDTH / aspect))};
        }
        // Preserve the actual screen aspect in portrait mode rather than
        // stretching a landscape-sized pixel grid into a narrow viewport.
        return new int[] {Math.max(1, Math.round(WORLD_WIDTH * aspect)), WORLD_WIDTH};
    }

    private static Mesh createWorldMesh(int vertexCount) {
        return createMesh(true, vertexCount);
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
        if (worldMesh != null) {
            worldMesh.dispose();
        }
        if (enemyMesh != null) {
            enemyMesh.dispose();
        }
        if (itemMesh != null) {
            itemMesh.dispose();
        }
        if (weaponMesh != null) {
            weaponMesh.dispose();
        }
        if (sceneBuffer != null) {
            sceneBuffer.dispose();
        }
        fullscreenQuad.dispose();
        worldShader.dispose();
        postShader.dispose();
    }

    private static final class FloatBuilder {
        private float[] data;
        private int size;

        FloatBuilder(int capacity) {
            data = new float[Math.max(capacity, STRIDE * 36)];
        }

        void vertex(float... values) {
            if (values.length != STRIDE) {
                throw new IllegalArgumentException("GPU vertex has an invalid stride");
            }
            ensure(size + STRIDE);
            System.arraycopy(values, 0, data, size, STRIDE);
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
