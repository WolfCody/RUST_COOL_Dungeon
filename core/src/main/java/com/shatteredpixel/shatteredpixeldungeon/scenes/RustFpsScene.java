package com.shatteredpixel.shatteredpixeldungeon.scenes;

import com.badlogic.gdx.Gdx;
import com.badlogic.gdx.Input;
import com.badlogic.gdx.InputAdapter;
import com.badlogic.gdx.graphics.Color;
import com.badlogic.gdx.graphics.GL20;
import com.badlogic.gdx.graphics.Mesh;
import com.badlogic.gdx.graphics.OrthographicCamera;
import com.badlogic.gdx.graphics.VertexAttribute;
import com.badlogic.gdx.graphics.VertexAttributes;
import com.badlogic.gdx.graphics.glutils.ShaderProgram;
import com.badlogic.gdx.graphics.Texture;
import com.badlogic.gdx.graphics.Pixmap;
import com.badlogic.gdx.graphics.g2d.BitmapFont;
import com.badlogic.gdx.graphics.g2d.SpriteBatch;
import com.badlogic.gdx.graphics.glutils.ShapeRenderer;
import com.badlogic.gdx.utils.Base64Coder;
import com.shatteredpixel.shatteredpixeldungeon.Assets;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustFpsBridge;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsAudio;
import com.shatteredpixel.shatteredpixeldungeon.fps.FpsLevelSnapshot;
import com.shatteredpixel.shatteredpixeldungeon.utils.RustGameModeBridge;
import com.shatteredpixel.shatteredpixeldungeon.Chrome;
import com.shatteredpixel.shatteredpixeldungeon.ShatteredPixelDungeon;
import com.shatteredpixel.shatteredpixeldungeon.scenes.GameScene;
import com.shatteredpixel.shatteredpixeldungeon.ui.StyledButton;
import com.watabou.input.PointerEvent;
import com.watabou.noosa.Camera;
import com.watabou.noosa.Game;
import com.watabou.noosa.PointerArea;
import com.watabou.noosa.Visual;
import com.watabou.noosa.audio.Music;

/**
 * Android FPS test mode.
 *
 * Java is deliberately limited to LibGDX input collection, screen navigation
 * and rasterizing screen-space data. Rust owns the demo arena, fixed-step
 * simulation, camera state, collision, AK mesh/material parsing, viewmodel
 * projection, weapon, enemy AI and damage.
 */
public final class RustFpsScene extends PixelScene {

    private static final int VIEW_COLUMNS = 192;
    private static final float FIELD_OF_VIEW = (float)Math.toRadians(100.0);
    private static final float MAX_VIEW_DISTANCE = 24.0f;
    private static final float MOVE_RADIUS = 58.0f;
    private static final float RELOAD_X = 0.68f;
    private static final float RELOAD_TOP = 0.46f;
    private static final float RELOAD_WIDTH = 0.18f;
    private static final float RELOAD_HEIGHT = 0.075f;

    private static FpsLevelSnapshot pendingLevelSnapshot;

    private FpsLevelSnapshot activeLevelSnapshot;
    private RustFpsBridge bridge;
    private FpsAudio audio;
    private int lastAudioEventFlags;
    private FpsFrameLayer frameLayer;
    private FpsWeaponOverlay weaponOverlay;
    private FpsTouchInput touchInput;
    private BackArea backArea;
    private ReloadArea reloadArea;

    private float moveForward;
    private float moveRight;
    private float lookDeltaX;
    private float lookDeltaY;
    private boolean triggerHeld;
    private boolean reloadPressed;
    private RuntimeException runtimeFailure;
    private boolean previousMusicEnabled;
    private boolean musicStateCaptured;

    /** Open an FPS preview built from the active campaign floor. */
    public static void enterFromCurrentLevel() {
        pendingLevelSnapshot = FpsLevelSnapshot.captureCurrentFloor();
        ShatteredPixelDungeon.switchNoFade(RustFpsScene.class);
    }

    @Override
    public void create() {
        super.create();

        // FPS uses only weapon and world audio. Disable the music service itself
        // so no scene callback can restart a dungeon track while this mode is active.
        previousMusicEnabled = Music.INSTANCE.isEnabled();
        musicStateCaptured = true;
        Music.INSTANCE.end();
        Music.INSTANCE.enable(false);

        if (RustGameModeBridge.currentMode() != RustGameModeBridge.MODE_FPS
                && !RustGameModeBridge.enterFpsMode()) {
            throw new IllegalStateException("Rust refused the FPS mode transition");
        }

        activeLevelSnapshot = pendingLevelSnapshot;
        pendingLevelSnapshot = null;
        bridge = new RustFpsBridge(VIEW_COLUMNS, activeLevelSnapshot);
        audio = new FpsAudio();

        frameLayer = new FpsFrameLayer();
        frameLayer.camera = Camera.main;
        addToBack(frameLayer);

        float viewWidth = Camera.main.width;
        float viewHeight = Camera.main.height;

        touchInput = new FpsTouchInput();
        Game.inputHandler.addInputProcessor(touchInput);

        backArea = new BackArea(5.0f, 5.0f, 43.0f, 17.0f);
        // Keep the reload touch box well clear of the fire/aim zone on tall screens.
        reloadArea = new ReloadArea(viewWidth * RELOAD_X, viewHeight * RELOAD_TOP,
                viewWidth * RELOAD_WIDTH, viewHeight * RELOAD_HEIGHT);
        add(backArea);
        add(reloadArea);

        // Draw the AK after the world layer and HUD in an isolated screen-space pass.
        weaponOverlay = new FpsWeaponOverlay();
        weaponOverlay.camera = Camera.main;
        add(weaponOverlay);
    }

    private void leaveMode() {
        RustGameModeBridge.leaveFpsMode();
        if (activeLevelSnapshot != null) {
            ShatteredPixelDungeon.switchNoFade(GameScene.class);
        } else {
            ShatteredPixelDungeon.switchNoFade(TitleScene.class);
        }
    }

    @Override
    public void update() {
        super.update();
        if (bridge == null || runtimeFailure != null) {
            return;
        }

        float forward = moveForward;
        float right = moveRight;
        if (Gdx.input.isKeyPressed(Input.Keys.W) || Gdx.input.isKeyPressed(Input.Keys.UP)) {
            forward = 1.0f;
        } else if (Gdx.input.isKeyPressed(Input.Keys.S)
                || Gdx.input.isKeyPressed(Input.Keys.DOWN)) {
            forward = -1.0f;
        }
        if (Gdx.input.isKeyPressed(Input.Keys.D) || Gdx.input.isKeyPressed(Input.Keys.RIGHT)) {
            right = 1.0f;
        } else if (Gdx.input.isKeyPressed(Input.Keys.A)
                || Gdx.input.isKeyPressed(Input.Keys.LEFT)) {
            right = -1.0f;
        }

        boolean sprint = Gdx.input.isKeyPressed(Input.Keys.SHIFT_LEFT)
                || Gdx.input.isKeyPressed(Input.Keys.SHIFT_RIGHT);
        boolean fire = triggerHeld || Gdx.input.isKeyPressed(Input.Keys.SPACE);
        boolean reload = reloadPressed || Gdx.input.isKeyJustPressed(Input.Keys.R);

        try {
            bridge.step(Game.elapsed, forward, right,
                    lookDeltaX, lookDeltaY, sprint, fire, reload);
            float[] state = bridge.state();
            int eventFlags = (int)state[RustFpsBridge.EVENT_FLAGS];
            int newEvents = eventFlags & ~lastAudioEventFlags;
            if (audio != null && newEvents != 0) {
                audio.playEvents(newEvents);
            }
            lastAudioEventFlags = eventFlags;
            if (eventFlags == 0) {
                lastAudioEventFlags = 0;
            }
            bridge.castColumns(FIELD_OF_VIEW, MAX_VIEW_DISTANCE);
            float viewmodelRecoil = clamp(state[RustFpsBridge.RECOIL] / 0.045f, 0.0f, 1.0f);
            bridge.renderAk47(Gdx.graphics.getWidth(), Gdx.graphics.getHeight(),
                    viewmodelRecoil, state[RustFpsBridge.BOB_PHASE],
                    state[RustFpsBridge.PLAYER_PITCH], state[RustFpsBridge.CAMERA_YAW_SWAY],
                    state[RustFpsBridge.RELOAD_PROGRESS], state[RustFpsBridge.BOLT_CYCLE],
                    state[RustFpsBridge.MUZZLE_FLASH]);
        } catch (RuntimeException error) {
            runtimeFailure = error;
        }

        lookDeltaX = 0.0f;
        lookDeltaY = 0.0f;
        reloadPressed = false;
    }

