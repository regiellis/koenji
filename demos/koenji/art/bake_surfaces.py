"""Bakes two surfaces into demos/koenji/assets/scans/. `just bake-koenji` runs it.

platform/  one 5.94 by 23.76 m stretch of concrete pavers, worn, stained and still damp from rain.
           Image rows run along the platform (+Z) and columns across it (+X).
grime/     what the years leave on paint, as a tint to multiply it by. It repeats both ways, and
           rows run down a wall.
"""

import subprocess
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parents[3]
SCANS = Path(__file__).resolve().parents[1] / "assets/scans"
WORK = ROOT / "target/koenji-floor"
TEXCONV = ROOT / "target/tools/texconv.exe"
Image.MAX_IMAGE_PIXELS = None

WIDE, LONG = 4096, 16384
METRES = 5.94, 23.76
TEXEL = METRES[0] / WIDE
PAVERS = 20, 40
rng = np.random.default_rng(1726)


def step(low, high, x):
    t = np.clip((x - low) / (high - low), 0, 1)
    return t * t * (3 - 2 * t)


def mix(a, b, t):
    return a + (b - a) * t


def noise(across, along):
    """Smooth noise from 0 to 1 that repeats along the platform, with this many cells each way."""
    cells = rng.random((along, across), np.float32)
    ring = np.pad(cells, 4, mode="wrap")
    box = (4, 4, across + 4, along + 4)
    return np.asarray(Image.fromarray(ring).resize((WIDE, LONG), Image.Resampling.BICUBIC, box=box))


def clouds(across, octaves=4):
    total, weight = np.zeros((LONG, WIDE), np.float32), 0
    for octave in range(octaves):
        share = 0.55**octave
        total += share * noise(across << octave, across * 4 << octave)
        weight += share
    total /= weight
    return np.clip((total - total.mean()) / (total.std() * 5) + 0.5, 0, 1)


