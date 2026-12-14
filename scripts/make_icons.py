"""Generate the fs_play icon set (application, tray and UI icons).

The icons are drawn at a high resolution from simple vector-like primitives and
downsampled with Lanczos filtering.  Requirements: Pillow and numpy.

Run from the repository root:

    python scripts/make_icons.py

Outputs:
    assets/fs_play.ico                       multi-size Windows icon
    assets/icons/tray-playing-32.rgba        tray icon, 32x32 RGBA
    assets/icons/tray-paused-32.rgba         tray icon (paused), 32x32 RGBA
    assets/icons/ui/<name>.rgba              64x64 RGBA UI glyphs
    tmp/icons-preview/*.png                  preview sheets (not tracked)
"""

from __future__ import annotations

import math
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parent.parent
ASSETS = ROOT / "assets"
ICON_DIR = ASSETS / "icons"
UI_DIR = ICON_DIR / "ui"
PREVIEW_DIR = ROOT / "tmp" / "icons-preview"

WHITE = (255, 255, 255, 255)
INK = (255, 255, 255)


def lerp(a: float, b: float, t: float) -> float:
    return a + (b - a) * t


def rounded_polygon(points: list[tuple[float, float]], radius: float, steps: int = 12):
    """Return a polygon with rounded corners (quadratic Bezier at each vertex)."""
    result: list[tuple[float, float]] = []
    n = len(points)
    for i, cur in enumerate(points):
        prev = points[(i - 1) % n]
        nxt = points[(i + 1) % n]
        v1 = (prev[0] - cur[0], prev[1] - cur[1])
        v2 = (nxt[0] - cur[0], nxt[1] - cur[1])
        l1 = math.hypot(*v1)
        l2 = math.hypot(*v2)
        r = min(radius, l1 / 2.0, l2 / 2.0)
        p1 = (cur[0] + v1[0] / l1 * r, cur[1] + v1[1] / l1 * r)
        p2 = (cur[0] + v2[0] / l2 * r, cur[1] + v2[1] / l2 * r)
        for s in range(steps + 1):
            t = s / steps
            x = (1 - t) ** 2 * p1[0] + 2 * (1 - t) * t * cur[0] + t**2 * p2[0]
            y = (1 - t) ** 2 * p1[1] + 2 * (1 - t) * t * cur[1] + t**2 * p2[1]
            result.append((x, y))
    return result


def arc_points(cx: float, cy: float, r: float, a0: float, a1: float, steps: int = 48):
    pts = []
    for i in range(steps + 1):
        a = math.radians(lerp(a0, a1, i / steps))
        pts.append((cx + math.cos(a) * r, cy + math.sin(a) * r))
    return pts


# ---------------------------------------------------------------- application icon


