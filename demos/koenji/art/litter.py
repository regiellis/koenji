"""Draws what the hole's wind takes off the platform and out of the trees, besides the tickets: a
page of the evening paper left on a seat (front in the top half of the picture, back in the bottom
half), a shop receipt (likewise), and four zelkova leaves in a two-by-two sheet with their outlines
in alpha. Writes newsprint.png, receipt.png and leaf.png into demos/koenji/assets/."""

import math
import random
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter, ImageFont

FONTS = Path("C:/Windows/Fonts")
INK = (38, 36, 34)
NEWSPRINT = (214, 207, 188)


def font(name: str, size: int) -> ImageFont.FreeTypeFont:
    return ImageFont.truetype(str(FONTS / name), size)


def columns(pen: ImageDraw.ImageDraw, box: tuple[int, int, int, int], rand: random.Random) -> None:
    """Fills a box with vertical lines of type, read right to left, as a Japanese paper sets them."""
    left, top, right, bottom = box
    x = right - 14
    while x > left + 6:
        y = top
        while y < bottom - 6:
            run = rand.randint(40, 180)
            pen.rectangle((x - 5, y, x + 5, min(y + run, bottom)), fill=(92, 88, 80))
            y += run + rand.choice((6, 6, 6, 22))
        x -= 15
    pen.line((left, top - 6, right, top - 6), fill=INK, width=2)


def page(front: bool, rand: random.Random) -> Image.Image:
    w, h = 600, 800
    paper = Image.new("RGB", (w, h), NEWSPRINT)
    pen = ImageDraw.Draw(paper)
    if front:
        pen.text((300, 58), "中央日報", font=font("YuGothB.ttc", 84), fill=INK, anchor="mm")
        pen.rectangle((24, 112, w - 24, 116), fill=INK)
        pen.text((300, 136), "夕刊　文化・芸能　東京版", font=font("YuGothM.ttc", 24), fill=INK, anchor="mm")
        pen.rectangle((24, 154, w - 24, 160), fill=INK)
        # The lead photograph, in the coarse grey of newsprint.
        pen.rectangle((36, 186, 330, 390), fill=(118, 122, 120))
        pen.rectangle((36, 318, 330, 390), fill=(64, 66, 66))
        for i in range(40):
            n = rand.uniform(20, 110)
            pen.rectangle((40 + i * 7, 390 - n, 45 + i * 7, 390), fill=(52, 54, 53) if i % 2 else (96, 98, 96))
        for i, ch in enumerate("商店街に夏の足音"):
            pen.text((520, 210 + i * 56), ch, font=font("YuGothB.ttc", 50), fill=INK, anchor="mm")
        columns(pen, (360, 186, 470, 650), rand)
        columns(pen, (36, 420, 330, 760), rand)
        columns(pen, (360, 680, w - 30, 760), rand)
    else:
        pen.text((300, 46), "テレビ・ラジオ", font=font("YuGothB.ttc", 40), fill=INK, anchor="mm")
        pen.rectangle((24, 80, w - 24, 84), fill=INK)
        # The listings grid, a channel to a column.
        for c in range(7):
            x = 30 + c * 78
            pen.rectangle((x, 100, x + 70, 128), fill=(64, 62, 58))
            for row in range(30):
                y = 140 + row * 21
                if rand.random() > 0.15:
                    pen.rectangle((x + 4, y, x + rand.randint(30, 66), y + 9), fill=(104, 100, 92))
        pen.rectangle((30, 690, w - 30, 770), fill=(176, 64, 52))
        pen.text((300, 730), "年末大売出し", font=font("YuGothB.ttc", 46), fill=(240, 232, 214), anchor="mm")
    # Fibres and the grey of a page that has been read.
    grain = Image.effect_noise((w, h), 18).convert("RGB")
    return Image.blend(paper, grain, 0.08)


