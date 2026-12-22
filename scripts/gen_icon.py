"""The Umbra Reimagined app icon: a total eclipse, its corona and one bead of light, on a dark glass tile.

Drawn from maths, no source picture. Each size is drawn for itself: the ring gets thicker and the fine rays go as the
icon shrinks, so it still reads at 16 px in the notification area.

Writes crates/lucent-app/resources/umbra-reimagined.ico and docs/icon.png.

Run: python scripts/gen_icon.py   (needs numpy and Pillow)
"""

import os

import numpy as np
from PIL import Image

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SIZES = [256, 128, 64, 48, 40, 32, 24, 20, 16]

TILE_TOP, TILE_BOTTOM = np.array([34, 28, 52]), np.array([9, 8, 15])
MOON = np.array([5, 4, 9])
CORONA, GLOW = np.array([236, 226, 255]), np.array([126, 84, 235])
BEAD_ANGLE = -0.72  # up and to the right, radians


def mix(a: np.ndarray, b: np.ndarray, t: np.ndarray) -> np.ndarray:
    return a + (b - a) * np.clip(t, 0, 1)[..., None]


def draw(size: int) -> Image.Image:
    """One frame, supersampled then reduced premultiplied (the edges do not darken)."""
    n = max(size * 8, 1024) if size <= 128 else size * 4
    small = float(np.clip((48 - size) / 32, 0, 1))  # 0 from 48 px up, 1 at 16 px
    px = 2 / n
    y, x = (np.mgrid[0:n, 0:n] + 0.5) * px - 1

    # The tile: a squircle, margin for its own soft edge.
    half = 0.94 + 0.05 * small
    edge = (np.abs(x / half) ** 5 + np.abs(y / half) ** 5) ** (1 / 5)
    alpha = np.clip((1 - edge) * half / px, 0, 1)
    rgb = mix(np.broadcast_to(TILE_TOP, (n, n, 3)).astype(float), TILE_BOTTOM, (y + 1) / 2)

    r, a = np.hypot(x, y), np.arctan2(y, x)
    moon = 0.50 + 0.04 * small
    out = np.maximum(r - moon, 0)
    # Brighter on the bead's side, like the last moment before totality.
    side = 0.5 + 0.5 * np.cos(a - BEAD_ANGLE)
    rays = 1 + (1 - small) * (0.20 * np.sin(a * 7 + 1.3) + 0.13 * np.sin(a * 13 + 4.1) + 0.09 * np.sin(a * 23 + 0.4))
    haze = np.exp(-out / (0.17 * rays)) * (0.42 + 0.58 * side)
    rgb = mix(rgb, GLOW, haze * (0.85 - 0.25 * small))
    ring = np.exp(-(out / (0.030 + 0.060 * small)) ** 1.35) * (0.50 + 0.50 * side + 0.25 * small)
    rgb = mix(rgb, CORONA, ring)

    # The moon, with a trace of light on its rim so that it is a body and not a hole.
    rim = np.exp(-np.maximum(moon - r, 0) / 0.05) * 0.10 * side
    body = mix(np.broadcast_to(MOON, (n, n, 3)).astype(float), GLOW, rim)
    rgb = mix(rgb, body, (moon - r) / px + 0.5)

    # The bead: a hot core on the edge of the moon and its bloom.
    bx, by = (moon + 0.012) * np.cos(BEAD_ANGLE), (moon + 0.012) * np.sin(BEAD_ANGLE)
    d = np.hypot(x - bx, y - by)
    rgb = mix(rgb, CORONA, 0.75 * np.exp(-(d / (0.17 + 0.04 * small)) ** 1.2))
    rgb = mix(rgb, np.array([255.0, 255.0, 255.0]), np.exp(-(d / (0.075 + 0.055 * small)) ** 2.4))

    # A 1 px lit rim, brighter at the top, so the tile shows on a dark taskbar.
    line = np.exp(-(((1 - edge) * half) / (0.016 + 0.03 * small)) ** 2) * (0.10 + 0.22 * (1 - (y + 1) / 2))
    rgb = mix(rgb, np.array([255.0, 255.0, 255.0]), line)

    img = Image.fromarray(np.dstack([np.clip(rgb, 0, 255), alpha * 255]).round().astype(np.uint8), "RGBA")
    return img.convert("RGBa").resize((size, size), Image.LANCZOS).convert("RGBA")


def main() -> None:
    frames = [draw(s) for s in SIZES]
    ico = os.path.join(ROOT, "crates", "lucent-app", "resources", "umbra-reimagined.ico")
    frames[0].save(ico, sizes=[(s, s) for s in SIZES], append_images=frames[1:])
    frames[0].save(os.path.join(ROOT, "docs", "icon.png"), optimize=True)
    print(ico, os.path.getsize(ico), "bytes")


if __name__ == "__main__":
    main()
