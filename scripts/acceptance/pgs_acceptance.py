"""Probe rendered PGS pixels through the native host's existing GL capture.

Usage:
  python pgs_acceptance.py fixture <output-directory> [ffmpeg]
  python pgs_acceptance.py analyze <pgs-red-blue.mkv> <qa-directory> <report.json>

`analyze` reads only the host's video-screenshot.png captures. It never treats
null video, command replies, or a black frame as subtitle-render evidence.
"""
from __future__ import annotations

import hashlib
import json
import pathlib
import struct
import subprocess
import sys
import time
import zlib


def segment(pts: float, kind: int, body: bytes) -> bytes:
    return b"PG" + struct.pack(">IIBH", round(pts * 90000), round(pts * 90000), kind, len(body)) + body


def display(pts: float, end: float, number: int, y_entry: int, y: int, rgb: tuple[int, int, int]) -> bytes:
    # Full-canvas presentation with one opaque 160x80 entry. Entry 1 is the only composition.
    pcs = struct.pack(">HHBBHBBBB", 320, 180, 0x10, number >> 8, number & 0xFF, 0x80, 0, 0, 1)
    pcs += struct.pack(">HBBHH", 0, 0, 0x80, 160, 80)
    pcs += struct.pack(">HHH", 0, y_entry, 0)
    wds = struct.pack(">BBHHHH", 1, 0, 160, 80, 160, 80)
    palette = bytes([0, 0, 0, 0, 255, *rgb, 255])
    # Literal palette index 1, repeated for 160 pixels, then EOL.
    rle = bytes([1, 1]) * 160 + bytes([0, 0])
    rle *= 80
    obj = struct.pack(">HBB", 0, 0, 0xC0) + (len(rle) + 4).to_bytes(3, "big")
    obj += struct.pack(">HH", 160, 80) + rle
    empty = struct.pack(">HHBBHBBBB", 320, 180, 0x10, (number + 1) >> 8, (number + 1) & 0xFF, 0, 0, 0, 0)
    parts = [segment(pts, k, b) for k, b in [(0x16, pcs), (0x17, wds), (0x14, palette), (0x15, obj), (0x80, b"")]]
    parts.extend([segment(end, 0x16, empty), segment(end, 0x80, b"")])
    return b"".join(parts)


def sha256(path: pathlib.Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def paeth(left: int, above: int, upper_left: int) -> int:
    predictor = left + above - upper_left
    distances = (abs(predictor - left), abs(predictor - above), abs(predictor - upper_left))
    return (left, above, upper_left)[distances.index(min(distances))]


def decode_png(path: pathlib.Path) -> tuple[int, int, bytes]:
    data = path.read_bytes()
    if not data or len(data) > 16 * 1024 * 1024 or not data.startswith(b"\x89PNG\r\n\x1a\n"):
        raise ValueError(f"invalid or oversized PNG: {path}")
    offset = 8
    width = height = color_type = bit_depth = None
    compressed = bytearray()
    ended = False
    while offset + 12 <= len(data):
        length = int.from_bytes(data[offset : offset + 4], "big")
        kind = data[offset + 4 : offset + 8]
        end = offset + 12 + length
        if end > len(data):
            raise ValueError("PNG chunk exceeds file")
        body = data[offset + 8 : offset + 8 + length]
        if zlib.crc32(kind + body) & 0xFFFFFFFF != int.from_bytes(data[offset + 8 + length : end], "big"):
            raise ValueError("PNG CRC mismatch")
        if kind == b"IHDR":
            if length != 13 or width is not None:
                raise ValueError("invalid PNG header")
            width, height = int.from_bytes(body[:4], "big"), int.from_bytes(body[4:8], "big")
            bit_depth, color_type = body[8], body[9]
            if body[10:] != b"\0\0\0":
                raise ValueError("unsupported PNG mode")
        elif kind == b"IDAT":
            compressed.extend(body)
        elif kind == b"IEND":
            ended = True
            break
        offset = end
    if not ended or width is None or height is None or width < 1 or height < 1 or width * height > 4_000_000:
        raise ValueError("invalid PNG dimensions")
    if bit_depth != 8 or color_type not in (2, 6):
        raise ValueError("expected 8-bit RGB/RGBA PNG")
    channels = 3 if color_type == 2 else 4
    stride = width * channels
    expected = height * (stride + 1)
    inflater = zlib.decompressobj()
    raster = inflater.decompress(bytes(compressed), expected + 1)
    if len(raster) > expected or inflater.unconsumed_tail:
        raise ValueError("PNG data exceeds dimensions")
    raster += inflater.flush()
    if len(raster) != expected or inflater.unused_data:
        raise ValueError("PNG data size mismatch")
    rows = bytearray(height * stride)
    source = 0
    for y in range(height):
        filter_type = raster[source]
        source += 1
        row_start = y * stride
        prior_start = (y - 1) * stride
        for index in range(stride):
            value = raster[source + index]
            left = rows[row_start + index - channels] if index >= channels else 0
            above = rows[prior_start + index] if y else 0
            upper_left = rows[prior_start + index - channels] if y and index >= channels else 0
            if filter_type == 1:
                value += left
            elif filter_type == 2:
                value += above
            elif filter_type == 3:
                value += (left + above) // 2
            elif filter_type == 4:
                value += paeth(left, above, upper_left)
            elif filter_type != 0:
                raise ValueError("unknown PNG filter")
            rows[row_start + index] = value & 0xFF
        source += stride
    return width, height, bytes(rows)


def frame_metrics(path: pathlib.Path) -> dict[str, object]:
    width, height, pixels = decode_png(path)
    # Host video FBO is 640x360, exactly 2x the 320x180 PGS canvas.
    red = blue = visible = 0
    red_bbox = [width, height, -1, -1]
    blue_bbox = [width, height, -1, -1]
    for y in range(height):
        for x in range(width):
            offset = (y * width + x) * 4
            r, g, b = pixels[offset : offset + 3]
            if max(r, g, b) > 16:
                visible += 1
            box = None
            if r >= 200 and g <= 80 and b <= 80:
                red += 1
                box = red_bbox
            elif b >= 200 and r <= 80 and g <= 80:
                blue += 1
                box = blue_bbox
            if box is not None:
                box[0], box[1] = min(box[0], x), min(box[1], y)
                box[2], box[3] = max(box[2], x), max(box[3], y)
    return {
        "path": str(path), "sha256": sha256(path), "width": width, "height": height,
        "visible_pixels": visible, "red_pixels": red, "blue_pixels": blue,
        "red_bbox": red_bbox, "blue_bbox": blue_bbox,
    }


def analyze(media: pathlib.Path, qa: pathlib.Path, report: pathlib.Path) -> None:
    captures = []
    for path in sorted(qa.glob("video-screenshot*.png")):
        captures.append({"capture": path.name, "mtime_unix": path.stat().st_mtime, **frame_metrics(path)})
    result = {
        "media": str(media), "media_sha256": sha256(media), "qa_directory": str(qa),
        "capture_count": len(captures), "captures": captures,
        "claim": "rendered PGS pixels" if any(c["red_pixels"] > 1000 or c["blue_pixels"] > 1000 for c in captures) else "no controlled PGS color observed",
    }
    report.parent.mkdir(parents=True, exist_ok=True)
    report.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(result, indent=2))
    if not captures:
        raise ValueError("no host video framebuffer captures found")


