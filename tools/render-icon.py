#!/usr/bin/env python3
"""Renders the app's icon from its master, crates/synth-app/assets/icon/tinkertone.svg
(design §10, The icon): a PNG at each size beside it, the Windows exe's tinkertone.ico, and
the site's favicons in site/theme/. Run it after changing the SVG, from anywhere, and commit
what it writes.

Needs librsvg through PyGObject, pycairo and Pillow: on Debian and Ubuntu,
`sudo apt install python3-gi gir1.2-rsvg-2.0 python3-gi-cairo python3-pil`.
"""

import io
import shutil
from pathlib import Path

import cairo
import gi
from PIL import Image

gi.require_version("Rsvg", "2.0")
from gi.repository import Rsvg  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
ICON = ROOT / "crates/synth-app/assets/icon"
SITE = ROOT / "site/theme"
# The sizes the Linux desktop's hicolor theme takes (the Flatpak's manifest installs each).
SIZES = [16, 24, 32, 48, 64, 128, 256, 512]
# Windows takes 256 px at most in an .ico.
ICO_SIZES = [size for size in SIZES if size <= 256]


def render(size):
    """The master at `size` px square, as PNG bytes."""
    svg = Rsvg.Handle.new_from_file(str(ICON / "tinkertone.svg"))
    surface = cairo.ImageSurface(cairo.FORMAT_ARGB32, size, size)
    viewport = Rsvg.Rectangle()
    viewport.x = viewport.y = 0
    viewport.width = viewport.height = size
    svg.render_document(cairo.Context(surface), viewport)
    png = io.BytesIO()
    surface.write_to_png(png)
    return png.getvalue()


def main():
    pngs = {size: render(size) for size in SIZES}
    for size, png in pngs.items():
        (ICON / f"tinkertone-{size}.png").write_bytes(png)
    # Each size drawn from the master, rather than Pillow scaling the largest down.
    images = [Image.open(io.BytesIO(pngs[size])) for size in ICO_SIZES]
    images[-1].save(
        ICON / "tinkertone.ico",
        sizes=[(size, size) for size in ICO_SIZES],
        append_images=images[:-1],
    )
    shutil.copyfile(ICON / "tinkertone.svg", SITE / "favicon.svg")
    (SITE / "favicon.png").write_bytes(pngs[32])


if __name__ == "__main__":
    main()
