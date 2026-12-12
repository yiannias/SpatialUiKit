"""Draws the main ribbon's sliding-row pictures from the dumps of the ignored kit test
`pictures::main_ribbon::tests::dump_main_ribbon_pictures` (see `src/pictures/main_ribbon/tests.rs`):
one still sheet per theme (Graphite, Dark, Light at 125%), one lossless moving .webp,
and a strip of 12 moments taken from the recorded open pod.

The rasterizer comes from `one-look-pictures.py`, loaded by path.

Run: python -I <this file> <dump-dir> <out-dir> <date>
"""

import importlib.util
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

HERE = Path(__file__).resolve().parent
_spec = importlib.util.spec_from_file_location("one_look", HERE / "one-look-pictures.py")
one_look = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(one_look)
rasterize = one_look.rasterize

THEMES = ("graphite", "dark", "light")
THEME_TITLES = {"graphite": "Graphite", "dark": "Dark", "light": "Light"}
SHOT = "125"
FRAME_SECONDS = 0.040
MARGIN = 8
POINTER_W, POINTER_H = 12, 20

# The eleven stills, in order, with the captions the sheets show above them.
ROWS = [
    ("1-idle-1400-rest", "1. Idle at 1400 wide, at rest."),
    ("2-idle-1400-modify-open", "2. Idle at 1400, pointer resting on Modify: Modify opens."),
    ("3-idle-1400-edit-by-arrow", "3. Idle at 1400, Edit's arrow clicked, then the pointer moves away: Edit stays open."),
    ("4-idle-1024-rest", "4. Idle at 1024 wide, at rest."),
    ("5-idle-1024-modify-open", "5. Idle at 1024, Modify open."),
    ("6-idle-1900-rest", "6. Idle at 1900 wide, at rest."),
    ("7-line-1400-rest", "7. Line at 1400: the tool is running and Line is selected."),
    ("8-sel-1400-rest", "8. Selection at 1400, at rest, with Category's frame highlighted."),
    ("9-sel-1024-rest", "9. Selection at 1024, at rest."),
    ("10-idle-1400-no-captions", "10. Idle at 1400 with captions hidden: 40 point buttons, icons centred."),
    ("11-idle-1024-explode-selected", "11. Idle at 1024 with Explode selected: the lit button stays visible in its pod."),
]

ARROW = [(0, 0), (0, 16), (4, 12), (7, 19), (9, 18), (6, 11), (11, 11)]


def font(size):
    for name in ("C:/Windows/Fonts/segoeui.ttf", "C:/Windows/Fonts/arial.ttf"):
        if Path(name).exists():
            return ImageFont.truetype(name, size)
    return ImageFont.load_default(size=size)


CAPTION = font(17)
TITLE = font(22)
SMALL = font(14)


def read_meta(path):
    rect, pointer, shown = None, None, ""
    for line in Path(path).read_text(encoding="utf-8").splitlines():
        parts = line.split()
        if parts[0] == "rect":
            rect = tuple(float(v) for v in parts[1:5])
        elif parts[0] == "pointer" and parts[1] != "none":
            pointer = (float(parts[1]), float(parts[2]))
        elif parts[0] == "shown":
            shown = " ".join(parts[1:])
    return rect, pointer, shown


def draw_pointer(image, at, ppp):
    """A plain arrow whose tip is at `at` (points, canvas space)."""
    x, y = at[0] * ppp, at[1] * ppp
    scale = ppp * 0.95
    points = [(x + px * scale, y + py * scale) for px, py in ARROW]
    ImageDraw.Draw(image).polygon(points, fill=(255, 255, 255), outline=(0, 0, 0))


def still_image(stills, row, theme):
    base = stills / f"{row}_{theme}_{SHOT}"
    rect, pointer, shown = read_meta(f"{base}.meta")
    image = rasterize(f"{base}.tri", f"{base}.atlas")
    ppp = float(Path(f"{base}.tri").read_text(encoding="utf-8").splitlines()[0].split()[3])
    if pointer:
        draw_pointer(image, pointer, ppp)
    left = max(int((rect[0] - MARGIN) * ppp), 0)
    top = max(int((rect[1] - MARGIN) * ppp), 0)
    right = min(int((rect[2] + MARGIN) * ppp), image.width)
    bottom = min(int((rect[3] + MARGIN) * ppp), image.height)
    if pointer:
        # Keep the whole pointer in the crop, below the ribbon as well.
        bottom = min(max(bottom, int((pointer[1] + POINTER_H) * ppp)), image.height)
        right = min(max(right, int((pointer[0] + POINTER_W) * ppp)), image.width)
    return image.crop((left, top, right, bottom)), shown


