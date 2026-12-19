"""Draws the link lists pictures from the dumps of the ignored kit test
`pictures::link_lists::tests::dump_link_lists_pictures` (see
`src/pictures/link_lists/tests.rs`). One PNG per dumped `.tri` and `.atlas`
pair. Any picture wider than 1,000 pixels is also scaled down to 1,000 wide,
and its full-size version is kept as `<stem>-full.png`.

Run: python -I <this file> <dump-dir> <out-dir>
"""

import sys
from pathlib import Path

import numpy as np
from PIL import Image

MAX_WIDTH = 1000


# rasterize: copied from docs/render/one-look-pictures.py (its `rasterize`),
# so this script stands alone and imports nothing from the other script.
def rasterize(tri_path, atlas_path):
    header, _, body = Path(atlas_path).read_bytes().partition(b"\n")
    aw, ah = (int(v) for v in header.split())
    atlas = np.frombuffer(body, dtype=np.uint8).reshape(ah, aw, 4) / 255.0
    lines = Path(tri_path).read_text(encoding="utf-8").splitlines()
    sw, sh, ppp = (float(v) for v in lines[0].split()[1:])
    w, h = round(sw * ppp), round(sh * ppp)
    out = np.zeros((h, w, 3))
    for line in lines[1:]:
        v = np.array([float(x) for x in line.split()[1:]])
        clip = np.round(v[:4] * ppp).astype(int)
        c = v[4:].reshape(3, 8)
        pts = c[:, :2] * ppp
        x0 = max(int(np.floor(pts[:, 0].min())), clip[0], 0)
        x1 = min(int(np.ceil(pts[:, 0].max())), clip[2], w)
        y0 = max(int(np.floor(pts[:, 1].min())), clip[1], 0)
        y1 = min(int(np.ceil(pts[:, 1].max())), clip[3], h)
        if x1 <= x0 or y1 <= y0:
            continue
        gx, gy = np.meshgrid(np.arange(x0, x1) + 0.5, np.arange(y0, y1) + 0.5)
        (ax, ay), (bx, by), (cx, cy) = pts
        den = (by - cy) * (ax - cx) + (cx - bx) * (ay - cy)
        if abs(den) < 1e-12:
            continue
        # The sign decides which edges own their pixels, so two triangles that
        # share an edge never both draw it.
        wa = ((by - cy) * (gx - cx) + (cx - bx) * (gy - cy)) / den
        wb = ((cy - ay) * (gx - cx) + (ax - cx) * (gy - cy)) / den
        wc = 1.0 - wa - wb
        inside = np.ones_like(wa, dtype=bool)
        for weight, (px, py), (qx, qy) in (
            (wa, pts[1], pts[2]), (wb, pts[2], pts[0]), (wc, pts[0], pts[1])
        ):
            dx, dy = (qx - px, qy - py) if den < 0 else (px - qx, py - qy)
            owns = dy > 0 or (dy == 0 and dx < 0)
            inside &= (weight > 1e-9) | (owns & (np.abs(weight) <= 1e-9))
        if not inside.any():
            continue
        mix = wa[..., None] * c[0] + wb[..., None] * c[1] + wc[..., None] * c[2]
        tx = np.clip((mix[..., 2] * aw).astype(int), 0, aw - 1)
        ty = np.clip((mix[..., 3] * ah).astype(int), 0, ah - 1)
        src = mix[..., 4:] / 255.0 * atlas[ty, tx]
        dst = out[y0:y1, x0:x1]
        dst[inside] = (src[..., :3] + dst * (1.0 - src[..., 3:]))[inside]
    return Image.fromarray((np.clip(out, 0, 1) * 255).round().astype(np.uint8))


def main():
    dump, out = Path(sys.argv[1]), Path(sys.argv[2])
    out.mkdir(parents=True, exist_ok=True)
    for tri in sorted(dump.glob("*.tri")):
        stem = tri.stem
        atlas = dump / f"{stem}.atlas"
        if not atlas.exists():
            print(f"skipped {stem}: no atlas", file=sys.stderr)
            continue
        image = rasterize(tri, atlas)
        if image.width > MAX_WIDTH:
            full = out / f"{stem}-full.png"
            image.save(full)
            scale = MAX_WIDTH / image.width
            small = image.resize(
                (MAX_WIDTH, round(image.height * scale)), Image.LANCZOS
            )
            path = out / f"{stem}.png"
            small.save(path)
            print(full)
        else:
            path = out / f"{stem}.png"
            image.save(path)
        print(path)


if __name__ == "__main__":
    main()
