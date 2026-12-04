"""Generate the premium Minimal RGB .ico mark (clean geometry, restrained RGB triad)."""
from __future__ import annotations

import io
import math
import struct
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "crates" / "rgb-app" / "assets" / "minimal-rgb.ico"
MEDIA = Path(
    r"C:\Users\noah\AppData\Local\Cursor\AgentStores"
    r"\cursor_agent_stores\bc-4891a592-3c7d-46ac-853b-cbb414d8cb2b\files\media"
)


def make_mark(size: int) -> Image.Image:
    scale = 8
    s = size * scale
    img = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)

    # Concentric radii: outer shell = inner well + gap
    pad = int(s * 0.035)
    outer_r = int(s * 0.235)
    gap = int(s * 0.05)
    inner_r = outer_r - gap

    plate = [pad, pad, s - pad - 1, s - pad - 1]
    d.rounded_rectangle(plate, radius=outer_r, fill=(12, 12, 14, 255))
    hair_w = max(scale // 2, int(s * 0.007))
    inset = hair_w
    border = [pad + inset, pad + inset, s - pad - 1 - inset, s - pad - 1 - inset]
    d.rounded_rectangle(
        border,
        radius=max(1, outer_r - inset),
        outline=(52, 52, 56, 255),
        width=hair_w,
    )

    well_pad = pad + gap
    well = [well_pad, well_pad, s - well_pad - 1, s - well_pad - 1]
    d.rounded_rectangle(well, radius=inner_r, fill=(18, 18, 20, 255))

    cx = cy = s / 2.0
    orbit = s * 0.132
    disc_r = s * 0.198
    colors = [
        (226, 64, 68),  # R
        (52, 190, 104),  # G
        (64, 126, 232),  # B
    ]
    angles = [
        -math.pi / 2,
        -math.pi / 2 + 2 * math.pi / 3,
        -math.pi / 2 + 4 * math.pi / 3,
    ]

    # Additive RGB via screen blend on black, then composite with soft alpha
    screen = Image.new("RGB", (s, s), (0, 0, 0))
    mask = Image.new("L", (s, s), 0)
    md = ImageDraw.Draw(mask)
    for col, ang in zip(colors, angles):
        layer = Image.new("RGB", (s, s), (0, 0, 0))
        ld = ImageDraw.Draw(layer)
        x = cx + math.cos(ang) * orbit
        y = cy + math.sin(ang) * orbit
        box = [x - disc_r, y - disc_r, x + disc_r, y + disc_r]
        ld.ellipse(box, fill=col)
        screen = ImageChops.screen(screen, layer)
        md.ellipse(box, fill=255)

    rgba = screen.convert("RGBA")
    # Soft overall opacity so discs sit in the charcoal well
    a = mask.point(lambda v: int(v * 0.82) if v else 0)
    rgba.putalpha(a)
    img = Image.alpha_composite(img, rgba)

    d = ImageDraw.Draw(img)
    # Tiny neutral nucleus
    nr = s * 0.036
    d.ellipse([cx - nr, cy - nr, cx + nr, cy + nr], fill=(244, 244, 246, 230))

    return img.resize((size, size), Image.Resampling.LANCZOS)


def write_ico(path: Path, sizes=(16, 24, 32, 48, 64, 128, 256)) -> None:
    images = [make_mark(sz) for sz in sizes]
    entries = []
    payloads = []
    offset = 6 + 16 * len(images)
    for im in images:
        buf = io.BytesIO()
        im.save(buf, format="PNG")
        data = buf.getvalue()
        w = 0 if im.width >= 256 else im.width
        h = 0 if im.height >= 256 else im.height
        entries.append(struct.pack("<BBBBHHII", w, h, 0, 0, 1, 32, len(data), offset))
        payloads.append(data)
        offset += len(data)
    with open(path, "wb") as f:
        f.write(struct.pack("<HHH", 0, 1, len(images)))
        for e in entries:
            f.write(e)
        for p in payloads:
            f.write(p)


def main() -> None:
    MEDIA.mkdir(parents=True, exist_ok=True)
    write_ico(OUT)
    preview = make_mark(256)
    preview_path = MEDIA / "premium-ui-after-logo-mark.png"
    preview.save(preview_path)
    print(f"Wrote {OUT} ({OUT.stat().st_size} bytes)")
    print(f"Preview {preview_path}")


if __name__ == "__main__":
    main()
