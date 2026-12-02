"""Classify this acceptance fixture's literal PGS bitmap, not renderer output.

Usage: python pgs_bitmap_control.py <fixture.sup>
"""
from __future__ import annotations

import hashlib
import json
import pathlib
import struct
import sys


def main() -> None:
    if len(sys.argv) != 2:
        raise SystemExit("usage: pgs_bitmap_control.py <fixture.sup>")
    path = pathlib.Path(sys.argv[1])
    data = path.read_bytes()
    offset = 0
    objects = {}
    palettes = {}
    presentations = []
    while offset < len(data):
        if data[offset : offset + 2] != b"PG" or offset + 13 > len(data):
            raise ValueError("invalid PGS segment header")
        pts, _dts, kind, length = struct.unpack(">IIBH", data[offset + 2 : offset + 13])
        body = data[offset + 13 : offset + 13 + length]
        if len(body) != length:
            raise ValueError("truncated PGS segment")
        offset += 13 + length
        if kind == 0x14:
            palettes[body[1]] = [tuple(body[index : index + 5]) for index in range(2, len(body), 5)]
        elif kind == 0x15:
            object_id = struct.unpack(">H", body[:2])[0]
            rle_length = int.from_bytes(body[4:7], "big") - 4
            width, height = struct.unpack(">HH", body[7:11])
            objects[object_id] = (width, height, body[11 : 11 + rle_length])
        elif kind == 0x16:
            number = struct.unpack(">H", body[4:6])[0]
            palette_id, count = body[6], body[11]
            refs = [struct.unpack(">HBBHH", body[12 + index * 8 : 20 + index * 8]) for index in range(count)]
            if count:
                presentations.append((pts, number, palette_id, refs))
    results = []
    for pts, number, palette_id, refs in presentations:
        width, height, rle = objects[refs[0][0]]
        if len(rle) != width * height + 2 * height:
            raise ValueError("unexpected literal PGS data length")
        row = bytes([1]) * width
        expected = row * height + b"\0\0" * height
        if rle != expected:
            raise ValueError("literal PGS rows do not match the controlled rectangle")
        palette = palettes[palette_id]
        if len(palette) < 2 or palette[1][4] != 255:
            raise ValueError("controlled PGS palette entry is not opaque")
        results.append({
            "pts_90khz": pts, "composition": number, "width": width, "height": height,
            "pixel_count": width * height, "palette_id": palette_id,
            "palette_y_cr_cb_alpha": palette, "pixel_indices": [1],
            "trailing_eol_bytes": 2 * height, "rle_sha256": hashlib.sha256(rle).hexdigest(),
        })
    print(json.dumps({"source": str(path), "source_sha256": hashlib.sha256(data).hexdigest(),
                      "classification": "decoded PGS bitmap control, not renderer output", "displays": results}, indent=2))
    if len(results) != 2:
        raise ValueError("expected two controlled PGS displays")


if __name__ == "__main__":
    main()