    private final class BackArea extends PointerArea {
        BackArea(float x, float y, float width, float height) {
            super(x, y, width, height);
        }

        @Override
        protected void onPointerDown(PointerEvent event) {
            leaveMode();
        }
    }

    private final class ReloadArea extends PointerArea {
        ReloadArea(float x, float y, float width, float height) {
            super(x, y, width, height);
        }

        @Override
        protected void onPointerDown(PointerEvent event) {
            reloadPressed = true;
        }
    }

    private final class FpsTouchInput extends InputAdapter {
        private int movementPointer = -1;
        private int lookPointer = -1;
        private int firePointer = -1;
        private float movementOriginX;
        private float movementOriginY;
        private float lookLastX;
        private float lookLastY;

        @Override
        public boolean touchDown(int screenX, int screenY, int pointer, int button) {
            if (bridge == null) {
                return false;
            }

            // Let the existing Noosa button areas process the Back and Reload controls.
            if ((backArea != null && backArea.overlapsScreenPoint(screenX, screenY))
                    || (reloadArea != null && reloadArea.overlapsScreenPoint(screenX, screenY))) {
                return false;
            }

            float width = Math.max(1.0f, Gdx.graphics.getWidth());
            float height = Math.max(1.0f, Gdx.graphics.getHeight());
            float density = Math.max(1.0f, Gdx.graphics.getDensity());

            boolean leftMovementZone = screenX < width * 0.43f
                    && screenY > height * 0.20f;
            boolean rightLookZone = screenX >= width * 0.43f
                    && screenY > height * 0.08f
                    && screenY < height * 0.96f;
            boolean rightFireZone = screenX >= width * 0.77f
                    && screenY > height * 0.67f;

            if (leftMovementZone && movementPointer == -1) {
                movementPointer = pointer;
                movementOriginX = screenX;
                movementOriginY = screenY;
                moveForward = 0.0f;
                moveRight = 0.0f;
                return true;
            }

            if (rightFireZone && firePointer == -1) {
                firePointer = pointer;
                triggerHeld = true;
                // One right thumb can aim and fire. A second right-side touch
                // can take over aiming while the first continues holding fire.
                if (lookPointer == -1) {
                    lookPointer = pointer;
                    lookLastX = screenX;
                    lookLastY = screenY;
                }
                return true;
            }

            if (rightLookZone
                    && (lookPointer == -1
                    || (lookPointer == firePointer && pointer != firePointer))) {
                lookPointer = pointer;
                lookLastX = screenX;
                lookLastY = screenY;
                return true;
            }

            return false;
        }

        @Override
        public boolean touchDragged(int screenX, int screenY, int pointer) {
            boolean handled = false;
            float radius = MOVE_RADIUS * Math.max(1.0f, Gdx.graphics.getDensity());

            if (pointer == movementPointer) {
                moveRight = clamp((screenX - movementOriginX) / radius, -1.0f, 1.0f);
                moveForward = clamp((movementOriginY - screenY) / radius, -1.0f, 1.0f);
                handled = true;
            }

            if (pointer == lookPointer) {
                lookDeltaX += screenX - lookLastX;
                lookDeltaY += screenY - lookLastY;
                lookLastX = screenX;
                lookLastY = screenY;
                handled = true;
            }

            return handled || pointer == firePointer;
        }

        @Override
        public boolean touchUp(int screenX, int screenY, int pointer, int button) {
            return releasePointer(pointer);
        }

        @Override
        public boolean touchCancelled(int screenX, int screenY, int pointer, int button) {
            return releasePointer(pointer);
        }

        private boolean releasePointer(int pointer) {
            boolean handled = false;
            if (pointer == movementPointer) {
                movementPointer = -1;
                moveForward = 0.0f;
                moveRight = 0.0f;
                handled = true;
            }
            if (pointer == lookPointer) {
                lookPointer = -1;
                handled = true;
            }
            if (pointer == firePointer) {
                firePointer = -1;
                triggerHeld = false;
                handled = true;
            }
            return handled;
        }

        void reset() {
            movementPointer = -1;
            lookPointer = -1;
            firePointer = -1;
            moveForward = 0.0f;
            moveRight = 0.0f;
            lookDeltaX = 0.0f;
            lookDeltaY = 0.0f;
            triggerHeld = false;
        }
    }

