"""Draws the sliding-pods pictures from the dumps of the ignored kit test
`pictures::sliding::tests::dump_sliding_pictures` (see `src/pictures/sliding/tests.rs`):
the settled stills, one moving run, its strip, and a check of pod edges.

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
SHOT = "125"
TEXT = "text150"
FRAME_SECONDS = 0.040
MAX_EDGE_JUMP = 60.0

# The seven rows, with the captions Chris's reference uses.
ROWS = [
    ("1-rest", "At rest. Each small arrow means the pod holds more."),
    ("2-create", "Pointer rests on Create: it opens, and Modify, Symbol, and Edit shrink."),
    ("3-modify", "Pointer rests on Modify: Create shrinks too. Every name stays in view."),
    ("4-create-to-edit", "From open Create to the last pod: Edit opens to the left, under the pointer."),
    ("5-spline-active", "Spline is active and Create is compressed: the active tool takes the last place."),
    ("6-keyboard", "Keyboard: Tab to Modify, then Right twice. The ring shows."),
    ("7-room-900", "With room for everything (900 wide): every command shows."),
]
THEME_TITLES = {"graphite": "Graphite", "dark": "Dark", "light": "Light"}
MARGIN = 8


def font(size):
    for name in ("C:/Windows/Fonts/segoeui.ttf", "C:/Windows/Fonts/arial.ttf"):
        if Path(name).exists():
            return ImageFont.truetype(name, size)
    return ImageFont.load_default(size=size)


CAPTION = font(17)
TITLE = font(22)
SMALL = font(14)


def read_meta(path):
    rect, pointer = None, None
    for line in Path(path).read_text(encoding="utf-8").splitlines():
        parts = line.split()
        if parts[0] == "rect":
            rect = tuple(float(v) for v in parts[1:5])
        elif parts[0] == "pointer" and parts[1] != "none":
            pointer = (float(parts[1]), float(parts[2]))
    return rect, pointer


ARROW = [(0, 0), (0, 16), (4, 12), (7, 19), (9, 18), (6, 11), (11, 11)]
POINTER_W, POINTER_H = 12, 20  # the arrow's extent past its tip, in points


def draw_pointer(image, at, ppp):
    """A plain arrow whose tip is at `at` (points, canvas space)."""
    x, y = at[0] * ppp, at[1] * ppp
    scale = ppp * 0.95
    points = [(x + px * scale, y + py * scale) for px, py in ARROW]
    draw = ImageDraw.Draw(image)
    draw.polygon(points, fill=(255, 255, 255), outline=(0, 0, 0))


def still_image(stills, row, theme, shot, width=None, look=SHOT):
    stem = f"{row}_{theme}_{look}" if width is None else f"{row}_{theme}_{look}_{width}"
    base = stills / stem
    rect, pointer = read_meta(f"{base}.meta")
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
    return image.crop((left, top, right, bottom))


def paste_row(sheet, x, y, cells, gap):
    for cell in cells:
        sheet.paste(cell, (x, y))
        x += cell.width + gap


def stills(stills_dir, out_path):
    cell_height = {}
    columns = []
    for theme in THEMES:
        column = []
        for row, _ in ROWS:
            column.append(still_image(stills_dir, row, theme, SHOT))
        columns.append(column)
    gap = 18
    caption_h = 26
    col_w = [max(columns[c][r].width for r in range(len(ROWS))) for c in range(3)]
    # The lower block: rows 1 to 3 at Text Size 150, at 510 and at 765 of width.
    big = {}
    for width in (510, 765):
        big[width] = [still_image(stills_dir, row, "graphite", SHOT, width, TEXT) for row, _ in ROWS[:3]]
    lower_w = [max(img.width for img in big[510]), max(img.width for img in big[765])]
    total_w = max(sum(col_w) + gap * 4, sum(lower_w) + gap * 3) + 40
    heights = []
    for r, (_, caption) in enumerate(ROWS):
        heights.append(caption_h + max(columns[c][r].height for c in range(3)) + gap)
    lower_h = [caption_h + max(big[510][r].height, big[765][r].height) + gap for r in range(3)]
    total_h = 64 + sum(heights) + 40 + caption_h + sum(lower_h) + 40
    sheet = Image.new("RGB", (total_w, total_h), (46, 46, 50))
    draw = ImageDraw.Draw(sheet)
    draw.text((20, 14), "Sliding Pods, Settled Stills (Symbol Editor, Pixels 125%, 510 Wide)", font=TITLE, fill=(230, 230, 230))
    y = 64
    for c, theme in enumerate(THEMES):
        x = 20 + sum(col_w[:c]) + gap * c
        draw.text((x, y - 26), THEME_TITLES[theme], font=SMALL, fill=(200, 200, 205))
    for r, (_, caption) in enumerate(ROWS):
        draw.text((20, y), caption, font=CAPTION, fill=(230, 230, 230))
        y += caption_h
        x = 20
        for c in range(3):
            cell = columns[c][r]
            sheet.paste(cell, (x, y))
            x += col_w[c] + gap
        y += max(columns[c][r].height for c in range(3)) + gap
    y += 30
    draw.text((20, y), "Graphite at Text Size 150%: 510 (below the smallest window at this text size) and 765 wide", font=TITLE, fill=(230, 230, 230))
    y += 40
    for r in range(3):
        caption = ROWS[r][1]
        draw.text((20, y), caption, font=CAPTION, fill=(230, 230, 230))
        y += caption_h
        x = 20
        for width in (510, 765):
            cell = big[width][r]
            sheet.paste(cell, (x, y))
            x += lower_w[0 if width == 510 else 1] + gap
        y += max(big[510][r].height, big[765][r].height) + gap
    sheet = sheet.crop((0, 0, total_w, y + 20))
    sheet.save(out_path)
    print(out_path, sheet.size)


def read_timeline(path):
    frames = []
    for line in Path(path).read_text(encoding="utf-8").splitlines():
        head, _, caption = line.partition(" | ")
        parts = head.split()
        index, seconds = int(parts[0]), float(parts[1])
        if parts[2] == "none":
            pointer = None
            rest = parts[3:]
        else:
            pointer = (float(parts[2]), float(parts[3]))
            rest = parts[4:]
        pods = {}
        for item in rest:
            label, x, w = item.split(":")
            pods[label] = (float(x), float(w))
        frames.append({"index": index, "time": seconds, "pointer": pointer, "pods": pods, "caption": caption})
    return frames


def check_edges(frames):
    """Pod edges may not move more than MAX_EDGE_JUMP in one frame, and pods may not overlap."""
    worst = (0.0, None)
    overlaps = []
    for prev, cur in zip(frames, frames[1:]):
        for label, (x, w) in cur["pods"].items():
            px, pw = prev["pods"][label]
            jump = max(abs(x - px), abs((x + w) - (px + pw)))
            if jump > worst[0]:
                worst = (jump, (cur["index"], label))
    for frame in frames:
        spans = sorted(frame["pods"].values())
        for (x0, w0), (x1, _) in zip(spans, spans[1:]):
            if x0 + w0 > x1 + 0.5:
                overlaps.append(frame["index"])
    return worst, overlaps


def frame_image(moving, frame, ppp_hint=1.25):
    base = moving / f"frame_{frame['index']:03d}"
    ppp = float(Path(f"{base}.tri").read_text(encoding="utf-8").splitlines()[0].split()[3])
    image = rasterize(f"{base}.tri", moving / "atlas.atlas")
    if frame["pointer"]:
        draw_pointer(image, frame["pointer"], ppp)
    band = 30
    canvas = Image.new("RGB", (image.width, image.height + band), (30, 30, 34))
    canvas.paste(image, (0, 0))
    draw = ImageDraw.Draw(canvas)
    draw.text((10, image.height + 5), f"{frame['time']:.2f} s   {frame['caption']}", font=CAPTION, fill=(225, 225, 228))
    return canvas


def strip_picks(frames):
    """Twelve frame indices: 0.4 s after each caption starts (ten), and the middle of
    the slide under the Create and Modify captions (two more), in time order."""
    starts = [0] + [i for i in range(1, len(frames)) if frames[i]["caption"] != frames[i - 1]["caption"]]
    picks = [min(i + round(0.4 / FRAME_SECONDS), len(frames) - 1) for i in starts]
    for caption in ("It stops on Create", "It stops on Modify"):
        run = [i for i, f in enumerate(frames) if f["caption"].startswith(caption)]
        moving_run = [i for i in run if i > 0 and frames[i]["pods"] != frames[i - 1]["pods"]]
        if moving_run:
            picks.append(moving_run[len(moving_run) // 2])
    return sorted(set(picks))[:12]


def moving(moving_dir, out_webp, strip_png, frames):
    images = [frame_image(moving_dir, f) for f in frames]
    images[0].save(
        out_webp,
        save_all=True,
        append_images=images[1:],
        duration=int(FRAME_SECONDS * 1000),
        loop=0,
        lossless=True,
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
        draw.text((x, y), f"Frame {frames[i]['index']}, {frames[i]['time']:.2f} s", font=SMALL, fill=(225, 225, 228))
        strip.paste(thumb, (x, y + 22))
    strip.save(strip_png)
    print(strip_png, strip.size)


def main():
    dump, out, date = Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3]
    out.mkdir(parents=True, exist_ok=True)
    stills(dump / "stills", out / f"{date}_sliding-pods-stills.png")
    frames = read_timeline(dump / "moving" / "timeline.txt")
    worst, overlaps = check_edges(frames)
    print(f"frames {len(frames)}, length {frames[-1]['time'] + FRAME_SECONDS:.2f} s")
    print(f"largest pod edge jump in one frame: {worst[0]:.1f} points at {worst[1]}")
    print(f"frames with overlapping pods: {len(overlaps)}")
    moving(dump / "moving", out / f"{date}_sliding-pods-moving.webp", out / f"{date}_sliding-pods-strip.png", frames)


if __name__ == "__main__":
    main()
