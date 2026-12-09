# Asset attribution and third-party content

This register identifies candidate material and the conditions that must be
satisfied before it is included in the repository or a distributed build.
A reference URL is not, by itself, permission to redistribute an asset.

## First firearm reference: Low Poly AK-47

- Source: [Low Poly AK-47 — Sketchfab](https://sketchfab.com/3d-models/low-poly-ak-47-9ee0f5c01dfe4f09a61d60b450ec5117)
- Author: Astrien (project-owner supplied metadata; verify on the source page).
- Polygon count: approximately 4.8k triangles (project-owner supplied metadata; verify against the downloaded original).
- License: CC BY-NC (project-owner supplied metadata; exact version and download terms must be verified).
- Intended role: first technical reference for an original game weapon presentation pipeline and the initial test asset, subject to the license gate below.

The Sketchfab page could not be independently retrieved during this documentation
pass. Therefore, the author, polygon count, and license above are explicitly
unverified and must not be treated as a completed rights review.

### Mandatory asset intake gate

1. Re-open the source page and confirm the author, exact Creative Commons
   license version, downloadable file terms, and triangle count.
2. Record the license URL, exact attribution text, retrieval date, source file
   hash, and every modification.
3. Keep the original download outside the repository until the review is
   complete. Do not add the raw model, textures, baked sprites, renders, or
   derivative atlas to a public release before approval.
4. The reported NonCommercial restriction excludes commercial use. Do not use
   this candidate in paid builds, commercial distribution, sponsorship
   deliverables, or other commercial contexts unless the rights holder grants
   separate permission.
5. A rendered sprite sheet or texture bake is still a derivative of the source
   asset; rendering it does not automatically remove attribution or license
   obligations.
6. Review the candidate separately for compatibility with this repository's
   GPL-3.0-or-later code and distribution model. If the terms conflict or are
   unclear, do not combine the asset with the code distribution. Use an
   original model or a separately verified compatible asset instead.

### Import manifest

When cleared, record:
- stable asset ID and source URL;
- author and exact license/version plus attribution text;
- source format and SHA-256 hash;
- Blender/importer version and conversion settings;
- original and optimized triangle counts;
- texture dimensions, formats, and color-space;
- object names, pivots, game-unit scale, forward/up axes, and animation tracks;
- muzzle and magazine socket transforms;
- generated atlas or GLB hashes and all derivative modifications.

Preserve the untouched source master separately from optimized runtime assets.
