#!/usr/bin/env python3
"""Draws the Ween OS wallpapers: ribbons of glass in the colours of each theme.

wallpapers.py OUT_DIR THUMB_DIR [name ...]      colours come from apps/ween/src/look.rs
"""
import os, re, sys, zlib
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import numpy as np
from PIL import Image

H = int(os.environ.get("HEIGHT", 2160))
W = H * 16 // 9
HERE = Path(__file__).resolve().parent
LOOKS = re.findall(
    r'\("(\w+)", "\w+", 0x(\w{6}), 0x(\w{6}), 0x(\w{6}), (true|false)',
    (HERE.parent / "apps/ween/src/look.rs").read_text())


def rgb(text):
    return np.array([int(text[i:i + 2], 16) / 255 for i in (0, 2, 4)], np.float32)


def smooth(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def draw(look):
    name, accent, second, tint, dark = look
    dark = dark == "true"
    r = np.random.default_rng(zlib.crc32(name.encode()))
    ground, second, accent = rgb(tint), rgb(second), rgb(accent)
    white = np.ones(3, np.float32)
    y, x = np.mgrid[0:H, 0:W].astype(np.float32)
    x, y = (x - W / 2) / H * 2, (y - H / 2) / H * 2
    turn = r.uniform(-0.55, -0.2) * r.choice([-1, 1])
    x, y = x * np.cos(turn) - y * np.sin(turn), x * np.sin(turn) + y * np.cos(turn)

    sky = smooth(-1.4, 1.5, y)[..., None]
    if dark:
        image = ground * 0.38 * (1 - sky) + (ground * 0.6 + second * 0.22) * sky
    else:
        image = (ground * 0.45 + white * 0.55) * (1 - sky) + (ground * 0.65 + second * 0.35) * sky
    # a glow where the ribbons come from
    glow = np.exp(-((x - r.uniform(-0.8, 0.8)) ** 2 * 0.5 + (y - 0.2) ** 2 * 1.6))[..., None]
    image += (accent * 0.24 if dark else white * 0.22) * glow

    # ribbons of glass lie over each other, the front ones are nearer and brighter
    count = 7
    swing = r.uniform(0, 6.28, 4)
    for i in range(count):
        near = i / (count - 1)
        line = -0.62 + 1.25 * near
        for wave, (long, high) in enumerate(((0.75, 0.30), (1.55, 0.13), (2.9, 0.035))):
            line = line + high * np.sin(long * x + swing[wave] + i * (0.42 + 0.23 * wave))
        slope = np.gradient(line, 2 / H, axis=1)
        depth = (y - line) / np.sqrt(1 + slope ** 2)  # distance from the edge, not height
        body = second * (1 - near) + accent * near
        hue = smooth(-1.6, 1.6, x + 0.8 * np.sin(i * 1.7 + swing[3]))[..., None]
        body = body * (1 - 0.45 * hue) + (accent if i % 2 else second) * 0.45 * hue
        if not dark:
            body = body * 0.72 + white * 0.28
        wide = 0.34 + 0.16 * np.sin(1.1 * x + i)
        inside = smooth(0, 0.0035, depth)
        # thick at the edge, clear further in
        veil = inside * (0.62 * np.exp(-np.clip(depth, 0, None) / wide) + 0.10)
        below = np.exp(-np.clip(-depth, 0, None) * 9) * (1 - inside)
        image *= (1 - below * (0.34 if dark else 0.13))[..., None]
        image = image * (1 - veil[..., None]) + body * veil[..., None]
        light = 0.35 + 0.65 * smooth(-0.5, 0.5, np.sin(1.3 * x + 1.9 * i + swing[1]))
        rim = np.exp(-((depth - 0.004) / 0.0032) ** 2) * 0.55 + inside * np.exp(-np.clip(depth, 0, None) / 0.03) * 0.20
        image += (rim * light)[..., None] * (body * 0.35 + white * 0.65) * (0.9 if dark else 0.75)
        # the inner reflection a thick edge of glass shows
        image += (np.exp(-((depth - 0.042) / 0.010) ** 2) * light * (0.07 if dark else 0.10))[..., None]
    image *= (1 - 0.14 * smooth(0.9, 2.1, np.hypot(x, y * 1.2)))[..., None]
    image += np.random.default_rng(1).normal(0, 0.0035, (H, W, 1)).astype(np.float32)  # no banding
    picture = Image.fromarray((np.clip(image, 0, 1) * 255 + 0.5).astype(np.uint8))
    out, thumbs = Path(sys.argv[1]), Path(sys.argv[2])
    picture.save(out / f"{name}.jpg", quality=90, subsampling=0, optimize=True)
    picture.resize((464, 261), Image.LANCZOS).save(thumbs / f"{name}.jpg", quality=86)
    return name


if __name__ == "__main__":
    for folder in sys.argv[1:3]:
        Path(folder).mkdir(parents=True, exist_ok=True)
    wanted = [look for look in LOOKS if len(sys.argv) < 4 or look[0] in sys.argv[3:]]
    assert wanted, "no such theme"
    with ProcessPoolExecutor(4) as pool:
        for name in pool.map(draw, wanted):
            print(name)
