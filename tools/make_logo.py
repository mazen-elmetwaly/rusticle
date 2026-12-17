"""Draws the Rusticle logo and writes the app icon assets.

Dev-only tool (needs Pillow): `python tools/make_logo.py`
Writes crates/app/assets/logo.png (256 px) and rusticle.ico (16-256 px).
The outputs are committed; the build never runs this.
"""

from pathlib import Path

from PIL import Image, ImageDraw

S = 1024  # drawn large, then downsampled for smooth edges
OUT = Path(__file__).resolve().parent.parent / "crates" / "app" / "assets"

BG_TOP = (36, 40, 52)
BG_BOTTOM = (16, 18, 24)
GREEN = (43, 255, 106)
EDGE = (0, 0, 0)


def gradient_square() -> Image.Image:
    bg = Image.new("RGBA", (S, S))
    px = bg.load()
    for y in range(S):
        t = y / (S - 1)
        c = tuple(round(a + (b - a) * t) for a, b in zip(BG_TOP, BG_BOTTOM))
        for x in range(S):
            px[x, y] = (*c, 255)
    mask = Image.new("L", (S, S), 0)
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, S - 1, S - 1), radius=S * 0.22, fill=255)
    bg.putalpha(mask)
    return bg


def crosshair(draw: ImageDraw.ImageDraw, color, grow: float) -> None:
    """Ring, four ticks pointing in, centre dot. `grow` widens every stroke
    (used to draw the dark edge under the green)."""
    c = S / 2
    r = S * 0.27
    w = S * 0.055 + grow * 2
    draw.ellipse((c - r - w / 2, c - r - w / 2, c + r + w / 2, c + r + w / 2), outline=color, width=round(w))
    tick_w = S * 0.06 + grow * 2
    outer = S * 0.42 + grow
    inner = S * 0.14 - grow
    for dx, dy in ((0, -1), (0, 1), (-1, 0), (1, 0)):
        if dx == 0:
            box = (c - tick_w / 2, c + dy * inner, c + tick_w / 2, c + dy * outer)
        else:
            box = (c + dx * inner, c - tick_w / 2, c + dx * outer, c + tick_w / 2)
        x0, y0, x1, y1 = box
        draw.rounded_rectangle(
            (min(x0, x1), min(y0, y1), max(x0, x1), max(y0, y1)), radius=tick_w / 2, fill=color
        )
    d = S * 0.05 + grow
    draw.ellipse((c - d, c - d, c + d, c + d), fill=color)


def logo() -> Image.Image:
    img = gradient_square()
    fg = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    draw = ImageDraw.Draw(fg)
    crosshair(draw, EDGE, grow=S * 0.014)
    crosshair(draw, GREEN, grow=0)
    return Image.alpha_composite(img, fg)


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    big = logo()
    big.resize((256, 256), Image.LANCZOS).save(OUT / "logo.png", optimize=True)
    sizes = [16, 24, 32, 48, 64, 128, 256]
    big.resize((256, 256), Image.LANCZOS).save(OUT / "rusticle.ico", sizes=[(s, s) for s in sizes])
    print("wrote", OUT / "logo.png", OUT / "rusticle.ico")


if __name__ == "__main__":
    main()
