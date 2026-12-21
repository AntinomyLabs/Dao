# Draws the app icon: the yin-yang mark (only the two fishes, no trigrams) on a dark rounded
# square, over a faint wall of dots like the website's. Also draws the macOS menu bar icons (black on clear, template
# images): the mark, and the mark with a dot beside it for while 道 is listening.
#
#   /usr/bin/python3 scripts/render-icon.py app/icons/source.png app/icons/tray-template.png app/icons/tray-recording-template.png
#   npx tauri icon app/icons/source.png -o app/icons
import math
import sys
from PIL import Image, ImageDraw

SS = 4  # drawn this many times larger, then scaled down, for smooth edges


def taiji(draw, cx, cy, r, light, dark, ring=None, ring_w=0):
    """The mark: a circle of two fishes, each with a dot of the other's colour."""
    box = lambda x, y, rr: (x - rr, y - rr, x + rr, y + rr)
    draw.ellipse(box(cx, cy, r), fill=dark)
    # the light fish: the right half, plus the lower small half-circle, minus the upper one
    draw.pieslice(box(cx, cy, r), -90, 90, fill=light)
    draw.ellipse(box(cx, cy + r / 2, r / 2), fill=light)
    draw.ellipse(box(cx, cy - r / 2, r / 2), fill=dark)
    dot = r * 0.13
    draw.ellipse(box(cx, cy + r / 2, dot), fill=dark)
    draw.ellipse(box(cx, cy - r / 2, dot), fill=light)
    if ring:
        draw.ellipse(box(cx, cy, r), outline=ring, width=ring_w)


def app_icon(path):
    size = 1024 * SS
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    # macOS icon grid: an 824 px body with a 100 px margin
    body, margin, radius = 824 * SS, 100 * SS, 186 * SS
    shade = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    sd = ImageDraw.Draw(shade)
    for y in range(margin, margin + body):
        t = (y - margin) / body
        c = tuple(int(a + (b - a) * t) for a, b in zip((28, 29, 32), (11, 12, 14)))
        sd.line((margin, y, margin + body, y), fill=c + (255,))
    mask = Image.new("L", (size, size), 0)
    ImageDraw.Draw(mask).rounded_rectangle((margin, margin, margin + body, margin + body), radius, fill=255)
    img.paste(shade, (0, 0), mask)

    # the dot wall, faint, fading toward the edges
    wall = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    wd = ImageDraw.Draw(wall)
    pitch = 26 * SS
    centre = size / 2
    for y in range(margin, margin + body, pitch):
        for x in range(margin, margin + body, pitch):
            fade = max(0.0, 1 - math.hypot(x - centre, y - centre) / (body * 0.62))
            if fade <= 0:
                continue
            rr = 2.2 * SS
            wd.ellipse((x - rr, y - rr, x + rr, y + rr), fill=(235, 236, 236, int(34 * fade)))
    img.alpha_composite(Image.composite(wall, Image.new("RGBA", (size, size), (0, 0, 0, 0)), mask))

    d = ImageDraw.Draw(img)
    # two greys rather than black and white: the dark fish stands out from the ground, and the pair
    # reads as balanced rather than stark
    taiji(d, size / 2, size / 2, 268 * SS, (236, 236, 237, 255), (58, 59, 64, 255))
    img.resize((1024, 1024), Image.LANCZOS).save(path)


def tray_icon(path, recording=False):
    # 22 pt menu bar icon at 2x; black on clear, so macOS can tint it for light and dark menus
    size = 44 * SS
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    clear, ink = (0, 0, 0, 0), (0, 0, 0, 255)
    taiji(d, size / 2, size / 2, 17 * SS, ink, clear, ring=ink, ring_w=int(2.2 * SS))
    if recording:
        # at the lower right, with a clear gap around it so it reads as a dot of its own
        x, y = 34 * SS, 34 * SS
        for r, fill in ((10 * SS, clear), (7 * SS, ink)):
            d.ellipse((x - r, y - r, x + r, y + r), fill=fill)
    img.resize((44, 44), Image.LANCZOS).save(path)


app_icon(sys.argv[1])
tray_icon(sys.argv[2])
tray_icon(sys.argv[3], recording=True)
