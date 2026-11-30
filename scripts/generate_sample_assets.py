import hashlib
import json
import math
import os
import struct
import zipfile
import zlib

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
THEMES_DIR = os.path.join(ROOT, "assets", "themes")
WALLPAPERS_DIR = os.path.join(ROOT, "assets", "wallpapers")
os.makedirs(THEMES_DIR, exist_ok=True)
os.makedirs(WALLPAPERS_DIR, exist_ok=True)


def make_gradient_png(width: int, height: int, c1: tuple[int, int, int], c2: tuple[int, int, int], accent: tuple[int, int, int]) -> bytes:
    """Generates a clean minimal RGB gradient PNG with subtle geometric accent ring."""
    rows = []
    cx = width * 0.72
    cy = height * 0.42
    rad = min(width, height) * 0.22
    for y in range(height):
        ty = y / max(1, height - 1)
        row = bytearray(1 + width * 3)
        row[0] = 0
        for x in range(width):
            tx = x / max(1, width - 1)
            t = 0.65 * ty + 0.35 * tx
            r = int(c1[0] * (1 - t) + c2[0] * t)
            g = int(c1[1] * (1 - t) + c2[1] * t)
            b = int(c1[2] * (1 - t) + c2[2] * t)
            d = math.hypot(x - cx, y - cy)
            glow = max(0.0, 1.0 - abs(d - rad) / 48.0) * 0.25
            if glow > 0:
                r = int(min(255, r + (accent[0] - r) * glow))
                g = int(min(255, g + (accent[1] - g) * glow))
                b = int(min(255, b + (accent[2] - b) * glow))
            off = 1 + x * 3
            row[off] = r
            row[off + 1] = g
            row[off + 2] = b
        rows.append(bytes(row))

    raw = b"".join(rows)

    def chunk(tag: bytes, data: bytes) -> bytes:
        return (
            struct.pack(">I", len(data))
            + tag
            + data
            + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)
        )

    ihdr = struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", ihdr)
        + chunk(b"IDAT", zlib.compress(raw, 9))
        + chunk(b"IEND", b"")
    )


def make_chime_wav() -> bytes:
    """Generates a gentle 0.25s 16-bit PCM stereo chime WAV."""
    sample_rate = 22050
    num_samples = int(sample_rate * 0.25)
    pcm = bytearray()
    for i in range(num_samples):
        t = i / sample_rate
        env = math.exp(-t * 14.0)
        val = int(10000 * env * (0.6 * math.sin(2 * math.pi * 660 * t) + 0.4 * math.sin(2 * math.pi * 990 * t)))
        pcm.extend(struct.pack("<hh", val, val))

    data_size = len(pcm)
    riff_size = 36 + data_size
    header = struct.pack(
        "<4sI4s4sIHHIIHH4sI",
        b"RIFF",
        riff_size,
        b"WAVE",
        b"fmt ",
        16,
        1,
        2,
        sample_rate,
        sample_rate * 4,
        4,
        16,
        b"data",
        data_size,
    )
    return header + bytes(pcm)


