"""The README's pictures: docs/player.jpg and docs/themes.jpg.

The wallpaper and the album cover are drawn here from maths. The dock and the player are the real ones: an ignored test
(crates/lucent-app/src/readme_pictures.rs) draws them with the app's own renderer over that wallpaper, off screen. Then
the titles go on top, in the app's own font.

Run: python scripts/gen_readme_pictures.py [work folder]   (needs numpy, Pillow, cargo and a GPU)
"""

import os
import subprocess
import sys
import tempfile

import numpy as np
from PIL import Image, ImageDraw, ImageFont

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
FONT = os.path.join(ROOT, "crates", "lucent-render", "fonts", "InterVariable.ttf")
W, H = 1600, 900


def colour(stops: list, t: np.ndarray) -> np.ndarray:
    """A gradient through `stops`, evenly spaced over t = 0..1."""
    at = np.linspace(0, 1, len(stops))
    return np.dstack([np.interp(t, at, [s[c] for s in stops]) for c in range(3)])


def save(rgb: np.ndarray, size: tuple, path: str) -> None:
    # A little noise, or the dark gradients show steps.
    rgb = rgb + np.random.default_rng(7).normal(0, 1.1, rgb.shape[:2])[..., None]
    Image.fromarray(np.clip(rgb, 0, 255).round().astype(np.uint8), "RGB").resize(size, Image.LANCZOS).save(path)


def wallpaper(path: str) -> None:
    """Folds of violet light in the dark, like silk lit from one side."""
    n = 2
    y, x = np.mgrid[0:H * n, 0:W * n] / (H * n)
    rgb = colour([(11, 8, 22), (20, 11, 40), (9, 7, 18)], np.clip(y + 0.12 * np.sin(x * 2.2), 0, 1))
    folds = [
        (0.22, 0.17, 2.1, 0.4, 0.34, (96, 52, 200), 0.62),
        (0.46, 0.20, 1.7, 1.9, 0.30, (150, 62, 214), 0.60),
        (0.70, 0.16, 2.4, 3.3, 0.36, (74, 58, 226), 0.72),
        (0.95, 0.14, 1.9, 5.0, 0.30, (188, 84, 206), 0.56),
    ]
    for base, amp, freq, phase, depth, tint, strength in folds:
        crest = base + amp * np.sin(x * freq + phase) + 0.045 * np.sin(x * freq * 2.3 + phase * 1.7)
        d = y - crest
        # A sharp lit crest above, a long fall into the shadow below.
        light = np.where(d < 0, np.exp(-(d / 0.012) ** 2), np.exp(-d / depth * 2.6))
        along = 0.45 + 0.55 * np.sin(x * 1.6 + phase * 2.1) ** 2
        k = (light * strength * along)[..., None]
        rgb = rgb * (1 - k) + np.array(tint) * k
        edge = np.exp(-(d / 0.0035) ** 2) * along * 0.35
        rgb += edge[..., None] * np.array([190, 150, 255])
    # Darker towards the corners.
    rgb *= (1 - 0.42 * np.clip(((x / (W / H) - 0.5) ** 2 + (y - 0.5) ** 2) * 2.2, 0, 1))[..., None]
    save(rgb, (W, H), path)


def cover(path: str) -> None:
    """The album: an eclipse over a dark sea."""
    n = 1024
    y, x = (np.mgrid[0:n, 0:n] + 0.5) / n * 2 - 1
    rgb = colour([(26, 14, 58), (92, 38, 150), (232, 112, 150), (255, 190, 140)], np.clip((y + 1) / 1.45, 0, 1))
    # Above the middle: the dock shows a wide band cut from the centre, which stays on the lit sky.
    cy, moon = -0.50, 0.29
    r = np.hypot(x, y - cy)
    out = np.maximum(r - moon, 0)
    glow = np.clip(np.exp(-out / 0.16) * 0.75 + np.exp(-(out / 0.035) ** 1.4), 0, 1)[..., None]
    rgb = rgb * (1 - glow) + np.array([255, 236, 224]) * glow
    body = np.clip((moon - r) * n / 2 + 0.5, 0, 1)[..., None]
    rgb = rgb * (1 - body) + np.array([14, 8, 30]) * body
    sea = y > 0.34
    depth = np.clip((y - 0.34) / 0.66, 0, 1)
    water = colour([(150, 66, 132), (30, 14, 62), (12, 8, 32)], depth)
    path_of_light = np.exp(-(x / (0.10 + 0.5 * depth)) ** 2) * (0.5 + 0.5 * np.sin(y * 150 + 3 * np.sin(x * 9 + y * 40))) ** 2
    water += (path_of_light * (1 - 0.6 * depth))[..., None] * np.array([240, 170, 150]) * 0.8
    rgb = np.where(sea[..., None], water, rgb)
    save(rgb, (512, 512), path)


def title(picture: str, text: str, y: int, out: str) -> None:
    img = Image.open(picture).convert("RGB")
    font = ImageFont.truetype(FONT, 104)
    font.set_variation_by_axes([32, 720] if len(font.get_variation_axes()) == 2 else [720])
    layer = Image.new("L", img.size, 0)
    ImageDraw.Draw(layer).text((W / 2, y), text, font=font, fill=255, anchor="mm")
    img.paste(Image.new("RGB", img.size, (246, 242, 255)), mask=layer)
    img.save(out, quality=92, optimize=True, subsampling=0)
    print(out, os.path.getsize(out) // 1024, "KB")


def main() -> None:
    work = os.path.abspath(sys.argv[1]) if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="umbra-pictures-")
    os.makedirs(work, exist_ok=True)
    wallpaper(os.path.join(work, "wallpaper.png"))
    cover(os.path.join(work, "cover.png"))
    test = ["cargo", "test", "--locked", "-p", "lucent-app", "--", "--ignored", "--exact", "readme_pictures::draw_the_readme_pictures", "--nocapture"]
    subprocess.run(test, cwd=ROOT, env={**os.environ, "LUCENT_README_PICTURES": work}, check=True)
    title(os.path.join(work, "player.png"), "With live lyrics.", 150, os.path.join(ROOT, "docs", "player.jpg"))
    title(os.path.join(work, "themes.png"), "Make it yours.", 150, os.path.join(ROOT, "docs", "themes.jpg"))


if __name__ == "__main__":
    main()
