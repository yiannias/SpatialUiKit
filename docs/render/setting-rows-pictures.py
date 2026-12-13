"""Draws the manager setting-row pictures from the dumps of the ignored kit test
`pictures::setting_rows::tests::dump_setting_rows_pictures` (see
`src/pictures/setting_rows/tests.rs`). The rasterizer comes from
`one-look-pictures.py`, loaded by path. 1.25 pixels per point, like the sheet.

Sheets (real size):
  <date>_setting-rows-<theme>.png          both scenes at 100%, 125% window zoom, and Text Size 150%
  <date>_setting-rows-beside-sheet.png     the one-look sheet's pictures (Dimension Styles, Text Styles
                                           settings sides) beside the kit's, in Graphite

Run: python -I <this file> <dump-dir> <out-dir> <date> <sheet-dim.png> <sheet-text.png>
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

SCENES = ["1-dimension", "2-text"]
TITLES = {"1-dimension": "Dimension style column", "2-text": "Text style side"}
THEME_TITLES = {"graphite": "Graphite", "dark": "Dark", "light": "Light"}
LOOKS = ["100", "125", "text150"]
LOOK_TITLES = {"100": "100%", "125": "window zoom 125%", "text150": "Text Size 150%"}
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
    for scene in SCENES:
        cells = [
            captioned(picture(dump, scene, theme, look), f"{TITLES[scene]}, {LOOK_TITLES[look]}")
            for look in LOOKS
        ]
        rows.append(row(cells))
    return stack(rows, f"Manager setting rows, {THEME_TITLES[theme]}")


def beside_sheet(dump, sheet_dim, sheet_text):
    dim = Image.open(sheet_dim).convert("RGB").crop((280, 225, 630, 615))
    text = Image.open(sheet_text).convert("RGB").crop((290, 225, 810, 800))
    rows = [
        row(
            [
                captioned(dim, "Sheet: Dimension Styles, the Ticks and Arrows column"),
                captioned(picture(dump, "1-dimension", "graphite", "100"), "Kit, 100%"),
            ]
        ),
        row(
            [
                captioned(text, "Sheet: Text Styles, the settings side"),
                captioned(picture(dump, "2-text", "graphite", "100"), "Kit, 100%"),
            ]
        ),
    ]
    return stack(rows, "Setting rows beside the one-look sheet (Graphite, 1.25 pixels per point)")


def main():
    dump, out, date = Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3]
    out.mkdir(parents=True, exist_ok=True)
    jobs = [(f"{date}_setting-rows-{t}.png", theme_sheet(dump, t)) for t in THEME_TITLES]
    if len(sys.argv) > 5:
        jobs.append(
            (f"{date}_setting-rows-beside-sheet.png", beside_sheet(dump, sys.argv[4], sys.argv[5]))
        )
    for name, image in jobs:
        path = out / name
        image.save(path)
        print(path, image.size)


if __name__ == "__main__":
    main()