def make_app_icon(px: int = 1024) -> Image.Image:
    """Blue gradient rounded square with a white play triangle."""
    scale = px / 64.0
    w = px

    yy, xx = np.mgrid[0:w, 0:w].astype(np.float32)
    u = xx / (w - 1)
    v = yy / (w - 1)

    # Diagonal blue gradient, close to the site logo palette.
    t = np.clip((u * 0.82 + v * 0.78) / 1.60, 0.0, 1.0)
    c0 = np.array([94.0, 232.0, 168.0])
    c1 = np.array([36.0, 196.0, 126.0])
    c2 = np.array([12.0, 128.0, 84.0])
    mid = c0 + (c1 - c0) * np.clip(t / 0.55, 0, 1)[..., None]
    rgb = mid + (c2 - mid) * np.clip((t - 0.55) / 0.45, 0, 1)[..., None]

    # Soft top-left highlight.
    d = np.sqrt((u - 0.18) ** 2 + (v - 0.12) ** 2)
    glow = np.clip(1.0 - d / 0.62, 0.0, 1.0) ** 2 * 0.26
    rgb = rgb + (255.0 - rgb) * glow[..., None]

    # Subtle darker bottom edge for depth.
    edge = np.clip((v - 0.72) / 0.28, 0.0, 1.0) ** 1.6 * 0.10
    rgb = rgb * (1.0 - edge[..., None])

    bg = Image.fromarray(np.clip(rgb, 0, 255).astype(np.uint8), "RGB")

    # Rounded-square alpha mask (inset 2 px on the 64 px grid).
    inset = 2.0 * scale
    radius = 15.0 * scale
    mask = Image.new("L", (w, w), 0)
    md = ImageDraw.Draw(mask)
    md.rounded_rectangle(
        (inset, inset, w - inset, w - inset), radius=radius, fill=255
    )

    # Inner rim highlight.
    rim = Image.new("L", (w, w), 0)
    rd = ImageDraw.Draw(rim)
    rim_inset = inset + 0.85 * scale
    rd.rounded_rectangle(
        (rim_inset, rim_inset, w - rim_inset, w - rim_inset),
        radius=radius - 0.85 * scale,
        outline=52,
        width=max(1, round(0.55 * scale)),
    )
    bg = Image.composite(Image.new("RGB", (w, w), (255, 255, 255)), bg, rim)

    # Play triangle with rounded corners and a soft shadow.
    tri = rounded_polygon(
        [(25.2, 18.0), (47.4, 32.0), (25.2, 46.0)], radius=3.4
    )
    tri_px = [(x * scale, y * scale) for x, y in tri]

    shadow_mask = Image.new("L", (w, w), 0)
    ImageDraw.Draw(shadow_mask).polygon(
        [(x, y + 0.9 * scale) for x, y in tri_px], fill=90
    )
    shadow_mask = shadow_mask.filter(ImageFilter.GaussianBlur(1.1 * scale))

    white = Image.new("RGB", (w, w), (246, 253, 249))
    bg = Image.composite(Image.new("RGB", (w, w), (6, 38, 26)), bg, shadow_mask)
    tri_mask = Image.new("L", (w, w), 0)
    ImageDraw.Draw(tri_mask).polygon(tri_px, fill=255)
    bg = Image.composite(white, bg, tri_mask)

    out = bg.convert("RGBA")
    out.putalpha(mask)
    return out


def save_master_and_ico(master: Image.Image) -> None:
    sizes = [16, 20, 24, 32, 40, 48, 64, 128, 256]
    by_size = {
        s: master.resize((s, s), Image.Resampling.LANCZOS) for s in sizes
    }

    # Pillow writes a multi-size ICO from a base image; use the 256 px variant
    # rendered from the 1024 px master.
    ico = by_size[256]
    ico.save(ASSETS / "fs_play.ico", format="ICO", sizes=[(s, s) for s in sizes])

    # Standalone PNG for docs and quick inspection.
    by_size[256].save(ASSETS / "icon-256.png")
    by_size[64].save(ASSETS / "icon-64.png")

    # Raw RGBA for the egui viewport icon (title bar and taskbar).
    data = np.array(by_size[64], dtype=np.uint8)
    data[data[..., 3] == 0] = 0
    (ICON_DIR / "app-64.rgba").write_bytes(data.tobytes())


def make_tray_icon(px: int, paused: bool) -> Image.Image:
    scale = px / 32.0
    w = px
    yy, xx = np.mgrid[0:w, 0:w].astype(np.float32)
    u = xx / (w - 1)
    v = yy / (w - 1)
    t = np.clip(u * 0.5 + v * 0.5, 0.0, 1.0)

    if paused:
        c0 = np.array([150.0, 188.0, 168.0])
        c1 = np.array([76.0, 112.0, 96.0])
    else:
        c0 = np.array([86.0, 228.0, 160.0])
        c1 = np.array([10.0, 126.0, 82.0])
    rgb = c0 + (c1 - c0) * t[..., None]
    glow = np.clip(1.0 - np.sqrt((u - 0.2) ** 2 + (v - 0.12) ** 2) / 0.7, 0, 1) ** 2 * 0.22
    rgb = rgb + (255.0 - rgb) * glow[..., None]
    bg = Image.fromarray(np.clip(rgb, 0, 255).astype(np.uint8), "RGB")

    inset = 1.0 * scale
    mask = Image.new("L", (w, w), 0)
    ImageDraw.Draw(mask).rounded_rectangle(
        (inset, inset, w - inset, w - inset), radius=7.0 * scale, fill=255
    )

    glyph = Image.new("L", (w, w), 0)
    gd = ImageDraw.Draw(glyph)
    if paused:
        for x0, x1 in ((10.0, 14.2), (17.8, 22.0)):
            gd.rounded_rectangle(
                (x0 * scale, 8.2 * scale, x1 * scale, 23.8 * scale),
                radius=1.4 * scale,
                fill=255,
            )
    else:
        tri = rounded_polygon(
            [(11.8, 8.2), (24.4, 16.0), (11.8, 23.8)], radius=2.0
        )
        gd.polygon([(x * scale, y * scale) for x, y in tri], fill=255)

    out = Image.composite(Image.new("RGB", (w, w), (248, 254, 250)), bg, glyph)
    out = out.convert("RGBA")
    out.putalpha(mask)
    return out