    private final class FpsFrameLayer extends Visual {
        private static final String WOLF_HEALTH_ICON_BASE64 =
                "iVBORw0KGgoAAAANSUhEUgAAADAAAAAwCAYAAABXAvmHAAAJt0lEQVR42u1Za3BV1RX+1j7n3EduLnmbJ6Qp5oZEZGrEyKMa"
                + "kMCMrTPF2utEdOqPolhtcULHGWzBm+jUGVtnqlN/EPuro1BMIMOUIjAC4QI+iJRRICCPECBP8iISSEjOvefrD85xLohIIAV+"
                + "uGbOnHv33XeftfZea33fWgf4Qb4lQlJiB+zvCoDc9torpRylVYzyAgAit6n+zo7v379//PZt2/9CMgMA9uzZYwBQJNWuXbtC"
                + "4XD457HG3TYSCoV0AAiHw/Nmz57NJUuW7CCZbivrWrlyZeVDs2fz1Vdf/Vvs/LGQMVlo+/btAIBPPvlk6oEDB7hnz54HEhIS"
                + "3v3oo4+a6+rqCitDoYeOHjtmjZ/wo2KSmohESYqI8HZxHyGpLV68eG1CQgIBXEhNTWUgEGBeXh4BRESEc+fObSWZP5ZuNFZH"
                + "SQBxvX19SV+fPQsRUT09PVZPT49lB7ZYloXe3l7fyZMn00geq62tHZOIvuFdqK2tddbI8cV5f4KLvqHkomgiotm7HXG73f7B"
                + "wcFiEWFtbS1uCwOCwSBJujdt2nT3qVMtvhgsgHM50tvbo+3cuTP/wIEDyUVFRXLLccFJnyQzX3nllVZd1wnAFBELwCWXUioC"
                + "ILJgwQI2NzfPt43X/q8K1tfX66FQSL8SspJUMXdt796G0ueff779SkYokSgAzp07l+vWrXuJpJ+kFrvO5c+uqanRqqurjSv9"
                + "dq07G+teqqamRguFQrp9Ob+JndN1ANi3b9/vy8vLz8TFxUXkotKWiFiapkWLi4utlStX1pB0A0B1dbUR8wwJBoNaaWmps2Ha"
                + "ZfqoUbuFruv4eMfH87ds2fKoy+W6ZI7L5QLJDJIGAPjifSBZtHfv3hkNDQ3hmTNnEkBE0zQLQDQhIYHvvfdeT3Nz84KOjo4S"
                + "kl4AcLvdIJnuGBUrra2t96xfv/4ZkvE2+F3RCLkMUVVVVZXV0tKSs2P79j+t/uCD37S0tqkXX1xcHQgEdh48cHDC4IVBf1dX"
                + "9z0d7e0FkWikyzCM1sjISNr5waE7jxw5kjY4NIjOzk73uXPnICIgCU3TkJmZmfpr9fisnJ+d8dnZ2E8lWTWlxF4YvTMzIyDi"
                + "TnZ39qdfr7UpLS+vMzMxMeOONN/5w+vTp7CeffHLb1KlTq2bMmLGzsrJSqqqqrKv6PADs3r174f33308AEQDDbreb6enp9Pv"
                + "99Hq9tPM+AdDlctEwDOe7ad+tK1zOetR1nW6XizYSf7OO3+9nSkoKk5OTnTUG09PT+fbbb6/2eDxXzJqXANmsWbMIAElJSf3"
                + "OHzKzMrXJd03u1nX9uGVFvYbhEpI5fX19SR6Ppys5Ofm4aZoRn8+XePjw4clffPEFSRKEEBdTqH0SkdzcXL24uLhT1/UjkUj"
                + "EME0zpbu7O+Dz+Uyfz3c8EhkZtiwO67ox7vjx5oJDhw56DcNAfHx8fyQSwbWmXSHpe+utt1bNf3T+2XdXvPtXkneRTLL9PqO"
                + "vr+/utWvXzt23b98kkikkE0kGGvc3/v2xXz72NQA6QayUsgBECycVWhs/3Li+v79/HskEkqkkx69Zs2b2l19+OY1kjh0PKSS"
                + "zN2/esuiJJ544XFFRcYhk0dXi4LuC2U0ywzCMay5kNE1DOBx+rqCgIAogopSyRMT0+Xz88+uvryHpGmU29JNMjk0u14TENlM"
                + "cFpFO0zRVTU2Nk7OFpIRCIRUMBrXY8fr6ei0ajWLatGk709PTIwA023WYmpKCjPT0XSIyEgwGXVdaJxQKqcvHRWRARPoueuF"
                + "1MNfRgEh1dbVRX1+v19bW/jErK8thoJaImEopLn1p6VaSoyWP8n06XHXBa7XaPrEoAOv999/3mGADRhDWjvX/c0aNHa5OTVw"
                + "xLkqSM9/U1DVCNRqOyfPnykQ8++MBORAnTHQ34NAthKCAg4M7Q0OAcj8dDnPOJNAZer1d1Op0mg8EwAsBFRKygoICemK/6D2"
                + "gBb29vfy8rK4v8wuDXDlELg6tXr6arV6/+iojmPM6807X4MZ2SntPbbDZBd1zaYQAgENGG0tJS17Jly0hX9dGqD0CNjY1Vio"
                + "uLRzwez3YAvKGhwaiPZbVavzL+WO/glz6zqVr4g/KUiIz6/crKStFqtYrahHySY337008/7U1JSSHG2AN/wBhTOefqkiVL1N"
                + "/97veDRJT+COYrWK1W8ejRowa/eYyTLb8nJSlJknD79u0fHDl85EcJyxK/yMnZ8jZj7Kb+3Gg0wuPxGAAsBbAQQBeAawCMAC"
                + "wDAwOZFf9dsbq3rzckOjo648iRI3EXL15UOedMj/9ERM899xx78803e/r6+qqCgoL6srKyGhYsWHAGwD0AbgDfArAIwE0AN0"
                + "wmk8vj8fgLOOT8+fM/vfzllxt37tr1m6VLl/5seHgY/5AArFYrP3jwoNrd3b381KlThY0NDetLDh8OioqKxr59P7Zv2rTpV3"
                + "a7PcIz4gkfGBywDA0NLWxpaV1xs6vLyDjzxcXFOZxOp0mR5eC79+4FXrlyBV6vF06nEzR+HGTBwcEwGo1ITExEdHT0MABnWN"
                + "jcoa5OR8yI2z0nOjrat2TJkutms/laYGCgy2w2301ISLhZV1e37d13301vbm7G3r173SkrV1ateeGFwoSEhGp9PZNWfT0Ht9"
                + "vt+1988UUCIIuiKAPwGY1Gio2NpdDQULJYLGQymQgAafbsA6Bo16T9dgPw+D0bLxQqGp8HwIgfvz6WrI8vSRIFBVkoJCSEYm"
                + "NjKSAggAD4BEGQAXiTkpLo0qVLJf4l+SOnwkTER0ZGSBRFRVEUAQCTZRkulwtEBEEQYDabYTKZ0N/fzwCIoigiPDxcT20551"
                + "zq7e0ln8+nTmRyjDFGRIxzLkZFRd0vpFQVBODu3btcV/ng4GCIggACQVUJLpcLXq8XAJiiKDAYDOrw8LAqy/KE4XNMAWRmZq"
                + "oAMG/evPr09PTh+vr6AIPBgOeffx45OTn1iYmJn/T19c3hnBndbo8oSVJEe3t7Wnt7uyUqKqo5OTm5yufzuRVFofj4ePXcuc"
                + "9+eOb02bl/qfmL4vV6+VhWwBgDY0xNTU0VsrKyPNu2bfvP1tZWcM6Z0WgUGhoa1rW1tSXGxMQMLV68uE6WZYfBYFAFQfCEhF"
                + "iG29o6/qW8vHxtdXU13G63sHbtWvmZZ56pBYDExMRHzyP0kNLc3Pzv3//X77sPHTpU43K5dhBR4GheQRBARAFENG8sMKOlpW"
                + "WHy+kqzc7OJq3u/4rqa9dy+ovp1NXZ9bHD4fjB6DEsFgu08QMNBsNY2mogolffe++9qp07d7rra2uLRVGcMItkk3CSRETxAP"
                + "7OGPPoPuJ+pVeFqirg888/1xeD0TZ369YtVlZW5pMkCadPn/nl66/n7+7q6pIZYwIR6VFACQ0NFX9x7Ngnr27d+j3G2PBouz"
                + "148KDs/14ZGRmCpq3IzMzE+vXrZb/QHSeIYpuqKEzzH1NDlZWV4sMyLb/k52vPGxoajBpPYm5urs8PANG/vrLxpZeIiLIAoK"
                + "KiQhpvjnFg90eG0sRJJjFMs1N5gspvTGpqalIAsI6OjgSHwyHchwRU7lcdqo7OTl5dXZ0AQuVg+aD8qHMAIMaYogliIt5HE8"
                + "BkB3sYNTY2kiiKZLfbc5qbm7+ilrpDdHQ40Pq/rTm0hkpZ3mOVweQPrvxT8QDdJpuamkSfz8eGh4YepqJMURUMjQzxKbXZf7"
                + "YAiIgxxtTy8nJvREQE3evvnzs0NPQ1YIQxBo/Hg44OR7D2TjTdSNC0YoJExPLy8jhjTLl9+/bqmpqaTT09PSnHjx9P93q9xD"
                + "kXVFUdnQDRjebmBAAJABr0CDRjoXDt96K6urq/p6amjk6ZxyqHvbGxsVRVVfUOMHNbY3rpHFZTU1O0Z8+evoULFyoAvAB8ox"
                + "OgUUKQGWO0f//+JiKSZioKzLu7u79TVFTUoIEfNIkC6Kv5wMaNKhGt+6a0gE/V4gsKCpjBYFDv3bv36xMnTiQ2NTV5RVFU2T"
                + "gxyR8j1Jyicv36dXbu3LkMLXyyGWX3RLSyqKioJywszCcIwoQo8Bja4TOZTFTyfsknc+bMmTpo6xsASxkRRb3zzjttWgN0Qr"
                + "UXBEHduHEjSZLkbwYKANqzZ4+DiIKmDeScSrLZbALnHBUVFYcjIyMJgHeC7o8KQA0LDVX++tfazoULF3r0+4IgKABoy9YtPi"
                + "JaPjqqPHE+wGq18ry8PEVRlJg///niTpfLRXqVN4Hds5SUle5Vq1b+cMWK5AEAjHOuJz/q3Tt3BQDRAFBeXv7ktsb8Gham73"
                + "43uz84OEQrRPhD6wgiUkRRpMzMzEYAJzMyMv8mSRKp/58ZqU6nk3V0dMx94lNhfXEWi6Wlqqqqpbv7Fu6ruKp/aYWIuO7tOe"
                + "dQVZUlJyez13e+/l+MMTU/P/+3q1atYlra/CA1njGxX8fif/JvP7FrAvFp4KXPaDTSoUOHBtatW+cFQJxz2WKxUElJyRdEFJ"
                + "CbmysQkam0tPTzkJAQ4pzLANRNmzapRLT2ifcB2oIZAF9UTNQtIlLDw8PFuXPDhLS0NPH9998/c+DAgZ8r9zcHqKqqqlGRkX"
                + "j55ZfPM8aG0tPTRcaYe+vWrZ8sWrQImhmozv5+5nA4ln0TPmBKUCIAuHDhwn+89tprdPr0mTqbzXapvr5+74IFC1BUVFRhNB"
                + "pJS4UVALRv374bfr0/sbCw8EvOuZ4O+zjnVFhYWEdEohZip00Ij10NZmZmKgCQlJT0m2PHjg2YzeYyaBshiIgXFhbO93q9pC"
                + "2EOOMICwsbBiBrgCWFh4cPGwwGpnWQmaqq6O/vN2saKmMmbqK02WxGzjlOfXrqSFRUlJ4fKDt27BggomwAqK2tNWhakLZ379"
                + "4eTUO88+fPp5N/OHlUFMWZs19QK4YE/7a4dv5Ofn7+AABFEAR66623uohonh8PIyJTcXHx/2gls5yTkzNMRClPvBMc7RC1rq"
                + "8e9/Vzq8ViGQDAFUWRz507F+PxeNYCQF1dnaDxrTh79uxyt9tNAITAwEvgBujxplZkFhBQYFut0sdDkekthAhPj7eJUnS3wC"
                + "gtbVVT36aFy9efFOzdcXhcAQDWKFFAT4jBZCZmcmtViu/1tiY0tHeLgDwmkwmlpqaWm02m1sBsLy8PMVqtXKDwXAnLS2tMjg"
                + "4GAB8LS0t+Oyzz1ZbrVY+b968mbmLXHdeH3/88a9DQkIIwMiiRYvo4sWL+7U6QvQPoy0tLbuTk5MJgFuSJCopKbkg3t9ZPvO"
                + "2y/o5wvVvvPFGD9Nq/82bN8tElDrKSeq88fn5+UM6TrB9+/ZBItqqbaqeOVqgw1g9PT3bdu/erRqNRhIEQeGcy+vWrVM7Ozv"
                + "z/fn0MxFteOWVV9ycc0UURcVgMCjb8/Lx...";

