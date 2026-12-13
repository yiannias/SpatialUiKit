"""Draws the Properties pictures from the dumps of the ignored kit test
`pictures::properties::tests::dump_properties_pictures` (see
`src/pictures/properties/tests.rs`). The rasterizer comes from
`one-look-pictures.py`, loaded by path. Cards are 300 and 360 wide, at 100% and
125% panel zoom, 1.25 pixels per point.

Sheets (real size):
  <date>_properties-<theme>.png          the four scenes, 100% over 125%, for graphite, dark, light
  <date>_properties-beside-study.png     the study's own B pictures (300 and 360 wide, 125%) beside the kit's,
                                         in Graphite

Run: python -I <this file> <dump-dir> <out-dir> <date> <study-appearance-125.png> <study-dimension-125.png>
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

SCENES = ["1-line-300", "1-line-360", "2-dimension-300", "2-dimension-360"]
TITLES = {
    "1-line-300": "Line, 300 wide",
    "1-line-360": "Line, 360 wide",
    "2-dimension-300": "Dimension, 300 wide",
    "2-dimension-360": "Dimension, 360 wide",
}
THEME_TITLES = {"graphite": "Graphite", "dark": "Dark", "light": "Light"}
LOOKS = ["100", "125"]
GROUND = (52, 52, 52)
GAP = 28
CAPTION_HEIGHT = 34


def font(size):
    for name in ("C:/Windows/Fonts/segoeui.ttf", "C:/Windows/Fonts/arial.ttf"):
        if Path(name).exists():
            return ImageFont.truetype(name, size)
    return ImageFont.load_default(size=size)


CAPTION = font(18)
TITLE = font(24)


def picture(dump, scene, theme, look):
    stem = dump / f"{scene}_{theme}_{look}"
    return rasterize(f"{stem}.tri", f"{stem}.atlas")


def captioned(image, text):
    cell = Image.new("RGB", (image.width, image.height + CAPTION_HEIGHT), GROUND)
    ImageDraw.Draw(cell).text((0, 6), text, font=CAPTION, fill=(235, 235, 238))
    cell.paste(image, (0, CAPTION_HEIGHT))
    return cell


def row(cells):
    height = max(c.height for c in cells)
    width = sum(c.width for c in cells) + GAP * (len(cells) - 1)
    out = Image.new("RGB", (width, height), GROUND)
    x = 0
    for c in cells:
        out.paste(c, (x, 0))
        x += c.width + GAP
    return out


def stack(rows, title):
    width = max(r.width for r in rows) + 2 * GAP
    height = sum(r.height + GAP for r in rows) + GAP + 50
    out = Image.new("RGB", (width, height), GROUND)
    ImageDraw.Draw(out).text((GAP, 12), title, font=TITLE, fill=(250, 250, 250))
    y = 50
    for r in rows:
        out.paste(r, (GAP, y))
        y += r.height + GAP
    return out


def theme_sheet(dump, theme):
    rows = []
    for look in LOOKS:
        cells = [
            captioned(picture(dump, s, theme, look), f"{TITLES[s]}, {look}%") for s in SCENES
        ]
        rows.append(row(cells))
    return stack(rows, f"Properties, steps 1 and 2, {THEME_TITLES[theme]}")


def crop_study(path, boxes):
    """The study's picture, cut to the given (left, top, right, bottom) boxes, side by side."""
    im = Image.open(path).convert("RGB")
    return row([im.crop(b) for b in boxes])


def beside_study(dump, appearance, dimension):
    rows = []
    # The study sheet puts its four cards (A 300, B 300, A 360, B 360) side by side, each under a caption.
    app = Image.open(appearance).convert("RGB")
    dim = Image.open(dimension).convert("RGB")
    rows.append(
        row(
            [
                captioned(app, "The study, Appearance A and B at 125% (B is the chosen one)"),
            ]
        )
    )
    rows.append(
        row(
            [
                captioned(picture(dump, "1-line-300", "graphite", "125"), "Kit: Line, 300 wide, 125%"),
                captioned(picture(dump, "1-line-360", "graphite", "125"), "Kit: Line, 360 wide, 125%"),
            ]
        )
    )
    rows.append(row([captioned(dim, "The study, Dimension at 125% and 100%")]))
    rows.append(
        row(
            [
                captioned(picture(dump, "2-dimension-360", "graphite", "125"), "Kit: Dimension, 360 wide, 125%"),
                captioned(picture(dump, "2-dimension-300", "graphite", "125"), "Kit: Dimension, 300 wide, 125%"),
                captioned(picture(dump, "2-dimension-300", "graphite", "100"), "Kit: Dimension, 300 wide, 100%"),
            ]
        )
    )
    return stack(rows, "Properties: the study's pictures, then the kit's")


def main():
    dump, out, date = Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3]
    out.mkdir(parents=True, exist_ok=True)
    jobs = [(f"{date}_properties-{t}.png", theme_sheet(dump, t)) for t in THEME_TITLES]
    if len(sys.argv) > 5:
        jobs.append(
            (f"{date}_properties-beside-study.png", beside_study(dump, sys.argv[4], sys.argv[5]))
        )
    for name, image in jobs:
        path = out / name
        image.save(path)
        print(path, image.size)


if __name__ == "__main__":
    main()
