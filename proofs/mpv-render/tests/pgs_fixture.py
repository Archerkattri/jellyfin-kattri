"""Create a synthetic PGS-in-Matroska fixture using only Python and ffmpeg.

Usage: python proofs/mpv-render/tests/pgs_fixture.py <output-directory>
No downloads or third-party inputs are used. Generated files are overwritten.
"""
import pathlib
import struct
import subprocess
import sys


def segment(pts, kind, body):
    return b"PG" + struct.pack(">IIBH", pts * 90000, pts * 90000, kind, len(body)) + body


def pgs():
    # An opaque white 80x20 rectangle on a 320x180 synthetic black video.
    pcs = struct.pack(">HHBHB BBB", 320, 180, 0x10, 0, 0x80, 0, 0, 1)
    pcs += struct.pack(">HBBHH", 0, 0, 0, 120, 120)
    wds = struct.pack(">BBHHHH", 1, 0, 120, 120, 80, 20)
    palette = bytes([0, 0, 0, 16, 128, 128, 0, 1, 235, 128, 128, 255])
    rle = (bytes([0, 0xC0, 80, 1, 0, 0]) * 20)
    obj = struct.pack(">HBB", 0, 0, 0xC0) + (len(rle) + 4).to_bytes(3, "big")
    obj += struct.pack(">HH", 80, 20) + rle
    empty = struct.pack(">HHBHB BBB", 320, 180, 0x10, 1, 0, 0, 0, 0)
    return b"".join(segment(1, k, b) for k, b in [(0x16, pcs), (0x17, wds), (0x14, palette), (0x15, obj), (0x80, b"")]) + segment(9, 0x16, empty) + segment(9, 0x80, b"")


def main():
    output = pathlib.Path(sys.argv[1]).resolve()
    output.mkdir(parents=True, exist_ok=True)
    sup = output / "synthetic-pgs.sup"
    sup.write_bytes(pgs())
    subprocess.run(["ffmpeg", "-hide_banner", "-loglevel", "error", "-y", "-f", "lavfi", "-i", "color=black:s=320x180:r=10:d=10", "-f", "lavfi", "-i", "sine=frequency=440:sample_rate=48000:duration=10", "-i", str(sup), "-map", "0:v", "-map", "1:a", "-map", "2:s", "-c:v", "ffv1", "-c:a", "pcm_s16le", "-c:s", "copy", "-disposition:s:0", "0", str(output / "synthetic-pgs.mkv")], check=True)


if __name__ == "__main__":
    main()