        private final ShapeRenderer shapes = new ShapeRenderer();
        private final SpriteBatch batch = new SpriteBatch();
        private final BitmapFont font = new BitmapFont();
        private final OrthographicCamera renderCamera = new OrthographicCamera();
        private final OrthographicCamera hudCamera = new OrthographicCamera();
        private final Texture wallAtlas;
        private final Texture wolfHealthIcon;
        private int grainFrame;

        FpsFrameLayer() {
            super(0.0f, 0.0f, Camera.main.width, Camera.main.height);

            Texture atlas = null;
            try {
                atlas = new Texture(Gdx.files.internal(Assets.Environment.TILES_PRISON));
                atlas.setFilter(Texture.TextureFilter.Nearest, Texture.TextureFilter.Nearest);
            } catch (RuntimeException ignored) {
                // Keep the solid-color fallback if an optional texture cannot be loaded.
            }
            wallAtlas = atlas;

            Texture healthIcon = null;
            Pixmap healthPixmap = null;
            try {
                byte[] encoded = Base64Coder.decode(WOLF_HEALTH_ICON_BASE64);
                healthPixmap = new Pixmap(encoded, 0, encoded.length);
                healthIcon = new Texture(healthPixmap);
                healthIcon.setFilter(Texture.TextureFilter.Linear, Texture.TextureFilter.Linear);
            } catch (RuntimeException ignored) {
                // The textual HP value and bar remain usable if icon decoding fails.
            } finally {
                if (healthPixmap != null) {
                    healthPixmap.dispose();
                }
            }
            wolfHealthIcon = healthIcon;
        }

        @Override
        public void draw() {
            if (bridge == null) {
                return;
            }

            float width = Gdx.graphics.getWidth();
            float height = Gdx.graphics.getHeight();
            float[] cameraState = bridge.state();
            renderCamera.setToOrtho(false, width, height);
            renderCamera.position.set(
                    width * 0.5f + cameraState[RustFpsBridge.CAMERA_OFFSET_X] * width,
                    height * 0.5f + cameraState[RustFpsBridge.CAMERA_OFFSET_Y] * height,
                    0.0f);
            float roll = cameraState[RustFpsBridge.CAMERA_ROLL];
            renderCamera.up.set(-(float)Math.sin(roll), (float)Math.cos(roll), 0.0f);
            renderCamera.update();
            shapes.setProjectionMatrix(renderCamera.combined);
            batch.setProjectionMatrix(renderCamera.combined);

            Gdx.gl.glClearColor(0.025f, 0.026f, 0.028f, 1.0f);
            Gdx.gl.glClear(GL20.GL_COLOR_BUFFER_BIT | GL20.GL_DEPTH_BUFFER_BIT);

            if (runtimeFailure != null) {
                drawFailure(width, height);
                return;
            }

            // The world and HUD use painter-ordered pseudo-3D/screen-space drawing.
            // The weapon overlay runs later with its own depth buffer; keeping the
            // world's depth state disabled prevents stale values rejecting wall spans.
            boolean depthTestWasEnabled = Gdx.gl.glIsEnabled(GL20.GL_DEPTH_TEST);
            Gdx.gl.glDisable(GL20.GL_DEPTH_TEST);
            Gdx.gl.glEnable(GL20.GL_BLEND);
            Gdx.gl.glBlendFunc(GL20.GL_SRC_ALPHA, GL20.GL_ONE_MINUS_SRC_ALPHA);

            // World geometry follows the bodycam camera. Rust returns the AK and
            // attached wolf paws in pixel coordinates; the later weapon pass maps
            // them to clip space while preserving per-vertex depth and a stable anchor.
            shapes.setProjectionMatrix(renderCamera.combined);
            shapes.begin(ShapeRenderer.ShapeType.Filled);
            drawRoom(width, height);
            shapes.end();

            // Reuse the original dungeon's 16x16 prison-wall atlas as real
            // wall material. Rust supplies the hit coordinate for each ray;
            // the renderer samples a narrow atlas strip and perspective-scales it.
            drawWallTextures(width, height);

            shapes.setProjectionMatrix(renderCamera.combined);
            shapes.begin(ShapeRenderer.ShapeType.Filled);
            drawEnemy(width, height);
            shapes.end();

            hudCamera.setToOrtho(false, width, height);
            shapes.setProjectionMatrix(hudCamera.combined);
            shapes.begin(ShapeRenderer.ShapeType.Filled);
            drawVignette(width, height);
            drawBodycamArtifacts(width, height);
            shapes.end();

            shapes.setProjectionMatrix(hudCamera.combined);
            shapes.begin(ShapeRenderer.ShapeType.Filled);
            drawMuzzleFlash(width, height);
            drawCrosshair(width, height);
            drawTouchHints(width, height);
            shapes.end();

            Gdx.gl.glDisable(GL20.GL_BLEND);
            drawHud(width, height);
            if (depthTestWasEnabled) {
                Gdx.gl.glEnable(GL20.GL_DEPTH_TEST);
            }
        }

