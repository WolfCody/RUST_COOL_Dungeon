#!/usr/bin/env python3
"""Validate actual PNG dimensions against the FPS renderer's atlas contract."""
import re
import struct
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
ASSETS = ROOT / "core/src/main/assets"
JAVA = ROOT / "core/src/main/java/com/shatteredpixel/shatteredpixeldungeon"


def png_size(path):
    with path.open("rb") as file:
        header = file.read(24)
    if len(header) != 24 or header[:8] != b"\x89PNG\r\n\x1a\n" or header[12:16] != b"IHDR":
        raise ValueError(f"{path}: invalid PNG header")
    return struct.unpack(">II", header[16:24])


def validate_dzek_png(path):
    """Require a complete non-interlaced RGB8 PNG, not a renamed WebP."""
    data = path.read_bytes()
    if png_size(path) != (1536, 1536):
        raise ValueError(f"{path}: expected 1536x1536 atlas")
    offset = 8
    idat = bytearray()
    seen_header = False
    seen_end = False
    while offset + 12 <= len(data):
        length, tag = struct.unpack_from(">I4s", data, offset)
        end = offset + 12 + length
        if end > len(data):
            raise ValueError(f"{path}: truncated PNG chunk")
        body = data[offset + 8:end - 4]
        crc, = struct.unpack_from(">I", data, end - 4)
        if zlib.crc32(tag + body) != crc:
            raise ValueError(f"{path}: corrupt PNG chunk {tag!r}")
        if not seen_header:
            if tag != b"IHDR" or length != 13 or body[8:] != bytes((8, 2, 0, 0, 0)):
                raise ValueError(f"{path}: expected non-interlaced RGB8 PNG")
            seen_header = True
        elif tag == b"IHDR":
            raise ValueError(f"{path}: duplicate PNG header")
        if tag == b"IDAT":
            idat.extend(body)
        offset = end
        if tag == b"IEND":
            seen_end = length == 0 and offset == len(data)
            break
    if not seen_end or not idat:
        raise ValueError(f"{path}: incomplete PNG")
    row_size = 1536 * 3 + 1
    decoder = zlib.decompressobj()
    raw = decoder.decompress(idat, 1536 * row_size + 1)
    if (not decoder.eof or decoder.unused_data or decoder.unconsumed_tail
            or len(raw) != 1536 * row_size
            or any(raw[i] > 4 for i in range(0, len(raw), row_size))):
        raise ValueError(f"{path}: invalid PNG scanline data")


def main():
    catalog = (JAVA / "fps/FpsEnemySpriteCatalog.java").read_text(encoding="utf-8")
    table = catalog.split("private static final Sheet[] SHEETS = new Sheet[] {", 1)[1].split("};", 1)[0]
    entries = re.split(r"\bnew Sheet\(", table)[1:]
    if not entries:
        raise ValueError("FPS sprite catalog is empty")
    sizes = {}
    frame_count = 0
    for entry in entries:
        match = re.match(r'\s*(\w+),\s*"([^"]+)",\s*(\d+),\s*(\d+),', entry)
        if not match:
            raise ValueError(f"Unrecognized sprite entry: {entry[:80]}")
        name, asset, fw, fh = match.groups()
        fw, fh = int(fw), int(fh)
        if asset not in sizes:
            sizes[asset] = png_size(ASSETS / asset)
        width, height = sizes[asset]
        if fw <= 0 or fh <= 0 or fw > width or fh > height:
            raise ValueError(f"{name}: invalid frame dimensions {fw}x{fh} for {width}x{height}")
        capacity = (width // fw) * (height // fh)
        sequences = re.findall(r"new int\[\]\{([^}]+)\}", entry)
        if len(sequences) != 4:
            raise ValueError(f"{name}: expected four animation sequences")
        for sequence in sequences:
            frames = [int(frame.strip()) for frame in sequence.split(",")]
            if not frames or min(frames) < 0 or max(frames) >= capacity:
                raise ValueError(f"{name}: animation frame outside {asset} capacity {capacity}")
            frame_count += len(frames)
    assets = (JAVA / "Assets.java").read_text(encoding="utf-8")
    terrain = re.findall(r'\bTILES_\w+\s*=\s*"([^"]+)"', assets)
    water = re.findall(r'\bWATER_\w+\s*=\s*"([^"]+)"', assets)
    if not terrain or not water:
        raise ValueError("Missing region texture declarations")
    for asset in terrain:
        if png_size(ASSETS / asset) != (256, 256):
            raise ValueError(f"{asset}: terrain atlas must be 256x256")
    for asset in water:
        width, height = png_size(ASSETS / asset)
        if not width or not height or width % 16 or height % 16:
            raise ValueError(f"{asset}: water texture must contain whole 16-pixel cells")
    if png_size(ASSETS / "sprites/watch_items.png") != (256, 512):
        raise ValueError("Watch inventory must contain 4 x 8 cells of 64px")
    if png_size(ASSETS / "sprites/items.png") != (256, 512):
        raise ValueError("Item atlas must be 256x512")
    for path in (ASSETS / "fps_models/black_Wolf_Dzek.png",
                 ROOT / "rust/crates/dungeon-render/assets/models/black_Wolf_Dzek/texture_camo.png"):
        validate_dzek_png(path)
    print(f"FPS sprite audit passed: {len(entries)} enemy variants, {len(sizes)} sprite sheets, "
          f"{frame_count} animation frame references, {len(terrain)} terrain atlases, "
          f"{len(water)} water textures, item atlas, both black_Wolf_Dzek atlases")


if __name__ == "__main__":
    main()
