"""Draws the Command & Status pictures from the dumps of the ignored kit test
`pictures::command_status::tests::dump_command_status_pictures` (see
`src/pictures/command_status/tests.rs`). The rasterizer comes from
`one-look-pictures.py`, loaded by path.

Sheets (real size):
  <date>_command-status-<theme>.png      three looks (100%, 125%, Text Size 150%) by three scenes
                                         (wide, narrow, wide with the coordinates off), for graphite, dark, light
  <date>_command-status-beside-proposal.png
                                         the proposal (option A) above the kit's Graphite, 100%, wide

Run: python -I <this file> <dump-dir> <out-dir> <date> <proposal-picture>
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

SCENES = ["wide", "narrow", "wide-off"]
SCENE_TITLES = {"wide": "Wide", "narrow": "Narrow", "wide-off": "Wide, coordinates off"}
LOOKS = [("100", "100%"), ("125", "125%"), ("text150", "Text Size 150%")]
THEME_TITLES = {"graphite": "Graphite", "dark": "Dark", "light": "Light"}
GROUND = (52, 52, 52)
GAP = 24
CAPTION_HEIGHT = 30


def font(size):
    for name in ("C:/Windows/Fonts/segoeui.ttf", "C:/Windows/Fonts/arial.ttf"):
        if Path(name).exists():
            return ImageFont.truetype(name, size)
    return ImageFont.load_default(size=size)


CAPTION = font(17)
TITLE = font(24)


def picture(dump, scene, theme, look):
    stem = dump / f"{scene}_{theme}_{look}"
    return rasterize(f"{stem}.tri", f"{stem}.atlas")


def captioned(image, text):
    cell = Image.new("RGB", (image.width, image.height + CAPTION_HEIGHT), GROUND)
    ImageDraw.Draw(cell).text((0, 4), text, font=CAPTION, fill=(235, 235, 238))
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
    for look, look_title in LOOKS:
        cells = [
            captioned(picture(dump, s, theme, look), f"{SCENE_TITLES[s]}, {look_title}")
            for s in SCENES
        ]
        rows.append(row(cells))
    return stack(rows, f"Command & Status, {THEME_TITLES[theme]}")


def beside_proposal(dump, proposal):
    shown = Image.open(proposal).convert("RGB")
    kit = picture(dump, "wide", "graphite", "100")
    return stack(
        [
            captioned(shown, "The proposal, option A with Chris's four changes"),
            captioned(kit, "The kit, Graphite, 100%, wide"),
        ],
        "Command & Status: the proposal, then the kit",
    )


def main():
    dump, out, date = Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3]
    out.mkdir(parents=True, exist_ok=True)
    jobs = [(f"{date}_command-status-{t}.png", theme_sheet(dump, t)) for t in THEME_TITLES]
    if len(sys.argv) > 4:
        jobs.append((f"{date}_command-status-beside-proposal.png", beside_proposal(dump, sys.argv[4])))
    for name, image in jobs:
        path = out / name
        image.save(path)
        print(path, image.size)


if __name__ == "__main__":
    main()