        private void drawRoom(float width, float height) {
            float pitch = bridge.state()[RustFpsBridge.PLAYER_PITCH];
            float horizon = cameraHorizon(height, pitch);

            shapes.setColor(0.045f, 0.046f, 0.050f, 1.0f);
            shapes.rect(0.0f, horizon, width, height - horizon);
            shapes.setColor(0.075f, 0.067f, 0.056f, 1.0f);
            shapes.rect(0.0f, 0.0f, width, horizon);

            // Low-contrast floor seams and ceiling ribs create a restrained,
            // dirty industrial room rather than a bright arcade corridor.
            for (int i = 1; i <= 8; i++) {
                float y = horizon * (i / 9.0f);
                float alpha = 0.025f + i * 0.003f;
                shapes.setColor(0.28f, 0.25f, 0.20f, alpha);
                shapes.rect(0.0f, y, width, Math.max(1.0f, height * 0.0012f));
            }

            float[] rays = bridge.columns();
            int columns = bridge.columnCount();
            for (int column = 0; column < columns; column++) {
                int base = column * RustFpsBridge.RAY_STRIDE;
                float distance = rays[base + RustFpsBridge.RAY_DISTANCE];
                if (distance < 0.0f) {
                    continue;
                }

                float corrected = Math.max(0.14f, distance);
                float wallHeight = Math.min(height * 1.8f, height * 0.76f / corrected);
                float shade = clamp(1.0f - corrected / 24.0f, 0.10f, 0.90f);
                float side = rays[base + RustFpsBridge.RAY_SIDE];
                float textureU = rays[base + RustFpsBridge.RAY_TEXTURE_U];
                float mortar = ((int)(textureU * 10.0f) % 4 == 0) ? 0.76f : 1.0f;
                float sideShade = side > 0.5f ? 0.72f : 1.0f;
                float red = (0.18f + shade * 0.10f) * shade * sideShade * mortar;
                float green = (0.17f + shade * 0.09f) * shade * sideShade * mortar;
                float blue = (0.15f + shade * 0.08f) * shade * sideShade * mortar;
                float left = rays[base + RustFpsBridge.RAY_SCREEN_LEFT] * width;
                float right = rays[base + RustFpsBridge.RAY_SCREEN_RIGHT] * width;
                float columnWidth = Math.max(1.0f, right - left);
                float bottom = horizon - wallHeight * 0.5f;

                shapes.setColor(red, green, blue, 1.0f);
                shapes.rect(left, bottom, columnWidth + 1.0f, wallHeight);

                if (((int)(textureU * 18.0f) % 5) == 0) {
                    shapes.setColor(0.018f, 0.020f, 0.021f, 0.52f);
                    shapes.rect(left, bottom, Math.max(1.0f, columnWidth * 0.20f), wallHeight);
                }
            }
        }

        private void drawWallTextures(float width, float height) {
            if (wallAtlas == null) {
                return;
            }

            float[] rays = bridge.columns();
            int columns = bridge.columnCount();
            float pitch = bridge.state()[RustFpsBridge.PLAYER_PITCH];
            float horizon = cameraHorizon(height, pitch);

            batch.setProjectionMatrix(renderCamera.combined);
            batch.begin();
            for (int column = 0; column < columns; column++) {
                int base = column * RustFpsBridge.RAY_STRIDE;
                float distance = rays[base + RustFpsBridge.RAY_DISTANCE];
                if (distance < 0.0f) {
                    continue;
                }

                float corrected = Math.max(0.14f, distance);
                float wallHeight = Math.min(height * 1.8f, height * 0.76f / corrected);
                float left = rays[base + RustFpsBridge.RAY_SCREEN_LEFT] * width;
                float right = rays[base + RustFpsBridge.RAY_SCREEN_RIGHT] * width;
                float columnWidth = Math.max(1.0f, right - left);
                float bottom = horizon - wallHeight * 0.5f;

                float shade = clamp(1.0f - corrected / MAX_VIEW_DISTANCE, 0.13f, 0.92f);
                if (rays[base + RustFpsBridge.RAY_SIDE] > 0.5f) {
                    shade *= 0.76f;
                }

                float u = rays[base + RustFpsBridge.RAY_TEXTURE_U];
                int sourceX = 1 + Math.min(13, Math.max(0, (int)(u * 14.0f)));
                // DungeonTileSheet.FLAT_WALL is atlas cell (0, 3), each cell 16px.
                batch.setColor(shade * 0.92f, shade * 0.90f, shade * 0.86f, 0.94f);
                batch.draw(wallAtlas, left, bottom, columnWidth + 0.8f, wallHeight,
                        sourceX, 48, 2, 16, false, false);
            }
            batch.end();
            batch.setColor(Color.WHITE);
            Gdx.gl.glEnable(GL20.GL_BLEND);
            Gdx.gl.glBlendFunc(GL20.GL_SRC_ALPHA, GL20.GL_ONE_MINUS_SRC_ALPHA);
        }

        private void drawEnemy(float width, float height) {
            float[] state = bridge.state();
            int enemyCount = Math.max(0, Math.min(RustFpsBridge.MAX_ENEMIES,
                    (int)state[RustFpsBridge.ENEMY_COUNT]));
            int[] drawOrder = new int[enemyCount];
            float[] distances = new float[enemyCount];

            for (int i = 0; i < enemyCount; i++) {
                int base = RustFpsBridge.ENEMY_DATA_START + i * RustFpsBridge.ENEMY_DATA_STRIDE;
                float dx = state[base] - state[RustFpsBridge.PLAYER_X];
                float dy = state[base + 1] - state[RustFpsBridge.PLAYER_Y];
                distances[i] = dx * dx + dy * dy;
                drawOrder[i] = i;
            }

            // Painter order: distant billboards first, near ones last.
            for (int i = 0; i < enemyCount - 1; i++) {
                for (int j = i + 1; j < enemyCount; j++) {
                    if (distances[drawOrder[i]] < distances[drawOrder[j]]) {
                        int swap = drawOrder[i];
                        drawOrder[i] = drawOrder[j];
                        drawOrder[j] = swap;
                    }
                }
            }

            for (int index : drawOrder) {
                int base = RustFpsBridge.ENEMY_DATA_START
                        + index * RustFpsBridge.ENEMY_DATA_STRIDE;
                drawEnemyBillboard(width, height, state, state[base], state[base + 1],
                        state[base + 2], state[base + 3] > 0.5f, index);
            }
        }

        private void drawEnemyBillboard(float width, float height, float[] state,
                                        float enemyX, float enemyY, float enemyHp,
                                        boolean alive, int variant) {
            if (!alive) {
                return;
            }

            float dx = enemyX - state[RustFpsBridge.PLAYER_X];
            float dy = enemyY - state[RustFpsBridge.PLAYER_Y];
            float distance = (float)Math.sqrt(dx * dx + dy * dy);
            if (distance < 0.10f) {
                return;
            }

            float angle = (float)Math.atan2(dx, dy) - state[RustFpsBridge.PLAYER_YAW];
            angle = (float)Math.atan2(Math.sin(angle), Math.cos(angle));
            if (Math.abs(angle) >= FIELD_OF_VIEW * 0.5f) {
                return;
            }

            int column = clampToColumn((int)((angle / FIELD_OF_VIEW + 0.5f) * bridge.columnCount()));
            float wallDistance = bridge.columns()[column * RustFpsBridge.RAY_STRIDE];
            if (wallDistance >= 0.0f && distance >= wallDistance) {
                return;
            }

            float enemyHeight = Math.min(height * 0.70f, height * 0.58f / distance);
            float enemyWidth = enemyHeight * 0.40f;
            float centerX = width * (0.5f
                    + (float)Math.tan(angle) / (float)Math.tan(FIELD_OF_VIEW * 0.5f) * 0.5f);
            float normalizedX = centerX / width * 2.0f - 1.0f;
            float distortion = state[RustFpsBridge.LENS_DISTORTION];
            normalizedX *= 1.0f + distortion * (normalizedX * normalizedX - 1.0f);
            centerX = (normalizedX + 1.0f) * width * 0.5f;
            float horizon = cameraHorizon(height, state[RustFpsBridge.PLAYER_PITCH]);
            float bottom = horizon - enemyHeight * 0.5f;

            float shade = variant == 0 ? 0.0f : (variant == 1 ? 0.025f : 0.045f);
            shapes.setColor(0.035f + shade, 0.033f + shade * 0.72f,
                    0.030f + shade * 0.45f, 1.0f);
            shapes.rect(centerX - enemyWidth * 0.28f, bottom,
                    enemyWidth * 0.56f, enemyHeight * 0.68f);
            shapes.triangle(centerX - enemyWidth * 0.28f, bottom + enemyHeight * 0.68f,
                    centerX + enemyWidth * 0.28f, bottom + enemyHeight * 0.68f,
                    centerX, bottom + enemyHeight);
            shapes.setColor(0.20f + shade, 0.16f + shade * 0.8f,
                    0.12f + shade * 0.55f, 1.0f);
            shapes.circle(centerX, bottom + enemyHeight * 0.82f, enemyWidth * 0.22f, 8);
            if (variant == 0) {
                shapes.setColor(0.52f, 0.07f, 0.035f, 1.0f);
            } else if (variant == 1) {
                shapes.setColor(0.50f, 0.30f, 0.06f, 1.0f);
            } else {
                shapes.setColor(0.32f, 0.34f, 0.20f, 1.0f);
            }
            shapes.rect(centerX - enemyWidth * 0.09f, bottom + enemyHeight * 0.82f,
                    enemyWidth * 0.18f, Math.max(2.0f, enemyHeight * 0.018f));
        }

