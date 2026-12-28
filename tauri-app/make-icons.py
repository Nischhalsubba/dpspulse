#!/usr/bin/env python3
"""Generate placeholder DPSPULSE icons (navy square, indigo pulse, amber dot)
with stdlib only, so CI needs no binary assets in git."""
import pathlib, struct, zlib
OUT = pathlib.Path(__file__).parent / "src-tauri" / "icons"
OUT.mkdir(parents=True, exist_ok=True)
def px(x, y, s):
    # rounded navy square
    r = s * 0.22
    cx = min(max(x, r), s - r); cy = min(max(y, r), s - r)
    if (x - cx) ** 2 + (y - cy) ** 2 > r * r: return (0, 0, 0, 0)
    # pulse polyline
    pts = [(0.18,0.55),(0.38,0.55),(0.47,0.32),(0.58,0.72),(0.66,0.55),(0.84,0.55)]
    u, v = x / s, y / s
    for (x1,y1),(x2,y2) in zip(pts, pts[1:]):
        dx, dy = x2-x1, y2-y1; L = dx*dx+dy*dy
        t = max(0, min(1, ((u-x1)*dx+(v-y1)*dy)/L)) if L else 0
        if ((u-(x1+t*dx))**2 + (v-(y1+t*dy))**2) ** 0.5 < 0.035: return (129,140,248,255)
    if (u-0.84)**2 + (v-0.55)**2 < 0.045**2: return (251,191,36,255)
    return (11,18,32,255)
def png(s):
    raw = b"".join(b"\x00" + b"".join(bytes(px(x,y,s)) for x in range(s)) for y in range(s))
    def chunk(t, d): return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t+d) & 0xffffffff)
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", s, s, 8, 6, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b""))
sizes = {32:"32x32.png",128:"128x128.png",256:"128x128@2x.png",512:"icon.png"}
for s, name in sizes.items(): (OUT/name).write_bytes(png(s))
# ICO embedding PNGs
imgs = [(s, png(s)) for s in (16,24,32,48,64,128,256)]
hdr = struct.pack("<HHH", 0, 1, len(imgs)); off = 6 + 16*len(imgs); entries = b""; data = b""
for s, d in imgs:
    entries += struct.pack("<BBBBHHII", s%256, s%256, 0, 0, 1, 32, len(d), off); data += d; off += len(d)
(OUT/"icon.ico").write_bytes(hdr + entries + data)
(OUT/"icon.icns").write_bytes(png(512))  # placeholder; Windows build uses .ico
print("icons written to", OUT)
