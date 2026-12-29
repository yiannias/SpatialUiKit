"""Draws the loading notice pictures from the dumps of the ignored kit test
`pictures::loading::tests::dump_loading_pictures` (see
`src/pictures/loading/tests.rs`). The rasterizer comes from
`one-look-pictures.py`, loaded by path. One picture per scene, real size.

Run: python -I <this file> <dump-dir> <out-dir>
"""

import importlib.util
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
_spec = importlib.util.spec_from_file_location("one_look", HERE / "one-look-pictures.py")
one_look = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(one_look)


def main():
    dump, out = Path(sys.argv[1]), Path(sys.argv[2])
    out.mkdir(parents=True, exist_ok=True)
    for tri in sorted(dump.glob("*.tri")):
        path = out / f"loading-{tri.stem}.png"
        one_look.rasterize(str(tri), str(tri.with_suffix(".atlas"))).save(path)
        print(path)


if __name__ == "__main__":
    main()
