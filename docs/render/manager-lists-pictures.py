"""Draws the manager-list pictures from the dumps of the ignored kit test
`pictures::manager_lists::tests::dump_manager_list_pictures` (see
`src/pictures/manager_lists/tests.rs`). The rasterizer comes from
`one-look-pictures.py`, loaded by path.

Sheets (real size, plain captions):
  <date>_manager-lists-graphite.png   the six scenes at 125%, Graphite
  <date>_manager-lists-light.png      the six scenes at 125%, Light
  <date>_manager-lists-sizes.png      scenes 1 and 5 at 100%, 125%, Text Size 150%, Graphite and Light
  <date>_manager-lists-beside-target.png  the approved target beside scene 1 in Graphite at 125%
  <date>_list-current-<theme>.png     scenes 7 and 8 (Set Current) at 100%, 125%, Text Size 150%, for graphite, dark, light
  <date>_list-unsaved-<theme>.png     scenes 10 and 11 (unsaved dot on Legend) at 100%, 125%, Text Size 150%, for graphite, dark, light

Run: python -I <this file> <dump-dir> <out-dir> <date> <target.png>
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

SCENES = ["1-list", "2-thumbnails", "3-rename-list", "4-rename-thumbnails", "5-narrow", "6-wide-samples"]
SCENE_TITLES = {
    "1-list": "1. List view",
    "2-thumbnails": "2. Thumbnails view",
    "3-rename-list": "3. Renaming Legend, List view",
    "4-rename-thumbnails": "4. Renaming Legend, Thumbnails view",
    "5-narrow": "5. Narrow window, 620 wide",
    "6-wide-samples": "6. Wide line samples",
}
CURRENT_SCENES = ["7-current-list", "8-current-thumbnails", "9-current-narrow"]
SCENE_TITLES["7-current-list"] = "7. Set Current, List (pointer on Interiors)"
SCENE_TITLES["8-current-thumbnails"] = "8. Set Current, Thumbnails (pointer on Interiors)"
SCENE_TITLES["9-current-narrow"] = "9. Narrow list, pointer on Benchmark (pill shown)"
UNSAVED_SCENES = ["10-unsaved-list", "11-unsaved-thumbnails"]
SCENE_TITLES["10-unsaved-list"] = "10. Unsaved dot on Legend, List"
SCENE_TITLES["11-unsaved-thumbnails"] = "11. Unsaved dot on Legend, Thumbnails"
THEME_TITLES = {"graphite": "Graphite", "dark": "Dark", "light": "Light"}
LOOK_TITLES = {"100": "100%", "125": "125%", "text150": "Text Size 150%"}
GAP = 24
CAPTION_HEIGHT = 34


def font(size):
    for name in ("C:/Windows/Fonts/segoeui.ttf", "C:/Windows/Fonts/arial.ttf"):
        if Path(name).exists():
            return ImageFont.truetype(name, size)
    return ImageFont.load_default(size=size)


CAPTION = font(20)
TITLE = font(26)


def picture(dump, scene, theme, look):
    stem = dump / f"{scene}_{theme}_{look}"
    return rasterize(f"{stem}.tri", f"{stem}.atlas")


def captioned(image, text):
    """The image with its caption above it, left-aligned, on the sheet's grey."""
    cell = Image.new("RGB", (image.width, image.height + CAPTION_HEIGHT), (120, 120, 124))
    ImageDraw.Draw(cell).text((0, 6), text, font=CAPTION, fill=(245, 245, 245))
    cell.paste(image, (0, CAPTION_HEIGHT))
    return cell


def grid(cells, columns):
    """Cells in rows of `columns`, each row as tall as its tallest cell."""
    rows = [cells[i : i + columns] for i in range(0, len(cells), columns)]
    widths = [max(c.width for c in row) for row in rows]
    col_w = [0] * columns
    for row in rows:
        for k, c in enumerate(row):
            col_w[k] = max(col_w[k], c.width)
    width = sum(col_w) + GAP * (columns + 1)
    height = sum(max(c.height for c in row) + GAP for row in rows) + GAP
    sheet = Image.new("RGB", (width, height), (120, 120, 124))
    y = GAP
    for row in rows:
        x = GAP
        for k, c in enumerate(row):
            sheet.paste(c, (x, y))
            x += col_w[k] + GAP
        y += max(c.height for c in row) + GAP
    return sheet