def stills(stills_dir, theme, out_path):
    """One sheet for one theme: each still at real size, its caption above it."""
    gap, caption_h = 18, 26
    cells = [(caption, *still_image(stills_dir, row, theme)) for row, caption in ROWS]
    width = max(image.width for _, image, _ in cells) + 40
    height = 64 + sum(caption_h + image.height + gap for _, image, _ in cells) + 20
    sheet = Image.new("RGB", (width, height), (46, 46, 50))
    draw = ImageDraw.Draw(sheet)
    draw.text((20, 14), f"Main Ribbon, Sliding Row: {THEME_TITLES[theme]}, Pixels 125%", font=TITLE, fill=(230, 230, 230))
    y = 64
    for caption, image, shown in cells:
        label = f"{caption}  ({shown})" if shown else caption
        draw.text((20, y), label, font=CAPTION, fill=(230, 230, 230))
        y += caption_h
        sheet.paste(image, (20, y))
        y += image.height + gap
    sheet.save(out_path)
    print(out_path, sheet.size)


def read_timeline(path):
    frames = []
    for line in Path(path).read_text(encoding="utf-8").splitlines():
        index, seconds, pointer, armed, opened = line.split("\t")
        frames.append(
            {
                "index": int(index),
                "time": float(seconds),
                "pointer": None if pointer == "none" else tuple(float(v) for v in pointer.split(",")),
                "armed": armed,
                "open": opened,
            }
        )
    return frames


def frame_image(moving, frame):
    base = moving / f"frame_{frame['index']:03d}"
    ppp = float(Path(f"{base}.tri").read_text(encoding="utf-8").splitlines()[0].split()[3])
    image = rasterize(f"{base}.tri", moving / "atlas.atlas")
    if frame["pointer"]:
        draw_pointer(image, frame["pointer"], ppp)
    band = 30
    canvas = Image.new("RGB", (image.width, image.height + band), (30, 30, 34))
    canvas.paste(image, (0, 0))
    text = f"{frame['time']:.2f} s   open: {frame['open']}   armed: {frame['armed']}"
    ImageDraw.Draw(canvas).text((10, image.height + 5), text, font=CAPTION, fill=(225, 225, 228))
    return canvas


def strip_picks(frames):
    """Twelve moments: each open or armed change, 0.4 s after it starts, then frames
    halving the longest stretches between them, in time order.
    Labels come from the recorded open pod in the timeline, not from the script."""
    changes = [
        i
        for i in range(1, len(frames))
        if frames[i]["open"] != frames[i - 1]["open"] or frames[i]["armed"] != frames[i - 1]["armed"]
    ]
    picks = [min(i + round(0.4 / FRAME_SECONDS), len(frames) - 1) for i in changes]
    picks = sorted(set(picks))
    if len(picks) > 12:
        step = len(picks) / 12
        picks = [picks[int(n * step)] for n in range(12)]
    while len(picks) < 12:
        ends = [0, *picks, len(frames) - 1]
        a, b = max(zip(ends, ends[1:]), key=lambda pair: pair[1] - pair[0])
        picks = sorted({*picks, (a + b) // 2})
    return picks


def moving(moving_dir, out_webp, strip_png, frames):
    images = [frame_image(moving_dir, f) for f in frames]
    images[0].save(
        out_webp,
        save_all=True,
        append_images=images[1:],
        duration=int(FRAME_SECONDS * 1000),
        loop=0,
        lossless=True,
        quality=90,
        method=4,
        minimize_size=True,
    )
    print(out_webp, len(images), "frames", images[0].size)
    picks = strip_picks(frames)
    thumbs = [frame_image(moving_dir, frames[i]) for i in picks]
    tw, th = thumbs[0].size
    cols, gap = 2, 16
    rows = (len(thumbs) + cols - 1) // cols
    strip = Image.new("RGB", (cols * tw + (cols + 1) * gap, rows * (th + 26) + (rows + 1) * gap), (46, 46, 50))
    draw = ImageDraw.Draw(strip)
    for n, (i, thumb) in enumerate(zip(picks, thumbs)):
        x = gap + (n % cols) * (tw + gap)
        y = gap + (n // cols) * (th + 26 + gap)
        label = f"{n + 1}. {frames[i]['time']:.2f} s, open: {frames[i]['open']}"
        draw.text((x, y), label, font=SMALL, fill=(225, 225, 228))
        strip.paste(thumb, (x, y + 22))
    strip.save(strip_png)
    print(strip_png, strip.size, len(picks), "moments")


def main():
    dump, out, date = Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3]
    out.mkdir(parents=True, exist_ok=True)
    for theme in THEMES:
        stills(dump / "stills", theme, out / f"{date}_main-ribbon-kit-stills-{theme}.png")
    frames = read_timeline(dump / "moving" / "timeline.txt")
    print(f"frames {len(frames)}, length {frames[-1]['time'] + FRAME_SECONDS:.2f} s")
    moving(
        dump / "moving",
        out / f"{date}_main-ribbon-kit-moving.webp",
        out / f"{date}_main-ribbon-kit-strip.png",
        frames,
    )


if __name__ == "__main__":
    main()
