#!/usr/bin/env python3
"""Draw the Store cover for Heads-Up Poker (1920x1080, 16:9) with PIL only.

Original art, no external assets. Matches the icon's look: deep green
felt, an ace of spades and king of hearts fanned in the centre, and
casino chips. Run: python3 store/make_cover.py
"""
from PIL import Image, ImageDraw, ImageFont, ImageFilter

W, H = 1920, 1080
BOLD = "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf"
REG = "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"

DEEP = (8, 46, 22)
FELT = (30, 107, 52)       # matches gizlet.toml color #1E6B34
FELT_LIGHT = (42, 138, 66)
GOLD = (242, 193, 78)
WHITE = (250, 250, 247)
BLACK = (24, 24, 28)
RED = (200, 40, 48)


def font(path, size):
    return ImageFont.truetype(path, size)


def rounded(draw, box, r, **kw):
    draw.rounded_rectangle(box, radius=r, **kw)


# --- background: radial gradient + subtle diamond pattern + vignette ---
img = Image.new("RGB", (W, H), DEEP)
px = img.load()
cx, cy = W / 2, H / 2
maxd = (cx ** 2 + cy ** 2) ** 0.5
for y in range(H):
    for x in range(0, W, 4):
        d = ((x - cx) ** 2 + (y - cy) ** 2) ** 0.5 / maxd
        t = max(0.0, 1.0 - d)
        r = int(DEEP[0] + (FELT[0] - DEEP[0]) * t ** 1.5)
        g = int(DEEP[1] + (FELT[1] - DEEP[1]) * t ** 1.5)
        b = int(DEEP[2] + (FELT[2] - DEEP[2]) * t ** 1.5)
        for dx in range(4):
            if x + dx < W:
                px[x + dx, y] = (r, g, b)

pattern = Image.new("RGBA", (W, H), (0, 0, 0, 0))
pd = ImageDraw.Draw(pattern)
step = 96
for row, yy in enumerate(range(-step, H + step, step)):
    off = step // 2 if row % 2 else 0
    for xx in range(-step + off, W + step, step):
        pd.polygon([(xx, yy - 16), (xx + 16, yy), (xx, yy + 16), (xx - 16, yy)],
                   fill=(255, 255, 255, 10))
img = Image.alpha_composite(img.convert("RGBA"), pattern)

d = ImageDraw.Draw(img, "RGBA")
# felt table ellipse
d.ellipse([W / 2 - 700, 300, W / 2 + 700, 1120], fill=FELT + (255,))
d.ellipse([W / 2 - 700, 300, W / 2 + 700, 1120], outline=(0, 0, 0, 90), width=10)
d.ellipse([W / 2 - 660, 330, W / 2 + 660, 1090], outline=(255, 255, 255, 28), width=4)


def draw_card(rank, suit, color):
    cw, ch = 430, 610
    card = Image.new("RGBA", (cw + 40, ch + 40), (0, 0, 0, 0))
    cd = ImageDraw.Draw(card)
    cd.rounded_rectangle([24, 24, cw + 16, ch + 16], radius=36, fill=(0, 0, 0, 110))
    cd.rounded_rectangle([20, 20, cw + 20, ch + 20], radius=36, fill=WHITE + (255,),
                         outline=(190, 190, 190, 255), width=3)
    cd.text((58, 44), rank, font=font(BOLD, 120), fill=color + (255,))
    cd.text((62, 168), suit, font=font(BOLD, 96), fill=color + (255,))
    cd.text(((cw + 40) / 2, (ch + 40) / 2 + 60), suit, font=font(BOLD, 300),
            fill=color + (255,), anchor="mm")
    return card


def paste_rot(base, layer, center, angle):
    rot = layer.rotate(angle, expand=True, resample=Image.BICUBIC)
    base.alpha_composite(rot, (int(center[0] - rot.width / 2),
                               int(center[1] - rot.height / 2)))


ace = draw_card("A", "\u2660", BLACK)
king = draw_card("K", "\u2665", RED)
paste_rot(img, ace, (W / 2 - 185, 690), -9)
paste_rot(img, king, (W / 2 + 185, 690), 8)


def chip_stack(x, base_y, color, n=4):
    for i in range(n):
        y = base_y - i * 26
        d.ellipse([x - 105, y - 34, x + 105, y + 34], fill=color + (255,),
                  outline=(255, 255, 255, 255), width=5)
        for k in range(6):
            import math
            a = k * math.pi / 3 + 0.3
            sx, sy = x + 88 * math.cos(a), y + 24 * math.sin(a)
            d.ellipse([sx - 13, sy - 9, sx + 13, sy + 9], fill=(255, 255, 255, 255))


chip_stack(300, 950, (30, 90, 200))
chip_stack(1630, 950, (20, 20, 24))
# one big red chip leaning at front centre-right, like the icon
d.ellipse([1180, 830, 1420, 1070], fill=RED + (255,), outline=(255, 255, 255, 255), width=10)
d.ellipse([1240, 890, 1360, 1010], outline=(255, 255, 255, 255), width=8)

# --- title ---
title = "HEADS-UP POKER"
tf = font(BOLD, 128)
tw = d.textlength(title, font=tf)
d.text((W / 2 - tw / 2 + 5, 76), title, font=tf, fill=(0, 0, 0, 130))
d.text((W / 2 - tw / 2, 71), title, font=tf, fill=(255, 255, 255, 255))
sub = "T E X A S   H O L D ' E M   \u00b7   1   V S   1   A I"
sf = font(BOLD, 54)
sw = d.textlength(sub, font=sf)
d.text((W / 2 - sw / 2, 232), sub, font=sf, fill=GOLD + (255,))

img = img.convert("RGB")
img.save("store/cover.png")
print("wrote store/cover.png", img.size)
