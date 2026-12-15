#!/usr/bin/env python3
"""Renders the app's icon from its master, crates/synth-app/assets/icon/tinkertone.svg
(design §10, The icon): a PNG at each size beside it, the Windows exe's tinkertone.ico,
the site's favicons in site/theme/, the Microsoft Store package's logos in
tools/windows/Assets/, and the Store listing's app tile icons in tools/windows/StoreListing/.
Run it after changing the SVG, from anywhere, and commit what it writes.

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
MSIX_ASSETS = ROOT / "tools/windows/Assets"
STORE_LISTING = ROOT / "tools/windows/StoreListing"
# The sizes the Linux desktop's hicolor theme takes (the Flatpak's manifest installs each).
SIZES = [16, 24, 32, 48, 64, 128, 256, 512]
# Windows takes 256 px at most in an .ico.
ICO_SIZES = [size for size in SIZES if size <= 256]
# The MSIX's logos (tools/windows/AppxManifest.xml), at each scale Windows picks from: name,
# size at 100 %, and the share of the square the icon fills. The Start menu's medium tile is
# the icon with a margin, as Windows' own tiles are; the others are the icon whole.
MSIX_LOGOS = [("StoreLogo", 50, 1), ("Square44x44Logo", 44, 1), ("Square150x150Logo", 150, 2 / 3)]
MSIX_SCALES = [100, 125, 150, 200, 400]
# The taskbar's, the title bar's and Explorer's icons, plated (on the accent colour) and not,
# at each target size Microsoft lists. The light taskbar's unplated icon is the same art,
# as its blue reads on white too.
MSIX_TARGET_SIZES = [16, 20, 24, 30, 32, 36, 40, 48, 60, 64, 72, 80, 96, 256]
# The Store listing's 1:1 app tile icon, uploaded in Partner Center rather than packed (the
# Store shows it instead of the package's logo): the icon whole, as StoreLogo is.
STORE_TILE_SIZES = [300, 150, 71]


def render(size, fill=1):
    """The master `size` px square, as PNG bytes: the icon `fill` of it wide, centred."""
    svg = Rsvg.Handle.new_from_file(str(ICON / "tinkertone.svg"))
    surface = cairo.ImageSurface(cairo.FORMAT_ARGB32, size, size)
    viewport = Rsvg.Rectangle()
    icon = round(size * fill)
    viewport.x = viewport.y = (size - icon) / 2
    viewport.width = viewport.height = icon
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
    shutil.rmtree(MSIX_ASSETS, ignore_errors=True)
    MSIX_ASSETS.mkdir(parents=True)
    for name, size, fill in MSIX_LOGOS:
        for scale in MSIX_SCALES:
            # Halves round up, as Microsoft's table of sizes does (StoreLogo at 125 %: 63 px).
            png = render((size * scale + 50) // 100, fill)
            (MSIX_ASSETS / f"{name}.scale-{scale}.png").write_bytes(png)
    for size in MSIX_TARGET_SIZES:
        for variant in ["", "_altform-unplated", "_altform-lightunplated"]:
            (MSIX_ASSETS / f"Square44x44Logo.targetsize-{size}{variant}.png").write_bytes(render(size))
    STORE_LISTING.mkdir(exist_ok=True)
    for size in STORE_TILE_SIZES:
        (STORE_LISTING / f"AppTileIcon-{size}.png").write_bytes(render(size))


if __name__ == "__main__":
    main()