def scan(kind):
    """The concrete scan over 2.97 m, laid twice across and eight times along."""
    image = Image.open(SCANS / "concrete_floor" / f"{kind}.jpg").convert("RGB")
    tile = np.asarray(image.resize((WIDE // 2, WIDE // 2), Image.Resampling.LANCZOS))
    return np.tile(tile, (LONG // (WIDE // 2), 2, 1)).astype(np.float32) / 255


def drawn(paint, blur):
    """What `paint` draws in white on black, at full size."""
    page = Image.new("L", (WIDE, LONG))
    paint(ImageDraw.Draw(page))
    return np.asarray(page.filter(ImageFilter.GaussianBlur(blur)), np.float32) / 255


def to_linear(c):
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4).astype(np.float32)


def to_srgb(c):
    c = np.clip(c, 0, 1)
    return np.where(c <= 0.0031308, c * 12.92, 1.055 * c ** (1 / 2.4) - 0.055).astype(np.float32)


# ---------- pavers ----------
x = (np.arange(WIDE, dtype=np.float32) + 0.5)[None, :] * TEXEL
z = (np.arange(LONG, dtype=np.float32) + 0.5)[:, None] * TEXEL
wide, long = METRES[0] / PAVERS[0], METRES[1] / PAVERS[1]
column, row = (x // wide).astype(int), (z // long).astype(int)

# Distance to the nearest joint, with edges that forty years of luggage have chipped.
chips = clouds(96, 3)
to_joint = np.minimum(np.minimum(x % wide, wide - x % wide), np.minimum(z % long, long - z % long))
to_joint = to_joint - 0.0045 * step(0.62, 0.95, chips)
joint = 1 - step(0.0012, 0.0032, to_joint)
shoulder = 1 - step(0.002, 0.009, to_joint)


def each(low, high):
    """One random figure for every paver."""
    return rng.uniform(low, high, (PAVERS[1], PAVERS[0])).astype(np.float32)[row, column]


tone = each(0.86, 1.1)
renewed = (each(0, 1) < 0.035).astype(np.float32)
# No paver lies quite flat: half a millimetre is enough to break up a reflection.
tilt = each(-1, 1) * 0.0006 * ((x % wide) / wide - 0.5) + each(-1, 1) * 0.0008 * ((z % long) / long - 0.5)
sunk = each(-0.0005, 0.0005)

# ---------- marks ----------
pixel = 1 / TEXEL


def gum(draw):
    for _ in range(620):
        cx, cy, r = rng.uniform(0, WIDE), rng.uniform(0, LONG), rng.uniform(0.007, 0.017) * pixel
        spin = rng.uniform(0, 6.28)
        edge = [(cx + np.cos(a) * r * s, cy + np.sin(a) * r * s * 0.85)
                for a, s in zip(np.linspace(spin, spin + 6.28, 14)[:-1], rng.uniform(0.78, 1.15, 13))]
        draw.polygon(edge, fill=int(rng.uniform(110, 255)))


def scuffs(draw):
    for _ in range(1500):
        cx, cy, r = rng.uniform(0, WIDE), rng.uniform(0, LONG), rng.uniform(0.1, 0.9) * pixel
        start = rng.uniform(0, 360)
        draw.arc((cx - r, cy - r, cx + r, cy + r), start, start + rng.uniform(3, 22),
                 fill=int(rng.uniform(40, 170)), width=int(rng.uniform(1, 5)))


def cracks(draw):
    for _ in range(26):
        at, way = np.array([rng.uniform(0, WIDE), rng.uniform(0, LONG)]), rng.uniform(0, 6.28)
        for _ in range(int(rng.uniform(14, 50))):
            way += rng.normal(0, 0.35)
            to = at + np.array([np.cos(way), np.sin(way)]) * rng.uniform(6, 20)
            draw.line((*at, *to), fill=255, width=2)
            at = to


gum, scuffs, cracks = drawn(gum, 1.2), drawn(scuffs, 1.0), drawn(cracks, 0.7)
stains, grime = clouds(5), clouds(22)
# People keep to a lane on either side of the columns.
off_centre = np.abs(x - METRES[0] / 2)
lane = np.exp(-(((off_centre - 1.75) / 0.6) ** 2)) * (0.7 + 0.6 * (clouds(3) - 0.5))

# ---------- shape, in metres ----------
arm = scan("arm")
rough_scan = arm[..., 1] - arm[..., 1].mean()
pits = clouds(512, 2)
height = tilt + sunk
height -= 0.0022 * joint + 0.0007 * shoulder + 0.0012 * cracks
height += 0.0006 * gum + 0.00018 * (pits - 0.5) * (1 - 0.5 * lane)

# ---------- water ----------
# It lies where the floor sags, deepest along the joints, and more of it towards the open side.
sag = clouds(4, 5) + 0.10 * step(1.6, 2.9, off_centre) - 0.05 * lane
level = np.quantile(sag, [0.80, 0.925, 0.955])
damp = step(level[0], level[1], sag + 0.02 * (pits - 0.5) + 0.03 * joint)
pool = step(level[1], level[2], sag - 48.0 * (sunk + tilt) + 0.02 * joint - 0.015 * (pits - 0.5))

# ---------- colour ----------
colour = to_linear(scan("Diffuse"))
grey = colour.mean(-1, keepdims=True)
# The scan is a brown workshop floor. Pavers are cement.
colour = mix(grey, colour, 0.35) * np.array([1.02, 1.0, 0.965], np.float32) * 1.12
shade = tone * mix(0.80, 1.12, stains) * mix(0.86, 1.06, grime) * (1 + 0.10 * lane)
shade *= 1 - 0.24 * step(0.5, 0.95, 1 - grime) * (1 - lane)
shade = mix(shade, 1.32, renewed * 0.8)
shade *= (1 - 0.66 * joint) * (1 - 0.18 * shoulder) * (1 - 0.35 * scuffs) * (1 - 0.6 * cracks)
shade = mix(shade, 0.42, gum * 0.8)
# Wet concrete is darker, as light that enters the water film is trapped under it.
shade *= mix(1.0, 0.50, damp)
colour = colour * shade[..., None]

rough = 0.74 + 0.5 * rough_scan - 0.13 * lane + 0.12 * joint + 0.08 * scuffs - 0.15 * gum
rough = mix(np.clip(rough, 0.35, 0.95), 0.30 + 0.12 * pits, damp)
rough = mix(rough, 0.045, pool)

# ---------- normals ----------
fine = scan("nor_gl")[..., :2] * 2 - 1
east = (np.roll(height, -1, 1) - np.roll(height, 1, 1)) / (2 * TEXEL)
south = (np.roll(height, -1, 0) - np.roll(height, 1, 0)) / (2 * TEXEL)
keep = (0.75 * (1 - pool) * (1 - 0.6 * damp))[..., None]
# Green points up the image, against the rows.
slope = np.stack([-east, south], -1) * (1 - pool)[..., None] + fine * keep
up = 1 / np.sqrt(1 + (slope**2).sum(-1, keepdims=True))
normal = np.concatenate([slope * up, up], -1) * 0.5 + 0.5

occlusion = 1 - 0.6 * joint * (1 - pool)
arm = np.stack([occlusion, rough, np.zeros_like(rough)], -1)


# ---------- grime ----------
SIDE = 2048


def wrapped(across, down):
    """Smooth noise that repeats both ways."""
    ring = np.pad(rng.random((down, across), np.float32), 4, mode="wrap")
    box = (4, 4, across + 4, down + 4)
    return np.asarray(Image.fromarray(ring).resize((SIDE, SIDE), Image.Resampling.BICUBIC, box=box))


def flecks(count, least, most, long=1.0):
    """Small marks, drawn again across every border."""
    page = Image.new("L", (SIDE, SIDE))
    draw = ImageDraw.Draw(page)
    for _ in range(count):
        cx, cy = rng.uniform(0, SIDE, 2)
        w = least + (most - least) * rng.random() ** 4
        h, tone = w * rng.uniform(0.6, long), int(rng.uniform(90, 255))
        for dx in (-SIDE, 0, SIDE):
            for dy in (-SIDE, 0, SIDE):
                draw.ellipse((cx + dx - w, cy + dy - h, cx + dx + w, cy + dy + h), fill=tone)
    return np.asarray(page.filter(ImageFilter.GaussianBlur(0.8)), np.float32) / 255


dust = sum(wrapped(4 << k, 4 << k) * 0.55**k for k in range(5)) / sum(0.55**k for k in range(5))
runs = wrapped(260, 6) * wrapped(60, 4)
hairline = step(0.90, 0.99, wrapped(700, 9)) * step(0.5, 0.8, wrapped(9, 9))
chip = flecks(170, 0.8, 7) * step(0.45, 0.65, wrapped(7, 7))
specks = flecks(2600, 0.5, 1.8)
tint = np.ones((SIDE, SIDE, 3), np.float32)
brown = np.array([0.62, 0.52, 0.40], np.float32)
for amount, towards in [
    (0.26 * step(0.40, 0.75, dust), brown),
    (0.24 * step(0.30, 0.75, runs), brown * 0.8),
    (0.30 * specks, brown * 0.5),
    (0.35 * hairline, brown * 0.6),
    (0.75 * chip, np.array([0.30, 0.19, 0.12], np.float32)),
]:
    tint = mix(tint, tint * towards, amount[..., None])

# ---------- out ----------
WORK.mkdir(parents=True, exist_ok=True)
for folder, name, pixels, form, flags in [
    ("platform", "colour", to_srgb(colour), "BC7_UNORM_SRGB", ["-srgb"]),
    ("platform", "normal", normal, "BC7_UNORM", []),
    ("platform", "arm", arm, "BC7_UNORM", []),
    ("grime", "tint", to_srgb(tint), "BC7_UNORM_SRGB", ["-srgb"]),
]:
    out = SCANS / folder
    out.mkdir(parents=True, exist_ok=True)
    raw = WORK / f"{name}.png"
    page = Image.fromarray((np.clip(pixels, 0, 1) * 255 + 0.5).astype(np.uint8))
    page.save(raw, compress_level=1)
    # To look at.
    page.resize((1024, 1024 * page.height // page.width)).crop((0, 0, 1024, 1024)).save(WORK / f"{name}-small.jpg")
    command = [TEXCONV, "-nologo", "-y", "-f", form, "-m", "0", "-dx10", "-if", "FANT", *flags, "-o", out, raw]
    subprocess.run([str(part) for part in command], check=True, stdout=subprocess.DEVNULL)
    raw.unlink()
    print(f"{name}: {(out / f'{name}.dds').stat().st_size / 1e6:.0f} MB", flush=True)
