# Draws 道 as a dot matrix on the website's background, for the app icon.
import sys
from PIL import Image, ImageDraw, ImageFont

out = sys.argv[1]
size = 1024
cells = 30                      # dots across
bg, fg = (8, 9, 10), (235, 236, 236)

# Render the glyph small, then read it back cell by cell.
mask = Image.new("L", (cells, cells), 0)
font = ImageFont.truetype("/System/Library/Fonts/STHeiti Medium.ttc", 27)
d = ImageDraw.Draw(mask)
box = d.textbbox((0, 0), "道", font=font)
w, h = box[2] - box[0], box[3] - box[1]
d.text(((cells - w) / 2 - box[0], (cells - h) / 2 - box[1]), "道", font=font, fill=255)

img = Image.new("RGB", (size, size), bg)
draw = ImageDraw.Draw(img)
pad = 150
step = (size - 2 * pad) / cells
for y in range(cells):
    for x in range(cells):
        v = mask.getpixel((x, y)) / 255
        cx, cy = pad + (x + 0.5) * step, pad + (y + 0.5) * step
        # Faint dots everywhere, like the dot wall; bright where the glyph is.
        r = step * (0.12 + 0.30 * v)
        c = tuple(int(bg[i] + (fg[i] - bg[i]) * (0.16 + 0.84 * v)) for i in range(3))
        draw.ellipse((cx - r, cy - r, cx + r, cy + r), fill=c)
img.save(out)
