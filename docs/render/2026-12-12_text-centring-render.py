"""Zoomed check of text centring in a dropdown and a value field (Chris,
2026-12-12: "center by eye"). Rasterizes the triangle dumps from the ignored
kit test `text_centre::render_dump::dump_text_centring`, with the font atlas
sampled per pixel, and puts the centred text beside its red guide line.

    TEXT_CENTRE_DUMP_DIR=<dir> cargo test --lib dump_text_centring -- --ignored

Run: python -I <this file> <dump-dir> <out-dir>
"""

import sys
from pathlib import Path

import numpy as np
from PIL import Image

CANVAS = (200.0, 100.0)
ZOOM = 4


def load_atlas(path):
    raw = Path(path).read_bytes()
    header, _, body = raw.partition(b"\n")
    width, height = (int(v) for v in header.split())
    return np.frombuffer(body, dtype=np.uint8).reshape(height, width, 4)


def load_triangles(path):
    tris = []
    for line in Path(path).read_text(encoding="utf-8").splitlines():
        parts = line.split()
        if not parts or parts[0] != "T":
            continue
        vals = [float(v) for v in parts[1:]]
        tris.append([vals[i * 8 : i * 8 + 8] for i in range(3)])
    return tris


def rasterize(tris, atlas, ppp):
    w, h = int(CANVAS[0] * ppp), int(CANVAS[1] * ppp)
    out = np.zeros((h, w, 3), dtype=np.float64)
    out[...] = (24 / 255.0, 24 / 255.0, 27 / 255.0)
    aw, ah = atlas.shape[1], atlas.shape[0]
    for verts in tris:
        pts = np.array([[v[0] * ppp, v[1] * ppp] for v in verts])
        uvs = np.array([[v[2], v[3]] for v in verts])
        cols = np.array([[c / 255.0 for c in v[4:8]] for v in verts])
        x0 = max(int(np.floor(pts[:, 0].min())), 0)
        x1 = min(int(np.ceil(pts[:, 0].max())), w)
        y0 = max(int(np.floor(pts[:, 1].min())), 0)
        y1 = min(int(np.ceil(pts[:, 1].max())), h)
        if x1 <= x0 or y1 <= y0:
            continue
        gx, gy = np.meshgrid(np.arange(x0, x1) + 0.5, np.arange(y0, y1) + 0.5)
        (ax, ay), (bx, by), (cx, cy) = pts
        den = (by - cy) * (ax - cx) + (cx - bx) * (ay - cy)
        if abs(den) < 1e-12:
            continue
        wa = ((by - cy) * (gx - cx) + (cx - bx) * (gy - cy)) / den
        wb = ((cy - ay) * (gx - cx) + (ax - cx) * (gy - cy)) / den
        wc = 1.0 - wa - wb
        inside = (wa >= -1e-9) & (wb >= -1e-9) & (wc >= -1e-9)
        if not inside.any():
            continue
        uv = wa[..., None] * uvs[0] + wb[..., None] * uvs[1] + wc[..., None] * uvs[2]
        tx = np.clip((uv[..., 0] * aw).astype(int), 0, aw - 1)
        ty = np.clip((uv[..., 1] * ah).astype(int), 0, ah - 1)
        tex = atlas[ty, tx].astype(np.float64) / 255.0
        src = wa[..., None] * cols[0] + wb[..., None] * cols[1] + wc[..., None] * cols[2]
        # Premultiplied vertex colour times the atlas texel, composited over.
        s_rgb = src[..., :3] * tex[..., :3]
        s_a = src[..., 3:4] * tex[..., 3:4]
        dst = out[y0:y1, x0:x1]
        blended = s_rgb + dst * (1.0 - s_a)
        out[y0:y1, x0:x1] = np.where(inside[..., None], blended, dst)
    rgb = (np.clip(out, 0.0, 1.0) * 255.0).round().astype(np.uint8)
    return Image.fromarray(rgb, "RGB")


def main():
    dump_dir, out_dir = Path(sys.argv[1]), Path(sys.argv[2])
    out_dir.mkdir(parents=True, exist_ok=True)
    for percent in (100, 125, 150):
        ppp = percent / 100.0
        atlas = load_atlas(dump_dir / f"atlas-{percent}.bin")
        tris = load_triangles(dump_dir / f"centre-{percent}.tri")
        image = rasterize(tris, atlas, ppp)
        image = image.resize((image.width * ZOOM, image.height * ZOOM), Image.NEAREST)
        out = out_dir / f"2026-12-12_text-centring-{percent}.png"
        image.save(out)
        print(out)


if __name__ == "__main__":
    main()
