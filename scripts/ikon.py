# assets/atolye.ico üretir: koyu kare üstünde üç raf.
import struct, zlib, pathlib

def png(n):
    rows = b""
    for y in range(n):
        rows += b"\0"
        for x in range(n):
            u, v = x / n, y / n
            shelf = any(a <= v < a + 0.11 for a in (0.22, 0.45, 0.68))
            if shelf and 0.18 <= u < 0.82:
                rows += bytes((244, 190, 79, 255))
            else:
                rows += bytes((33, 58, 52, 255))
    def chunk(t, d):
        return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d))
    head = struct.pack(">IIBBBBB", n, n, 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(rows, 9)) + chunk(b"IEND", b"")

images = [(n, png(n)) for n in (16, 32, 48, 256)]
offset = 6 + 16 * len(images)
out = struct.pack("<HHH", 0, 1, len(images))
for n, data in images:
    out += struct.pack("<BBBBHHII", n % 256, n % 256, 0, 0, 1, 32, len(data), offset)
    offset += len(data)
out += b"".join(d for _, d in images)
pathlib.Path(__file__).parent.parent.joinpath("assets/atolye.ico").write_bytes(out)