def titled(sheet, text):
    """The sheet with a plain title over it."""
    out = Image.new("RGB", (sheet.width, sheet.height + 60), (120, 120, 124))
    ImageDraw.Draw(out).text((GAP, 14), text, font=TITLE, fill=(250, 250, 250))
    out.paste(sheet, (0, 60))
    return out


def theme_sheet(dump, theme):
    cells = [captioned(picture(dump, s, theme, "125"), SCENE_TITLES[s]) for s in SCENES]
    return titled(grid(cells, 2), f"Manager lists, {THEME_TITLES[theme]}, 125%")


def sizes_sheet(dump):
    rows = []
    for scene in ("1-list", "5-narrow"):
        for theme in ("graphite", "light"):
            cells = [
                captioned(
                    picture(dump, scene, theme, look),
                    f"{SCENE_TITLES[scene]}, {THEME_TITLES[theme]}, {LOOK_TITLES[look]}",
                )
                for look in ("100", "125", "text150")
            ]
            rows.append(grid(cells, 3))
    width = max(r.width for r in rows)
    height = sum(r.height for r in rows)
    sheet = Image.new("RGB", (width, height), (120, 120, 124))
    y = 0
    for r in rows:
        sheet.paste(r, (0, y))
        y += r.height
    return titled(sheet, "Manager lists at 100%, 125%, and Text Size 150%")


def current_sheet(dump, theme):
    rows = []
    for look in ("100", "125", "text150"):
        cells = [
            captioned(picture(dump, scene, theme, look), f"{SCENE_TITLES[scene]}, {LOOK_TITLES[look]}")
            for scene in CURRENT_SCENES
        ]
        rows.append(grid(cells, 2))
    width = max(r.width for r in rows)
    sheet = Image.new("RGB", (width, sum(r.height for r in rows)), (120, 120, 124))
    y = 0
    for r in rows:
        sheet.paste(r, (0, y))
        y += r.height
    return titled(sheet, f"Set Current, {THEME_TITLES[theme]}")


def unsaved_sheet(dump, theme):
    rows = []
    for look in ("100", "125", "text150"):
        cells = [
            captioned(picture(dump, scene, theme, look), f"{SCENE_TITLES[scene]}, {LOOK_TITLES[look]}")
            for scene in UNSAVED_SCENES
        ]
        rows.append(grid(cells, 2))
    width = max(r.width for r in rows)
    sheet = Image.new("RGB", (width, sum(r.height for r in rows)), (120, 120, 124))
    y = 0
    for r in rows:
        sheet.paste(r, (0, y))
        y += r.height
    return titled(sheet, f"Unsaved dot, {THEME_TITLES[theme]}")


def beside_target(dump, target):
    left = Image.open(target).convert("RGB")
    right = picture(dump, "1-list", "graphite", "125")
    gap = 40
    out = Image.new("RGB", (left.width + gap + right.width, max(left.height, right.height) + CAPTION_HEIGHT),
                    (120, 120, 124))
    out.paste(left, (0, CAPTION_HEIGHT))
    out.paste(right, (left.width + gap, CAPTION_HEIGHT))
    draw = ImageDraw.Draw(out)
    draw.text((0, 6), "Approved target (OC-target-tables.png), 125%", font=CAPTION, fill=(245, 245, 245))
    draw.text((left.width + gap, 6), "Scene 1, Graphite, 125%", font=CAPTION, fill=(245, 245, 245))
    return out


def main():
    dump, out, date = Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3]
    target = Path(sys.argv[4])
    out.mkdir(parents=True, exist_ok=True)
    jobs = [
        (f"{date}_manager-lists-graphite.png", theme_sheet(dump, "graphite")),
        (f"{date}_manager-lists-light.png", theme_sheet(dump, "light")),
        (f"{date}_manager-lists-sizes.png", sizes_sheet(dump)),
        (f"{date}_manager-lists-beside-target.png", beside_target(dump, target)),
    ]
    for theme in ("graphite", "dark", "light"):
        jobs.append((f"{date}_list-current-{theme}.png", current_sheet(dump, theme)))
        jobs.append((f"{date}_list-unsaved-{theme}.png", unsaved_sheet(dump, theme)))
    for name, image in jobs:
        path = out / name
        image.save(path)
        print(path, image.size)


if __name__ == "__main__":
    main()