def make_arrow_cur(fill: tuple[int, int, int, int] = (248, 220, 80, 255), border_rgba: tuple[int, int, int, int] = (25, 35, 50, 255)) -> bytes:
    """Generates a valid minimal 16x16 32-bit .CUR pointer."""
    w, h = 16, 16
    bih = struct.pack("<IiiHHIIiiII", 40, w, h * 2, 1, 32, 0, w * h * 4, 0, 0, 0, 0)
    pixels = bytearray()
    for y in range(h - 1, -1, -1):
        for x in range(w):
            if x <= y and y < 12 and x < 10:
                border = x == 0 or x == y or y == 11
                pixels.extend(border_rgba if border else fill)
            else:
                pixels.extend((0, 0, 0, 0))
    and_mask = bytes(((w + 31) // 32) * 4 * h)
    dib = bih + bytes(pixels) + and_mask
    icon_dir = struct.pack("<HHH", 0, 2, 1)
    dir_entry = struct.pack("<BBBBHHII", w, h, 0, 0, 0, 0, len(dib), 22)
    return icon_dir + dir_entry + dib


def build_pack(
    pack_id: str,
    name: str,
    author: str,
    description: str,
    profile: str,
    apps_light: bool,
    accent: str,
    wp_bytes: bytes,
    wav_bytes: bytes | None,
    cur_bytes: bytes | None,
    widgets_cfg: dict | None = None,
):
    pack_dir = os.path.join(THEMES_DIR, pack_id)
    assets_dir = os.path.join(pack_dir, "assets")
    os.makedirs(assets_dir, exist_ok=True)

    wp_rel = "assets/wallpaper.png"
    with open(os.path.join(pack_dir, wp_rel), "wb") as f:
        f.write(wp_bytes)
    with open(os.path.join(WALLPAPERS_DIR, f"{pack_id}.png"), "wb") as f:
        f.write(wp_bytes)

    assets = [
        {
            "relative_path": wp_rel,
            "kind": "image",
            "sha256": hashlib.sha256(wp_bytes).hexdigest(),
            "size_bytes": len(wp_bytes),
        }
    ]
    enabled_modules = ["wallpaper", "appearance", "taskbar"]
    sound_events = []
    if wav_bytes is not None:
        wav_rel = "assets/notify.wav"
        with open(os.path.join(pack_dir, wav_rel), "wb") as f:
            f.write(wav_bytes)
        assets.append({
            "relative_path": wav_rel,
            "kind": "sound",
            "sha256": hashlib.sha256(wav_bytes).hexdigest(),
            "size_bytes": len(wav_bytes),
        })
        enabled_modules.append("sounds")
        sound_events.append({"event_name": "SystemNotification", "wav_path": wav_rel})

    cursor_roles = {
        "arrow": None,
        "hand": None,
        "ibeam": None,
        "wait": None,
        "app_starting": None,
        "crosshair": None,
        "size_all": None,
    }
    if cur_bytes is not None:
        cur_rel = "assets/arrow.cur"
        with open(os.path.join(pack_dir, cur_rel), "wb") as f:
            f.write(cur_bytes)
        assets.append({
            "relative_path": cur_rel,
            "kind": "cursor",
            "sha256": hashlib.sha256(cur_bytes).hexdigest(),
            "size_bytes": len(cur_bytes),
        })
        enabled_modules.append("cursor")
        cursor_roles["arrow"] = cur_rel

    if widgets_cfg and widgets_cfg.get("enabled"):
        enabled_modules.append("widgets")

    module_configs = {
        "wallpaper": {
            "enabled": True,
            "mode": "static",
            "static_path": wp_rel,
            "fit": "fill",
        },
        "taskbar": {
            "enabled": True,
            "enable_transparency": True,
            "color_prevalence": False,
        },
        "appearance": {
            "enabled": True,
            "apps_light_theme": apps_light,
            "system_light_theme": apps_light,
            "accent_color_hex": accent,
            "transparency_enabled": True,
        },
        "sounds": {
            "enabled": wav_bytes is not None,
            "pack_name": pack_id if wav_bytes is not None else None,
            "events": sound_events,
        },
        "cursor": {
            "enabled": cur_bytes is not None,
            "pack_name": pack_id if cur_bytes is not None else None,
            "roles": cursor_roles,
        },
    }
    if widgets_cfg is not None:
        module_configs["widgets"] = widgets_cfg

    manifest = {
        "schema_version": 1,
        "id": pack_id,
        "name": name,
        "author": author,
        "description": description,
        "version": "1.0.0",
        "preview_image": wp_rel,
        "min_app_version": "0.1.0",
        "supported_windows": ["win10", "win11"],
        "enabled_modules": enabled_modules,
        "module_configs": module_configs,
        "performance_profile": profile,
        "assets": assets,
    }

    manifest_bytes = json.dumps(manifest, indent=2).encode("utf-8")
    with open(os.path.join(pack_dir, "theme.json"), "wb") as f:
        f.write(manifest_bytes)

    archive_path = os.path.join(THEMES_DIR, f"{pack_id}.theme68")
    with zipfile.ZipFile(archive_path, "w", compression=zipfile.ZIP_DEFLATED) as zf:
        zf.writestr("theme.json", manifest_bytes)
        for asset in assets:
            rel = asset["relative_path"]
            zf.write(os.path.join(pack_dir, rel), arcname=rel)


def main():
    chime = make_chime_wav()
    cur = make_arrow_cur()

    build_pack(
        "nord-midnight",
        "Nord Midnight",
        "theme68",
        "Arctic slate dark desktop with subtle cyan horizon accent.",
        "balanced",
        False,
        "#88C0D0",
        make_gradient_png(960, 540, (15, 23, 42), (30, 41, 59), (136, 192, 208)),
        chime,
        None,
    )
    build_pack(
        "solar-daylight",
        "Solar Daylight",
        "theme68",
        "Clean light-mode desktop tuned for low battery and daytime readability.",
        "eco",
        True,
        "#0284C7",
        make_gradient_png(960, 540, (226, 238, 250), (248, 250, 252), (56, 189, 248)),
        None,
        None,
    )
    build_pack(
        "cyber-slate",
        "Cyber Slate",
        "theme68",
        "Deep slate workspace with electric cyan accents, custom cursor, and chime.",
        "balanced",
        False,
        "#22D3EE",
        make_gradient_png(960, 540, (9, 14, 24), (17, 29, 48), (34, 211, 238)),
        chime,
        cur,
    )

    ash_cur = make_arrow_cur(fill=(28, 28, 28, 255), border_rgba=(224, 224, 224, 255))
    ash_widgets = {
        "enabled": True,
        "grid_size": 16,
        "items": [
            {
                "id": f"ash-{kind}",
                "kind": kind,
                "enabled": True,
                "x": 32,
                "y": 32 + idx * 112,
                "width": 240,
                "height": 96,
                "scale": 1.0,
                "opacity": 0.92,
                "font_family": "Consolas",
                "font_size": 22.0,
                "text_color": "#E0E0E0",
                "background_color": "#121212DC",
                "accent_color": "#9E9E9E",
                "snap_to_grid": True,
                "click_through": False,
                "custom_text": "ash",
            }
            for idx, kind in enumerate(["clock", "cpu", "ram", "network"])
        ],
    }
    build_pack(
        "ash-monochrome",
        "Ash Monochrome",
        "theme68",
        "Monochrome dark obsidian workspace (#121212 / #626262 / #E0E0E0) with HUD widgets and matte cursor.",
        "balanced",
        False,
        "#626262",
        make_gradient_png(1920, 1080, (8, 8, 8), (18, 18, 18), (64, 38, 40)),
        None,
        ash_cur,
        ash_widgets,
    )
    print("Generated 4 sample theme packs in assets/themes/")


if __name__ == "__main__":
    main()