        private void drawMuzzleFlash(float width, float height) {
            // The muzzle position is projected by Rust from the glTF
            // muzzle_socket. The flash lasts 45 ms and follows recoil/sway.
            float intensity = bridge.muzzleFlashIntensity();
            if (intensity <= 0.01f) {
                return;
            }

            float x = bridge.muzzleFlashX();
            float y = bridge.muzzleFlashY();
            if (!isFinite(x) || !isFinite(y)) {
                return;
            }
            x = clamp(x, width * 0.74f, width * 0.99f);
            y = clamp(y, height * 0.10f, height * 0.42f);
            float scale = 0.82f + intensity * 0.42f;
            float bloom = Math.max(width, height) * 0.022f * scale;

            // Layered translucent discs act as a compact point-light bloom
            // on the nearby wall while retaining the crisp, low-poly core.
            shapes.setColor(0.96f, 0.39f, 0.12f, 0.045f * intensity);
            shapes.circle(x, y, bloom * 2.6f, 14);
            shapes.setColor(0.98f, 0.56f, 0.20f, 0.085f * intensity);
            shapes.circle(x, y, bloom * 1.55f, 12);
            shapes.setColor(1.0f, 0.69f, 0.31f, 0.20f * intensity);
            shapes.circle(x, y, bloom * 0.82f, 10);

            // Cross-shaped pair of planar triangles creates the hot muzzle flash.
            shapes.setColor(1.0f, 0.70f, 0.28f, 0.88f * intensity);
            shapes.triangle(x - bloom * 0.20f, y - bloom * 0.15f,
                    x + bloom * 1.40f, y + bloom * 0.46f,
                    x + bloom * 0.12f, y + bloom * 1.72f);
            shapes.triangle(x - bloom * 0.16f, y - bloom * 0.08f,
                    x - bloom * 0.58f, y + bloom * 1.62f,
                    x - bloom * 1.45f, y + bloom * 0.48f);
            shapes.setColor(1.0f, 0.94f, 0.73f, 0.92f * intensity);
            shapes.circle(x, y, bloom * 0.34f, 8);
        }

        private void drawCrosshair(float width, float height) {
            shapes.setColor(0.83f, 0.80f, 0.70f, 0.88f);
            float x = width * 0.5f;
            float y = height * 0.54f;
            float gap = Math.max(3.0f, width * 0.004f);
            float arm = Math.max(7.0f, width * 0.009f);
            shapes.rect(x - gap - arm, y, arm, 1.7f);
            shapes.rect(x + gap, y, arm, 1.7f);
            shapes.rect(x, y - gap - arm, 1.7f, arm);
            shapes.rect(x, y + gap, 1.7f, arm);
        }

        private void drawTouchHints(float width, float height) {
            shapes.setColor(0.65f, 0.65f, 0.60f, 0.13f);
            shapes.circle(width * 0.15f, height * 0.18f, height * 0.070f, 24);
            shapes.setColor(0.80f, 0.79f, 0.72f, 0.30f);
            shapes.circle(width * 0.15f + moveRight * width * 0.035f,
                    height * 0.18f + moveForward * height * 0.035f,
                    height * 0.024f, 16);
            shapes.setColor(0.58f, 0.58f, 0.52f, 0.24f);
            shapes.circle(width * 0.88f, height * 0.16f, height * 0.052f, 24);

            // Visible reload target; its hitbox is the matching ReloadArea above.
            float buttonX = width * RELOAD_X;
            float buttonY = height * (1.0f - RELOAD_TOP - RELOAD_HEIGHT);
            float buttonWidth = width * RELOAD_WIDTH;
            float buttonHeight = height * RELOAD_HEIGHT;
            shapes.setColor(0.62f, 0.58f, 0.48f, 0.52f);
            shapes.rect(buttonX - 2.0f, buttonY - 2.0f,
                    buttonWidth + 4.0f, buttonHeight + 4.0f);
            shapes.setColor(0.045f, 0.047f, 0.048f, 0.86f);
            shapes.rect(buttonX, buttonY, buttonWidth, buttonHeight);
            shapes.setColor(0.72f, 0.66f, 0.52f, 0.66f);
            shapes.rect(buttonX, buttonY + buttonHeight - 2.0f, buttonWidth, 2.0f);
        }

        private void drawVignette(float width, float height) {
            float strength = bridge.state()[RustFpsBridge.VIGNETTE];
            for (int layer = 0; layer < 7; layer++) {
                float falloff = (7.0f - layer) / 7.0f;
                float alpha = strength * falloff * 0.12f;
                float horizontal = width * (0.008f + layer * 0.007f);
                float vertical = height * (0.010f + layer * 0.008f);
                shapes.setColor(0.0f, 0.0f, 0.0f, alpha);
                shapes.rect(0.0f, 0.0f, horizontal, height);
                shapes.rect(width - horizontal, 0.0f, horizontal, height);
                shapes.rect(0.0f, 0.0f, width, vertical);
                shapes.rect(0.0f, height - vertical, width, vertical);
            }
        }

        private void drawBodycamArtifacts(float width, float height) {
            float[] state = bridge.state();
            float grain = state[RustFpsBridge.SENSOR_GRAIN];
            float chromatic = state[RustFpsBridge.CHROMATIC_ABERRATION];
            float scanlines = state[RustFpsBridge.SCANLINE_STRENGTH];

            // Fine scanlines stay intentionally subtle so the image remains sharp.
            shapes.setColor(0.72f, 0.74f, 0.75f, scanlines * 0.24f);
            int lineCount = Math.max(20, (int)(height / 28.0f));
            for (int line = 0; line < lineCount; line++) {
                float y = line * height / lineCount;
                shapes.rect(0.0f, y, width, 1.0f);
            }

            // Red/blue edge separation imitates a small wide-angle sensor fringe.
            float fringeWidth = Math.max(1.0f, width * 0.006f);
            shapes.setColor(0.18f, 0.39f, 0.56f, chromatic * 0.75f);
            shapes.rect(0.0f, height * 0.08f, fringeWidth, height * 0.84f);
            shapes.setColor(0.58f, 0.24f, 0.18f, chromatic * 0.75f);
            shapes.rect(width - fringeWidth, height * 0.08f, fringeWidth, height * 0.84f);

            // Deterministic low-amplitude sensor grain, refreshed per frame.
            int seed = 0x6D2B79F5 ^ (++grainFrame * 0x9E3779B9);
            for (int dot = 0; dot < 112; dot++) {
                seed ^= seed << 13;
                seed ^= seed >>> 17;
                seed ^= seed << 5;
                float x = (seed & 0x7fffffff) % Math.max(1, (int)width);
                seed ^= seed << 13;
                seed ^= seed >>> 17;
                seed ^= seed << 5;
                float y = (seed & 0x7fffffff) % Math.max(1, (int)height);
                float alpha = grain * (0.18f + ((seed >>> 8) & 0xff) / 255.0f * 0.42f);
                if ((seed & 1) == 0) {
                    shapes.setColor(0.92f, 0.88f, 0.78f, alpha);
                } else {
                    shapes.setColor(0.12f, 0.14f, 0.17f, alpha);
                }
                shapes.rect(x, y, 1.5f, 1.5f);
            }
        }

