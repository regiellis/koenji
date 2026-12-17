"""Draws the paper ticket that lifts off the platform while the hole is open: the front in the top
half of the picture, the magnetic back in the bottom half. Writes demos/koenji/assets/ticket.png."""

import math
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

W, H = 640, 320
FONTS = Path("C:/Windows/Fonts")


def font(name: str, size: int, index: int = 0) -> ImageFont.FreeTypeFont:
    return ImageFont.truetype(str(FONTS / name), size, index=index)


def front() -> Image.Image:
    paper = Image.new("RGB", (W, H), (226, 236, 228))
    pen = ImageDraw.Draw(paper)
    # The guilloche that makes a ticket hard to copy.
    for row in range(-2, 30):
        points = [(x, row * 12 + 5 * math.sin(x / 23 + row * 0.7)) for x in range(0, W + 8, 8)]
        pen.line(points, fill=(170, 205, 196), width=1)
    pen.rectangle((0, 0, W, 22), fill=(46, 139, 87))
    bold = font("YuGothB.ttc", 44)
    pen.text((28, 40), "乗車券", font=bold, fill=(30, 32, 38))
    pen.text((28, 112), "高円寺 → 新 宿", font=font("YuGothB.ttc", 58), fill=(30, 32, 38))
    pen.text((448, 44), "¥160", font=font("YuGothB.ttc", 40), fill=(30, 32, 38))
    small = font("YuGothM.ttc", 26)
    pen.text((28, 206), "発売当日限り有効　下車前途無効", font=small, fill=(40, 44, 48))
    pen.text((28, 254), "26.12.14　高円寺駅 2 発行　0427", font=small, fill=(40, 44, 48))
    # The gate's punch.
    pen.ellipse((520, 222, 584, 286), outline=(178, 54, 38), width=5)
    pen.text((538, 230), "済", font=font("YuGothB.ttc", 34), fill=(178, 54, 38))
    return paper


def back() -> Image.Image:
    card = Image.new("RGB", (W, H), (58, 50, 44))
    pen = ImageDraw.Draw(card)
    pen.rectangle((0, 120, W, 200), fill=(26, 22, 20))
    return card


def main() -> None:
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parents[1] / "assets/ticket.png"
    sheet = Image.new("RGB", (W, H * 2))
    sheet.paste(front(), (0, 0))
    sheet.paste(back(), (0, H))
    sheet.save(out, optimize=True)
    print(f"wrote {out}")


if __name__ == "__main__":
    main()