# ---------------------------------------------------------------- UI glyphs

UI_SCALE = 8  # 64 * 8 = 512 px canvas
UI_SIZE = 64


def new_mask() -> tuple[Image.Image, ImageDraw.ImageDraw]:
    img = Image.new("L", (UI_SIZE * UI_SCALE, UI_SIZE * UI_SCALE), 0)
    return img, ImageDraw.Draw(img)


def px(points: list[tuple[float, float]]) -> list[tuple[float, float]]:
    return [(x * UI_SCALE, y * UI_SCALE) for x, y in points]


def draw_stroke(
    draw: ImageDraw.ImageDraw,
    points: list[tuple[float, float]],
    width: float = 5.2,
    closed: bool = False,
) -> None:
    pts = px(points)
    if closed:
        pts = pts + [pts[0]]
    w = max(1, round(width * UI_SCALE))
    draw.line(pts, fill=255, width=w, joint="curve")
    r = w / 2.0
    for x, y in pts:
        draw.ellipse((x - r, y - r, x + r, y + r), fill=255)


def draw_arc(
    draw: ImageDraw.ImageDraw,
    cx: float,
    cy: float,
    r: float,
    a0: float,
    a1: float,
    width: float = 5.2,
) -> None:
    draw_stroke(draw, arc_points(cx, cy, r, a0, a1), width=width)


def draw_dot(draw: ImageDraw.ImageDraw, cx: float, cy: float, radius: float) -> None:
    s = UI_SCALE
    draw.ellipse(
        ((cx - radius) * s, (cy - radius) * s, (cx + radius) * s, (cy + radius) * s),
        fill=255,
    )


def finish_glyph(mask: Image.Image, name: str) -> None:
    alpha = mask.resize((UI_SIZE, UI_SIZE), Image.Resampling.LANCZOS)
    rgba = Image.new("RGBA", (UI_SIZE, UI_SIZE), (255, 255, 255, 0))
    rgba.putalpha(alpha)
    # Keep RGB pure white so tinting in egui does not darken anti-aliased edges.
    data = np.array(rgba, dtype=np.uint8)
    data[..., 0:3] = 255
    data[data[..., 3] == 0] = 0
    (UI_DIR / f"{name}.rgba").write_bytes(data.tobytes())