        private void drawHud(float width, float height) {
            float[] state = bridge.state();
            int hp = Math.max(0, (int)state[RustFpsBridge.PLAYER_HP]);
            int maxHp = activeLevelSnapshot == null ? 100 : Math.max(1, activeLevelSnapshot.playerHp);
            float healthRatio = clamp(hp / (float)maxHp, 0.0f, 1.0f);
            float barWidth = Math.min(150.0f, Math.max(104.0f, width * 0.22f));
            float barX = 78.0f;
            float barY = height - 52.0f;

            hudCamera.setToOrtho(false, width, height);
            shapes.setProjectionMatrix(hudCamera.combined);
            shapes.begin(ShapeRenderer.ShapeType.Filled);
            shapes.setColor(0.025f, 0.028f, 0.032f, 0.96f);
            shapes.rect(barX, barY, barWidth, 9.0f);
            if (healthRatio > 0.55f) {
                shapes.setColor(0.16f, 0.34f, 0.23f, 1.0f);
            } else if (healthRatio > 0.25f) {
                shapes.setColor(0.43f, 0.31f, 0.13f, 1.0f);
            } else {
                shapes.setColor(0.48f, 0.13f, 0.12f, 1.0f);
            }
            shapes.rect(barX + 1.0f, barY + 1.0f,
                    Math.max(0.0f, (barWidth - 2.0f) * healthRatio), 7.0f);
            shapes.end();

            shapes.begin(ShapeRenderer.ShapeType.Line);
            shapes.setColor(0.48f, 0.49f, 0.47f, 0.92f);
            shapes.rect(barX, barY, barWidth, 9.0f);
            shapes.end();

            batch.setProjectionMatrix(hudCamera.combined);
            batch.begin();
            if (wolfHealthIcon != null) {
                batch.draw(wolfHealthIcon, 14.0f, height - 72.0f, 56.0f, 56.0f);
            }
            font.setColor(new Color(0.90f, 0.89f, 0.84f, 1.0f));
            font.draw(batch, "HP  " + hp + " / " + maxHp, barX, height - 27.0f);
            font.setColor(new Color(0.83f, 0.82f, 0.76f, 1.0f));
            font.draw(batch, "AK  " + (int)state[RustFpsBridge.MAGAZINE]
                    + " / " + (int)state[RustFpsBridge.RESERVE_AMMO], barX, height - 76.0f);
            font.setColor(new Color(0.50f, 0.50f, 0.46f, 1.0f));
            font.draw(batch, activeLevelSnapshot == null
                    ? "FPS TRAINING / STONE HALLS"
                    : "CAMPAIGN FLOOR / FPS PREVIEW", barX, height - 100.0f);

            int hostilesRemaining = 0;
            int enemyCount = Math.max(0, Math.min(RustFpsBridge.MAX_ENEMIES,
                    (int)state[RustFpsBridge.ENEMY_COUNT]));
            for (int i = 0; i < enemyCount; i++) {
                int base = RustFpsBridge.ENEMY_DATA_START
                        + i * RustFpsBridge.ENEMY_DATA_STRIDE;
                if (state[base + 3] > 0.5f) {
                    hostilesRemaining++;
                }
            }
            String hostileLabel = activeLevelSnapshot == null
                    ? "HOSTILES  " + hostilesRemaining
                    : "TRACKED  " + hostilesRemaining + " / "
                            + activeLevelSnapshot.totalEnemies;
            font.draw(batch, hostileLabel, width * 0.68f, height - 26.0f);
            font.setColor(new Color(0.88f, 0.83f, 0.70f, 0.96f));
            font.draw(batch, state[RustFpsBridge.RELOADING] > 0.5f ? "RELOADING" : "RELOAD",
                    width * (RELOAD_X + 0.015f),
                    height * (1.0f - RELOAD_TOP - RELOAD_HEIGHT * 0.35f));
            if (state[RustFpsBridge.RELOADING] > 0.5f) {
                font.draw(batch, "RELOADING  "
                        + (int)(state[RustFpsBridge.RELOAD_PROGRESS] * 100.0f) + "%",
                        width * (RELOAD_X - 0.015f),
                        height * (1.0f - RELOAD_TOP - RELOAD_HEIGHT - 0.04f));
            }
            if (state[RustFpsBridge.PLAYER_ALIVE] < 0.5f) {
                font.setColor(Color.WHITE);
                font.draw(batch, "YOU DIED  -  BACK TO MENU", width * 0.35f, height * 0.48f);
            }
            batch.end();
        }

        private void drawFailure(float width, float height) {
            Gdx.gl.glClearColor(0.075f, 0.018f, 0.018f, 1.0f);
            Gdx.gl.glClear(GL20.GL_COLOR_BUFFER_BIT);
            batch.begin();
            font.setColor(Color.WHITE);
            font.draw(batch, "RUST FPS ERROR: " + runtimeFailure.getMessage(),
                    width * 0.06f, height * 0.5f);
            batch.end();
        }

        private int clampToColumn(int value) {
            return Math.max(0, Math.min(bridge.columnCount() - 1, value));
        }

        @Override
        public void destroy() {
            font.dispose();
            batch.dispose();
            shapes.dispose();
            if (wallAtlas != null) {
                wallAtlas.dispose();
            }
            if (wolfHealthIcon != null) {
                wolfHealthIcon.dispose();
            }
            super.destroy();
        }
    }

    /**
     * Foreground-only AK renderer. Keeping the viewmodel in a final scene layer
     * prevents world, vignette, sensor and HUD passes from covering the weapon.
     */
    /**
     * Foreground AK + black-wolf paw renderer. Rust supplies screen-space
     * vertices with per-vertex perspective depth; this pass owns a fresh depth
     * buffer and uses a minimal GLES2 mesh shader, independent of world/HUD state.
     */
    private final class FpsWeaponOverlay extends Visual {
        private static final String WEAPON_VERTEX_SHADER =
                "attribute vec3 a_position;\n"
                + "attribute vec4 a_color;\n"
                + "varying vec4 v_color;\n"
                + "void main() {\n"
                + "  gl_Position = vec4(a_position, 1.0);\n"
                + "  v_color = a_color;\n"
                + "}\n";

        private static final String WEAPON_FRAGMENT_SHADER =
                "#ifdef GL_ES\n"
                + "precision mediump float;\n"
                + "#endif\n"
                + "varying vec4 v_color;\n"
                + "void main() { gl_FragColor = v_color; }\n";

        private static final int RUST_TRIANGLE_STRIDE = 12;
        private static final int FLOATS_PER_VERTEX = 7;

        private final ShapeRenderer weaponShapes = new ShapeRenderer();
        private final OrthographicCamera fallbackCamera = new OrthographicCamera();
        private final Mesh weaponMesh;
        private final ShaderProgram weaponShader;
        private final float[] meshVertices;

        FpsWeaponOverlay() {
            super(0.0f, 0.0f, Camera.main.width, Camera.main.height);
            int triangleCapacity = Math.max(1, bridge == null ? 1 : bridge.ak47TriangleCount());
            weaponMesh = new Mesh(
                    false,
                    triangleCapacity * 3,
                    0,
                    new VertexAttribute(
                            VertexAttributes.Usage.Position, 3, ShaderProgram.POSITION_ATTRIBUTE),
                    new VertexAttribute(
                            VertexAttributes.Usage.ColorUnpacked, 4, ShaderProgram.COLOR_ATTRIBUTE));
            meshVertices = new float[triangleCapacity * 3 * FLOATS_PER_VERTEX];
            weaponShader = new ShaderProgram(WEAPON_VERTEX_SHADER, WEAPON_FRAGMENT_SHADER);
        }

