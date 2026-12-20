BLACK WOLF v2 - VRChat / Unity avatar (same skeleton and UV as v1)

FILES
  black_wolf_v2.fbx                 the avatar. Embedded texture = the dark (black + red) version.
  black_wolf_v2_texture.png         dark colourway (black camo with maroon patches).
  black_wolf_v2_texture_camo.png    the original green camo (same UV, just swap the texture).
  black_wolf_v2_preview.glb         only for looking at the model on a phone. NOT for Unity.

WHAT CHANGED
  - Arms: upper arms and forearms about 1.7x thicker, paws 1.5x bigger, with fur tufts
    on the arms and shoulders. Weights and UV of the old parts are untouched.
  - Red wrist wraps, red cloth mantle over both shoulders.
  - Red tattered cape on the back with 9 new bones (Cape_L/M/R_01..03), ready for PhysBones.
  - Camo can be switched to the black/maroon colourway (default) or kept green.

NUMBERS
  Triangles 7,426 (v1 had 7,020). Bones 71 (62 humanoid + 9 cape). 1 mesh, 1 material,
  1 texture 1024x1024, max 3 bones per vertex. Blend shape "blink" is kept.
  This stays inside VRChat's Quest "Excellent" limits (7,500 triangles, 75 bones).
  The material uses 'Closest' filtering, so keep the texture on Point filtering for the flat look.

SETUP IN UNITY
  1. Import the FBX, set Rig = Humanoid (the 62 original bones map as before).
  2. Cape: add a VRCPhysBone to each of Cape_L_01, Cape_M_01, Cape_R_01 (Chest children).
     Suggested: Pull 0.15, Spring 0.25, Gravity 0.6, Immobile 0.3, small collider on the Chest/Hips.
     Without PhysBones the cape just hangs still on the back.
  3. The cape is a thin closed solid, so it is visible from both sides with any shader.
  4. Front faces +Z in Unity, like v1.