def fixture(output: pathlib.Path, ffmpeg: pathlib.Path) -> None:
    output.mkdir(parents=True, exist_ok=True)
    sup = output / "pgs-red-blue.sup"
    mkv = output / "pgs-red-blue.mkv"
    # Cue 1: red [1,5). Cue 2: blue [6,10). No subtitle [0,1), [5,6), [10,12).
    sup.write_bytes(display(1, 5, 0, 20, 20, (255, 0, 0)) + display(6, 10, 2, 80, 80, (0, 0, 255)))
    command = [
        str(ffmpeg), "-hide_banner", "-loglevel", "error", "-y",
        "-f", "lavfi", "-i", "color=black:s=320x180:r=30:d=12",
        "-f", "lavfi", "-i", "anullsrc=r=48000:cl=stereo:d=12",
        "-i", str(sup), "-map", "0:v:0", "-map", "1:a:0", "-map", "2:s:0",
        "-c:v", "ffv1", "-c:a", "pcm_s16le", "-c:s", "copy",
        "-disposition:s:0", "0", str(mkv),
    ]
    started = time.perf_counter()
    subprocess.run(command, check=True)
    print(f"fixture_command={command!r}")
    print(f"fixture_elapsed_seconds={time.perf_counter() - started:.6f}")
    print(f"fixture_sup_bytes={sup.stat().st_size} fixture_sup_sha256={sha256(sup)}")
    print(f"fixture_mkv_bytes={mkv.stat().st_size} fixture_mkv_sha256={sha256(mkv)}")


if __name__ == "__main__":
    if len(sys.argv) < 3:
        raise SystemExit("usage: pgs_acceptance.py fixture <output-directory> [ffmpeg] | analyze <media> <qa-directory> <report.json>")
    command = sys.argv[1]
    if command == "fixture":
        fixture(pathlib.Path(sys.argv[2]).resolve(), pathlib.Path(sys.argv[3]).resolve() if len(sys.argv) > 3 else pathlib.Path("ffmpeg"))
    elif command == "analyze" and len(sys.argv) == 5:
        analyze(*(pathlib.Path(value).resolve() for value in sys.argv[2:]))
    else:
        raise SystemExit("usage: pgs_acceptance.py fixture <output-directory> [ffmpeg] | analyze <media> <qa-directory> <report.json>")
