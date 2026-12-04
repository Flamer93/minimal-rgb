"""Generate a monochrome Minimal RGB .ico mark (premium, no color fills)."""
from __future__ import annotations

import io
import math
import struct
from pathlib import Path

from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "crates" / "rgb-app" / "assets" / "minimal-rgb.ico"
MEDIA = Path(
    r"C:\Users\noah\AppData\Local\Cursor\AgentStores"
    r"\cursor_agent_stores\bc-4891a592-3c7d-46ac-853b-cbb414d8cb2b\files\media"
)


def make_mark(size: int) -> Image.Image:
    """Monochrome geometric mark: charcoal plate + white hairline RGB triad."""
    scale = 8
    s = size * scale
    img = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)

    # Concentric plate: outer = inner + gap
    pad = int(s * 0.04)
    outer_r = int(s * 0.24)
    gap = int(s * 0.055)
    inner_r = outer_r - gap

    plate = [pad, pad, s - pad - 1, s - pad - 1]
    d.rounded_rectangle(plate, radius=outer_r, fill=(12, 12, 14, 255))

    hair_w = max(scale // 2, int(s * 0.008))
    border = [pad + hair_w, pad + hair_w, s - pad - 1 - hair_w, s - pad - 1 - hair_w]
    d.rounded_rectangle(
        border,
        radius=max(1, outer_r - hair_w),
        outline=(210, 210, 214, 255),
        width=hair_w,
    )

    well_pad = pad + gap
    well = [well_pad, well_pad, s - well_pad - 1, s - well_pad - 1]
    d.rounded_rectangle(well, radius=inner_r, fill=(18, 18, 20, 255))

    cx = cy = s / 2.0
    orbit = s * 0.128
    disc_r = s * 0.195
    angles = [
        -math.pi / 2,
        -math.pi / 2 + 2 * math.pi / 3,
        -math.pi / 2 + 4 * math.pi / 3,
    ]

    # Pure monochrome: white hairline rings only (no RGB fills)
    stroke = max(scale, int(s * 0.022))
    ink = (242, 242, 245, 255)
    soft = (242, 242, 245, 90)

    for ang in angles:
        x = cx + math.cos(ang) * orbit
        y = cy + math.sin(ang) * orbit
        box = [x - disc_r, y - disc_r, x + disc_r, y + disc_r]
        d.ellipse(box, outline=ink, width=stroke)

    # Soft inner echo for depth at large sizes
    inner_off = stroke * 1.6
    for ang in angles:
        x = cx + math.cos(ang) * orbit
        y = cy + math.sin(ang) * orbit
        r2 = disc_r - inner_off
        if r2 > stroke * 2:
            box = [x - r2, y - r2, x + r2, y + r2]
            d.ellipse(box, outline=soft, width=max(1, stroke // 2))

    # Neutral nucleus
    nr = s * 0.034
    d.ellipse([cx - nr, cy - nr, cx + nr, cy + nr], fill=ink)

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
    preview_path = MEDIA / "premium-ui-v081-logo-mark.png"
    preview.save(preview_path)
    # Also save small-size proof
    make_mark(32).resize((128, 128), Image.Resampling.NEAREST).save(
        MEDIA / "premium-ui-v081-logo-mark-32x.png"
    )
    print(f"Wrote {OUT} ({OUT.stat().st_size} bytes)")
    print(f"Preview {preview_path}")


if __name__ == "__main__":
    main()
