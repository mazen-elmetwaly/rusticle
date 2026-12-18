"""Turn the settings window's debug screenshot into docs/settings.png.

Make the BMP on Windows with a debug build and an empty settings folder, so
the picture shows a fresh install (PowerShell):

    $env:APPDATA = "$env:TEMP\\rusticle-shot\\appdata"
    $env:RUSTICLE_SHOT_DIR = "$env:TEMP\\rusticle-shot\\out"
    target\\debug\\rusticle.exe --settings

then: python tools/shot_to_png.py <out>\\Simple.bmp docs/settings.png

The palette is the 256 most used exact colours, so the flat UI and the colour
swatches keep their exact values; only the game-scene preview (a gradient) is
dithered, which avoids banding without adding grain to the rest.
"""

import sys

from PIL import Image

# The preview scene on the Simple page, in pixels of the 1175 x 1200 screenshot.
PREVIEW_BOX = (21, 85, 396, 409)


def main() -> None:
    src, dst = sys.argv[1], sys.argv[2]
    image = Image.open(src).convert("RGB")
    counts = sorted(image.getcolors(1 << 24), reverse=True)
    top = [colour for _, colour in counts[:256]]
    palette = Image.new("P", (1, 1))
    palette.putpalette([v for c in top for v in c] + [0] * (768 - 3 * len(top)))

    flat = image.quantize(palette=palette, dither=Image.Dither.NONE)
    preview = image.crop(PREVIEW_BOX).quantize(
        palette=palette, dither=Image.Dither.FLOYDSTEINBERG
    )
    flat.paste(preview, PREVIEW_BOX[:2])
    flat.save(dst, optimize=True)


if __name__ == "__main__":
    main()
