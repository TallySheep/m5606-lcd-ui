# SPDX-License-Identifier: GPL-3.0-or-later
import pathlib, struct, zlib

def read_ppm(p):
    b = pathlib.Path(p).read_bytes()
    hdr_end = b.index(b"255\n") + 4
    parts = b[:hdr_end].split()
    return int(parts[1]), int(parts[2]), b[hdr_end:]

names = ["page1", "page2", "page3", "page4", "test_pattern"]
imgs = [read_ppm(f"preview/{n}.ppm") for n in names]
scale, gap = 3, 18
W = len(imgs) * (128 * scale) + (len(imgs) + 1) * gap
H = 160 * scale + 2 * gap
buf = bytearray([6, 9, 18] * (W * H))
for idx, (w, h, data) in enumerate(imgs):
    ox = gap + idx * (w * scale + gap)
    oy = gap
    for y in range(h):
        for x in range(w):
            i = (y * w + x) * 3
            r, g, b = data[i], data[i + 1], data[i + 2]
            for sy in range(scale):
                row = (oy + y * scale + sy) * W
                for sx in range(scale):
                    j = (row + ox + x * scale + sx) * 3
                    buf[j], buf[j + 1], buf[j + 2] = r, g, b

def chunk(t, d):
    return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d) & 0xFFFFFFFF)

raw = b"".join(b"\x00" + bytes(buf[y * W * 3:(y + 1) * W * 3]) for y in range(H))
png = (
    b"\x89PNG\r\n\x1a\n"
    + chunk(b"IHDR", struct.pack(">IIBBBBB", W, H, 8, 2, 0, 0, 0))
    + chunk(b"IDAT", zlib.compress(raw, 6))
    + chunk(b"IEND", b"")
)
pathlib.Path("preview/sheet.png").write_bytes(png)
print(f"preview/sheet.png: {len(png)} bytes ({W}x{H})")