def receipt(front: bool) -> Image.Image:
    w, h = 240, 600
    paper = Image.new("RGB", (w, h), (238, 236, 230))
    if not front:
        return paper
    pen = ImageDraw.Draw(paper)
    small = font("YuGothM.ttc", 17)
    pen.text((120, 34), "サンマート 高円寺北口店", font=font("YuGothB.ttc", 20), fill=INK, anchor="mm")
    pen.text((120, 62), "2026年12月14日(月) 17:21", font=small, fill=INK, anchor="mm")
    lines = [("おにぎり 鮭", "¥160"), ("緑茶 525ml", "¥140"), ("からあげ 5個", "¥238"), ("のど飴", "¥198")]
    y = 104
    for item, price in lines:
        pen.text((20, y), item, font=small, fill=INK)
        pen.text((220, y), price, font=small, fill=INK, anchor="ra")
        y += 30
    pen.line((18, y + 6, 222, y + 6), fill=INK, width=1)
    pen.text((20, y + 18), "合計", font=font("YuGothB.ttc", 22), fill=INK)
    pen.text((220, y + 18), "¥736", font=font("YuGothB.ttc", 22), fill=INK, anchor="ra")
    pen.text((20, y + 56), "交通系IC 支払", font=small, fill=INK)
    # The barcode at the foot.
    rand = random.Random(7)
    x = 30
    while x < 210:
        width = rand.choice((1, 2, 3))
        pen.rectangle((x, 520, x + width, 568), fill=INK)
        x += width + rand.choice((2, 3))
    # Thermal print fades unevenly.
    fade = Image.new("L", (w, h), 0)
    ImageDraw.Draw(fade).rectangle((0, 0, w, h), fill=40)
    return Image.composite(Image.new("RGB", (w, h), (238, 236, 230)), paper, fade)


def leaf(colour: tuple[int, int, int], rand: random.Random) -> Image.Image:
    """A zelkova leaf: ovate, pointed, with saw teeth and straight side veins, stalk at the bottom."""
    size = 256
    scale = 4
    big = size * scale
    image = Image.new("RGBA", (big, big), (0, 0, 0, 0))
    pen = ImageDraw.Draw(image)
    length, width = big * 0.8, big * 0.36
    top, bottom = big * 0.08, big * 0.88
    edge = []
    teeth = 13
    for side in (1, -1):
        points = []
        for i in range(teeth * 4 + 1):
            t = i / (teeth * 4)
            y = bottom - t * length
            half = width * math.sin(math.pi * t ** 0.8) * (1 - 0.25 * t)
            tooth = (i % 4 == 2) * width * 0.05
            points.append((big / 2 + side * (half + tooth), y))
        edge.append(points if side == 1 else points[::-1])
    outline = edge[0] + edge[1]
    r, g, b = colour
    pen.polygon(outline, fill=(r, g, b, 255))
    vein = (min(r + 34, 255), min(g + 34, 255), min(b + 20, 255), 255)
    pen.line([(big / 2, bottom + big * 0.06), (big / 2, top + big * 0.02)], fill=vein, width=scale * 3)
    for i in range(1, teeth):
        t = i / teeth
        y = bottom - t * length
        half = width * math.sin(math.pi * t ** 0.8) * (1 - 0.25 * t)
        for side in (1, -1):
            pen.line([(big / 2, y), (big / 2 + side * half * 0.92, y - length * 0.07)], fill=vein, width=scale)
    # A little of each leaf's own wear: a paler patch, a darker one.
    shade = Image.new("RGBA", (big, big), (0, 0, 0, 0))
    spots = ImageDraw.Draw(shade)
    for _ in range(6):
        cx, cy = rand.uniform(0.3, 0.7) * big, rand.uniform(0.2, 0.8) * big
        radius = rand.uniform(0.05, 0.14) * big
        tone = rand.choice(((255, 240, 160, 40), (40, 30, 10, 50)))
        spots.ellipse((cx - radius, cy - radius, cx + radius, cy + radius), fill=tone)
    shade = shade.filter(ImageFilter.GaussianBlur(scale * 10))
    image = Image.alpha_composite(image, Image.composite(shade, Image.new("RGBA", (big, big)), image.split()[3]))
    return image.resize((size, size), Image.LANCZOS)


def main() -> None:
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parents[1] / "assets"
    rand = random.Random(275)
    sheet = Image.new("RGB", (600, 1600))
    sheet.paste(page(True, rand), (0, 0))
    sheet.paste(page(False, rand), (0, 800))
    sheet.save(out / "newsprint.png", optimize=True)
    slip = Image.new("RGB", (240, 1200))
    slip.paste(receipt(True), (0, 0))
    slip.paste(receipt(False), (0, 600))
    slip.save(out / "receipt.png", optimize=True)
    # Summer green, a darker one from the shade, and two turning, as the street trees are in December.
    colours = [(78, 112, 46), (56, 88, 40), (150, 128, 52), (164, 92, 40)]
    leaves = Image.new("RGBA", (512, 512), (0, 0, 0, 0))
    for i, colour in enumerate(colours):
        leaves.paste(leaf(colour, rand), ((i % 2) * 256, (i // 2) * 256))
    leaves.save(out / "leaf.png", optimize=True)
    print(f"wrote newsprint.png, receipt.png and leaf.png into {out}")


if __name__ == "__main__":
    main()
