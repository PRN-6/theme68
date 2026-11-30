import os
import struct
import zlib

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CHAR_DIR = os.path.join(ROOT, "assets", "characters")
os.makedirs(CHAR_DIR, exist_ok=True)


def make_sprite_sheet() -> bytes:
    """Generates a 256x256 (4x4 grid of 64x64 frames) RGBA pixel-fox sprite sheet.
    Row 0: Idle, Row 1: Walk, Row 2: Run, Row 3: Sleep.
    """
    frame = 64
    cols, rows = 4, 4
    w, h = frame * cols, frame * rows
    buf = bytearray(w * h * 4)

    def put_px(x: int, y: int, rgba: tuple[int, int, int, int]):
        if 0 <= x < w and 0 <= y < h:
            i = (y * w + x) * 4
            buf[i : i + 4] = bytes(rgba)

    def fill_rect(x0: int, y0: int, rw: int, rh: int, rgba: tuple[int, int, int, int]):
        for yy in range(y0, y0 + rh):
            for xx in range(x0, x0 + rw):
                put_px(xx, yy, rgba)

    orange = (249, 115, 22, 255)
    dark_orange = (194, 65, 12, 255)
    cream = (255, 247, 237, 255)
    eye = (15, 23, 42, 255)
    accent = (56, 189, 248, 255)

    for row in range(rows):
        for col in range(cols):
            ox = col * frame
            oy = row * frame
            bob = -2 if (row in (1, 2) and col % 2 == 1) else (1 if row == 0 and col >= 2 else 0)
            sleep = row == 3

            # Tail
            tail_y = oy + 36 + bob + (2 if col % 2 else 0)
            fill_rect(ox + 10, tail_y, 12, 8, dark_orange)
            fill_rect(ox + 8, tail_y, 5, 6, cream)

            # Body
            body_h = 12 if sleep else 16
            body_y = oy + (38 if sleep else 32 + bob)
            fill_rect(ox + 20, body_y, 24, body_h, orange)
            fill_rect(ox + 26, body_y + 4, 14, body_h - 6, cream)

            # Head
            head_y = oy + (34 if sleep else 20 + bob)
            fill_rect(ox + 32, head_y, 18, 15, orange)
            fill_rect(ox + 38, head_y + 7, 11, 7, cream)

            # Ears
            fill_rect(ox + 33, head_y - 5, 5, 5, dark_orange)
            fill_rect(ox + 44, head_y - 5, 5, 5, dark_orange)

            # Eyes / Sleep Zzz
            if sleep:
                fill_rect(ox + 41, head_y + 5, 4, 2, eye)
                if col % 2 == 0:
                    fill_rect(ox + 48, oy + 18, 5, 2, accent)
                    fill_rect(ox + 48, oy + 22, 5, 2, accent)
            else:
                fill_rect(ox + 42, head_y + 4, 3, 3, eye)
                fill_rect(ox + 49, head_y + 8, 2, 2, eye)

            # Legs
            if not sleep:
                stride = (col - 1.5) * (4 if row == 2 else (2 if row == 1 else 0))
                fill_rect(ox + 23 + int(stride), oy + 48, 4, 6, dark_orange)
                fill_rect(ox + 38 - int(stride), oy + 48, 4, 6, dark_orange)

    def chunk(tag: bytes, data: bytes) -> bytes:
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)

    raw = b"".join(b"\x00" + bytes(buf[y * w * 4 : (y + 1) * w * 4]) for y in range(h))
    ihdr = struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b"")


def main():
    out_path = os.path.join(CHAR_DIR, "pixel-fox.png")
    with open(out_path, "wb") as f:
        f.write(make_sprite_sheet())
    print(f"Generated {out_path} ({os.path.getsize(out_path)} bytes)")


if __name__ == "__main__":
    main()
