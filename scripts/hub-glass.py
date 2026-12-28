#!/usr/bin/env python3
"""Bakes the hub's glass: the timer's page, blurred, under a dark veil.

The hub stands over the page it was opened from, and the page behind it is
seen through dark glass. Blurring the live screen every frame is what the
handheld cannot afford, so the glass is made here, once, and the app only lays
it down and fades it in.

The page is flat by design — one colour, the fruit's soft shadow and the fruit
itself — so the picture is composed from the same three assets the app draws,
at the mock's 1024×768, blurred, veiled, and kept at 512×384: a blurred picture
survives being blown up, and the program carries less of it.

    python3 scripts/hub-glass.py            # writes assets/hub_glass_*.png
"""

from pathlib import Path

from PIL import Image, ImageFilter

ROOT = Path(__file__).resolve().parent.parent
ASSETS = ROOT / "assets"

W, H = 1024, 768
# Where the timer's page lays its fruit and shadow, in the mock's pixels.
FACE = (220, 41, 583, 605)
SHADOW = (362.5, 643.5, 298, 63)
# The veil laid over the page: its colour, and how much of it.
VEIL = (0x1C, 0x0F, 0x08)
VEIL_ALPHA = 0.78
BLUR = 24
OUT = (W // 2, H // 2)

SKINS = {
    "day": ((0xFE, 0xF4, 0xDA), "tomato_face_day.png"),
    "night": ((0x00, 0x00, 0x00), "tomato_face_night.png"),
}


def compose(page_rgb, face_name):
    page = Image.new("RGBA", (W, H), page_rgb + (255,))
    shadow = Image.open(ASSETS / "tomato_shadow.png").convert("RGBA")
    shadow = shadow.resize((int(SHADOW[2]), int(SHADOW[3])), Image.LANCZOS)
    page.alpha_composite(shadow, (int(SHADOW[0]), int(SHADOW[1])))
    face = Image.open(ASSETS / face_name).convert("RGBA")
    face = face.resize((FACE[2], FACE[3]), Image.LANCZOS)
    page.alpha_composite(face, (FACE[0], FACE[1]))
    return page


def main():
    for name, (page_rgb, face_name) in SKINS.items():
        picture = compose(page_rgb, face_name).convert("RGB")
        picture = picture.filter(ImageFilter.GaussianBlur(BLUR))
        # The veil is in the picture, so the app lays it down as one quad.
        veil = Image.new("RGB", (W, H), VEIL)
        picture = Image.blend(picture, veil, VEIL_ALPHA)
        picture = picture.resize(OUT, Image.LANCZOS)
        path = ASSETS / f"hub_glass_{name}.png"
        picture.save(path, optimize=True)
        print(path.relative_to(ROOT), picture.size, path.stat().st_size)


if __name__ == "__main__":
    main()
