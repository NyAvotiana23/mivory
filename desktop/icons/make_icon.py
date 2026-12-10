"""Mivory icon: an M drawn as audio level bars, with the REC dot in the middle.
Usage: python make_icon.py <icons_dir>"""
import sys
from PIL import Image, ImageDraw

INK = (36, 66, 94, 255)      # tile, deeper than --accent #2f5577 for contrast
IVORY = (241, 235, 221, 255)  # bars
REC = (229, 72, 77, 255)      # REC red, reserved for recording

S = 1024
SS = 4  # supersampling


def draw(dot, size, tile_radius=0.225, dot_scale=1.0):
    n = S * SS
    im = Image.new("RGBA", (n, n), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    k = SS
    d.rounded_rectangle([0, 0, n - 1, n - 1], radius=int(S * tile_radius * k), fill=INK)
    w, gap, base = 124, 34, 806
    x0 = (S - (5 * w + 4 * gap)) // 2
    tops = [218, 318, None, 318, 218]  # outer strokes tall, inner lower: M silhouette
    for i, top in enumerate(tops):
        x = x0 + i * (w + gap)
        if top is None:
            r = w / 2 * dot_scale
            cx, cy = x + w / 2, base - w / 2
            d.ellipse([(cx - r) * k, (cy - r) * k, (cx + r) * k, (cy + r) * k], fill=dot)
        else:
            d.rounded_rectangle([x * k, top * k, (x + w) * k, base * k], radius=w // 2 * k, fill=IVORY)
    return im.resize((size, size), Image.LANCZOS)


out = sys.argv[1]
draw(REC, 1024).save(f"{out}/app-icon.png")
# Tray: idle dot ivory (calm), recording dot red and larger (F-REC-03).
draw(IVORY, 32, tile_radius=0.2).save(f"{out}/tray.png")
draw(REC, 32, tile_radius=0.2, dot_scale=1.35).save(f"{out}/tray-rec.png")
draw(REC, 256).save(f"{out}/preview-256.png")