def make_ui_icons() -> None:
    icons: dict[str, Image.Image] = {}

    # play
    m, _ = new_mask()
    d = ImageDraw.Draw(m)
    tri = rounded_polygon([(23.0, 16.6), (48.2, 32.0), (23.0, 47.4)], radius=3.8)
    d.polygon(px(tri), fill=255)
    icons["play"] = m

    # pause
    m, _ = new_mask()
    d = ImageDraw.Draw(m)
    for x0, x1 in ((19.0, 27.2), (36.8, 45.0)):
        d.rounded_rectangle(
            (x0 * UI_SCALE, 15.5 * UI_SCALE, x1 * UI_SCALE, 48.5 * UI_SCALE),
            radius=3.4 * UI_SCALE,
            fill=255,
        )
    icons["pause"] = m

    # previous / next
    m, _ = new_mask()
    d = ImageDraw.Draw(m)
    d.rounded_rectangle(
        (15.0 * UI_SCALE, 15.5 * UI_SCALE, 20.0 * UI_SCALE, 48.5 * UI_SCALE),
        radius=2.5 * UI_SCALE,
        fill=255,
    )
    tri = rounded_polygon([(48.0, 15.5), (26.5, 32.0), (48.0, 48.5)], radius=3.0)
    d.polygon(px(tri), fill=255)
    icons["previous"] = m

    m, _ = new_mask()
    d = ImageDraw.Draw(m)
    tri = rounded_polygon([(16.0, 15.5), (37.5, 32.0), (16.0, 48.5)], radius=3.0)
    d.polygon(px(tri), fill=255)
    d.rounded_rectangle(
        (44.0 * UI_SCALE, 15.5 * UI_SCALE, 49.0 * UI_SCALE, 48.5 * UI_SCALE),
        radius=2.5 * UI_SCALE,
        fill=255,
    )
    icons["next"] = m

    # shuffle: two crossing arrows
    m, _ = new_mask()
    d = ImageDraw.Draw(m)
    draw_stroke(d, [(11.0, 20.0), (18.0, 20.0), (32.0, 32.0), (45.5, 44.0), (51.5, 44.0)], width=4.8)
    draw_stroke(d, [(45.0, 38.0), (51.5, 44.0), (45.0, 50.0)], width=4.8)
    draw_stroke(d, [(11.0, 44.0), (18.0, 44.0), (32.0, 32.0), (45.5, 20.0), (51.5, 20.0)], width=4.8)
    draw_stroke(d, [(45.0, 14.0), (51.5, 20.0), (45.0, 26.0)], width=4.8)
    icons["shuffle"] = m

    # music note
    m, _ = new_mask()
    d = ImageDraw.Draw(m)
    draw_stroke(d, [(25.0, 42.0), (25.0, 17.5), (47.0, 13.5), (47.0, 39.0)], width=4.6)
    draw_stroke(d, [(25.0, 17.5), (47.0, 13.5)], width=6.2)
    draw_dot(d, 19.0, 43.0, 6.4)
    draw_dot(d, 41.0, 40.0, 6.4)
    icons["music"] = m

    # open file: document outline + folded corner + small play triangle
    m, _ = new_mask()
    d = ImageDraw.Draw(m)
    draw_stroke(
        d,
        [(18.0, 11.5), (37.5, 11.5), (46.5, 20.5), (46.5, 52.5), (18.0, 52.5)],
        width=5.0,
        closed=True,
    )
    draw_stroke(d, [(37.5, 11.5), (37.5, 20.5), (46.5, 20.5)], width=5.0)
    tri = rounded_polygon([(26.8, 27.2), (37.8, 34.0), (26.8, 40.8)], radius=2.0)
    d.polygon(px(tri), fill=255)
    icons["open_file"] = m

    # open folder
    m, _ = new_mask()
    d = ImageDraw.Draw(m)
    draw_stroke(
        d,
        [
            (10.5, 22.0),
            (23.5, 22.0),
            (27.5, 27.0),
            (53.5, 27.0),
            (53.5, 51.0),
            (10.5, 51.0),
        ],
        width=5.0,
        closed=True,
    )
    icons["open_folder"] = m

    # repeat arrows (base for repeat_all / repeat_one / repeat_off)
    def repeat_base() -> Image.Image:
        m, _ = new_mask()
        d = ImageDraw.Draw(m)
        draw_stroke(
            d,
            [(15.0, 28.0), (15.0, 24.5), (19.0, 19.5), (25.0, 18.0), (47.0, 18.0)],
            width=5.0,
        )
        draw_stroke(d, [(41.5, 12.5), (47.0, 18.0), (41.5, 23.5)], width=5.0)
        draw_stroke(
            d,
            [(49.0, 36.0), (49.0, 39.5), (45.0, 44.5), (39.0, 46.0), (17.0, 46.0)],
            width=5.0,
        )
        draw_stroke(d, [(22.5, 40.5), (17.0, 46.0), (22.5, 51.5)], width=5.0)
        return m

    icons["repeat_all"] = repeat_base()

    m_one = repeat_base().copy()
    d = ImageDraw.Draw(m_one)
    draw_stroke(d, [(32.0, 25.5), (32.0, 39.5)], width=4.2)
    draw_stroke(d, [(32.0, 25.5), (28.0, 29.5)], width=4.2)
    draw_stroke(d, [(27.5, 39.5), (36.5, 39.5)], width=4.2)
    icons["repeat_one"] = m_one

    m_off = repeat_base().copy()
    d = ImageDraw.Draw(m_off)
    draw_stroke(d, [(12.5, 51.5), (51.5, 12.5)], width=5.4)
    icons["repeat_off"] = m_off

    # playlist: bullets + lines
    m, _ = new_mask()
    d = ImageDraw.Draw(m)
    for y in (18.0, 32.0, 46.0):
        draw_dot(d, 14.0, y, 3.4)
        draw_stroke(d, [(24.0, y), (52.0, y)], width=5.2)
    icons["playlist"] = m

    # settings: gear
    m, _ = new_mask()
    d = ImageDraw.Draw(m)
    cx = cy = 32.0
    d.ellipse(
        ((cx - 18.5) * UI_SCALE, (cy - 18.5) * UI_SCALE, (cx + 18.5) * UI_SCALE, (cy + 18.5) * UI_SCALE),
        fill=255,
    )
    for i in range(8):
        a = math.radians(i * 45.0)
        r0, r1 = 15.0, 24.5
        x0, y0 = cx + math.cos(a) * r0, cy + math.sin(a) * r0
        x1, y1 = cx + math.cos(a) * r1, cy + math.sin(a) * r1
        draw_stroke(d, [(x0, y0), (x1, y1)], width=7.4)
    d.ellipse(
        ((cx - 7.6) * UI_SCALE, (cy - 7.6) * UI_SCALE, (cx + 7.6) * UI_SCALE, (cy + 7.6) * UI_SCALE),
        fill=0,
    )
    icons["settings"] = m

    # help: circle + question mark
    m, _ = new_mask()
    d = ImageDraw.Draw(m)
    draw_arc(d, 32.0, 32.0, 24.0, 0.0, 360.0, width=5.0)
    # question mark curve
    q = []
    for i in range(25):
        t = i / 24
        # start at (23, 25.5), rise to the top, curl right and come down to the stem
        if t < 0.5:
            u = t / 0.5
            x = lerp(23.0, 32.0, u)
            y = 25.5 - 9.0 * math.sin(u * math.pi / 2)
        else:
            u = (t - 0.5) / 0.5
            x = 32.0 + 9.0 * math.sin(u * math.pi)
            y = 16.5 + 17.0 * u ** 1.7
        q.append((x, y))
    draw_stroke(d, q, width=5.0)
    draw_stroke(d, [(32.0, 38.0), (32.0, 39.0)], width=5.0)
    draw_dot(d, 32.0, 46.8, 3.2)
    icons["help"] = m

    # speaker base
    def speaker() -> Image.Image:
        m, _ = new_mask()
        d = ImageDraw.Draw(m)
        poly = rounded_polygon(
            [(8.5, 24.5), (18.0, 24.5), (30.0, 13.5), (30.0, 50.5), (18.0, 39.5), (8.5, 39.5)],
            radius=2.2,
        )
        d.polygon(px(poly), fill=255)
        return m

    m_vol = speaker()
    d = ImageDraw.Draw(m_vol)
    draw_arc(d, 30.0, 32.0, 11.5, -48.0, 48.0, width=5.0)
    draw_arc(d, 30.0, 32.0, 19.5, -48.0, 48.0, width=5.0)
    icons["volume"] = m_vol

    m_mute = speaker()
    d = ImageDraw.Draw(m_mute)
    draw_stroke(d, [(40.0, 24.0), (54.5, 40.0)], width=5.2)
    draw_stroke(d, [(54.5, 24.0), (40.0, 40.0)], width=5.2)
    icons["mute"] = m_mute

    # fullscreen: four outward corner brackets
    m, _ = new_mask()
    d = ImageDraw.Draw(m)
    for pts in (
        [(12.0, 25.0), (12.0, 12.0), (25.0, 12.0)],
        [(39.0, 12.0), (52.0, 12.0), (52.0, 25.0)],
        [(52.0, 39.0), (52.0, 52.0), (39.0, 52.0)],
        [(25.0, 52.0), (12.0, 52.0), (12.0, 39.0)],
    ):
        draw_stroke(d, pts, width=5.2)
    icons["fullscreen"] = m

    # exit fullscreen: four inward arrows
    m, _ = new_mask()
    d = ImageDraw.Draw(m)
    corners = [
        ((12.0, 12.0), (25.5, 25.5), [(19.0, 25.5), (25.5, 19.0)]),
        ((52.0, 12.0), (38.5, 25.5), [(38.5, 19.0), (45.0, 25.5)]),
        ((52.0, 52.0), (38.5, 38.5), [(45.0, 38.5), (38.5, 45.0)]),
        ((12.0, 52.0), (25.5, 38.5), [(25.5, 45.0), (19.0, 38.5)]),
    ]
    for start, end, head in corners:
        draw_stroke(d, [start, end], width=5.2)
        draw_stroke(d, [end, head[0]], width=5.2)
        draw_stroke(d, [end, head[1]], width=5.2)
    icons["exit_fullscreen"] = m

    # replay: circular arrow
    m, _ = new_mask()
    d = ImageDraw.Draw(m)
    cx, cy, r = 32.0, 33.0, 19.5
    draw_arc(d, cx, cy, r, -75.0, 255.0, width=5.2)
    end = math.radians(255.0)
    px0 = cx + math.cos(end) * r
    py0 = cy + math.sin(end) * r
    tx, ty = -math.sin(end), math.cos(end)
    nx, ny = -ty, tx
    tip = (px0 + tx * 8.0, py0 + ty * 8.0)
    b1 = (px0 + nx * 6.4 - tx * 0.5, py0 + ny * 6.4 - ty * 0.5)
    b2 = (px0 - nx * 6.4 - tx * 0.5, py0 - ny * 6.4 - ty * 0.5)
    d.polygon(px([tip, b1, b2]), fill=255)
    icons["replay"] = m

    UI_DIR.mkdir(parents=True, exist_ok=True)
    for name, mask in icons.items():
        finish_glyph(mask, name)

    return icons


