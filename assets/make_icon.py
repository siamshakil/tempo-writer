"""Draws icon.png and icon.ico. Needs Pillow. Run from any folder."""
from pathlib import Path

from PIL import Image, ImageDraw

S = 1024  # drawn large, then scaled down
NAVY, WHITE, ORANGE = (28, 52, 84), (255, 255, 255), (240, 128, 60)


def draw(small: bool) -> Image.Image:
    """The small version has fewer, thicker details so it stays clear at 16-32 px."""
    sky = Image.new("RGBA", (1, S))
    top, bottom = (58, 134, 196), (150, 205, 232)
    for y in range(S):
        t = y / S
        sky.putpixel((0, y), tuple(round(a + (b - a) * t) for a, b in zip(top, bottom)) + (255,))
    mask = Image.new("L", (S, S), 0)
    ImageDraw.Draw(mask).rounded_rectangle((20, 20, S - 20, S - 20), 200, fill=255)
    img = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    img.paste(sky.resize((S, S)), mask=mask)

    d = ImageDraw.Draw(img)
    d.rounded_rectangle((190, 130, 740, 880), 60, fill=WHITE)
    rows = [(290, 640), (450, 640)] if small else [(260, 640), (370, 640), (480, 560), (590, 420)]
    h = 76 if small else 44
    for y, right in rows:
        d.rounded_rectangle((280, y, right, y + h), h // 2, fill=NAVY)

    cx, cy, r = 690, 700, 250 if small else 230
    ring = 70 if small else 46
    d.ellipse((cx - r - 30, cy - r - 30, cx + r + 30, cy + r + 30), fill=NAVY)
    d.ellipse((cx - r, cy - r, cx + r, cy + r), fill=ORANGE)
    d.ellipse((cx - r + ring, cy - r + ring, cx + r - ring, cy + r - ring), fill=WHITE)
    w = 64 if small else 40
    d.line((cx, cy, cx, cy - 130), fill=NAVY, width=w)
    d.line((cx, cy, cx + 95, cy), fill=NAVY, width=w)
    d.ellipse((cx - w // 2, cy - w // 2, cx + w // 2, cy + w // 2), fill=NAVY)
    return img


here = Path(__file__).parent
sizes = [256, 128, 64, 48, 32, 24, 16]
images = [draw(s <= 32).resize((s, s), Image.Resampling.LANCZOS) for s in sizes]
images[0].save(here / "icon.png")
images[0].save(here / "icon.ico", sizes=[(s, s) for s in sizes], append_images=images[1:])