        @Override
        public void draw() {
            if (bridge == null) {
                return;
            }

            float width = Gdx.graphics.getWidth();
            float height = Gdx.graphics.getHeight();
            if (width <= 0.0f || height <= 0.0f) {
                return;
            }

            fallbackCamera.setToOrtho(false, width, height);
            weaponShapes.setProjectionMatrix(fallbackCamera.combined);

            boolean depthWasEnabled = Gdx.gl.glIsEnabled(GL20.GL_DEPTH_TEST);
            boolean cullWasEnabled = Gdx.gl.glIsEnabled(GL20.GL_CULL_FACE);
            boolean blendWasEnabled = Gdx.gl.glIsEnabled(GL20.GL_BLEND);
            boolean scissorWasEnabled = Gdx.gl.glIsEnabled(GL20.GL_SCISSOR_TEST);

            try {
                int vertexCount = buildMeshVertices(width, height);
                if (vertexCount == 0 || !weaponShader.isCompiled()) {
                    drawFallbackWeapon(width, height);
                    return;
                }

                // The world is painter-ordered pseudo-3D, so its depth values
                // must not leak into the independent weapon viewmodel.
                Gdx.gl.glDisable(GL20.GL_BLEND);
                Gdx.gl.glDisable(GL20.GL_SCISSOR_TEST);
                Gdx.gl.glDepthMask(true);
                Gdx.gl.glClearDepthf(1.0f);
                Gdx.gl.glClear(GL20.GL_DEPTH_BUFFER_BIT);
                Gdx.gl.glEnable(GL20.GL_DEPTH_TEST);
                Gdx.gl.glDepthFunc(GL20.GL_LEQUAL);
                Gdx.gl.glEnable(GL20.GL_CULL_FACE);
                Gdx.gl.glCullFace(GL20.GL_BACK);
                Gdx.gl.glFrontFace(GL20.GL_CCW);

                weaponMesh.setVertices(meshVertices, 0, vertexCount * FLOATS_PER_VERTEX);
                weaponShader.begin();
                try {
                    weaponMesh.render(weaponShader, GL20.GL_TRIANGLES, 0, vertexCount);
                } finally {
                    weaponShader.end();
                }
            } finally {
                Gdx.gl.glDepthMask(true);
                Gdx.gl.glDepthFunc(GL20.GL_LESS);
                Gdx.gl.glFrontFace(GL20.GL_CCW);
                Gdx.gl.glCullFace(GL20.GL_BACK);
                restoreGlState(GL20.GL_DEPTH_TEST, depthWasEnabled);
                restoreGlState(GL20.GL_CULL_FACE, cullWasEnabled);
                restoreGlState(GL20.GL_BLEND, blendWasEnabled);
                restoreGlState(GL20.GL_SCISSOR_TEST, scissorWasEnabled);
            }
        }

        /**
         * Convert Rust's (x, y, depth) x3 + RGB record to interleaved
         * clip-space position/color vertices. Rust already culls back faces
         * and normalizes the surviving screen winding to CCW.
         */
        private int buildMeshVertices(float width, float height) {
            float[] triangles = bridge.ak47Triangles();
            int triangleCount = Math.min(
                    bridge.ak47TriangleCount(), triangles.length / RUST_TRIANGLE_STRIDE);
            int vertexCount = 0;

            for (int triangleIndex = 0; triangleIndex < triangleCount; triangleIndex++) {
                int source = triangleIndex * RUST_TRIANGLE_STRIDE;
                float x1 = triangles[source];
                float y1 = triangles[source + 1];
                float x2 = triangles[source + 3];
                float y2 = triangles[source + 4];
                float x3 = triangles[source + 6];
                float y3 = triangles[source + 7];
                float red = triangles[source + 9];
                float green = triangles[source + 10];
                float blue = triangles[source + 11];
                float depth0 = triangles[source + 2];
                float depth1 = triangles[source + 5];
                float depth2 = triangles[source + 8];
                if (!isFinite(x1) || !isFinite(y1)
                        || !isFinite(x2) || !isFinite(y2)
                        || !isFinite(x3) || !isFinite(y3)
                        || !isFinite(red) || !isFinite(green) || !isFinite(blue)
                        || !isFinite(depth0) || !isFinite(depth1) || !isFinite(depth2)) {
                    continue;
                }

                float area = (x2 - x1) * (y3 - y1) - (y2 - y1) * (x3 - x1);
                if (area < 0.1f) {
                    continue;
                }

                for (int corner = 0; corner < 3; corner++) {
                    float x = corner == 0 ? x1 : (corner == 1 ? x2 : x3);
                    float y = corner == 0 ? y1 : (corner == 1 ? y2 : y3);
                    float depth = corner == 0 ? depth0 : (corner == 1 ? depth1 : depth2);
                    int target = vertexCount * FLOATS_PER_VERTEX;
                    meshVertices[target] = x / width * 2.0f - 1.0f;
                    meshVertices[target + 1] = y / height * 2.0f - 1.0f;
                    meshVertices[target + 2] = clamp(depth, 0.0f, 1.0f) * 2.0f - 1.0f;
                    meshVertices[target + 3] = clamp(red, 0.0f, 1.0f);
                    meshVertices[target + 4] = clamp(green, 0.0f, 1.0f);
                    meshVertices[target + 5] = clamp(blue, 0.0f, 1.0f);
                    meshVertices[target + 6] = 1.0f;
                    vertexCount++;
                }
            }
            return vertexCount;
        }

        private void restoreGlState(int capability, boolean wasEnabled) {
            if (wasEnabled) {
                Gdx.gl.glEnable(capability);
            } else {
                Gdx.gl.glDisable(capability);
            }
        }

        /** Keep a readable silhouette if the GLES shader cannot be created. */
        private void drawFallbackWeapon(float width, float height) {
            weaponShapes.begin(ShapeRenderer.ShapeType.Filled);
            weaponShapes.setColor(0.10f, 0.11f, 0.11f, 1.0f);
            weaponShapes.rect(width * 0.43f, height * 0.18f, width * 0.34f, height * 0.045f);
            weaponShapes.rect(width * 0.69f, height * 0.195f, width * 0.23f, height * 0.012f);
            weaponShapes.rect(width * 0.45f, height * 0.12f, width * 0.075f, height * 0.075f);
            weaponShapes.setColor(0.31f, 0.18f, 0.09f, 1.0f);
            weaponShapes.rect(width * 0.38f, height * 0.19f, width * 0.09f, height * 0.035f);
            weaponShapes.setColor(0.025f, 0.028f, 0.033f, 1.0f);
            weaponShapes.rect(width * 0.64f, height * 0.05f, width * 0.075f, height * 0.14f);
            weaponShapes.rect(width * 0.48f, height * 0.05f, width * 0.075f, height * 0.14f);
            weaponShapes.end();
        }

        @Override
        public void destroy() {
            weaponMesh.dispose();
            weaponShader.dispose();
            weaponShapes.dispose();
            super.destroy();
        }
    }

    private static float cameraHorizon(float height, float pitchRadians) {
        // Match the room's pitch projection so actors shift with the world when the player looks up/down.
        return height * (0.54f - pitchRadians * 0.10f);
    }

    private static boolean isFinite(float value) {
        return !Float.isNaN(value) && !Float.isInfinite(value);
    }

    private static float clamp(float value, float min, float max) {
        return Math.max(min, Math.min(max, value));
    }

    @Override
    public void destroy() {
        if (touchInput != null) {
            touchInput.reset();
            Game.inputHandler.removeInputProcessor(touchInput);
            touchInput = null;
        }
        if (audio != null) {
            audio.close();
            audio = null;
        }
        if (bridge != null) {
            bridge.close();
            bridge = null;
        }
        RustGameModeBridge.leaveFpsMode();
        if (musicStateCaptured) {
            Music.INSTANCE.enable(previousMusicEnabled);
            musicStateCaptured = false;
        }
        super.destroy();
    }
}