# ---------------------------------------------------------------- previews


def make_previews(master: Image.Image, ui_icons: dict[str, Image.Image]) -> None:
    PREVIEW_DIR.mkdir(parents=True, exist_ok=True)

    # Application icon sizes on dark and light backgrounds.
    sizes = [16, 20, 24, 32, 40, 48, 64, 128, 256]
    col_w = 272
    sheet = Image.new("RGB", (len(sizes) * col_w + 16, 2 * 296 + 16), (24, 28, 36))
    draw = ImageDraw.Draw(sheet)
    for row, bg in enumerate(((24, 28, 36), (235, 238, 244))):
        draw.rectangle((0, row * 296 + 8, sheet.width, row * 296 + 296 + 8), fill=bg)
        x = 16
        for s in sizes:
            icon = master.resize((s, s), Image.Resampling.LANCZOS)
            y = row * 296 + 8 + (288 - s) // 2
            sheet.paste(icon, (x, y), icon)
            x += col_w
    sheet.save(PREVIEW_DIR / "app-sizes.png")

    # Tray icons at 16, 24, 32 px.
    tray = Image.new("RGB", (330, 150), (24, 28, 36))
    td = ImageDraw.Draw(tray)
    for row, bg in enumerate(((24, 28, 36), (235, 238, 244))):
        td.rectangle((0, row * 75, 330, row * 75 + 75), fill=bg)
        x = 18
        for paused in (False, True):
            src = make_tray_icon(256, paused).resize((32, 32), Image.Resampling.LANCZOS)
            for s in (16, 20, 24, 32):
                im = src.resize((s, s), Image.Resampling.LANCZOS)
                tray.paste(im, (x, row * 75 + 16 + (32 - s) // 2), im)
                x += 42
            x += 10
    tray.save(PREVIEW_DIR / "tray.png")

    # UI glyphs on dark toolbar background.
    names = list(ui_icons.keys())
    cols = 5
    rows = (len(names) + cols - 1) // cols
    cell = 104
    ui_sheet = Image.new("RGB", (cols * cell, rows * cell), (22, 27, 35))
    ud = ImageDraw.Draw(ui_sheet)
    for i, name in enumerate(names):
        cx = (i % cols) * cell
        cy = (i // cols) * cell
        mask = ui_icons[name].resize((64, 64), Image.Resampling.LANCZOS)
        rgba = Image.new("RGBA", (64, 64), (255, 255, 255, 0))
        rgba.putalpha(mask)
        ui_sheet.paste(rgba, (cx + 20, cy + 12), rgba)
        ud.text((cx + 8, cy + 82), name, fill=(180, 195, 215))
    ui_sheet.save(PREVIEW_DIR / "ui-glyphs.png")


def main() -> None:
    ASSETS.mkdir(parents=True, exist_ok=True)
    ICON_DIR.mkdir(parents=True, exist_ok=True)

    master = make_app_icon(1024)
    save_master_and_ico(master)

    for name, paused in (("tray-playing-32.rgba", False), ("tray-paused-32.rgba", True)):
        img = make_tray_icon(256, paused).resize((32, 32), Image.Resampling.LANCZOS)
        data = np.array(img, dtype=np.uint8)
        # Clean transparent pixels.
        data[data[..., 3] == 0] = 0
        (ICON_DIR / name).write_bytes(data.tobytes())

    ui_icons = make_ui_icons()
    make_previews(master, ui_icons)
    print(f"generated {len(ui_icons)} UI icons, tray icons and assets/fs_play.ico")


if __name__ == "__main__":
    main()
