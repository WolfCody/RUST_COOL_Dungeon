# Custom inventory icon atlas

Owner-approved `rust_item_icons.zip` (Git blob 5491e249f6d89128f3aaf9074c3e521b4ab9375f) contains seven 64x64 RGBA icons. Each ZIP entry CRC was checked. The 512x64 `sprites/rust_item_icons.png` stores radio, medkit, ammo, ale, Green Wolf, waterskin, pouch at indices 0–6; the final slot is transparent. The FPS HUD caches it once per scene, reuses the world atlas for normal items and the existing AK asset for AK.

Four previously transparent 16x16 cells in the 256x512 campaign atlas are reserved for dedicated mod item IDs 503–506 (radio, medkit, ale, Green Wolf). Alpha-weighted 4x4 downsampling keeps the silhouettes readable. No existing nontransparent pixels or original sprite coordinates are changed. All PNG encodings were round-trip checked against decoded RGBA pixels. Vanilla waterskin/bags keep their original campaign sprites; the tactical versions are FPS HUD-only. Ammo is currently a shop supply, not a new campaign item. No save schema or item ownership changes.

Verify on Android: backpack, quick slots, shop/radio, 2D inventory and ground heaps for each custom item, normal item and AK sprite recycling, stack counters and scene transitions. New pistol/weapon art is outside this pass.
