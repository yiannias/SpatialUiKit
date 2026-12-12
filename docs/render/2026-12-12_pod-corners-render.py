"""Zoomed corner check for ribbon pods and an open fly-out (Chris, 2026-12-12).

Reads the triangle dumps written by the ignored kit test
`ribbon::pod_render_dump::dump_pod_corners_for_the_render`:

    POD_DUMP_DIR=<dir> cargo test --lib dump_pod_corners -- --ignored

Each dump line is `T clip_x0 clip_y0 clip_x1 clip_y1 (x y r g b a) x3` in
points, colours premultiplied. This rasterizes the triangles (no text: the
labels are empty in the scenes), composites them over the window colour, and
writes one contact sheet per theme and scale: a row per pod (and the fly-out
column), a cell per corner, each cell 16 x 16 points zoomed 8 times.

Run: python -I <this file> <dump-dir> <out-dir>
"""

import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

BACKGROUND = {"dark": (30, 30, 35), "light": (240, 240, 242)}
CANVAS = (560.0, 260.0)
CELL_POINTS = 16
ZOOM = 8

# The scene's pods, in points, as drawn by the kit test.
PODS = [
    ("normal", (20, 20, 150, 56)),
    ("highlighted", (200, 20, 150, 56)),
    ("tall", (380, 20, 150, 90)),
    ("animating", (20, 120, 150, 56)),
    ("flow-out pod", (200, 120, 150, 56)),
]
# The fly-out column hangs below the flow-out pod.
COLUMN = ("fly-out column", (200, 176, 110, 56))


def load(path):
    tris = []
    for line in Path(path).read_text(encoding="utf-8").splitlines():
        parts = line.split()
        if not parts or parts[0] != "T":
            continue
        clip = [float(v) for v in parts[1:5]]
        vals = [float(v) for v in parts[5:]]
        verts = [vals[i * 6 : i * 6 + 6] for i in range(3)]
        tris.append((clip, verts))
    return tris


def rasterize(tris, ppp, background):
    w, h = int(CANVAS[0] * ppp), int(CANVAS[1] * ppp)
    out = np.zeros((h, w, 4), dtype=np.float64)
    out[..., :3] = np.array(background, dtype=np.float64) / 255.0
    out[..., 3] = 1.0
    for clip, verts in tris:
        pts = np.array([[v[0] * ppp, v[1] * ppp] for v in verts])
        cols = np.array([[c / 255.0 for c in v[2:6]] for v in verts])
        x0 = max(int(np.floor(pts[:, 0].min())), int(clip[0] * ppp), 0)
        x1 = min(int(np.ceil(pts[:, 0].max())), int(np.ceil(clip[2] * ppp)), w)
        y0 = max(int(np.floor(pts[:, 1].min())), int(clip[1] * ppp), 0)
        y1 = min(int(np.ceil(pts[:, 1].max())), int(np.ceil(clip[3] * ppp)), h)
        if x1 <= x0 or y1 <= y0:
            continue
        gx, gy = np.meshgrid(
            np.arange(x0, x1) + 0.5, np.arange(y0, y1) + 0.5
        )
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
        src = (
            wa[..., None] * cols[0] + wb[..., None] * cols[1] + wc[..., None] * cols[2]
        )
        dst = out[y0:y1, x0:x1]
        # Premultiplied "over": out = src + dst * (1 - src alpha).
        blended = src[..., :3] + dst[..., :3] * (1.0 - src[..., 3:4])
        dst[...] = np.where(
            inside[..., None],
            np.concatenate([blended, (src[..., 3:4] + dst[..., 3:4] * (1.0 - src[..., 3:4]))], axis=2),
            dst,
        )
    rgb = (np.clip(out[..., :3], 0.0, 1.0) * 255.0).round().astype(np.uint8)
    return Image.fromarray(rgb, "RGB")


def corner_cells(rect):
    x, y, w, h = rect
    size = CELL_POINTS
    return [
        ("TL", (x, y)),
        ("TR", (x + w - size, y)),
        ("BL", (x, y + h - size)),
        ("BR", (x + w - size, y + h - size)),
    ]


def sheet(image, ppp, theme, scale_label, out_path):
    rows = PODS + [COLUMN]
    cell = CELL_POINTS * ZOOM
    label_w, header = 130, 26
    width = label_w + 4 * (cell + 6)
    height = header + len(rows) * (cell + 6) + 8
    canvas = Image.new("RGB", (width, height), (16, 16, 18))
    draw = ImageDraw.Draw(canvas)
    draw.text((8, 6), f"{theme} {scale_label}: TL TR BL BR, {ZOOM}x", fill=(220, 220, 220))
    for r, (name, rect) in enumerate(rows):
        y = header + r * (cell + 6)
        draw.text((8, y + cell // 2 - 6), name, fill=(200, 200, 200))
        for c, (corner, (px, py)) in enumerate(corner_cells(rect)):
            crop = image.crop(
                (
                    round(px * ppp),
                    round(py * ppp),
                    round((px + CELL_POINTS) * ppp),
                    round((py + CELL_POINTS) * ppp),
                )
            )
            zoomed = crop.resize((cell, cell), Image.NEAREST)
            x = label_w + c * (cell + 6)
            canvas.paste(zoomed, (x, y))
            draw.text((x + 2, y + 2), corner, fill=(255, 255, 0))
    canvas.save(out_path)


def main():
    dump_dir, out_dir = Path(sys.argv[1]), Path(sys.argv[2])
    out_dir.mkdir(parents=True, exist_ok=True)
    for theme in ("dark", "light"):
        for percent in (100, 125):
            ppp = percent / 100.0
            tris = load(dump_dir / f"pods-{theme}-{percent}.txt")
            image = rasterize(tris, ppp, BACKGROUND[theme])
            out = out_dir / f"2026-12-12_pod-corners-{theme}-{percent}.png"
            sheet(image, ppp, theme, f"{percent}%", out)
            print(out)


if __name__ == "__main__":
    main()
